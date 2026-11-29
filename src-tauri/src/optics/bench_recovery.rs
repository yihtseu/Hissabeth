//! Alignment recoverability: which declared actuators the detector readouts
//! resolve, a travel-bounded Levenberg–Marquardt alignment from a given
//! misalignment, and a seeded Monte Carlo of what remains after alignment.
//!
//! State: one value per declared actuator ([`Bench::actuators`]): a mount
//! axis in quarter turns of its adjuster, a stage position in mm, a PZT in µm.
//! A misalignment `e` is the physical setting minus the knob reading; the knob
//! `k` stays within its travel and the bench sees `k + e`.
//!
//! Readouts: for every detector lit at the nominal setting, the centroid of
//! the arriving centre rays in the detector's local (transverse, height) mm
//! and their power as a fraction of the launched power. Each ray counts with
//! the share of its Gaussian beam (radius from the envelope) that the circular
//! aperture passes, so power falls smoothly as the beam walks off. Power is
//! the incoherent ray power; interference fringes belong to `bench_readout`.
use super::{
    System, V3, add,
    bench::{Actuator, Bench, Kind, local},
    center_bench, envelope, scale, sub,
};
use crate::optics::epsilon::TOLERANCES;
use serde::Serialize;
use std::collections::BTreeMap;

/// Readout noise that weights the Jacobian rows.
const CENTROID_SIGMA_MM: f64 = TOLERANCES.recovery.centroid_sigma_mm;
const POWER_SIGMA: f64 = TOLERANCES.recovery.power_sigma;
/// Adjuster stroke either side of centre assumed for a kinematic mount.
const MOUNT_STROKE_MM: f64 = 3.;
/// Actuator steps that scale the Jacobian columns.
const QUARTER_TURN: f64 = 1.;
const STAGE_STEP_MM: f64 = 0.01;
const PZT_STEP_UM: f64 = 0.1;
/// A detector counts as lit at this fraction of its nominal power.
const LIT: f64 = TOLERANCES.recovery.lit;
/// Below one noise σ per actuator step a direction is not resolvable.
const RESOLVABLE: f64 = TOLERANCES.recovery.resolvable;
/// An actuator is unresolved when this share of its step is unobservable.
const HIDDEN: f64 = TOLERANCES.recovery.hidden;
const MAX_SCAN_POINTS: usize = 4096;
const LM_ITERATIONS: usize = 40;
/// Converged when the weighted readout RMS falls below this many σ.
const CONVERGED: f64 = TOLERANCES.recovery.converged;

struct Dof {
    id: String,
    actuator: Actuator,
    unit: &'static str,
    scale: f64,
    travel: [f64; 2],
    nominal: f64,
    /// Mount tilt per quarter turn (rad); unused for stages.
    radians: f64,
    /// Lost-beam scan step.
    scan_step: f64,
}

