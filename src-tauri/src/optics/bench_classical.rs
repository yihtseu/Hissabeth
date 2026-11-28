//! Classical-limit self-check of a complete network export.
//!
//! For each source s and detector D the export's power Σ_out∈D |T·J_s|² (J_s
//! the source's declared Jones vector in the input basis, or the H and V
//! columns averaged for an unpolarized source) is compared with the coherent
//! power of the same beams on the face: s alone is traced with its declared
//! polarization, and its detected chief rays are superposed as Gaussian beams
//! over the whole face, Σ_ab Re(F_a·F_b* ∫ f_a f_b*), with the exact pairwise
//! overlaps rather than the export's same/distinct mode grouping and the world
//! field vectors rather than the H/V projections. Both come from one tracing
//! model, so the check covers mode grouping, basis projection and matrix
//! assembly, not the physics of the elements.
//!
//! Each source's power ledger then closes the export's paths against the
//! trace: the incoherent power of every exported path (|Jones·J|²) plus
//! detected scattered light plus the absorbed, blocked, escaped and truncated
//! power must give the launched power, so no detected specular ray is dropped
//! or rescaled on its way into the export. The ray tracer books losses
//! incoherently, so the ledger closes on incoherent path power; the coherent
//! matrix outputs differ from it by `interference`, which is reported but not
//! judged: light leaving through an undetected port or absorbed in a lossy
//! splitter carries the complementary interference.

use super::super::super::super::{
    System,
    bench::{Bench, Kind, Source},
};
use super::{
    C, DISTINCT_MODE, Detected, Keep, Network, Pol, RESOLUTION, detected, launch, rotate, round,
    scattered,
};
use crate::optics::epsilon::TOLERANCES;
use serde::Serialize;

/// Absolute tolerance on powers, as fractions of the source power; the matrix
/// entries are rounded to 1e-9.
const POWER_TOLERANCE: f64 = TOLERANCES.network.classical_power;

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct ClassicalCheck {
    /// True when every detector comparison and every ledger is within tolerance.
    pub passed: bool,
    pub detectors: Vec<DetectorCheck>,
    pub ledgers: Vec<PowerLedger>,
}

/// One source on one detector, powers as fractions of the source power.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct DetectorCheck {
    pub source: String,
    pub detector: String,
    /// Σ over the detector's outputs of |T·J|².
    pub network: f64,
    /// Coherent sum of the detected beams over the face.
    pub coherent: f64,
    /// network − coherent.
    pub difference: f64,
    /// 1e-6 plus, for every pair of beams on the face, 2·|F_a|·|F_b|·√1e-6:
    /// the overlap a pair may keep and still count as one or distinct modes.
    pub tolerance: f64,
    pub passed: bool,
}

#[derive(Serialize, schemars::JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Launch {
    /// The source's declared polarization.
    Declared,
    /// Unpolarized: the H and V launches averaged.
    Unpolarized,
}

/// One source's power, as fractions of its launched power.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct PowerLedger {
    pub source: String,
    pub launch: Launch,
    /// Σ over all outputs of |T·J|² (coherent; not part of the closure).
    pub outputs: f64,
    /// Σ over the export's paths of this source of |Jones·J|² (incoherent).
    pub paths: f64,
    /// Scattered light that reaches a detector (not a network path).
    pub scatter_detected: f64,
    pub absorbed: f64,
    pub blocked: f64,
    pub escaped: f64,
    pub truncated: f64,
    /// outputs − paths.
    pub interference: f64,
    /// 1 − (paths + scatter_detected + absorbed + blocked + escaped + truncated).
    pub residual: f64,
    /// |residual| ≤ 1e-6.
    pub passed: bool,
}

/// The bench with only source `id`; connections leaving other sources and
/// pending inputs on them go too, and so do the named branches, folds,
/// assertions, relays and annotations, which may route through the removed
/// sources and do not change the trace.
fn alone(bench: &Bench, id: &str) -> Bench {
    let mut one = bench.clone();
    let others: Vec<String> = bench
        .sources
        .iter()
        .filter(|s| s.id != id)
        .map(|s| s.id.clone())
        .collect();
    one.sources.retain(|s| s.id == id);
    one.connections.retain(|c| !others.contains(&c.from));
    one.pending.retain(|p| !others.contains(&p.target));
    one.branches.clear();
    one.folds.clear();
    one.assertions.clear();
    one.relays.clear();
    one.annotations.clear();
    one
}