impl Dof {
    fn clamp(&self, value: f64) -> f64 {
        value.clamp(self.travel[0], self.travel[1])
    }
    fn at_bound(&self, value: f64) -> Option<f64> {
        let near = |b: f64| (value - b).abs() <= TOLERANCES.recovery.bound * b.abs().max(1.);
        if near(self.travel[1]) {
            Some(1.)
        } else if near(self.travel[0]) {
            Some(-1.)
        } else {
            None
        }
    }
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct DofReport {
    id: String,
    unit: &'static str,
    /// Actuator step one Jacobian column is scaled by.
    scale: f64,
    travel: [f64; 2],
    nominal: f64,
    /// Difference used at the nominal setting: `central`, or `forward` /
    /// `backward` next to a travel end; `none` when the travel is shorter
    /// than the step, `lost` when a probe loses the beam.
    difference: &'static str,
    /// Share of a unit step on this actuator lying in the unobservable
    /// directions, ‖P_null e‖²: 0 when the readouts pin it down alone.
    hidden: f64,
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct ReadoutRow {
    /// `<detector>:y` and `<detector>:z` (centroid, mm) or `<detector>:power`
    /// (fraction of launched power).
    id: String,
    unit: &'static str,
    sigma: f64,
    nominal: f64,
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct Direction {
    /// Weighted singular value: readout σ per actuator step along it.
    singular_value: f64,
    /// Unit actuator combination (in steps), components of at least 0.05.
    components: Vec<(String, f64)>,
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct Simulation {
    misalignment: BTreeMap<String, f64>,
    /// Deterministic scan run because a lit detector was dark.
    #[serde(skip_serializing_if = "Option::is_none")]
    scan: Option<ScanReport>,
    /// Whether every nominally lit detector receives light at the end.
    found: bool,
    iterations: usize,
    knobs: BTreeMap<String, f64>,
    /// Physical setting minus nominal after alignment.
    residual: BTreeMap<String, f64>,
    /// Weighted readout RMS after alignment, in σ; null when the beam is lost.
    readout_rms: Option<f64>,
    /// Actuators held at a travel end that the fit still pushes outward.
    saturated: Vec<String>,
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct ScanReport {
    actuators: Vec<String>,
    steps: Vec<f64>,
    points: usize,
    found: bool,
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct DofSpread {
    id: String,
    rms: f64,
    max_abs: f64,
    /// Samples ending with this actuator saturated.
    saturated: usize,
}

#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct MonteCarlo {
    seed: u32,
    samples: usize,
    /// Samples ending with the beam found and readouts within 1 σ RMS.
    recovered: usize,
    /// Samples that needed the lost-beam scan.
    scanned: usize,
    /// Samples whose scan did not find the beam.
    lost: usize,
    /// Residual physical misalignment after alignment, per actuator.
    residual: Vec<DofSpread>,
    /// Weighted readout RMS (σ) percentiles over samples with the beam found.
    readout_rms_p50: Option<f64>,
    readout_rms_p90: Option<f64>,
    readout_rms_max: Option<f64>,
}

/// Recoverability of the declared actuators from the detector readouts.
#[derive(schemars::JsonSchema, Serialize)]
pub(crate) struct Recovery {
    centroid_sigma_mm: f64,
    power_sigma: f64,
    /// Mount travel is ± this adjuster stroke, in quarter turns per mount.
    mount_stroke_mm: f64,
    actuators: Vec<DofReport>,
    readouts: Vec<ReadoutRow>,
    /// d readout / d actuator at the nominal setting, rows as `readouts`,
    /// columns as `actuators`, in their units.
    jacobian: Vec<Vec<f64>>,
    /// Of the Jacobian weighted to readout σ per actuator step, descending.
    singular_values: Vec<f64>,
    /// Numerical rank (σ above 1e-9 of the largest, `recovery.rank`).
    rank: usize,
    /// Directions moving the readouts by at least 1 σ per actuator step.
    resolvable_rank: usize,
    /// Largest over smallest weighted singular value; null when singular.
    condition_number: Option<f64>,
    /// Largest over smallest of the numerically nonzero singular values: the
    /// conditioning within the observable subspace.
    observable_condition_number: Option<f64>,
    /// Actuator combinations moving the readouts by less than 1 σ per step.
    unobservable: Vec<Direction>,
    /// Actuators whose misalignment the readouts cannot resolve: at least 1%
    /// of a unit step on them lies in the unobservable directions, so it can
    /// be traded against the other actuators without changing the readouts.
    unresolved: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    simulation: Option<Simulation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    monte_carlo: Option<MonteCarlo>,
}

/// Fraction of a circular Gaussian beam (1/e² radius `w`) centred `d` from the
/// centre of a circular aperture of radius `a` that the aperture passes:
/// ∫₀ᵃ (4r/w²) exp(−2(r−d)²/w²) I₀ₑ(4rd/w²) dr.
fn gaussian_in_circle(d: f64, w: f64, a: f64) -> f64 {
    if !(w.is_finite() && w > 0.) {
        return if d <= a { 1. } else { 0. };
    }
    let (lo, hi) = ((d - 6. * w).max(0.), (d + 6. * w).min(a));
    if hi <= lo {
        return 0.;
    }
    let f = |r: f64| {
        let x = 4. * r * d / (w * w);
        4. * r / (w * w) * (-2. * (r - d).powi(2) / (w * w)).exp() * i0e(x)
    };
    let n = 256;
    let h = (hi - lo) / n as f64;
    let sum: f64 = (0..=n)
        .map(|i| {
            let weight = if i == 0 || i == n {
                1.
            } else if i % 2 == 1 {
                4.
            } else {
                2.
            };
            weight * f(lo + i as f64 * h)
        })
        .sum();
    (sum * h / 3.).clamp(0., 1.)
}

/// Exponentially scaled modified Bessel function e⁻ˣ I₀(x), x ≥ 0
/// (Abramowitz & Stegun 9.8.1–9.8.2).
fn i0e(x: f64) -> f64 {
    if x <= 3.75 {
        let t = (x / 3.75).powi(2);
        let poly = [
            1., 3.5156229, 3.0899424, 1.2067492, 0.2659732, 0.0360768, 0.0045813,
        ];
        poly.iter().rev().fold(0., |acc, c| acc * t + c) * (-x).exp()
    } else {
        let t = 3.75 / x;
        let poly = [
            0.39894228,
            0.01328592,
            0.00225319,
            -0.00157565,
            0.00916281,
            -0.02057706,
            0.02635537,
            -0.01647633,
            0.00392377,
        ];
        poly.iter().rev().fold(0., |acc, c| acc * t + c) / x.sqrt()
    }
}

/// One-sided Jacobi SVD of the matrix given by its columns: singular values
/// in descending order with their right singular vectors.
fn svd(columns: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = columns.len();
    let mut u = columns.to_vec();
    let mut v: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    for _ in 0..80 {
        let mut rotated = false;
        for p in 0..n {
            for q in p + 1..n {
                let (alpha, beta, gamma) =
                    (dot(&u[p], &u[p]), dot(&u[q], &u[q]), dot(&u[p], &u[q]));
                if gamma == 0. || gamma.abs() <= TOLERANCES.recovery.jacobi * (alpha * beta).sqrt()
                {
                    continue;
                }
                rotated = true;
                let zeta = (beta - alpha) / (2. * gamma);
                let t = zeta.signum() / (zeta.abs() + (1. + zeta * zeta).sqrt());
                let c = 1. / (1. + t * t).sqrt();
                let s = c * t;
                for m in [&mut u, &mut v] {
                    let (a, b) = m.split_at_mut(q);
                    for (x, y) in a[p].iter_mut().zip(b[0].iter_mut()) {
                        let (xp, yq) = (*x, *y);
                        *x = c * xp - s * yq;
                        *y = s * xp + c * yq;
                    }
                }
            }
        }
        if !rotated {
            break;
        }
    }
    let mut order: Vec<_> = (0..n).map(|j| (dot(&u[j], &u[j]).sqrt(), j)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    (
        order.iter().map(|o| o.0).collect(),
        order.iter().map(|o| v[o.1].clone()).collect(),
    )
}

/// SplitMix64, for reproducible draws from an explicit seed.
struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    /// Box–Muller standard normal.
    fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        (-2. * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

struct Model<'a> {
    scene: Bench,
    /// Periscope mirrors, which keep their layer when a stage moves them.
    periscope: Vec<String>,
    system: &'a System,
    dofs: Vec<Dof>,
    /// Detector element indices read, and their nominal raw readouts.
    detectors: Vec<usize>,
    nominal: Vec<f64>,
    sigma: Vec<f64>,
}

struct ShellWalk<'a> {
    radius: i64,
    ranges: &'a [(i64, i64)],
    /// `later[d]`: an actuator at depth d or after can reach the shell.
    later: &'a [bool],
    scan: &'a [usize],
    start: &'a [f64],
    error: &'a [f64],
    report: &'a mut ScanReport,
    knob: &'a mut [f64],
}

struct Outcome {
    scan: Option<ScanReport>,
    found: bool,
    iterations: usize,
    knob: Vec<f64>,
    rms: Option<f64>,
    saturated: Vec<usize>,
}

impl Model<'_> {
    /// The scene at physical actuator values.
    fn setting(&self, physical: &[f64]) -> Bench {
        let mut bench = self.scene.clone();
        for (dof, &value) in self.dofs.iter().zip(physical) {
            let delta = value - dof.nominal;
            let (stage, mm) = match dof.actuator {
                Actuator::Tilt { element, axis } => {
                    if let Some(rotation) = bench.elements[element].rotation.as_mut() {
                        rotation[axis] += (delta * dof.radians).to_degrees();
                    }
                    continue;
                }
                Actuator::Stage(stage) => (stage, delta),
                Actuator::Pzt(stage) => (stage, delta / 1000.),
            };
            let axis: V3 = bench.stages[stage].axis;
            let members = bench.stages[stage].members.clone();
            for e in bench
                .elements
                .iter_mut()
                .filter(|e| members.contains(&e.id))
            {
                e.position = add(e.position, scale(axis, mm));
                // A moved member is physically off its nominal layer height;
                // periscope mirrors are exempt from it already.
                if mm != 0. && !self.periscope.contains(&e.id) {
                    e.layer = None;
                }
            }
        }
        bench
    }

    /// Per detector: power fraction and centroid (NaN when dark).
    fn read(&self, physical: &[f64], detectors: &[usize]) -> Result<Vec<(f64, [f64; 2])>, String> {
        let bench = center_bench(&self.setting(physical));
        let trace = bench.trace_resolved(self.system)?;
        let gaussian = envelope(&bench, self.system, &trace)?;
        let launched = trace.power.launched.max(f64::MIN_POSITIVE);
        Ok(detectors
            .iter()
            .map(|&d| {
                let e = &bench.elements[d];
                let (mut p, mut y, mut z) = (0., 0., 0.);
                for (i, segment) in trace.segments.iter().enumerate() {
                    if segment.element.as_deref() != Some(e.id.as_str())
                        || !matches!(segment.status.as_str(), "hit" | "clipped")
                    {
                        continue;
                    }
                    let h = local(sub(segment.to, e.position), e.rotation());
                    let w = gaussian.segments.get(i).map_or(0., |g| g.w_to);
                    let power = segment.power * gaussian_in_circle(h[1].hypot(h[2]), w, e.aperture);
                    p += power;
                    y += power * h[1];
                    z += power * h[2];
                }
                (p / launched, [y / p, z / p])
            })
            .collect())
    }

    /// Raw readouts `[y, z, power]` per read detector, or None when one of
    /// them is dark.
    fn values(&self, physical: &[f64]) -> Result<Option<Vec<f64>>, String> {
        let reading = self.read(physical, &self.detectors)?;
        let mut out = Vec::with_capacity(3 * reading.len());
        for (k, (p, [y, z])) in reading.into_iter().enumerate() {
            if p.is_nan() || p < LIT * self.nominal[3 * k + 2] || !y.is_finite() || !z.is_finite() {
                return Ok(None);
            }
            out.extend([y, z, p]);
        }
        Ok(Some(out))
    }

    fn residual(&self, values: &[f64]) -> Vec<f64> {
        values
            .iter()
            .zip(&self.nominal)
            .zip(&self.sigma)
            .map(|((v, n), s)| (v - n) / s)
            .collect()
    }

    /// Raw Jacobian columns at knob `k` with misalignment `e`, and the
    /// difference used per actuator.
    fn jacobian(
        &self,
        knob: &[f64],
        error: &[f64],
        here: &[f64],
    ) -> Result<(Vec<Vec<f64>>, Vec<&'static str>), String> {
        let physical =
            |k: &[f64]| -> Vec<f64> { k.iter().zip(error).map(|(k, e)| k + e).collect() };
        let mut columns = Vec::with_capacity(self.dofs.len());
        let mut kinds = Vec::with_capacity(self.dofs.len());
        for (j, dof) in self.dofs.iter().enumerate() {
            let h = 0.1 * dof.scale;
            let [lo, hi] = dof.travel;
            let (up, down, kind) = if knob[j] + h <= hi && knob[j] - h >= lo {
                (h, -h, "central")
            } else if knob[j] + h <= hi {
                (h, 0., "forward")
            } else if knob[j] - h >= lo {
                (0., -h, "backward")
            } else {
                columns.push(vec![0.; here.len()]);
                kinds.push("none");
                continue;
            };
            let at = |offset: f64| -> Result<Option<Vec<f64>>, String> {
                if offset == 0. {
                    return Ok(Some(here.to_vec()));
                }
                let mut k = knob.to_vec();
                k[j] += offset;
                self.values(&physical(&k))
            };
            let difference = |a: &[f64], b: &[f64], span: f64| -> Vec<f64> {
                a.iter().zip(b).map(|(a, b)| (a - b) / span).collect()
            };
            // A probe that loses the beam falls back to the other side.
            match (at(up)?, at(down)?) {
                (Some(a), Some(b)) => {
                    columns.push(difference(&a, &b, up - down));
                    kinds.push(kind);
                }
                (Some(a), None) if up != 0. => {
                    columns.push(difference(&a, here, up));
                    kinds.push("forward");
                }
                (None, Some(b)) if down != 0. => {
                    columns.push(difference(here, &b, -down));
                    kinds.push("backward");
                }
                _ => {
                    columns.push(vec![0.; here.len()]);
                    kinds.push("lost");
                }
            }
        }
        Ok((columns, kinds))
    }

    /// Columns weighted to readout σ per actuator step.
    fn weighted(&self, columns: &[Vec<f64>]) -> Vec<Vec<f64>> {
        columns
            .iter()
            .zip(&self.dofs)
            .map(|(column, dof)| {
                column
                    .iter()
                    .zip(&self.sigma)
                    .map(|(v, s)| v * dof.scale / s)
                    .collect()
            })
            .collect()
    }

    /// Deterministic search for the beam: L∞ shells of a grid over `scan`,
    /// each shell in lexicographic order of the offsets, within travel. Only
    /// in-travel points of the shell are generated, so the work is bounded by
    /// the points tried (at most `MAX_SCAN_POINTS`) times the dimension.
    fn scan(&self, knob: &mut [f64], error: &[f64], scan: &[usize]) -> Result<ScanReport, String> {
        let mut report = ScanReport {
            actuators: scan.iter().map(|&j| self.dofs[j].id.clone()).collect(),
            steps: scan.iter().map(|&j| self.dofs[j].scan_step).collect(),
            points: 0,
            found: false,
        };
        let start = knob.to_vec();
        // Grid offsets within travel along each scanned actuator.
        let ranges: Vec<(i64, i64)> = scan
            .iter()
            .map(|&j| {
                let dof = &self.dofs[j];
                let steps = |b: f64| (b - start[j]) / dof.scan_step;
                let lo = (steps(dof.travel[0]) - TOLERANCES.geometry.count_rounding)
                    .ceil()
                    .max(-1e6) as i64;
                let hi = (steps(dof.travel[1]) + TOLERANCES.geometry.count_rounding)
                    .floor()
                    .min(1e6) as i64;
                (lo.min(0), hi.max(0))
            })
            .collect();
        let reach = ranges
            .iter()
            .map(|&(lo, hi)| (-lo).max(hi))
            .max()
            .unwrap_or(0);
        let mut offsets = Vec::with_capacity(scan.len());
        for radius in 1..=reach {
            // Whether an actuator at or after each depth can reach the shell.
            let mut later = vec![false; scan.len() + 1];
            for depth in (0..scan.len()).rev() {
                let (lo, hi) = ranges[depth];
                later[depth] = later[depth + 1] || -lo >= radius || hi >= radius;
            }
            let stop = self.shell(
                &mut ShellWalk {
                    radius,
                    ranges: &ranges,
                    later: &later,
                    scan,
                    start: &start,
                    error,
                    report: &mut report,
                    knob: &mut *knob,
                },
                0,
                false,
                &mut offsets,
            )?;
            if stop {
                break;
            }
        }
        Ok(report)
    }

    /// Visits the shell's in-travel points below `depth`; true to stop.
    fn shell(
        &self,
        walk: &mut ShellWalk<'_>,
        depth: usize,
        on_shell: bool,
        offsets: &mut Vec<i64>,
    ) -> Result<bool, String> {
        if depth == walk.ranges.len() {
            let mut k = walk.start.to_vec();
            for (&j, &o) in walk.scan.iter().zip(offsets.iter()) {
                let dof = &self.dofs[j];
                k[j] = dof.clamp(walk.start[j] + o as f64 * dof.scan_step);
            }
            walk.report.points += 1;
            let physical: Vec<f64> = k.iter().zip(walk.error).map(|(k, e)| k + e).collect();
            if self.values(&physical)?.is_some() {
                walk.knob.copy_from_slice(&k);
                walk.report.found = true;
                return Ok(true);
            }
            return Ok(walk.report.points >= MAX_SCAN_POINTS);
        }
        let r = walk.radius;
        let (lo, hi) = walk.ranges[depth];
        for o in lo.max(-r)..=hi.min(r) {
            let reached = on_shell || o.abs() == r;
            if !reached && !walk.later[depth + 1] {
                continue;
            }
            offsets.push(o);
            let stop = self.shell(walk, depth + 1, reached, offsets)?;
            offsets.pop();
            if stop {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn simulate(&self, error: &[f64], scan: &[usize]) -> Result<Outcome, String> {
        let mut knob: Vec<f64> = self.dofs.iter().map(|d| d.nominal).collect();
        let physical =
            |k: &[f64]| -> Vec<f64> { k.iter().zip(error).map(|(k, e)| k + e).collect() };
        let mut scan_report = None;
        let mut values = self.values(&physical(&knob))?;
        if values.is_none() {
            let report = self.scan(&mut knob, error, scan)?;
            if report.found {
                values = self.values(&physical(&knob))?;
            }
            scan_report = Some(report);
        }
        let Some(mut values) = values else {
            return Ok(Outcome {
                scan: scan_report,
                found: false,
                iterations: 0,
                knob,
                rms: None,
                saturated: vec![],
            });
        };
        let cost = |v: &[f64]| self.residual(v).iter().map(|r| r * r).sum::<f64>();
        let rms = |c: f64| (c / self.nominal.len().max(1) as f64).sqrt();
        let mut current = cost(&values);
        let mut damping = TOLERANCES.recovery.damping_start;
        let mut iterations = 0;
        while iterations < LM_ITERATIONS
            && rms(current) > CONVERGED
            && damping < TOLERANCES.recovery.damping_cap
        {
            iterations += 1;
            let (columns, _) = self.jacobian(&knob, error, &values)?;
            let weighted = self.weighted(&columns);
            let residual = self.residual(&values);
            let Some(step) = super::alignment_solver::least_squares(&weighted, &residual, damping)
            else {
                break;
            };
            let trial: Vec<f64> = knob
                .iter()
                .zip(&step)
                .zip(&self.dofs)
                .map(|((k, s), dof)| dof.clamp(k + s * dof.scale))
                .collect();
            if trial == knob {
                break;
            }
            match self.values(&physical(&trial))? {
                Some(next) if cost(&next) < current => {
                    knob = trial;
                    current = cost(&next);
                    values = next;
                    damping = (damping / 4.).max(TOLERANCES.alignment.damping_floor);
                }
                _ => damping *= 10.,
            }
        }
        let saturated = if rms(current) > CONVERGED {
            // Descent moves along −gradient; saturated when that leaves the travel.
            let (columns, _) = self.jacobian(&knob, error, &values)?;
            let residual = self.residual(&values);
            let gradient: Vec<f64> = self
                .weighted(&columns)
                .iter()
                .map(|c| c.iter().zip(&residual).map(|(a, b)| a * b).sum())
                .collect();
            self.dofs
                .iter()
                .enumerate()
                .filter(|(j, dof)| {
                    dof.at_bound(knob[*j])
                        .is_some_and(|side| -gradient[*j] * side > TOLERANCES.recovery.gradient)
                })
                .map(|(j, _)| j)
                .collect()
        } else {
            vec![]
        };
        Ok(Outcome {
            scan: scan_report,
            found: true,
            iterations,
            knob,
            rms: Some(rms(current)),
            saturated,
        })
    }
}

pub(crate) fn recovery(bench: &Bench, system: &System) -> Result<Option<Recovery>, String> {
    let actuators = bench.actuators();
    if actuators.is_empty() {
        return Ok(None);
    }
    let mut scene = bench.resolved_stages()?.into_owned();
    // Named branches, folds, assertions, relays and notes describe the nominal
    // layout and do not change the physical trace; a perturbed setting need
    // not satisfy them.
    scene.branches.clear();
    scene.folds.clear();
    scene.assertions.clear();
    scene.relays.clear();
    scene.annotations.clear();
    // Inputs awaiting the user's value are checked against the nominal layout.
    scene.pending.clear();
    let dofs: Vec<Dof> = actuators
        .into_iter()
        .map(|(id, actuator)| match actuator {
            Actuator::Tilt { element, .. } => {
                let e = &bench.elements[element];
                let pitch = 0.25 * 25.4 / e.screw_tpi.unwrap_or(100.);
                let travel = MOUNT_STROKE_MM / pitch;
                Dof {
                    id,
                    actuator,
                    unit: "quarter_turn",
                    scale: QUARTER_TURN,
                    travel: [-travel, travel],
                    nominal: 0.,
                    radians: pitch / e.lever_arm_mm.unwrap_or(25.4),
                    scan_step: QUARTER_TURN,
                }
            }
            Actuator::Stage(index) => {
                let stage = &bench.stages[index];
                Dof {
                    id,
                    actuator,
                    unit: "mm",
                    scale: STAGE_STEP_MM,
                    travel: stage.travel,
                    nominal: stage.position_mm,
                    radians: 0.,
                    scan_step: 0.5,
                }
            }
            Actuator::Pzt(index) => {
                let pzt = bench.stages[index].pzt.as_ref().expect("PZT actuator");
                Dof {
                    id,
                    actuator,
                    unit: "µm",
                    scale: PZT_STEP_UM,
                    travel: pzt.range_um,
                    nominal: pzt.value_um,
                    radians: 0.,
                    scan_step: (pzt.range_um[1] - pzt.range_um[0]) / 8.,
                }
            }
        })
        .collect();
    let periscope = scene
        .periscopes
        .iter()
        .flat_map(|p| [p.lower.clone(), p.upper.clone()])
        .collect();
    let mut model = Model {
        scene,
        periscope,
        system,
        dofs,
        detectors: vec![],
        nominal: vec![],
        sigma: vec![],
    };
    let nominal_knob: Vec<f64> = model.dofs.iter().map(|d| d.nominal).collect();
    let all: Vec<usize> = (0..model.scene.elements.len())
        .filter(|&i| model.scene.elements[i].kind == Kind::Detector)
        .collect();
    let mut readouts = Vec::new();
    for (&d, (p, [y, z])) in all.iter().zip(model.read(&nominal_knob, &all)?) {
        if p > TOLERANCES.recovery.dark && y.is_finite() && z.is_finite() {
            model.detectors.push(d);
            model.nominal.extend([y, z, p]);
            model
                .sigma
                .extend([CENTROID_SIGMA_MM, CENTROID_SIGMA_MM, POWER_SIGMA]);
            let id = &model.scene.elements[d].id;
            for (axis, unit, sigma, value) in [
                ("y", "mm", CENTROID_SIGMA_MM, y),
                ("z", "mm", CENTROID_SIGMA_MM, z),
                ("power", "fraction", POWER_SIGMA, p),
            ] {
                readouts.push(ReadoutRow {
                    id: format!("{id}:{axis}"),
                    unit,
                    sigma,
                    nominal: value,
                });
            }
        }
    }
    let zero = vec![0.; model.dofs.len()];
    let nominal_values = model.nominal.clone();
    let (columns, differences) = model.jacobian(&nominal_knob, &zero, &nominal_values)?;
    let (singular_values, vectors) = svd(&model.weighted(&columns));
    let largest = singular_values.first().copied().unwrap_or(0.);
    let rank = singular_values
        .iter()
        .filter(|&&s| largest > 0. && s > TOLERANCES.recovery.rank * largest)
        .count();
    let resolvable_rank = singular_values.iter().filter(|&&s| s >= RESOLVABLE).count();
    let smallest = singular_values.last().copied().unwrap_or(0.);
    let condition_number =
        (largest > 0. && rank == singular_values.len() && rank <= readouts.len())
            .then(|| largest / smallest);
    let observable_condition_number = (rank > 0).then(|| largest / singular_values[rank - 1]);
    let mut hidden = vec![0.; model.dofs.len()];
    let mut unobservable = Vec::new();
    for (s, v) in singular_values.iter().zip(&vectors) {
        if *s >= RESOLVABLE {
            continue;
        }
        for (h, c) in hidden.iter_mut().zip(v) {
            *h += c * c;
        }
        let mut components: Vec<_> = v
            .iter()
            .zip(&model.dofs)
            .filter(|(c, _)| c.abs() >= TOLERANCES.recovery.component_share)
            .map(|(c, dof)| (dof.id.clone(), *c))
            .collect();
        components.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        unobservable.push(Direction {
            singular_value: *s,
            components,
        });
    }
    let unresolved: Vec<String> = model
        .dofs
        .iter()
        .zip(&hidden)
        .filter(|(_, h)| **h >= HIDDEN)
        .map(|(dof, _)| dof.id.clone())
        .collect();
    let jacobian = (0..nominal_values.len())
        .map(|i| columns.iter().map(|c| c[i]).collect())
        .collect();
    let spec = bench.recovery.clone().unwrap_or_default();
    let index = |id: &String| model.dofs.iter().position(|d| &d.id == id);
    let scan: Vec<usize> = if spec.scan.is_empty() {
        (0..model.dofs.len())
            .filter(|&j| matches!(model.dofs[j].actuator, Actuator::Tilt { .. }))
            .collect()
    } else {
        spec.scan.iter().filter_map(index).collect()
    };
    let simulation = if spec.misalignment.is_empty() {
        None
    } else {
        let mut error = zero.clone();
        for (id, value) in &spec.misalignment {
            if let Some(j) = index(id) {
                error[j] = *value;
            }
        }
        let outcome = model.simulate(&error, &scan)?;
        let named = |values: &[f64]| -> BTreeMap<String, f64> {
            model
                .dofs
                .iter()
                .zip(values)
                .map(|(d, v)| (d.id.clone(), *v))
                .collect()
        };
        let residual: Vec<f64> = outcome
            .knob
            .iter()
            .zip(&error)
            .zip(&model.dofs)
            .map(|((k, e), d)| k + e - d.nominal)
            .collect();
        Some(Simulation {
            misalignment: spec.misalignment.clone(),
            scan: outcome.scan,
            found: outcome.found,
            iterations: outcome.iterations,
            knobs: named(&outcome.knob),
            residual: named(&residual),
            readout_rms: outcome.rms,
            saturated: outcome
                .saturated
                .iter()
                .map(|&j| model.dofs[j].id.clone())
                .collect(),
        })
    };
    let monte_carlo = match &spec.monte_carlo {
        None => None,
        Some(mc) => {
            let mut rng = Rng(u64::from(mc.seed));
            let n = model.dofs.len();
            let mut sum2 = vec![0.; n];
            let mut max_abs = vec![0_f64; n];
            let mut saturated = vec![0; n];
            let (mut recovered, mut scanned, mut lost) = (0, 0, 0);
            let mut rms = Vec::new();
            // Draw every trial's misalignment in seed order, simulate the
            // independent trials in parallel, then fold them in trial order.
            let errors: Vec<Vec<f64>> = (0..mc.samples)
                .map(|_| {
                    model
                        .dofs
                        .iter()
                        .map(|d| {
                            let sigma = match d.actuator {
                                Actuator::Tilt { .. } => mc.sigma_quarter_turns,
                                Actuator::Stage(_) => mc.sigma_stage_mm,
                                Actuator::Pzt(_) => mc.sigma_pzt_um,
                            };
                            sigma * rng.normal()
                        })
                        .collect()
                })
                .collect();
            let outcomes =
                crate::optics::parallel::par_map(&errors, 1, |error| model.simulate(error, &scan));
            for (error, outcome) in errors.iter().zip(outcomes) {
                let outcome = outcome?;
                if let Some(report) = &outcome.scan {
                    scanned += 1;
                    lost += usize::from(!report.found);
                }
                if let Some(r) = outcome.rms {
                    rms.push(r);
                    recovered += usize::from(r <= RESOLVABLE);
                }
                for j in 0..n {
                    let residual = outcome.knob[j] + error[j] - model.dofs[j].nominal;
                    sum2[j] += residual * residual;
                    max_abs[j] = max_abs[j].max(residual.abs());
                }
                for &j in &outcome.saturated {
                    saturated[j] += 1;
                }
            }
            rms.sort_by(f64::total_cmp);
            let percentile = |q: f64| -> Option<f64> {
                (!rms.is_empty()).then(|| rms[((rms.len() - 1) as f64 * q).round() as usize])
            };
            Some(MonteCarlo {
                seed: mc.seed,
                samples: mc.samples,
                recovered,
                scanned,
                lost,
                residual: model
                    .dofs
                    .iter()
                    .enumerate()
                    .map(|(j, d)| DofSpread {
                        id: d.id.clone(),
                        rms: (sum2[j] / mc.samples as f64).sqrt(),
                        max_abs: max_abs[j],
                        saturated: saturated[j],
                    })
                    .collect(),
                readout_rms_p50: percentile(0.5),
                readout_rms_p90: percentile(0.9),
                readout_rms_max: percentile(1.),
            })
        }
    };
    Ok(Some(Recovery {
        centroid_sigma_mm: CENTROID_SIGMA_MM,
        power_sigma: POWER_SIGMA,
        mount_stroke_mm: MOUNT_STROKE_MM,
        actuators: model
            .dofs
            .iter()
            .zip(differences)
            .zip(&hidden)
            .map(|((d, difference), &hidden)| DofReport {
                id: d.id.clone(),
                unit: d.unit,
                scale: d.scale,
                travel: d.travel,
                nominal: d.nominal,
                difference,
                hidden,
            })
            .collect(),
        readouts,
        jacobian,
        singular_values,
        rank,
        resolvable_rank,
        condition_number,
        observable_condition_number,
        unobservable,
        unresolved,
        simulation,
        monte_carlo,
    }))
}

/// Markdown section for the alignment SOP.
pub(crate) fn markdown(recovery: &Recovery, cell: impl Fn(&str) -> String) -> String {
    use std::fmt::Write;
    let mut out = String::from("\n## Alignment recoverability\n\n");
    let n = recovery.actuators.len();
    writeln!(
        out,
        "Readouts: centroid and power on {} lit detector(s), weighted by σ = {} mm and {} of launched power. Rank {} of {n} actuators ({} resolvable at 1 σ per step); condition number {}.\n",
        recovery.readouts.len() / 3,
        recovery.centroid_sigma_mm,
        recovery.power_sigma,
        recovery.rank,
        recovery.resolvable_rank,
        recovery
            .condition_number
            .map_or_else(|| "∞".to_owned(), |c| format!("{c:.3e}")),
    )
    .unwrap();
    writeln!(
        out,
        "Assumptions: each kinematic mount has ±{} mm of adjuster stroke (an assumed value, not a catalogue figure); power is the incoherent ray power the aperture passes, so interference fringes are not modelled here (see `bench_readout`).\n",
        recovery.mount_stroke_mm
    )
    .unwrap();
    out.push_str("| Actuator | Unit | Step | Travel | Difference | Hidden | Resolved |\n| --- | --- | ---: | --- | --- | ---: | --- |\n");
    for a in &recovery.actuators {
        writeln!(
            out,
            "| {} | {} | {} | {:.3} … {:.3} | {} | {:.3} | {} |",
            cell(&a.id),
            a.unit,
            a.scale,
            a.travel[0],
            a.travel[1],
            a.difference,
            a.hidden,
            if recovery.unresolved.contains(&a.id) {
                "no"
            } else {
                "yes"
            }
        )
        .unwrap();
    }
    if !recovery.unobservable.is_empty() {
        out.push_str("\nUnobservable directions (readout σ per actuator step):\n\n");
        for d in &recovery.unobservable {
            let parts: Vec<_> = d
                .components
                .iter()
                .map(|(id, c)| format!("{c:+.3}·{}", cell(id)))
                .collect();
            writeln!(out, "- {:.3e}: {}", d.singular_value, parts.join(" ")).unwrap();
        }
    }
    if let Some(s) = &recovery.simulation {
        out.push_str("\n### Simulated alignment\n\n");
        if let Some(scan) = &s.scan {
            writeln!(
                out,
                "Beam lost at the start; scanned {} over {} point(s): {}.",
                scan.actuators.join(", "),
                scan.points,
                if scan.found { "found" } else { "not found" }
            )
            .unwrap();
        }
        writeln!(
            out,
            "{} after {} iteration(s), readout RMS {}. Saturated: {}.\n",
            if s.found { "Beam found" } else { "Beam lost" },
            s.iterations,
            s.readout_rms
                .map_or_else(|| "—".to_owned(), |r| format!("{r:.3e} σ")),
            if s.saturated.is_empty() {
                "none".to_owned()
            } else {
                s.saturated.join(", ")
            }
        )
        .unwrap();
        out.push_str(
            "| Actuator | Misalignment | Knob | Residual |\n| --- | ---: | ---: | ---: |\n",
        );
        for (id, knob) in &s.knobs {
            writeln!(
                out,
                "| {} | {:.4} | {knob:.4} | {:.4} |",
                cell(id),
                s.misalignment.get(id).copied().unwrap_or(0.),
                s.residual[id]
            )
            .unwrap();
        }
    }
    if let Some(mc) = &recovery.monte_carlo {
        writeln!(
            out,
            "\n### Monte Carlo (seed {}, {} samples)\n\nRecovered {}; scanned {}, beam not found {}. Readout RMS p50 / p90 / max: {}.\n",
            mc.seed,
            mc.samples,
            mc.recovered,
            mc.scanned,
            mc.lost,
            [mc.readout_rms_p50, mc.readout_rms_p90, mc.readout_rms_max]
                .map(|v| v.map_or_else(|| "—".to_owned(), |v| format!("{v:.3e}")))
                .join(" / ")
        )
        .unwrap();
        out.push_str(
            "| Actuator | Residual RMS | Max | Saturated |\n| --- | ---: | ---: | ---: |\n",
        );
        for r in &mc.residual {
            writeln!(
                out,
                "| {} | {:.4} | {:.4} | {} |",
                cell(&r.id),
                r.rms,
                r.max_abs,
                r.saturated
            )
            .unwrap();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{alignment_guide, export_blueprint, template};
    use super::*;
    use crate::optics::bench::{
        Connection, HeightLayer, MonteCarloSpec, RecoverySpec, Stage, StagePose,
    };

    /// Source → M1 (45° fold, kinematic mount) → detector `distance` mm on.
    fn fold(distance: f64, tpi: f64, lever: f64) -> Bench {
        let mut bench = template("beam_expander_focus").unwrap();
        bench
            .elements
            .retain(|e| ["M1", "D"].contains(&e.id.as_str()));
        let m1 = bench.elements.iter().position(|e| e.id == "M1").unwrap();
        bench.elements[m1].screw_tpi = Some(tpi);
        bench.elements[m1].lever_arm_mm = Some(lever);
        let p = bench.elements[m1].position;
        let d = bench.elements.iter().position(|e| e.id == "D").unwrap();
        bench.elements[d].position = [p[0], p[1] + distance, p[2]];
        bench.connections = vec![
            Connection {
                from: "S1".into(),
                port: "out".into(),
                to: "M1".into(),
            },
            Connection {
                from: "M1".into(),
                port: "reflected".into(),
                to: "D".into(),
            },
        ];
        bench.validate().unwrap();
        bench
    }

    fn spec(misalignment: &[(&str, f64)], scan: &[&str]) -> RecoverySpec {
        RecoverySpec {
            misalignment: misalignment
                .iter()
                .map(|(id, v)| ((*id).into(), *v))
                .collect(),
            scan: scan.iter().map(|id| (*id).into()).collect(),
            monte_carlo: None,
        }
    }

    fn run(bench: &Bench) -> Recovery {
        recovery(bench, &System::default()).unwrap().unwrap()
    }

    #[test]
    fn the_aperture_share_of_a_gaussian_beam_matches_closed_forms() {
        for (w, a) in [(0.5_f64, 1_f64), (1., 1.), (0.3, 2.), (2., 0.5)] {
            let expected = 1. - (-2. * a * a / (w * w)).exp();
            assert!(
                (gaussian_in_circle(0., w, a) - expected).abs() < 1e-7,
                "{w} {a}"
            );
        }
        // A beam centred on the rim loses half (to first order in w/a).
        assert!((gaussian_in_circle(10., 0.05, 10.) - 0.5).abs() < 1e-3);
        assert!(gaussian_in_circle(5., 0.5, 1.) < 1e-12);
        assert!(gaussian_in_circle(0.3, 1e-4, 1.) > 1. - 1e-6);
        assert_eq!(gaussian_in_circle(0.5, 0., 1.), 1.);
        assert_eq!(gaussian_in_circle(1.5, 0., 1.), 0.);
        // e⁻ˣ I₀(x): I₀(1) = 1.2660659, I₀(5) = 27.239872.
        assert!((i0e(1.) - 1.266_065_9 * (-1_f64).exp()).abs() < 1e-7);
        assert!((i0e(5.) - 27.239_872 * (-5_f64).exp()).abs() < 1e-6);
    }

    #[test]
    fn the_jacobi_svd_matches_a_known_decomposition() {
        // Rows [3 0; 4 5]: AᵀA = [25 20; 20 25], eigenvalues 45 and 5.
        let (values, vectors) = svd(&[vec![3., 4.], vec![0., 5.]]);
        assert!((values[0] - 45_f64.sqrt()).abs() < 1e-12);
        assert!((values[1] - 5_f64.sqrt()).abs() < 1e-12);
        let r = std::f64::consts::FRAC_1_SQRT_2;
        assert!((vectors[0][0].abs() - r).abs() < 1e-12 && vectors[0][0] * vectors[0][1] > 0.);
        assert!((vectors[1][0].abs() - r).abs() < 1e-12 && vectors[1][0] * vectors[1][1] < 0.);
        // A repeated column is rank one with the null vector (1, −1)/√2.
        let (values, vectors) = svd(&[vec![1., 2., 2.], vec![1., 2., 2.]]);
        assert!((values[0] - 18_f64.sqrt()).abs() < 1e-12 && values[1] < 1e-12);
        assert!((vectors[1][0] + vectors[1][1]).abs() < 1e-12);
    }

    #[test]
    fn mount_columns_follow_the_mirror_law() {
        // 100 TPI on a 25.4 mm lever: a quarter turn tilts by 2.5 mrad. At 45°
        // incidence the in-plane tilt turns the beam by 2θ, the out-of-plane
        // tilt by √2·θ; the detector is 250 mm on.
        let r = run(&fold(250., 100., 25.4));
        assert_eq!(
            r.readouts.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
            ["D:y", "D:z", "D:power"]
        );
        let ids: Vec<_> = r.actuators.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["M1:pitch", "M1:yaw"]);
        let theta = 0.25 * 25.4 / 100. / 25.4;
        let mut moves: Vec<f64> = (0..2)
            .map(|j| r.jacobian[0][j].hypot(r.jacobian[1][j]))
            .collect();
        moves.sort_by(f64::total_cmp);
        assert!(
            (moves[0] - 2_f64.sqrt() * theta * 250.).abs() < 1e-3 * moves[0],
            "{moves:?}"
        );
        assert!(
            (moves[1] - 2. * theta * 250.).abs() < 1e-3 * moves[1],
            "{moves:?}"
        );
        // Each axis moves the spot along one detector axis only.
        for j in 0..2 {
            assert!(r.jacobian[0][j].abs().min(r.jacobian[1][j].abs()) < 1e-6);
            assert!(r.jacobian[2][j].abs() < 1e-6);
        }
        assert_eq!((r.rank, r.resolvable_rank), (2, 2));
        assert!(r.unresolved.is_empty() && r.unobservable.is_empty());
        assert!(r.condition_number.unwrap() > 1.4 && r.condition_number.unwrap() < 1.42);
        assert!(
            r.actuators
                .iter()
                .all(|a| a.difference == "central" && a.hidden < 1e-9)
        );
        assert!(r.simulation.is_none() && r.monte_carlo.is_none());
    }

    #[test]
    fn a_retroreflector_stage_is_unobservable_from_centroids_and_power() {
        // The delay stage translates M3 and M4 together along the beam: the
        // output centroids and the incoherent powers do not move.
        let r = run(&template("delay_line").unwrap());
        for id in ["delay:position", "delay:pzt"] {
            assert!(r.unresolved.iter().any(|u| u == id), "{id}");
            let a = r.actuators.iter().find(|a| a.id == id).unwrap();
            assert!((a.hidden - 1.).abs() < 1e-9, "{id} {}", a.hidden);
        }
        assert!(
            r.unobservable
                .iter()
                .any(|d| d.components == [("delay:position".to_owned(), 1.)])
        );
        assert_eq!(r.readouts.len(), 6);
        assert_eq!(r.actuators.len(), 10);
        // Two detectors × two centroid axes bound the rank of eight mount axes.
        assert_eq!((r.rank, r.resolvable_rank), (4, 4));
        assert!(r.condition_number.is_none() && r.observable_condition_number.is_some());
    }

    #[test]
    fn a_small_mount_misalignment_is_aligned_away() {
        let mut bench = fold(250., 100., 25.4);
        bench.recovery = Some(spec(&[("M1:pitch", 0.3), ("M1:yaw", -0.2)], &[]));
        bench.validate().unwrap();
        let s = run(&bench).simulation.unwrap();
        assert!(s.found && s.scan.is_none() && s.saturated.is_empty());
        assert!(s.iterations >= 1 && s.readout_rms.unwrap() < CONVERGED);
        assert!((s.knobs["M1:pitch"] + 0.3).abs() < 1e-5 && (s.knobs["M1:yaw"] - 0.2).abs() < 1e-5);
        assert!(s.residual.values().all(|r| r.abs() < 1e-5));
    }

    #[test]
    fn a_knob_at_its_travel_end_is_reported_saturated() {
        // 200 mm lever: ±47.2 quarter turns of travel, 0.32 mrad each.
        let mut bench = fold(60., 100., 200.);
        bench.recovery = Some(spec(&[("M1:yaw", 52.)], &[]));
        bench.validate().unwrap();
        let r = run(&bench);
        let travel = r.actuators[1].travel;
        assert!((travel[1] - 3. / 0.0635).abs() < 1e-9 && travel[0] == -travel[1]);
        let s = r.simulation.unwrap();
        assert!(s.found && s.scan.is_none());
        assert_eq!(s.saturated, ["M1:yaw"]);
        assert!((s.knobs["M1:yaw"] - travel[0]).abs() < 1e-9);
        assert!((s.residual["M1:yaw"] - (52. + travel[0])).abs() < 1e-9);
        assert!(s.readout_rms.unwrap() > 1.);
        // Within travel the same mount aligns fully.
        bench.recovery = Some(spec(&[("M1:yaw", 40.)], &[]));
        let s = run(&bench).simulation.unwrap();
        assert!(s.saturated.is_empty() && s.residual["M1:yaw"].abs() < 1e-4);
        assert!(s.readout_rms.unwrap() < CONVERGED);
    }

    #[test]
    fn a_lost_beam_is_found_by_the_scan_then_aligned() {
        let mut bench = fold(250., 100., 25.4);
        bench.recovery = Some(spec(&[("M1:pitch", 30.)], &["M1:pitch"]));
        bench.validate().unwrap();
        let s = run(&bench).simulation.unwrap();
        let scan = s.scan.as_ref().unwrap();
        assert!(scan.found && scan.actuators == ["M1:pitch"] && scan.steps == [1.]);
        assert!(scan.points <= 60, "{}", scan.points);
        assert!(s.found && s.residual.values().all(|r| r.abs() < 1e-5));
        // Out of reach of the travel the scan reports the beam lost.
        bench.recovery = Some(spec(&[("M1:pitch", 60.)], &["M1:pitch"]));
        let s = run(&bench).simulation.unwrap();
        let scan = s.scan.as_ref().unwrap();
        assert!(!scan.found && !s.found && s.readout_rms.is_none() && s.iterations == 0);
        // Every in-travel grid point but the start was tried: ±⌊47.2⌋.
        assert_eq!(scan.points, 94);
        assert_eq!(s.knobs["M1:pitch"], 0.);
    }

    #[test]
    fn the_monte_carlo_is_reproducible_from_its_seed() {
        let mut bench = fold(250., 100., 25.4);
        let mc = |seed| {
            let mut spec = spec(&[], &[]);
            spec.monte_carlo = Some(MonteCarloSpec {
                seed,
                samples: 12,
                sigma_quarter_turns: 3.,
                sigma_stage_mm: 0.,
                sigma_pzt_um: 0.,
            });
            spec
        };
        let draw = |bench: &mut Bench, seed| {
            bench.recovery = Some(mc(seed));
            bench.validate().unwrap();
            serde_json::to_value(run(bench).monte_carlo.unwrap()).unwrap()
        };
        let a = draw(&mut bench, 7);
        assert_eq!(a, draw(&mut bench, 7));
        assert_ne!(a, draw(&mut bench, 8));
        assert_eq!(a["samples"], 12);
        assert_eq!(a["recovered"], 12);
        assert_eq!(a["lost"], 0);
        assert!(a["readout_rms_max"].as_f64().unwrap() < 1.);
        assert!(
            a["residual"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["max_abs"].as_f64().unwrap() < 1e-3)
        );
        // Draws are standard normal: mean and variance over many.
        let mut rng = Rng(1);
        let draws: Vec<f64> = (0..20000).map(|_| rng.normal()).collect();
        let mean = draws.iter().sum::<f64>() / draws.len() as f64;
        let var = draws.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / draws.len() as f64;
        assert!(mean.abs() < 0.03 && (var - 1.).abs() < 0.05, "{mean} {var}");
    }

    #[test]
    fn recovery_specs_name_declared_actuators() {
        let mut bench = fold(250., 100., 25.4);
        let bad = |bench: &mut Bench, spec: RecoverySpec, needle: &str| {
            bench.recovery = Some(spec);
            let error = bench.validate().unwrap_err();
            assert!(error.contains(needle), "{error}");
        };
        bad(
            &mut bench,
            spec(&[("D:pitch", 1.)], &[]),
            "Recovery misalignment \"D:pitch\"",
        );
        bad(&mut bench, spec(&[("M1:roll", 1.)], &[]), "M1:roll");
        bad(&mut bench, spec(&[("M1:yaw", f64::NAN)], &[]), "finite");
        bad(&mut bench, spec(&[], &["M1:yaw", "M1:yaw"]), "distinct");
        bad(&mut bench, spec(&[], &["S1:position"]), "Recovery scan");
        let mut zero = spec(&[], &[]);
        zero.monte_carlo = Some(MonteCarloSpec {
            seed: 0,
            samples: 0,
            sigma_quarter_turns: 1.,
            sigma_stage_mm: 0.,
            sigma_pzt_um: 0.,
        });
        bad(&mut bench, zero.clone(), "1–256 samples");
        zero.monte_carlo.as_mut().unwrap().samples = 4;
        zero.monte_carlo.as_mut().unwrap().sigma_stage_mm = -1.;
        bad(&mut bench, zero, "non-negative");
        // Without an adjuster pitch the mount is not an actuator.
        bench
            .elements
            .iter_mut()
            .find(|e| e.id == "M1")
            .unwrap()
            .screw_tpi = None;
        bad(&mut bench, spec(&[("M1:pitch", 1.)], &[]), "M1:pitch");
        bench.recovery = None;
        assert!(recovery(&bench, &System::default()).unwrap().is_none());
    }

    #[test]
    fn the_guide_and_the_sop_report_recoverability() {
        let mut bench = fold(250., 100., 25.4);
        bench.recovery = Some(spec(&[("M1:pitch", 0.5)], &[]));
        let guide = alignment_guide(&bench, &System::default()).unwrap();
        assert_eq!(guide["recovery"]["rank"], 2);
        assert_eq!(guide["recovery"]["simulation"]["found"], true);
        let md = export_blueprint(&bench, &System::default(), "alignment_md").unwrap();
        let sop = md["content"].as_str().unwrap();
        let section = sop.find("## Alignment recoverability").unwrap();
        assert!(section > sop.find("## Kinematic screw sensitivity").unwrap());
        assert!(section < sop.find("## Lab clearance warnings").unwrap());
        assert!(sop.contains("### Simulated alignment") && sop.contains("| M1:pitch | 0.5000 |"));
        assert!(sop.contains("±3 mm of adjuster stroke") && sop.contains("`bench_readout`"));
        bench
            .elements
            .iter_mut()
            .find(|e| e.id == "M1")
            .unwrap()
            .screw_tpi = None;
        bench.recovery = None;
        let guide = alignment_guide(&bench, &System::default()).unwrap();
        assert!(guide.get("recovery").is_none());
    }

    #[test]
    fn a_vertical_stage_moves_a_layered_mirror_off_its_layer_height() {
        let mut bench = fold(250., 100., 25.4);
        let m1 = bench.elements.iter().position(|e| e.id == "M1").unwrap();
        let height = bench.elements[m1].position[2];
        bench.layers.push(HeightLayer {
            id: "deck".into(),
            height_mm: height,
        });
        bench.elements[m1].layer = Some("deck".into());
        let e = &bench.elements[m1];
        bench.stages.push(Stage {
            id: "lift".into(),
            members: vec!["M1".into()],
            reference_pose: [(
                "M1".to_owned(),
                StagePose {
                    position: e.position,
                    rotation: e.rotation(),
                },
            )]
            .into(),
            axis: [0., 0., 1.],
            travel: [-1., 1.],
            position_mm: 0.,
            pzt: None,
        });
        bench.recovery = Some(spec(&[("lift:position", 0.2)], &[]));
        bench.validate().unwrap();
        let r = run(&bench);
        let lift = r
            .actuators
            .iter()
            .position(|a| a.id == "lift:position")
            .unwrap();
        assert_eq!(r.actuators[lift].difference, "central");
        // The fold mirror's plane is vertical: lifting it slides the mirror
        // within its own plane, which no readout sees.
        assert!(r.jacobian.iter().all(|row| row[lift].abs() < 1e-9));
        assert_eq!(r.unresolved, ["lift:position"]);
        let s = r.simulation.unwrap();
        assert!(s.found && s.readout_rms.unwrap() < CONVERGED);
        assert!((s.residual["lift:position"] - 0.2).abs() < 1e-12);
        alignment_guide(&bench, &System::default()).unwrap();
    }

    #[test]
    fn the_lost_beam_scan_stays_bounded_in_many_dimensions() {
        // Twenty off-beam mounts make 42 mount axes for the default scan; the
        // first shell alone has 3⁴² − 1 points.
        let mut bench = fold(250., 100., 25.4);
        let template = bench
            .elements
            .iter()
            .find(|e| e.id == "M1")
            .unwrap()
            .clone();
        for i in 0..20 {
            let mut e = template.clone();
            e.id = format!("X{i}");
            e.label = e.id.clone();
            e.position = [100. + 40. * f64::from(i), 600., e.position[2]];
            bench.elements.push(e);
        }
        bench.recovery = Some(spec(&[("M1:pitch", 60.)], &[]));
        bench.validate().unwrap();
        let s = run(&bench).simulation.unwrap();
        let scan = s.scan.unwrap();
        assert_eq!(scan.actuators.len(), 42);
        assert!(!scan.found && !s.found);
        assert_eq!(scan.points, MAX_SCAN_POINTS);
    }
}