/// ∫ f_a f_b* over the face for unit-norm Gaussians
/// f = exp(−g·|ρ − ρ₀|² + iκ·(ρ − ρ₀)), κ the transverse wavevector.
pub(super) fn field_overlap(a: &Detected, b: &Detected) -> C {
    let r = a.detector.rotation();
    (0..2)
        .map(|axis| {
            let e = rotate(
                if axis == 0 {
                    [0., 1., 0.]
                } else {
                    [0., 0., 1.]
                },
                r,
            );
            axis_amplitude(
                a.gauss,
                b.gauss,
                b.point[axis] - a.point[axis],
                a.k * super::dot(a.direction, e),
                b.k * super::dot(b.direction, e),
            )
        })
        .fold(C::new(1., 0.), |p, o| p * o)
}

/// ∫ f₁ f₂* dx / (‖f₁‖‖f₂‖) for f₁ = exp(−g₁x² + iκ₁x) and
/// f₂ = exp(−g₂(x − d)² + iκ₂(x − d)).
fn axis_amplitude(g1: C, g2: C, d: f64, kappa1: f64, kappa2: f64) -> C {
    let g2c = g2.conj();
    let a = g1 + g2c;
    let b = g2c.scale(2. * d) + C::new(0., kappa1 - kappa2);
    let constant = C::new(0., kappa2 * d) - g2c.scale(d * d);
    let exponent = super::div(b * b, a.scale(4.)) + constant;
    let norm = (4. * g1.re * g2.re).powf(0.25);
    let root = C::cis(a.im.atan2(a.re) / 2.).scale(a.norm2().powf(0.25));
    super::div(C::cis(exponent.im).scale(norm * exponent.re.exp()), root)
}

/// A traced launch: the polarization forced on the source (None keeps the
/// declared one), its Jones vector in the input basis and its weight.
type LaunchState = (Option<Pol>, [C; 2], f64);

/// The classical-limit check of `network` over `inputs`.
pub(super) fn check(
    bench: &Bench,
    system: &System,
    inputs: &[&Source],
    network: &Network,
) -> Result<ClassicalCheck, String> {
    let slack = 2. * DISTINCT_MODE.sqrt();
    let mut detectors = Vec::new();
    let mut ledgers = Vec::new();
    for source in inputs {
        let column = |pol: Pol| {
            network
                .inputs
                .iter()
                .position(|i| i.source == source.id && i.polarization == pol)
                .ok_or_else(|| format!("No network input {}:{pol:?}", source.id))
        };
        let (h, v) = (column(Pol::H)?, column(Pol::V)?);
        let (launch_kind, states): (Launch, Vec<LaunchState>) = match source.launch_jones() {
            Some([[hr, hi], [vr, vi]]) => (
                Launch::Declared,
                vec![(None, [C::new(hr, hi), C::new(vr, vi)], 1.)],
            ),
            None => (
                Launch::Unpolarized,
                vec![
                    (Some(Pol::H), [C::new(1., 0.), C::ZERO], 0.5),
                    (Some(Pol::V), [C::ZERO, C::new(1., 0.)], 0.5),
                ],
            ),
        };
        let one = alone(bench, &source.id);
        let ids: Vec<&str> = bench
            .elements
            .iter()
            .filter(|e| e.kind == Kind::Detector)
            .map(|e| e.id.as_str())
            .collect();
        let mut matrix = vec![0.; ids.len()];
        let mut coherent = vec![0.; ids.len()];
        let mut tolerance = vec![POWER_TOLERANCE; ids.len()];
        let mut reached = vec![false; ids.len()];
        let mut ledger = PowerLedger {
            source: source.id.clone(),
            launch: launch_kind,
            outputs: 0.,
            paths: 0.,
            scatter_detected: 0.,
            absorbed: 0.,
            blocked: 0.,
            escaped: 0.,
            truncated: 0.,
            interference: 0.,
            residual: 0.,
            passed: false,
        };
        for (pol, jones, weight) in states {
            for (row, output) in network.outputs.iter().enumerate() {
                let d = ids
                    .iter()
                    .position(|id| *id == output.detector)
                    .ok_or_else(|| format!("Output on unknown detector {}", output.detector))?;
                let entry = |c: usize| C::new(network.matrix[row][c][0], network.matrix[row][c][1]);
                matrix[d] += weight * (entry(h) * jones[0] + entry(v) * jones[1]).norm2();
                reached[d] = true;
            }
            for path in network.paths.iter().filter(|p| p.source == source.id) {
                let j = |r: usize, c: usize| C::new(path.jones[r][c][0], path.jones[r][c][1]);
                let out = [0, 1].map(|r| j(r, 0) * jones[0] + j(r, 1) * jones[1]);
                ledger.paths += weight * (out[0].norm2() + out[1].norm2());
            }
            let trace = launch(&one, system, pol, Keep::Scatter)?;
            let center = launch(&one, system, pol, Keep::Center)?;
            let beams = detected(&one, system, &trace, &center, &[*source])?;
            for (d, id) in ids.iter().enumerate() {
                let on: Vec<&Detected> = beams.iter().filter(|b| b.detector.id == *id).collect();
                reached[d] |= !on.is_empty();
                for (i, a) in on.iter().enumerate() {
                    let pa = super::super::inner(a.field, a.field).re;
                    coherent[d] += weight * pa;
                    for b in &on[i + 1..] {
                        let pb = super::super::inner(b.field, b.field).re;
                        let cross = super::super::inner(a.field, b.field) * field_overlap(a, b);
                        coherent[d] += weight * 2. * cross.re;
                        tolerance[d] += weight * slack * (pa * pb).sqrt();
                    }
                }
            }
            let launched = trace.power.launched;
            if launched <= 0. {
                return Err(format!("Source {} launches no power", source.id));
            }
            let scatter: f64 = trace
                .terminations
                .iter()
                .filter(|t| t.source == source.id && t.reason == "detected")
                .filter(|t| {
                    t.last_segment.is_some_and(|end| {
                        trace.segments[end]
                            .beam
                            .iter()
                            .any(|port| scattered(&one, port))
                    })
                })
                .map(|t| t.power)
                .sum();
            // Every detector the light reaches, scattered light included.
            for t in trace.terminations.iter().filter(|t| t.reason == "detected") {
                if let Some(d) = ids.iter().position(|id| Some(*id) == t.element.as_deref()) {
                    reached[d] = true;
                }
            }
            let p = &trace.power;
            ledger.scatter_detected += weight * scatter / launched;
            ledger.absorbed += weight * p.absorbed / launched;
            ledger.blocked += weight * p.blocked / launched;
            ledger.escaped += weight * p.escaped / launched;
            ledger.truncated += weight * p.truncated / launched;
        }
        for (d, id) in ids.iter().enumerate() {
            if !reached[d] {
                continue;
            }
            let difference = matrix[d] - coherent[d];
            let passed = difference.abs() <= tolerance[d];
            detectors.push(DetectorCheck {
                source: source.id.clone(),
                detector: (*id).into(),
                network: power(matrix[d]),
                coherent: power(coherent[d]),
                difference: power(difference),
                tolerance: power(tolerance[d]),
                passed,
            });
        }
        ledger.outputs = matrix.iter().sum();
        ledger.interference = ledger.outputs - ledger.paths;
        ledger.residual = 1.
            - (ledger.paths
                + ledger.scatter_detected
                + ledger.absorbed
                + ledger.blocked
                + ledger.escaped
                + ledger.truncated);
        ledger.passed = ledger.residual.abs() <= POWER_TOLERANCE;
        for x in [
            &mut ledger.outputs,
            &mut ledger.paths,
            &mut ledger.scatter_detected,
            &mut ledger.absorbed,
            &mut ledger.blocked,
            &mut ledger.escaped,
            &mut ledger.truncated,
            &mut ledger.interference,
            &mut ledger.residual,
        ] {
            *x = power(*x);
        }
        ledgers.push(ledger);
    }
    let passed = detectors.iter().all(|d| d.passed) && ledgers.iter().all(|l| l.passed);
    Ok(ClassicalCheck {
        passed,
        detectors,
        ledgers,
    })
}

fn power(x: f64) -> f64 {
    round(x, RESOLUTION.amplitude)
}
