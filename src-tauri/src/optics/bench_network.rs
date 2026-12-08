//! Linear optical network export: the bench at one wavelength as a complex
//! transfer matrix T[out, in] from each source's H and V launch polarizations
//! to the polarized spatial modes on the detector faces.
//!
//! The bench is traced twice, every source launched H and then V. Each chief ray
//! detected on a detector is one path, measured from its source launch along the
//! same chain bench_field's arms use (2π·OPL/λ, plate and reflection phases, the
//! traced Jones vector and power). Paths on one detector whose Gaussian beams are
//! one mode add into one output; distinct modes are separate outputs. Anything
//! that keeps the matrix from being complete is a structured issue, and the
//! export then carries no matrix at all.

use super::super::super::{
    System,
    bench::{
        Bench, BranchPath, Element, Kind, Polarization, Port, Source, Trace, cross, local, rotate,
    },
    interval::Dual,
    math::{V3, dot, scale, sub, unit},
};
use super::super::{
    AssumptionCode, Basis, BasisKind, C_MM_PER_FS, center_bench, coherent_basis, envelope,
};
use super::{C, Chief, chief, element, polarization};
use crate::optics::epsilon::TOLERANCES;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::f64::consts::TAU;

#[path = "bench_classical.rs"]
mod classical;
pub(crate) use classical::ClassicalCheck;

/// Overlap |η|² at or above which two beams on one detector are one mode.
const SAME_MODE: f64 = 1. - TOLERANCES.network.same_mode;
/// Overlap |η|² at or below which two beams on one detector are distinct modes.
const DISTINCT_MODE: f64 = TOLERANCES.network.distinct_mode;
/// Sources within this many nm of the requested wavelength are inputs.
const WAVELENGTH_TOLERANCE_NM: f64 = TOLERANCES.network.wavelength_nm;
const RESOLUTION: Resolution = Resolution {
    amplitude: 1e-9,
    opl_mm: 1e-9,
    group_delay_fs: 1e-6,
    position_mm: 1e-6,
    direction: 1e-9,
    overlap: 1e-9,
};

const CONVENTIONS: Conventions = Conventions {
    time_factor: "exp(-i omega t)",
    phase_sign: "a field advancing by optical path L gains phase +2 pi L / lambda; a longer path has the larger phase",
    amplitude: "complex field amplitude in sqrt(W) units: |T|^2 is the power fraction from an input to an output; scatter removes its TIS from the specular path and scattered light is not a network path",
    matrix: "matrix[out][in] = [re, im], rows ordered as outputs and columns as inputs",
    input_basis: "at each source launch direction d: H = unit(z x d), or unit(x x d) when d is vertical, and V = d x H; z is the table normal",
    output_basis: "per output mode, along its arriving chief ray d: H = the detector-local y axis and V = the detector-local z axis, Gram-Schmidt orthonormalised transverse to d",
    input_reference: "the source launch point, phase zero",
    output_reference: "the chief-ray hit on the detector face",
    reflection_phase: "mirrors and curved mirrors add pi; a splitter or PBS adds its declared splitter_phase, else the symmetric pi/2 on reflection and 0 on transmission; phase plates add their declared phase; coatings, waveplates and polarizers act through the traced Jones gains; filters, ND and region masks add no phase",
    mode_identity: "beams on one detector are one mode when their flat-face Gaussian overlap |eta|^2 >= 1 - 1e-6 (beam parameter, hit offset and tilt in the detector-local y, z axes) and distinct modes when it is <= 1e-6; anything between is a partial_overlap issue",
    group_delay: "sum over flights of n_g L / c with n_g = n - lambda dn/dlambda of the flight medium, plus phase-plate delays (dispersion-free)",
    classical: "classical-limit self-check of a complete export: per source and detector, sum over the detector's outputs of |T J|^2 (J the declared launch Jones vector in the input basis; an unpolarized source averages the H and V columns) against the coherent power of the same source's detected chief-ray Gaussian beams over the whole face with exact pairwise overlaps; per source, the incoherent power of the exported paths (|Jones J|^2) + detected scatter + absorbed + blocked + escaped + truncated = launched, the coherent outputs minus the path power reported as interference and not judged; powers as fractions of the source power",
    hash: "SHA-256 (hex) of the returned document without its saved, revision and input_hashes fields and with hash set to the empty string, serialised as compact JSON with every object's keys sorted and numbers as printed in the response",
};

#[derive(Serialize, schemars::JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum IssueCode {
    /// No wavelength was given and the sources emit several.
    MixedWavelengths,
    /// No source emits at the requested wavelength.
    NoInput,
    /// No input light reaches a detector.
    NoOutput,
    /// Input light circulates: a path cut by the interaction budget revisits an
    /// element output, or a lens group's internal ghosts hit their bounce limit.
    Cavity,
    /// Input light above the bench's min_power was cut by the interaction budget.
    InteractionBudget,
    /// An element stands behind a detector on a detected chief ray.
    ElementAfterOutput,
    /// Two beams on one detector are neither one mode nor distinct modes.
    PartialOverlap,
    /// Paths into one output mode differ in thin elements whose phase the model
    /// leaves out.
    UndefinedPhase,
}

#[derive(Serialize, schemars::JsonSchema, Clone, Debug, PartialEq)]
pub(crate) struct NetworkIssue {
    pub code: IssueCode,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<String>,
    pub detail: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct Conventions {
    time_factor: &'static str,
    phase_sign: &'static str,
    amplitude: &'static str,
    matrix: &'static str,
    input_basis: &'static str,
    output_basis: &'static str,
    input_reference: &'static str,
    output_reference: &'static str,
    reflection_phase: &'static str,
    mode_identity: &'static str,
    group_delay: &'static str,
    classical: &'static str,
    hash: &'static str,
}

/// Rounding step of each reported quantity.
#[derive(Serialize, schemars::JsonSchema, Clone, Copy)]
pub(crate) struct Resolution {
    /// Matrix and Jones entries (dimensionless amplitude).
    amplitude: f64,
    opl_mm: f64,
    group_delay_fs: f64,
    position_mm: f64,
    /// Direction and basis vector components.
    direction: f64,
    overlap: f64,
}

#[derive(Serialize, schemars::JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pol {
    H,
    V,
}

const POLS: [Pol; 2] = [Pol::H, Pol::V];

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct NetworkInput {
    /// "source:H" or "source:V".
    pub id: String,
    pub source: String,
    pub polarization: Pol,
    /// World unit vectors [H, V] at the launch.
    pub basis: [V3; 2],
}

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct NetworkOutput {
    /// "detector#mode:H" or "detector#mode:V".
    pub id: String,
    pub detector: String,
    /// Mode index on the detector, in order of first arrival.
    pub mode: usize,
    pub polarization: Pol,
    /// Detector-local [y, z] of the mode's chief-ray hit (mm), where the
    /// output's phase is referenced.
    pub point_mm: [f64; 2],
    /// World direction of the arriving chief ray.
    pub direction: V3,
    /// Major 1/e² Gaussian intensity radius on the detector face (mm).
    pub radius_mm: f64,
    /// World unit vectors [H, V] of the output polarization basis.
    pub basis: [V3; 2],
}

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct NetworkPath {
    /// "p0", "p1", … in output order.
    pub id: String,
    pub source: String,
    pub detector: String,
    pub mode: usize,
    /// Element ports crossed from the launch to the detector input.
    pub ports: Vec<Port>,
    pub opl_mm: f64,
    pub group_delay_fs: f64,
    /// Jones amplitude [[HH, HV], [VH, VV]] (rows output, columns input
    /// polarization), each [re, im]; the path's contribution to the matrix:
    /// its field projected onto the output mode, so a beam that hits the face
    /// away from the mode's point carries the phase between the two hits.
    pub jones: [[[f64; 2]; 2]; 2],
}

/// Two paths reaching the same output mode.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct NetworkPair {
    pub paths: [String; 2],
    pub detector: String,
    pub mode: usize,
    /// First path minus second.
    pub delta_opl_mm: f64,
    pub delta_group_delay_fs: f64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct Network {
    pub inputs: Vec<NetworkInput>,
    pub outputs: Vec<NetworkOutput>,
    pub matrix: Vec<Vec<[f64; 2]>>,
    pub paths: Vec<NetworkPath>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<NetworkPair>,
    /// What the relative phases of paths into one output rest on.
    pub phase_basis: Basis,
}

#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct NetworkExport {
    /// Null when no single wavelength could be chosen.
    pub wavelength_nm: Option<f64>,
    /// True when the matrix is complete; false with a non-empty issue list.
    pub complete: bool,
    pub conventions: Conventions,
    pub resolution: Resolution,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<NetworkIssue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    /// The classical-limit self-check, with the matrix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classical: Option<ClassicalCheck>,
    pub hash: String,
}

/// One detected chief ray, merged over the H and V launches.
struct Arrival<'a> {
    source: usize,
    detector: &'a Element,
    path: BranchPath,
    /// World field per input polarization, None where that launch did not arrive.
    field: [Option<[C; 3]>; 2],
    opl_mm: f64,
    delay_fs: f64,
    point: [f64; 2],
    direction: V3,
    radius: f64,
    gauss: FaceGaussian,
    mode: usize,
}

pub(crate) fn network(
    bench: &Bench,
    system: &System,
    wavelength: Option<f64>,
) -> Result<NetworkExport, String> {
    let scene = bench.resolved_stages()?;
    let bench = scene.as_ref();
    bench.validate()?;
    let mut issues = Vec::new();
    let mut wavelengths: Vec<f64> = bench.sources.iter().map(|s| s.wavelength).collect();
    wavelengths.sort_by(f64::total_cmp);
    wavelengths.dedup();
    let chosen = match (wavelength, wavelengths.as_slice()) {
        (Some(w), _) => Some(w),
        (None, [w]) => Some(*w),
        // validate() refuses a bench without sources, so these are several.
        (None, many) => {
            issues.push(NetworkIssue {
                code: IssueCode::MixedWavelengths,
                elements: vec![],
                detail: format!("Sources emit {}; give wavelength_nm", nm_list(many)),
            });
            None
        }
    };
    let inputs: Vec<&Source> = chosen.map_or_else(Vec::new, |w| {
        bench
            .sources
            .iter()
            .filter(|s| (s.wavelength - w).abs() <= WAVELENGTH_TOLERANCE_NM)
            .collect()
    });
    if let Some(w) = chosen
        && inputs.is_empty()
    {
        issues.push(NetworkIssue {
            code: IssueCode::NoInput,
            elements: vec![],
            detail: format!(
                "No source emits at {w} nm; sources emit {}",
                nm_list(&wavelengths)
            ),
        });
    }
    let network = match chosen {
        Some(_) if issues.is_empty() => build(bench, system, &inputs, &mut issues)?,
        _ => None,
    };
    let network = network.filter(|_| issues.is_empty());
    let classical = match &network {
        Some(n) => Some(classical::check(bench, system, &inputs, n)?),
        None => None,
    };
    let mut export = NetworkExport {
        wavelength_nm: chosen,
        complete: network.is_some(),
        conventions: CONVENTIONS,
        resolution: RESOLUTION,
        issues,
        network,
        classical,
        hash: String::new(),
    };
    let value = serde_json::to_value(&export).map_err(|e| e.to_string())?;
    export.hash = digest(&value);
    Ok(export)
}

/// SHA-256 (hex) of `value` as compact JSON with every object's keys sorted.
pub(crate) fn digest(value: &serde_json::Value) -> String {
    fn write(value: &serde_json::Value, out: &mut String) {
        match value {
            serde_json::Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                out.push('{');
                for (i, key) in keys.into_iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&serde_json::Value::String(key.clone()).to_string());
                    out.push(':');
                    write(&map[key], out);
                }
                out.push('}');
            }
            serde_json::Value::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write(item, out);
                }
                out.push(']');
            }
            scalar => out.push_str(&scalar.to_string()),
        }
    }
    let mut text = String::new();
    write(value, &mut text);
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn nm_list(wavelengths: &[f64]) -> String {
    wavelengths
        .iter()
        .map(|w| format!("{w} nm"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// How much of the bench a launch keeps.
#[derive(Clone, Copy, PartialEq)]
enum Keep {
    /// Rings, scatter and lens-group ghosts as declared: where light is cut.
    All,
    /// One centre ray per source, no ghosts, scatter models kept, so
    /// specular rays carry the R(1 − TIS) loss: the network's paths.
    Scatter,
    /// One centre ray, no scatter or ghosts: the Gaussian envelope's trace.
    Center,
}

/// The bench traced with every source launched `pol` (None keeps the declared
/// polarizations), keeping `keep`.
fn launch(bench: &Bench, system: &System, pol: Option<Pol>, keep: Keep) -> Result<Trace, String> {
    let mut polarized = if keep == Keep::All {
        bench.clone()
    } else {
        center_bench(bench)
    };
    if keep == Keep::Scatter {
        for (e, original) in polarized.elements.iter_mut().zip(&bench.elements) {
            e.scatter.clone_from(&original.scatter);
        }
    }
    for source in polarized.sources.iter_mut().filter(|_| pol.is_some()) {
        source.polarization = Some(match pol.expect("filtered") {
            Pol::H => Polarization::Horizontal {},
            Pol::V => Polarization::Vertical {},
        });
        if let Some(field) = &mut source.field {
            field.polarization = None;
        }
    }
    polarized.trace_resolved(system)
}

/// Whether `port` is a scatter-ray departure: a "scatterK" port of an element
/// with a scatter model. validate() keeps regions off scattering elements, so
/// a region port that happens to be named "scatter0" is never one.
fn scattered(bench: &Bench, port: &Port) -> bool {
    port.port.starts_with("scatter")
        && element(bench, &port.element).is_some_and(|e| e.scatter.is_some())
}

fn push(issues: &mut Vec<NetworkIssue>, issue: NetworkIssue) {
    if !issues.contains(&issue) {
        issues.push(issue);
    }
}

fn build(
    bench: &Bench,
    system: &System,
    inputs: &[&Source],
    issues: &mut Vec<NetworkIssue>,
) -> Result<Option<Network>, String> {
    let traces = [
        launch(bench, system, Some(Pol::H), Keep::Scatter)?,
        launch(bench, system, Some(Pol::V), Keep::Scatter)?,
    ];
    let centers = [
        launch(bench, system, Some(Pol::H), Keep::Center)?,
        launch(bench, system, Some(Pol::V), Keep::Center)?,
    ];
    let input = |id: &str| inputs.iter().position(|s| s.id == id);
    // Circulation and budget cuts as the bench actually traces (rings, scatter
    // and lens-group ghosts included) under each input polarization: a cut
    // that only one basis input reaches still makes the matrix incomplete.
    let full = [
        launch(bench, system, Some(Pol::H), Keep::All)?,
        launch(bench, system, Some(Pol::V), Keep::All)?,
    ];
    for trace in full.iter().chain(&traces) {
        cut_light(bench, trace, &input, issues);
    }
    if !issues.is_empty() {
        // Cut light already makes the export incomplete; report it rather than
        // whatever the envelope of a truncated trace would say.
        return Ok(None);
    }
    let mut arrivals: Vec<Arrival> = Vec::new();
    for (p, trace) in traces.iter().enumerate() {
        for d in detected(bench, system, trace, &centers[p], inputs)? {
            if let Some(known) = arrivals
                .iter_mut()
                .find(|a| a.source == d.source && a.path.ports == d.path.ports)
            {
                known.field[p] = Some(d.field);
                continue;
            }
            let mut field = [None, None];
            field[p] = Some(d.field);
            arrivals.push(Arrival {
                source: d.source,
                detector: d.detector,
                path: d.path,
                field,
                opl_mm: d.opl_mm,
                delay_fs: d.delay_fs,
                point: d.point,
                direction: d.direction,
                radius: d.gauss.major_radius(),
                gauss: d.gauss,
                mode: 0,
            });
        }
    }
    // Stable order: sources, then detectors in bench order, then trace order.
    let order = |a: &Arrival| {
        (
            a.source,
            bench
                .elements
                .iter()
                .position(|e| e.id == a.detector.id)
                .unwrap_or(usize::MAX),
        )
    };
    arrivals.sort_by_key(order);
    if arrivals.is_empty() {
        issues.push(NetworkIssue {
            code: IssueCode::NoOutput,
            elements: vec![],
            detail: "No input light reaches a detector".into(),
        });
        return Ok(None);
    }
    let modes = assign_modes(&mut arrivals, issues);
    for a in &arrivals {
        if let Some((_, behind, ..)) = bench.nearest(
            system,
            trace_point(a, &traces),
            a.direction,
            Some(&a.detector.id),
        ) {
            push(
                issues,
                NetworkIssue {
                    code: IssueCode::ElementAfterOutput,
                    elements: vec![a.detector.id.clone(), behind.id.clone()],
                    detail: format!(
                        "{} stands behind output plane {} on a detected ray",
                        behind.id, a.detector.id
                    ),
                },
            );
        }
    }
    let paths: Vec<BranchPath> = arrivals.iter().map(|a| a.path.clone()).collect();
    let same = |a: usize, b: usize| {
        arrivals[a].detector.id == arrivals[b].detector.id && arrivals[a].mode == arrivals[b].mode
    };
    let phase_basis = coherent_basis(bench, &paths, same);
    if phase_basis.kind != BasisKind::Model {
        let mut elements: Vec<String> = phase_basis
            .assumptions
            .iter()
            .filter(|a| {
                matches!(
                    a.code,
                    AssumptionCode::ThinLens
                        | AssumptionCode::ThinPlate
                        | AssumptionCode::ThinFilter
                )
            })
            .flat_map(|a| a.elements.iter().cloned())
            .collect();
        elements.sort();
        elements.dedup();
        issues.push(NetworkIssue {
            code: IssueCode::UndefinedPhase,
            detail: format!(
                "Paths into one output cross {} differently; their relative phase is not modelled",
                elements.join(", ")
            ),
            elements,
        });
    }
    if !issues.is_empty() {
        return Ok(None);
    }
    Ok(Some(assemble(
        bench,
        &traces[0],
        inputs,
        &arrivals,
        &modes,
        phase_basis,
    )?))
}

/// One detected specular chief ray of one launch.
struct Detected<'a> {
    source: usize,
    detector: &'a Element,
    path: BranchPath,
    /// World field: the traced Jones vector times √(power fraction) and the
    /// path phase at the chief-ray hit.
    field: [C; 3],
    opl_mm: f64,
    delay_fs: f64,
    point: [f64; 2],
    direction: V3,
    gauss: FaceGaussian,
}

/// The detected specular chief rays of `trace` from the sources in `inputs`,
/// with Gaussian beam parameters from its scatter-free twin `center`, whose
/// detected ends are matched by beam (the chain of departure ports).
fn detected<'a>(
    bench: &'a Bench,
    system: &System,
    trace: &Trace,
    center: &Trace,
    inputs: &[&Source],
) -> Result<Vec<Detected<'a>>, String> {
    let gaussian = envelope(bench, system, center)?;
    let twins: HashMap<&[Port], usize> = center
        .terminations
        .iter()
        .filter_map(|t| t.last_segment)
        .map(|i| (center.segments[i].beam.as_slice(), i))
        .collect();
    let mut out = Vec::new();
    for t in &trace.terminations {
        let (Some(source), Some(end), Some(id)) = (
            inputs.iter().position(|s| s.id == t.source),
            t.last_segment,
            t.element.as_deref(),
        ) else {
            continue;
        };
        let beam = &trace.segments[end].beam;
        if t.reason != "detected" || t.power <= 0. || beam.iter().any(|port| scattered(bench, port))
        {
            continue;
        }
        let detector = element(bench, id).ok_or_else(|| format!("Unknown detector {id}"))?;
        let path = BranchPath::launched_to(bench, &trace.segments, end);
        let label = format!("{} to {id}", t.source);
        let Chief {
            chain,
            frames,
            launched,
            piston,
            opl_mm,
            jones,
        } = chief(bench, trace, end, &label)?;
        let last = frames.last().ok_or("Empty path")?;
        let amplitude = (trace.segments[end].power / launched).sqrt();
        let phase = C::cis(piston).scale(amplitude);
        let field = polarization(jones, last.basis).map(|c| c * phase);
        let r = detector.rotation();
        let hit = local(sub(trace.segments[end].to, detector.position), r);
        let flight = trace.segments[end]
            .flight
            .as_ref()
            .ok_or("Arrival without flight")?;
        let twin = *twins
            .get(beam.as_slice())
            .ok_or_else(|| format!("No scatter-free twin of {label}"))?;
        let segment = &gaussian.segments[twin];
        let (Some(beam), Some([u, v])) = (segment.beam_to, segment.frame_to) else {
            return Err(format!("No Gaussian beam parameter where {label} arrives"));
        };
        let src = inputs[source];
        let air = system.material_index("AIR", src.wavelength)?;
        let wavelength_mm = src.wavelength * 1e-6;
        let exponent = beam.exponent(air)?.map(|c| C::new(c.re, c.im));
        out.push(Detected {
            source,
            detector,
            path,
            field,
            opl_mm,
            delay_fs: group_delay(system, trace, &chain)?,
            point: [hit[1], hit[2]],
            direction: last.direction,
            gauss: FaceGaussian::general(
                exponent,
                [local(u, r), local(v, r)],
                local(last.direction, r),
                TAU * flight.index / wavelength_mm,
            ),
        });
    }
    Ok(out)
}

fn trace_point(a: &Arrival, traces: &[Trace; 2]) -> V3 {
    let end = a.path.end_segment.expect("arrival end");
    let p = usize::from(a.field[0].is_none());
    traces[p].segments[end].to
}

/// Budget-cut input light: a cavity when its path revisits an element output
/// (or a group's ghosts ran out of bounces), else lost power above min_power.
fn cut_light(
    bench: &Bench,
    trace: &Trace,
    input: &impl Fn(&str) -> Option<usize>,
    issues: &mut Vec<NetworkIssue>,
) {
    for t in &trace.terminations {
        if input(&t.source).is_none()
            || !matches!(t.reason.as_str(), "budget" | "ghost_bounce_limit")
        {
            continue;
        }
        let mut seen: Vec<(&str, &str)> = Vec::new();
        let mut repeated: Vec<String> = Vec::new();
        let mut at = t.last_segment;
        while let Some(i) = at {
            let Some(f) = trace.segments[i].flight.as_ref() else {
                break;
            };
            let port = (f.from_element.as_str(), f.from_port.as_str());
            // Glass flights inside one crossing share the "substrate" label;
            // they are not departures from an output port.
            if trace.segments[i].status == "substrate" {
                at = f.previous_segment;
                continue;
            }
            if seen.contains(&port) {
                if !repeated.contains(&f.from_element) {
                    repeated.push(f.from_element.clone());
                }
            } else {
                seen.push(port);
            }
            at = f.previous_segment;
        }
        repeated.sort();
        let element = t.element.iter().cloned().collect::<Vec<_>>();
        if t.reason == "ghost_bounce_limit" || !repeated.is_empty() {
            push(
                issues,
                NetworkIssue {
                    code: IssueCode::Cavity,
                    detail: format!(
                        "Light from {} circulates until the interaction budget cuts it",
                        t.source
                    ),
                    elements: if repeated.is_empty() {
                        element
                    } else {
                        repeated
                    },
                },
            );
        } else if t.power >= bench.min_power {
            push(
                issues,
                NetworkIssue {
                    code: IssueCode::InteractionBudget,
                    detail: format!(
                        "Light from {} above min_power is cut by max_interactions",
                        t.source
                    ),
                    elements: element,
                },
            );
        }
    }
}

/// Groups the arrivals on each detector into modes; returns each mode's
/// representative arrival, per detector in order of first arrival.
fn assign_modes(arrivals: &mut [Arrival], issues: &mut Vec<NetworkIssue>) -> Vec<usize> {
    let detectors: Vec<&str> = arrivals.iter().map(|a| a.detector.id.as_str()).collect();
    let (modes, partial) = group_modes(&detectors, |i, j| overlap(&arrivals[i], &arrivals[j]));
    for (i, j, eta) in partial {
        push(
            issues,
            NetworkIssue {
                code: IssueCode::PartialOverlap,
                elements: vec![arrivals[i].detector.id.clone()],
                detail: format!(
                    "Beams from {} and {} on {} overlap by |eta|^2 = {}",
                    arrivals[i].path.source,
                    arrivals[j].path.source,
                    arrivals[i].detector.id,
                    round(eta, RESOLUTION.overlap)
                ),
            },
        );
    }
    let mut representatives = Vec::new();
    for (i, mode) in modes.into_iter().enumerate() {
        arrivals[i].mode = mode;
        if !representatives
            .iter()
            .any(|&r: &usize| detectors[r] == detectors[i] && arrivals[r].mode == mode)
        {
            representatives.push(i);
        }
    }
    representatives
}

/// Mode index per arrival (per detector, numbered by first arrival) and the
/// pairs that block the matrix. Every pair on a detector is judged, so the
/// result does not depend on the arrival order: "same mode" is not
/// transitive, and beams joined only through others must each be the same
/// mode, or they are reported with their |η|².
fn group_modes(
    detectors: &[&str],
    eta: impl Fn(usize, usize) -> f64,
) -> (Vec<usize>, Vec<(usize, usize, f64)>) {
    let n = detectors.len();
    let mut group: Vec<usize> = (0..n).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut overlaps = HashMap::new();
    let mut partial = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            if detectors[i] != detectors[j] {
                continue;
            }
            let e = eta(i, j);
            overlaps.insert((i, j), e);
            if e >= SAME_MODE {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a.max(b)] = a.min(b);
            } else if e > DISTINCT_MODE {
                partial.push((i, j, e));
            }
        }
    }
    for i in 0..n {
        for j in i + 1..n {
            let e = overlaps.get(&(i, j)).copied().unwrap_or(0.);
            if e <= DISTINCT_MODE && root(&mut group, i) == root(&mut group, j) {
                partial.push((i, j, e));
            }
        }
    }
    partial.sort_by_key(|&(i, j, _)| (i, j));
    let mut modes = vec![0; n];
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for i in 0..n {
        // The root is the group's first arrival, so its mode is already set.
        let r = root(&mut group, i);
        modes[i] = if r == i {
            let count = counts.entry(detectors[i]).or_default();
            *count += 1;
            *count - 1
        } else {
            modes[r]
        };
    }
    (modes, partial)
}

/// Restriction of a transverse Gaussian to the detector plane. The field goes
/// as exp(−ξᵀ A ξ) for the transverse coordinates ξ = (x·u, x·v) of a face
/// point x; writing A = (a−b) uuᵀ + (c−b) vvᵀ + b (u+v)(u+v)ᵀ for
/// A = [[a, b], [b, c]] makes it Σ c_k (p_k·x)², p_k the in-face components of
/// u, v and u+v. A circular beam has A = a (I − [y,z][y,z]ᵀ) for local
/// direction (n,y,z).
#[derive(Clone, Copy)]
struct FaceGaussian {
    /// (c_k, p_k) for the three rank-one terms.
    terms: [(C, [f64; 2]); 3],
    /// Normal component n of the local ray direction; any two of one beam's
    /// p_k have cross product ±n.
    normal: f64,
    phase_gradient: [f64; 2],
}

/// det(Σ c_k p_k p_kᵀ) = Σ_{k<l} c_k c_l (p_k × p_l)², free of the
/// cancellation in yy·zz − yz² at grazing incidence.
fn rank_one_det(
    terms: &[(C, [f64; 2])],
    same_beam_cross: impl Fn(usize, usize) -> Option<f64>,
) -> C {
    let mut det = C::ZERO;
    for k in 0..terms.len() {
        for l in k + 1..terms.len() {
            let (pk, pl) = (terms[k].1, terms[l].1);
            let cross = same_beam_cross(k, l).unwrap_or(pk[0] * pl[1] - pk[1] * pl[0]);
            det += (terms[k].0 * terms[l].0).scale(cross * cross);
        }
    }
    det
}

impl FaceGaussian {
    /// A circular beam of exponent a = 1/w² − i·k/(2R).
    #[cfg(test)]
    fn new(exponent: C, direction: V3, k: f64) -> Self {
        let helper = if direction[0].abs() < 0.9 {
            [1., 0., 0.]
        } else {
            [0., 1., 0.]
        };
        let u = unit(cross(direction, helper)).expect("transverse axis");
        Self::astigmatic([exponent; 2], u, direction, k)
    }

    /// Exponents [a_u, a_v] along the transverse axis u and d × u, all in
    /// detector-local coordinates, d the unit ray direction.
    #[cfg(test)]
    fn astigmatic(exponents: [C; 2], u: V3, direction: V3, k: f64) -> Self {
        let u = unit(sub(u, scale(direction, dot(u, direction)))).unwrap_or(u);
        Self::general(
            [exponents[0], C::ZERO, exponents[1]],
            [u, cross(direction, u)],
            direction,
            k,
        )
    }

    /// Exponent matrix [a, b, c] in the orthonormal transverse frame [u, v],
    /// all in detector-local coordinates, d the unit ray direction.
    fn general([a, b, c]: [C; 3], [u, v]: [V3; 2], direction: V3, k: f64) -> Self {
        let p = |e: V3| [e[1], e[2]];
        Self {
            terms: [
                (a - b, p(u)),
                (c - b, p(v)),
                (b, p([u[0] + v[0], u[1] + v[1], u[2] + v[2]])),
            ],
            normal: direction[0],
            phase_gradient: [k * direction[1], k * direction[2]],
        }
    }

    /// det(Re A) on the face, n²·det of the transverse Re A.
    fn real_det(self) -> f64 {
        let real = self.terms.map(|(c, p)| (C::new(c.re, 0.), p));
        rank_one_det(&real, |_, _| Some(self.normal)).re
    }

    /// Largest 1/e² intensity radius on the face, 1/√λ_min(Re A).
    fn major_radius(self) -> f64 {
        let sum =
            |f: fn([f64; 2]) -> f64| self.terms.iter().fold(0., |acc, &(c, p)| acc + c.re * f(p));
        let (yy, yz, zz) = (
            sum(|p| p[0] * p[0]),
            sum(|p| p[0] * p[1]),
            sum(|p| p[1] * p[1]),
        );
        let largest = 0.5 * (yy + zz + (yy - zz).hypot(2. * yz));
        (largest / self.real_det()).sqrt()
    }

    /// Normalized integral of f_a conj(f_b), relative to each chief's hit.
    fn amplitude(self, other: Self, offset: [f64; 2]) -> C {
        let conj = other.terms.map(|(c, p)| (c.conj(), p));
        let all: [(C, [f64; 2]); 6] =
            std::array::from_fn(|i| if i < 3 { self.terms[i] } else { conj[i - 3] });
        let sum =
            |f: fn([f64; 2]) -> f64| all.iter().fold(C::ZERO, |acc, &(c, p)| acc + c.scale(f(p)));
        let (yy, yz, zz) = (
            sum(|p| p[0] * p[0]),
            sum(|p| p[0] * p[1]),
            sum(|p| p[1] * p[1]),
        );
        let det = rank_one_det(&all, |k, l| match (k < 3, l < 3) {
            (true, true) => Some(self.normal),
            (false, false) => Some(other.normal),
            _ => None,
        });
        let [dy, dz] = offset;
        // B̄ d and dᵀ B̄ d for the conjugated second beam.
        let projected = conj.map(|(c, p)| (c, p[0] * dy + p[1] * dz));
        let bd: [C; 2] = std::array::from_fn(|i| {
            projected
                .iter()
                .zip(&conj)
                .fold(C::ZERO, |acc, (&(c, t), &(_, p))| acc + c.scale(t * p[i]))
        });
        let dbd = projected
            .iter()
            .fold(C::ZERO, |acc, &(c, t)| acc + c.scale(t * t));
        let [hy, hz] = std::array::from_fn(|i| {
            bd[i] + C::new(0., (self.phase_gradient[i] - other.phase_gradient[i]) * 0.5)
        });
        let quadratic = div(zz * hy * hy - (yz * hy * hz).scale(2.) + yy * hz * hz, det);
        let phase = other.phase_gradient[0] * dy + other.phase_gradient[1] * dz;
        let exponent = quadratic - dbd + C::new(0., phase);
        let norm = 2. * (self.real_det() * other.real_det()).powf(0.25) / det.norm2().powf(0.25);
        C::cis(exponent.im - 0.5 * det.arg()).scale(norm * exponent.re.exp())
    }
}

fn overlap(a: &Arrival, b: &Arrival) -> f64 {
    a.gauss
        .amplitude(b.gauss, [b.point[0] - a.point[0], b.point[1] - a.point[1]])
        .norm2()
}

fn div(a: C, b: C) -> C {
    (a * b.conj()).scale(1. / b.norm2())
}

/// Σ n_g·L/c over the chain's flights, n_g = n − λ·dn/dλ of each flight's
/// medium, plus the dispersion-free delay of phase plates (fs).
fn group_delay(system: &System, trace: &Trace, chain: &[usize]) -> Result<f64, String> {
    let mut delay = 0.;
    for &at in chain {
        let f = trace.segments[at]
            .flight
            .as_ref()
            .ok_or("Path flight missing")?;
        let n = system.material_index_real(&f.medium, Dual::var(f.wavelength_nm))?;
        let group = f.index - f.wavelength_nm * n.d;
        delay += (group * f.length_mm + f.plate_opl_mm()) / C_MM_PER_FS;
    }
    Ok(delay)
}

/// `x` to the nearest multiple of `step` (a power of ten), printed at that
/// many decimals so the JSON carries no binary noise.
fn round(x: f64, step: f64) -> f64 {
    let decimals = (-step.log10()).round().max(0.) as usize;
    let r: f64 = format!("{x:.decimals$}").parse().unwrap_or(x);
    if r == 0. { 0. } else { r }
}

fn round3(v: V3) -> V3 {
    v.map(|x| round(x, RESOLUTION.direction))
}

/// Unit vectors [H, V] at a launch along `d`, as the trace's frames start.
fn launch_basis(d: V3) -> Result<[V3; 2], String> {
    let h = unit(cross([0., 0., 1.], d)).or_else(|_| unit(cross([1., 0., 0.], d)))?;
    Ok([h, cross(d, h)])
}

/// Detector-local y and z, Gram–Schmidt orthonormalised transverse to `d`.
fn output_basis(detector: &Element, d: V3) -> Result<[V3; 2], String> {
    let r = detector.rotation();
    let (y, z) = (rotate([0., 1., 0.], r), rotate([0., 0., 1.], r));
    let h = unit(sub(y, scale(d, dot(y, d))))
        .map_err(|_| format!("Ray arrives along {}'s y axis", detector.id))?;
    let v = unit(sub(sub(z, scale(d, dot(z, d))), scale(h, dot(z, h))))
        .map_err(|_| format!("Ray arrives in {}'s plane", detector.id))?;
    Ok([h, v])
}

fn project(field: [C; 3], e: V3) -> C {
    (0..3).fold(C::ZERO, |s, k| s + field[k].scale(e[k]))
}

fn complex(c: C) -> [f64; 2] {
    [
        round(c.re, RESOLUTION.amplitude),
        round(c.im, RESOLUTION.amplitude),
    ]
}

fn assemble(
    bench: &Bench,
    trace: &Trace,
    inputs: &[&Source],
    arrivals: &[Arrival],
    representatives: &[usize],
    phase_basis: Basis,
) -> Result<Network, String> {
    let mut network_inputs = Vec::new();
    for s in inputs {
        let d = trace
            .segments
            .iter()
            .find(|seg| {
                seg.source == s.id
                    && seg.axial
                    && seg
                        .flight
                        .as_ref()
                        .is_some_and(|f| f.previous_segment.is_none())
            })
            .and_then(|seg| unit(sub(seg.to, seg.from)).ok())
            .map_or_else(|| unit(s.direction), Ok)?;
        let basis = launch_basis(d)?;
        for pol in POLS {
            network_inputs.push(NetworkInput {
                id: format!("{}:{pol:?}", s.id),
                source: s.id.clone(),
                polarization: pol,
                basis: [round3(basis[0]), round3(basis[1])],
            });
        }
    }
    // Output modes in detector (bench) order, then by mode index.
    let mut modes: Vec<usize> = representatives.to_vec();
    let rank = |r: &usize| {
        (
            bench
                .elements
                .iter()
                .position(|e| e.id == arrivals[*r].detector.id && e.kind == Kind::Detector),
            arrivals[*r].mode,
        )
    };
    modes.sort_by_key(rank);
    let mut outputs = Vec::new();
    let mut bases = Vec::new();
    for &r in &modes {
        let a = &arrivals[r];
        let basis = output_basis(a.detector, a.direction)?;
        bases.push(basis);
        for pol in POLS {
            outputs.push(NetworkOutput {
                id: format!("{}#{}:{pol:?}", a.detector.id, a.mode),
                detector: a.detector.id.clone(),
                mode: a.mode,
                polarization: pol,
                point_mm: a.point.map(|x| round(x, RESOLUTION.position_mm)),
                direction: round3(a.direction),
                radius_mm: round(a.radius, RESOLUTION.position_mm),
                basis: [round3(basis[0]), round3(basis[1])],
            });
        }
    }
    let slot = |a: &Arrival| {
        modes
            .iter()
            .position(|&r| arrivals[r].detector.id == a.detector.id && arrivals[r].mode == a.mode)
            .expect("assigned mode")
    };
    let mut matrix = vec![vec![C::ZERO; network_inputs.len()]; outputs.len()];
    // Paths listed in output order.
    let mut order: Vec<usize> = (0..arrivals.len()).collect();
    order.sort_by_key(|&i| (slot(&arrivals[i]), arrivals[i].source));
    let mut paths = Vec::new();
    for (n, &i) in order.iter().enumerate() {
        let a = &arrivals[i];
        let m = slot(a);
        // Each field is phased at its own chief hit; projecting it onto the
        // representative's mode refers it to the output's point. Same-mode
        // beams keep |η| ≈ 1, but the phase between the hits (a tilted face's
        // k·sinθ·d, or curvature) decides whether they add or cancel.
        let r = &arrivals[modes[m]];
        let eta = if modes[m] == i {
            C::new(1., 0.)
        } else {
            a.gauss
                .amplitude(r.gauss, [r.point[0] - a.point[0], r.point[1] - a.point[1]])
        };
        let mut jones = [[C::ZERO; 2]; 2];
        for (p, field) in a.field.iter().enumerate() {
            let Some(field) = field else { continue };
            for (q, row) in jones.iter_mut().enumerate() {
                let t = project(*field, bases[m][q]) * eta;
                row[p] = t;
                matrix[2 * m + q][2 * a.source + p] += t;
            }
        }
        paths.push(NetworkPath {
            id: format!("p{n}"),
            source: inputs[a.source].id.clone(),
            detector: a.detector.id.clone(),
            mode: a.mode,
            ports: a.path.ports.clone(),
            opl_mm: round(a.opl_mm, RESOLUTION.opl_mm),
            group_delay_fs: round(a.delay_fs, RESOLUTION.group_delay_fs),
            jones: jones.map(|row| row.map(complex)),
        });
    }
    let mut pairs = Vec::new();
    for (x, &i) in order.iter().enumerate() {
        for (y, &j) in order.iter().enumerate().skip(x + 1) {
            let (a, b) = (&arrivals[i], &arrivals[j]);
            if slot(a) != slot(b) {
                continue;
            }
            pairs.push(NetworkPair {
                paths: [format!("p{x}"), format!("p{y}")],
                detector: a.detector.id.clone(),
                mode: a.mode,
                delta_opl_mm: round(a.opl_mm - b.opl_mm, RESOLUTION.opl_mm),
                delta_group_delay_fs: round(a.delay_fs - b.delay_fs, RESOLUTION.group_delay_fs),
            });
        }
    }
    Ok(Network {
        inputs: network_inputs,
        outputs,
        matrix: matrix
            .into_iter()
            .map(|row| row.into_iter().map(complex).collect())
            .collect(),
        paths,
        pairs,
        phase_basis,
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::Q;
    use super::super::super::{DETECTOR, HWP, MASK, MIRROR, SPLITTER, mount_element, template};
    use super::*;

    /// Exponent a of the Gaussian field exp(−a·r²) for beam parameter q = z + i·z_R
    /// under exp(−iωt): a = 1/w² − i·k/(2R), the conjugate of i·k/(2q), so a
    /// diverging beam's phase grows outward like +k·L.
    fn beam_exponent(q: Q, k: f64) -> C {
        div(C::new(0., k / 2.), C::new(q.re, q.im)).conj()
    }
    use crate::optics::bench::{Action, Connection, PhasePlate};
    use std::f64::consts::PI;

    /// The Mach–Zehnder template: S1 into BS1, arms over M1 and M2, BS2 out to
    /// D1 (+x) and D2 (+y).
    fn mach_zehnder() -> Bench {
        let mut bench = template("mach_zehnder").unwrap();
        bench.assertions.clear();
        for (port, to) in [("transmitted", "D1"), ("reflected", "D2")] {
            bench.connections.push(Connection {
                from: "BS2".into(),
                port: port.into(),
                to: to.into(),
            });
        }
        bench
    }

    /// A second source S2 entering BS1 along +y, into the same two arms.
    fn with_second_source(bench: &mut Bench, wavelength: f64) {
        let mut s2 = bench.sources[0].clone();
        s2.id = "S2".into();
        s2.position = [250., 50., 75.];
        s2.direction = [0., 1., 0.];
        s2.wavelength = wavelength;
        bench.sources.push(s2);
    }

    /// Puts `element` on arm b, between BS1 and M2.
    fn on_arm_b(bench: &mut Bench, mut element: Element) {
        element.position = [350., 200., 75.];
        let id = element.id.clone();
        bench.elements.push(element);
        let link = bench
            .connections
            .iter_mut()
            .find(|c| c.from == "BS1" && c.port == "transmitted")
            .unwrap();
        link.to = id.clone();
        bench.connections.push(Connection {
            from: id,
            port: "out".into(),
            to: "M2".into(),
        });
    }

    fn export(bench: &Bench, wavelength: Option<f64>) -> NetworkExport {
        network(bench, &System::default(), wavelength).unwrap()
    }

    fn complete(bench: &Bench) -> Network {
        let e = export(bench, None);
        assert!(e.complete && e.issues.is_empty(), "{:?}", e.issues);
        e.network.unwrap()
    }

    fn entry(n: &Network, out: &str, input: &str) -> C {
        let o = n.outputs.iter().position(|o| o.id == out).unwrap();
        let i = n.inputs.iter().position(|i| i.id == input).unwrap();
        let [re, im] = n.matrix[o][i];
        C::new(re, im)
    }

    fn codes(e: &NetworkExport) -> Vec<IssueCode> {
        e.issues.iter().map(|i| i.code).collect()
    }

    #[test]
    fn the_stated_mode_identity_is_the_configured_one() {
        let n = TOLERANCES.network;
        assert!(
            CONVENTIONS
                .mode_identity
                .contains(&format!(">= 1 - {:e}", n.same_mode))
                && CONVENTIONS
                    .mode_identity
                    .contains(&format!("<= {:e}", n.distinct_mode)),
            "{}",
            CONVENTIONS.mode_identity
        );
    }
    #[test]
    fn mach_zehnder_adds_both_arms_into_each_output() {
        let n = complete(&mach_zehnder());
        let ids = |v: Vec<&str>| v.into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(
            n.inputs.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
            ids(vec!["S1:H", "S1:V"])
        );
        assert_eq!(
            n.outputs.iter().map(|o| o.id.clone()).collect::<Vec<_>>(),
            ids(vec!["D1#0:H", "D1#0:V", "D2#0:H", "D2#0:V"])
        );
        assert_eq!(n.paths.len(), 4);
        assert_eq!(n.phase_basis.kind, BasisKind::Model);
        // Each output is the sum of its two paths' Jones blocks.
        for (out, row) in [("D1#0:H", 0), ("D1#0:V", 1), ("D2#0:H", 0), ("D2#0:V", 1)] {
            let detector = &out[..2];
            for (input, column) in [("S1:H", 0), ("S1:V", 1)] {
                let sum = n
                    .paths
                    .iter()
                    .filter(|p| p.detector == detector)
                    .fold(C::ZERO, |s, p| {
                        s + C::new(p.jones[row][column][0], p.jones[row][column][1])
                    });
                assert!(
                    (entry(&n, out, input) - sum).norm2().sqrt() < 3e-9,
                    "{out} {input}"
                );
            }
        }
        // Equal arms through symmetric lossless splitters: D1 bright, D2 dark,
        // and no H/V mixing.
        let path_power: f64 = n
            .paths
            .iter()
            .map(|p| p.jones[0][0][0].powi(2) + p.jones[0][0][1].powi(2))
            .sum();
        let bright = entry(&n, "D1#0:H", "S1:H").norm2();
        assert!((bright - path_power).abs() < 1e-8, "{bright} {path_power}");
        assert!(entry(&n, "D2#0:H", "S1:H").norm2() < 1e-16);
        assert!(entry(&n, "D1#0:V", "S1:H").norm2() < 1e-16);
        assert!(entry(&n, "D1#0:H", "S1:V").norm2() < 1e-16);
        assert!((entry(&n, "D1#0:V", "S1:V").norm2() - bright).abs() < 1e-8);
        assert_eq!(n.pairs.len(), 2);
        assert!(
            n.pairs
                .iter()
                .all(|p| p.delta_opl_mm == 0. && p.delta_group_delay_fs == 0.)
        );
        assert_eq!(n.paths[0].opl_mm, 750.);
        // The default AIR is non-dispersive: group and phase delay agree.
        assert!((n.paths[0].group_delay_fs - 750. / C_MM_PER_FS).abs() < 1e-3);
        assert_eq!(n.outputs[0].direction, [1., 0., 0.]);
        // Output bases are the detector-local y and z, independent of the matrix.
        let mz = mach_zehnder();
        for out in &n.outputs {
            let det = element(&mz, &out.detector).unwrap();
            let r = det.rotation();
            let [h, v] = out.basis;
            assert!(
                dot(h, rotate([0., 1., 0.], r)).abs() > 1. - 1e-9,
                "{} {h:?}",
                out.id
            );
            assert!(
                dot(v, rotate([0., 0., 1.], r)).abs() > 1. - 1e-9,
                "{} {v:?}",
                out.id
            );
            assert!(dot(h, v).abs() < 1e-9 && dot(h, out.direction).abs() < 1e-9);
        }
        assert_eq!(n.inputs[0].basis, [[0., 1., 0.], [0., 0., 1.]]);
    }

    fn classical(bench: &Bench) -> ClassicalCheck {
        let e = export(bench, None);
        assert!(e.complete, "{:?}", e.issues);
        e.classical.expect("complete export")
    }

    fn reading<'c>(
        c: &'c ClassicalCheck,
        source: &str,
        detector: &str,
    ) -> &'c classical::DetectorCheck {
        c.detectors
            .iter()
            .find(|d| d.source == source && d.detector == detector)
            .unwrap()
    }

    #[test]
    fn the_classical_limit_matches_the_mach_zehnder() {
        let c = classical(&mach_zehnder());
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        let (d1, d2) = (reading(&c, "S1", "D1"), reading(&c, "S1", "D2"));
        let ledger = &c.ledgers[0];
        // All detected light interferes into D1; D2 is dark both ways.
        assert!((d1.network - d1.coherent).abs() < 1e-8 && d1.network > 0.9);
        assert!(d2.network.abs() < 1e-8 && d2.coherent.abs() < 1e-8);
        assert!((ledger.outputs - d1.network).abs() < 1e-8);
        assert!(ledger.interference.abs() < 1e-8 && ledger.residual.abs() < 1e-8);
        // Two beams per face: the tolerance carries their overlap slack.
        assert!(d1.tolerance > 1e-6 && d1.tolerance < 2e-3);
    }

    #[test]
    fn same_mode_beams_add_with_the_phase_between_their_hits() {
        // D1 turned to 60° incidence; nudging M2 moves arm b's hit along the
        // face by fractions of a wavelength. The beams stay one mode, but the
        // plane-wave phase k·sinθ·d between the two hits sweeps a fringe.
        let mut fringe = Vec::new();
        for step in 0..8 {
            let mut bench = mach_zehnder();
            for e in &mut bench.elements {
                match e.id.as_str() {
                    "D1" => e.rotation.as_mut().unwrap()[2] += 60.,
                    "M2" => e.position[0] += step as f64 * 6e-5,
                    _ => {}
                }
            }
            let e = export(&bench, None);
            assert!(e.complete, "{:?}", e.issues);
            let n = e.network.unwrap();
            assert_eq!(n.outputs.len(), 4, "the arms stay one mode on each face");
            let c = e.classical.unwrap();
            let d1 = reading(&c, "S1", "D1");
            assert!(
                (d1.network - d1.coherent).abs() < 1e-7,
                "step {step}: network {} vs coherent {}",
                d1.network,
                d1.coherent
            );
            assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
            fringe.push(d1.coherent);
        }
        let (lo, hi) = fringe
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        assert!(
            hi - lo > 0.5 * hi,
            "the sweep must cross a fringe: {fringe:?}"
        );
    }

    #[test]
    fn the_classical_limit_follows_the_declared_polarization() {
        for polarization in [
            Polarization::Unpolarized {},
            Polarization::Diagonal45 {},
            Polarization::RightCircular {},
            Polarization::Linear { angle_deg: 30. },
        ] {
            // A half-wave plate at 22.5° before BS1 turns the launch by 45°, so
            // every H/V entry of the matrix is non-zero and each declared
            // polarization projects differently.
            let mut bench = mach_zehnder();
            let mut plate = mount_element("W", HWP, [175., 200., 75.], [1., 0., 0.]);
            plate.fast_axis_deg = Some(22.5);
            bench.elements.push(plate);
            let link = bench
                .connections
                .iter_mut()
                .find(|c| c.from == "S1")
                .unwrap();
            link.to = "W".into();
            bench.connections.push(Connection {
                from: "W".into(),
                port: "out".into(),
                to: "BS1".into(),
            });
            bench.sources[0].polarization = Some(polarization);
            let c = classical(&bench);
            assert!(
                c.passed,
                "{polarization:?}: {}",
                serde_json::to_string(&c).unwrap()
            );
            let expected = if matches!(polarization, Polarization::Unpolarized {}) {
                classical::Launch::Unpolarized
            } else {
                classical::Launch::Declared
            };
            assert_eq!(
                serde_json::to_value(c.ledgers[0].launch).unwrap(),
                serde_json::to_value(expected).unwrap()
            );
        }
        // Two sources: each column is checked on its own launch.
        let mut bench = mach_zehnder();
        with_second_source(&mut bench, 532.);
        bench.sources[1].polarization = Some(Polarization::Vertical {});
        // A named branch from S2 must not break the check of S1 alone.
        bench.connections.push(Connection {
            from: "S2".into(),
            port: "out".into(),
            to: "BS1".into(),
        });
        bench.branches.push(crate::optics::bench::Branch {
            id: "launch2".into(),
            from: crate::optics::bench::Port::new("S2", "out"),
            to: crate::optics::bench::Port::new("BS1", "in"),
            via: vec![],
            style: None,
        });
        // So must a pending input on S2.
        bench.pending = serde_json::from_value(serde_json::json!(
            [{"target": "S2", "field": "power"}]
        ))
        .unwrap();
        bench.validate().unwrap();
        let c = classical(&bench);
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        assert_eq!(c.ledgers.len(), 2);
        assert!(reading(&c, "S2", "D2").coherent > 0.9);
    }

    #[test]
    fn a_misassembled_matrix_fails_the_classical_limit() {
        let bench = mach_zehnder();
        let mut n = complete(&bench);
        let system = System::default();
        let inputs: Vec<&Source> = bench.sources.iter().collect();
        assert!(
            classical::check(&bench, &system, &inputs, &n)
                .unwrap()
                .passed
        );
        // Swap the bright and dark outputs' H rows: D2 now claims D1's light.
        let (d1, d2) = (
            n.outputs.iter().position(|o| o.id == "D1#0:H").unwrap(),
            n.outputs.iter().position(|o| o.id == "D2#0:H").unwrap(),
        );
        n.matrix.swap(d1, d2);
        let c = classical::check(&bench, &system, &inputs, &n).unwrap();
        assert!(!c.passed);
        assert!(!reading(&c, "S1", "D1").passed && !reading(&c, "S1", "D2").passed);
        // The paths are unchanged, so the ledger alone would not notice.
        assert!(c.ledgers[0].passed);
        // A halved input column misstates every detector it reaches.
        let mut n = complete(&bench);
        for row in &mut n.matrix {
            row[0] = [row[0][0] / 2., row[0][1] / 2.];
        }
        let c = classical::check(&bench, &system, &inputs, &n).unwrap();
        assert!(!reading(&c, "S1", "D1").passed && c.ledgers[0].passed);
        // A dropped path loses power the ledger catches.
        let mut n = complete(&bench);
        n.paths.remove(0);
        let c = classical::check(&bench, &system, &inputs, &n).unwrap();
        assert!(!c.ledgers[0].passed && c.ledgers[0].residual > 0.1);
    }

    #[test]
    fn the_power_ledger_counts_absorption_and_scatter() {
        let lossy = |bench: &mut Bench, phase: Option<f64>| {
            for e in bench.elements.iter_mut().filter(|e| e.id.starts_with("BS")) {
                e.reflectance = 0.4;
                e.transmittance = 0.4;
                if let Some(r) = phase {
                    e.splitter_phase = Some(crate::optics::bench::SplitterPhase {
                        reflected_rad: r,
                        transmitted_rad: 0.,
                    });
                }
            }
        };
        let mut bench = mach_zehnder();
        lossy(&mut bench, None);
        let c = classical(&bench);
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        let l = &c.ledgers[0];
        // 0.4 × 0.4 per arm through two splitters, times the mirrors' loss.
        let mirrors = classical(&mach_zehnder()).ledgers[0].outputs;
        assert!((l.outputs - 0.64 * mirrors).abs() < 1e-8, "{}", l.outputs);
        assert!((l.paths + l.absorbed - 1.).abs() < 1e-8);
        // Off quadrature, lossy (still passive) splitters' outputs interfere to
        // more than the rays carry; the ray ledger absorbs incoherently, so it
        // closes on the path powers and only reports the interference.
        let mut bench = mach_zehnder();
        lossy(&mut bench, Some(1.4));
        bench.validate().unwrap();
        let c = classical(&bench);
        let l = &c.ledgers[0];
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        assert!(l.interference > 1e-3, "{}", l.interference);
        assert!((l.outputs - l.paths - l.interference).abs() < 1e-8);
        // An undetected port carries the complementary fringe: without D2 the
        // bright 3/4 reaches D1 while the escaped rays book 1/2 incoherently.
        let mut bench = mach_zehnder();
        bench.elements.retain(|e| e.id != "D2");
        bench.connections.retain(|c| c.to != "D2");
        let mut plate = mount_element("P", MASK, [0.; 3], [1., 0., 0.]);
        plate.phase = Some(PhasePlate {
            radians: Some(PI / 3.),
            waves: None,
            at_wavelength_nm: 532.,
        });
        on_arm_b(&mut bench, plate);
        let c = classical(&bench);
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        let l = &c.ledgers[0];
        assert!(
            l.escaped > 0.45 && l.interference > 0.2,
            "{}",
            l.interference
        );
        // Scattered light leaves the specular paths and lands in the ledger.
        let mut bench = mach_zehnder();
        bench
            .elements
            .iter_mut()
            .find(|e| e.id == "M1")
            .unwrap()
            .scatter = Some(
            serde_json::from_value(serde_json::json!(
                {"model":"lambertian","fraction":0.5,"rays":1}
            ))
            .unwrap(),
        );
        let c = classical(&bench);
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        let l = &c.ledgers[0];
        let lost = l.scatter_detected + l.escaped + l.blocked + l.absorbed + l.truncated;
        // Half of arm a's quarter scatters off M1; the mirrors absorb the rest.
        assert!((l.paths + lost - 1.).abs() < 1e-8 && lost > 0.25, "{lost}");
        assert!(l.scatter_detected + l.escaped + l.blocked > 0.124, "{lost}");
    }

    #[test]
    fn a_detector_reached_only_by_scatter_is_listed() {
        // S1 folds off a half-lambertian mirror M onto D1; D2 faces M along its
        // normal and sees only the scattered light.
        let mut bench = mach_zehnder();
        let mut mirror = mount_element("M", MIRROR, [200., 200., 75.], [-1., 1., 0.]);
        mirror.reflectance = 1.;
        mirror.transmittance = 0.;
        mirror.scatter = Some(
            serde_json::from_value(serde_json::json!(
                {"model":"lambertian","fraction":0.5,"rays":16}
            ))
            .unwrap(),
        );
        let n = std::f64::consts::FRAC_1_SQRT_2;
        let mut d2 = mount_element(
            "D2",
            DETECTOR,
            [200. - 30. * n, 200. + 30. * n, 75.],
            [-n, n, 0.],
        );
        d2.aperture = 17.;
        bench.elements = vec![
            mirror,
            mount_element("D1", DETECTOR, [200., 300., 75.], [0., 1., 0.]),
            d2,
        ];
        bench.connections = [("S1", "out", "M"), ("M", "reflected", "D1")]
            .map(|(from, port, to)| Connection {
                from: from.into(),
                port: port.into(),
                to: to.into(),
            })
            .into();
        bench.branches.clear();
        let c = classical(&bench);
        assert!(c.passed, "{}", serde_json::to_string(&c).unwrap());
        assert!(
            c.ledgers[0].scatter_detected > 0.,
            "{}",
            c.ledgers[0].scatter_detected
        );
        let d2 = reading(&c, "S1", "D2");
        assert!(d2.network == 0. && d2.coherent == 0. && d2.passed);
    }

    #[test]
    fn the_classical_limit_agrees_with_the_sampled_readout() {
        use crate::optics::bench::{
            Branch, FieldProfile, FieldSampling, ModeBasis, ModeFamily, ModeNormalization, Port,
            Readout, ReadoutPort,
        };
        // The check superposes Gaussians over an unbounded face; bench_readout
        // samples the same arms on a grid inside an ROI. With the ROI well past
        // the beam the two must give the same fringe power on D1. Readout
        // branches follow the connections, so both BS2 outputs close on D1 and
        // the D2 light escapes.
        let mut bench = template("mach_zehnder").unwrap();
        bench.assertions.clear();
        bench.elements.retain(|e| e.id != "D2");
        for port in ["transmitted", "reflected"] {
            bench.connections.push(Connection {
                from: "BS2".into(),
                port: port.into(),
                to: "D1".into(),
            });
        }
        let mut plate = mount_element("P", MASK, [0.; 3], [1., 0., 0.]);
        plate.phase = Some(PhasePlate {
            radians: Some(PI / 3.),
            waves: None,
            at_wavelength_nm: 532.,
        });
        on_arm_b(&mut bench, plate);
        bench.sources[0].field = Some(FieldSampling {
            grid: [128; 2],
            pitch_um: 40.,
            profile: FieldProfile::Gaussian,
            waist_um: 700.,
            polarization: Some([[1., 0.], [0., 0.]]),
        });
        let d1 = bench.elements.iter_mut().find(|e| e.id == "D1").unwrap();
        d1.readout = Some(Readout {
            ports: vec![ReadoutPort {
                id: "all".into(),
                roi: [0., 0., 4.5, 4.5],
            }],
            modes: ModeBasis {
                basis: ModeFamily::HermiteGauss,
                indices: vec![[0, 0]],
                custom: vec![],
                waist_um: 700.,
                normalization: ModeNormalization::Power,
            },
            balanced_pairs: vec![],
        });
        // At D1 arm a leaves BS2 transmitted and arm b reflected.
        bench.branches = [
            ("a", "reflected", "transmitted"),
            ("b", "transmitted", "reflected"),
        ]
        .map(|(id, start, end)| Branch {
            id: id.into(),
            from: Port::new("BS1", start),
            to: Port::new("D1", "in"),
            via: vec![Port::new("BS2", end)],
            style: None,
        })
        .into();
        let check = classical(&bench);
        let sampled = super::super::readout::readout(&bench, &System::default(), "D1", None)
            .unwrap()
            .ports[0]
            .power;
        let analytic = reading(&check, "S1", "D1").coherent;
        assert!(analytic > 0.1 && analytic < 0.9, "{analytic}");
        assert!(
            (sampled - analytic).abs() < 1e-6,
            "readout {sampled} classical {analytic}"
        );
    }

    #[test]
    fn the_complex_overlap_agrees_with_the_overlap_modulus() {
        let mz = mach_zehnder();
        let d = element(&mz, "D1").unwrap();
        let beam = |point: [f64; 2], tilt: f64, waist: f64, curvature: f64| Detected {
            source: 0,
            detector: d,
            path: BranchPath::default(),
            field: [C::ZERO; 3],
            opl_mm: 0.,
            delay_fs: 0.,
            point,
            direction: unit([1., tilt, 0.]).unwrap(),
            gauss: FaceGaussian::new(
                C::new(1. / (waist * waist), curvature),
                local(unit([1., tilt, 0.]).unwrap(), d.rotation()),
                1e4,
            ),
        };
        let a = beam([0., 0.], 0., 0.5, 0.);
        let one = classical::field_overlap(&a, &a);
        assert!((one - C::new(1., 0.)).norm2() < 1e-24, "{one:?}");
        for b in [
            beam([0.3, -0.1], 0., 0.5, 0.),
            beam([0., 0.], 1e-4, 0.4, 2.),
            beam([0.2, 0.1], -2e-4, 0.7, -1.),
        ] {
            let o = classical::field_overlap(&a, &b);
            let arrival = |x: &Detected<'_>| Arrival {
                source: 0,
                detector: d,
                path: BranchPath::default(),
                field: [None, None],
                opl_mm: 0.,
                delay_fs: 0.,
                point: x.point,
                direction: x.direction,
                radius: 0.,
                gauss: x.gauss,
                mode: 0,
            };
            let (p, q) = (arrival(&a), arrival(&b));
            assert!(
                (o.norm2() - overlap(&p, &q)).abs() < 1e-12,
                "{} {}",
                o.norm2(),
                overlap(&p, &q)
            );
            // Swapping the beams conjugates the overlap.
            let back = classical::field_overlap(&b, &a);
            assert!((back - o.conj()).norm2() < 1e-20);
        }
    }

    #[test]
    fn a_half_wave_plate_on_one_arm_swaps_the_outputs() {
        let mut bench = mach_zehnder();
        let mut plate = mount_element("P", MASK, [0.; 3], [1., 0., 0.]);
        plate.phase = Some(PhasePlate {
            radians: Some(PI),
            waves: None,
            at_wavelength_nm: 532.,
        });
        on_arm_b(&mut bench, plate);
        let n = complete(&bench);
        assert!(entry(&n, "D1#0:H", "S1:H").norm2() < 1e-16);
        assert!(entry(&n, "D2#0:H", "S1:H").norm2() > 0.9);
    }

    #[test]
    fn two_inputs_through_lossless_splitters_give_orthogonal_columns() {
        let mut bench = mach_zehnder();
        with_second_source(&mut bench, 532.);
        let n = complete(&bench);
        assert_eq!(n.inputs.len(), 4);
        let column = |input: &str| ["D1#0:H", "D2#0:H"].map(|out| entry(&n, out, input));
        let (a, b) = (column("S1:H"), column("S2:H"));
        let norm = |c: [C; 2]| c[0].norm2() + c[1].norm2();
        assert!(
            norm(a) > 0.9 && (norm(a) - norm(b)).abs() < 1e-8,
            "{} {}",
            norm(a),
            norm(b)
        );
        let inner = a[0].conj() * b[0] + a[1].conj() * b[1];
        assert!(inner.norm2().sqrt() < 1e-8, "{inner:?}");
    }

    #[test]
    fn the_hash_is_stable_and_covers_the_document() {
        let bench = mach_zehnder();
        let (a, b) = (export(&bench, None), export(&bench, None));
        assert_eq!(a.hash, b.hash);
        assert_eq!(a.hash.len(), 64);
        let hash = a.hash.clone();
        let mut blank = a;
        blank.hash.clear();
        assert_eq!(digest(&serde_json::to_value(&blank).unwrap()), hash);
        // Key order does not matter, field order of the document does not leak in.
        let sorted: serde_json::Value =
            serde_json::from_str(r#"{"b":[1,{"y":2,"x":"\u00e9"}],"a":null}"#).unwrap();
        let text = r#"{"a":null,"b":[1,{"x":"é","y":2}]}"#;
        let expected: String = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(digest(&sorted), expected);
        let mut moved = bench.clone();
        moved
            .elements
            .iter_mut()
            .find(|e| e.id == "D1")
            .unwrap()
            .position[0] += 1.;
        assert_ne!(export(&moved, None).hash, hash);
    }

    #[test]
    fn several_wavelengths_need_a_choice() {
        let mut bench = mach_zehnder();
        with_second_source(&mut bench, 633.);
        let mixed = export(&bench, None);
        assert_eq!(codes(&mixed), [IssueCode::MixedWavelengths]);
        assert!(!mixed.complete && mixed.network.is_none() && mixed.wavelength_nm.is_none());
        let green = export(&bench, Some(532.));
        assert!(green.complete, "{:?}", green.issues);
        let n = green.network.unwrap();
        assert!(n.inputs.iter().all(|i| i.source == "S1"));
        assert!(n.paths.iter().all(|p| p.source == "S1"));
        let none = export(&bench, Some(700.));
        assert_eq!(codes(&none), [IssueCode::NoInput]);
        assert_eq!(none.wavelength_nm, Some(700.));
    }

    #[test]
    fn a_thin_filter_on_one_arm_leaves_the_phase_undefined() {
        let mut bench = mach_zehnder();
        let mut f = mount_element("F", MASK, [0.; 3], [1., 0., 0.]);
        f.action = Some(Action::Nd { od: 0.3 });
        on_arm_b(&mut bench, f);
        let e = export(&bench, None);
        assert_eq!(codes(&e), [IssueCode::UndefinedPhase]);
        assert_eq!(e.issues[0].elements, ["F"]);
        assert!(e.network.is_none());
    }

    #[test]
    fn an_element_behind_an_output_plane_is_an_issue() {
        let mut bench = mach_zehnder();
        bench
            .elements
            .push(mount_element("X", MIRROR, [700., 400., 75.], [1., 0., 0.]));
        let e = export(&bench, None);
        assert!(
            e.issues
                .iter()
                .any(|i| i.code == IssueCode::ElementAfterOutput && i.elements == ["D1", "X"]),
            "{:?}",
            e.issues
        );
        assert!(e.network.is_none());
    }

    #[test]
    fn displaced_beams_are_distinct_modes_or_a_partial_overlap() {
        let shifted = |dx: f64| {
            let mut bench = mach_zehnder();
            bench
                .elements
                .iter_mut()
                .find(|e| e.id == "M2")
                .unwrap()
                .position[0] += dx;
            bench
        };
        // 3.5 mm apart (inside D1's 4.75 mm radius): |eta|^2 ~ exp(-23).
        let n = complete(&shifted(3.5));
        assert_eq!(n.outputs.len(), 8);
        assert!(n.pairs.is_empty());
        assert_eq!(n.outputs[2].id, "D1#1:H");
        let o = &n.outputs;
        assert!((o[0].point_mm[0] - o[2].point_mm[0]).abs() > 3.4);
        let partial = export(&shifted(0.5), None);
        assert!(
            codes(&partial).contains(&IssueCode::PartialOverlap),
            "{:?}",
            partial.issues
        );
    }

    #[test]
    fn circulating_or_budget_cut_light_is_an_issue() {
        let mut cavity = mach_zehnder();
        cavity.connections.clear();
        cavity.branches.clear();
        cavity.elements = vec![
            mount_element("A", SPLITTER, [200., 200., 75.], [1., 0., 0.]),
            mount_element("B", SPLITTER, [300., 200., 75.], [1., 0., 0.]),
            mount_element("D", DETECTOR, [400., 200., 75.], [1., 0., 0.]),
        ];
        let e = export(&cavity, None);
        assert!(codes(&e).contains(&IssueCode::Cavity), "{:?}", e.issues);
        assert!(e.network.is_none());
        let mut short = mach_zehnder();
        short.max_interactions = 2;
        let e = export(&short, None);
        assert!(
            codes(&e).contains(&IssueCode::InteractionBudget),
            "{:?}",
            e.issues
        );
    }

    /// S1 (heading +x along y = 200) through `first` at x = 250 onto D at x = 400.
    fn line(first: Element) -> Bench {
        let mut bench = mach_zehnder();
        bench.connections.clear();
        bench.branches.clear();
        let mut first = first;
        first.position = [250., 200., 75.];
        bench.elements = vec![
            first,
            mount_element("D", DETECTOR, [400., 200., 75.], [1., 0., 0.]),
        ];
        bench
    }

    #[test]
    fn a_region_port_named_like_scatter_is_a_path() {
        let mut mask = mount_element("A", MASK, [0.; 3], [1., 0., 0.]);
        mask.regions = vec![
            serde_json::from_value(serde_json::json!(
                {"port":"scatter0","shape":{"kind":"circle","center":[0,0],"radius":3}}
            ))
            .unwrap(),
        ];
        let mut bench = line(mask);
        bench.connections.push(Connection {
            from: "A".into(),
            port: "scatter0".into(),
            to: "D".into(),
        });
        let n = complete(&bench);
        assert_eq!(n.paths.len(), 1);
        assert!(n.paths[0].ports.contains(&Port::new("A", "scatter0")));
    }

    #[test]
    fn one_back_coated_reflection_is_not_a_cavity() {
        // At 45° the reflection off the back coating crosses the glass twice,
        // both flights labelled (B, substrate); one interaction then cuts it.
        let mut splitter = mount_element("B", SPLITTER, [0.; 3], [-1., 1., 0.]);
        splitter.reflectance = 0.5;
        splitter.transmittance = 0.5;
        splitter.substrate = Some(crate::optics::bench::Substrate {
            material: "N-BK7_SCHOTT".into(),
            thickness_mm: 5.,
            wedge_deg: None,
            coated_face: Some(crate::optics::bench::Face::Back),
        });
        let mut bench = line(splitter);
        bench.max_interactions = 1;
        let trace = bench.trace_resolved(&System::default()).unwrap();
        let glass = trace
            .terminations
            .iter()
            .filter_map(|t| t.last_segment)
            .map(|end| {
                let mut count = 0;
                let mut at = Some(end);
                while let Some(i) = at {
                    count += usize::from(trace.segments[i].status == "substrate");
                    at = trace.segments[i]
                        .flight
                        .as_ref()
                        .and_then(|f| f.previous_segment);
                }
                count
            })
            .max();
        assert_eq!(glass, Some(2));
        let e = export(&bench, None);
        assert_eq!(
            codes(&e),
            vec![IssueCode::InteractionBudget],
            "{:?}",
            e.issues
        );
    }

    #[test]
    fn a_ghost_cut_only_one_input_basis_reaches_is_a_cavity() {
        // S → polarizer passing V → lens group with one ghost bounce → D. An
        // H source never reaches the group, but the V basis input does.
        for source_pol in [Polarization::Horizontal {}, Polarization::Vertical {}] {
            let mut polarizer = mount_element("P", MASK, [0.; 3], [1., 0., 0.]);
            polarizer.kind = Kind::Polarizer;
            polarizer.fast_axis_deg = Some(90.);
            polarizer.extinction_ratio = Some(1000.);
            let mut bench = line(polarizer);
            bench.elements[0].position[0] = 75.;
            let mut group = mount_element("G", MASK, [100., 200., 75.], [1., 0., 0.]);
            group.kind = Kind::LensGroup;
            group.rotation = Some([0.; 3]);
            group.reflectance = 0.;
            group.transmittance = 1.;
            group.mount = None;
            group.ghosts = 1;
            bench.elements.insert(1, group);
            bench.elements[2].position[0] = 160.;
            bench.sources[0].position[0] = 50.;
            bench.sources[0].rings = 0;
            bench.sources[0].polarization = Some(source_pol);
            bench.min_power = 0.01;
            let e = export(&bench, None);
            assert!(codes(&e).contains(&IssueCode::Cavity), "{:?}", e.issues);
            assert!(!e.complete && e.network.is_none());
        }
    }

    #[test]
    fn mode_grouping_judges_every_pair_in_any_order() {
        // Three parallel waists, w = 1 mm, offset along y: A/B and A/C are one
        // mode, B/C only partly overlap, whichever beam arrives first.
        let ys = [0., 0.00075, -0.00075];
        let flat = C::new(1., 0.);
        for order in [[0, 1, 2], [1, 0, 2], [2, 1, 0], [1, 2, 0]] {
            let y = order.map(|k| ys[k]);
            let (modes, partial) =
                group_modes(&["D"; 3], |i, j| axis_overlap(flat, flat, y[j] - y[i], 0.));
            assert_eq!(partial.len(), 1, "{order:?} {modes:?} {partial:?}");
            let (i, j, eta) = partial[0];
            assert_eq!([order[i], order[j]].iter().sum::<usize>(), 3, "{order:?}");
            assert!((eta - 0.9999977500025312).abs() < 1e-13, "{eta}");
        }
        let (modes, partial) = group_modes(&["D", "E", "D"], |_, _| 1.);
        assert_eq!((modes, partial), (vec![0, 0, 0], vec![]));
        let (modes, _) = group_modes(&["D", "D", "D"], |i, j| f64::from(i == 0 && j == 2));
        assert_eq!(modes, vec![0, 1, 0]);
    }

    #[test]
    fn scatter_loss_scales_the_specular_paths() {
        let plain = complete(&mach_zehnder());
        let mut bench = mach_zehnder();
        bench
            .elements
            .iter_mut()
            .find(|e| e.id == "M1")
            .unwrap()
            .scatter = Some(
            serde_json::from_value(serde_json::json!(
                {"model":"lambertian","fraction":0.5,"rays":1}
            ))
            .unwrap(),
        );
        let lossy = complete(&bench);
        let norm = |p: &NetworkPath| {
            p.jones
                .iter()
                .flatten()
                .map(|c| c[0] * c[0] + c[1] * c[1])
                .sum::<f64>()
        };
        let mut scaled = 0;
        for (a, b) in plain.paths.iter().zip(&lossy.paths) {
            assert_eq!(a.ports, b.ports);
            let through = a.ports.iter().any(|p| p.element == "M1");
            let ratio = norm(b) / norm(a);
            let expected = if through { 0.5 } else { 1. };
            assert!((ratio - expected).abs() < 1e-8, "{} {ratio}", a.id);
            scaled += usize::from(through);
        }
        assert_eq!(scaled, 2);
    }

    #[test]
    fn launch_basis_follows_the_conventions() {
        let [h, v] = launch_basis([1., 0., 0.]).unwrap();
        assert_eq!((h, v), ([0., 1., 0.], [0., 0., 1.]));
        let [h, v] = launch_basis([0., 0., 1.]).unwrap();
        assert!(dot(h, [0., -1., 0.]) > 1. - 1e-12, "{h:?}");
        assert!(dot(v, [1., 0., 0.]) > 1. - 1e-12, "{v:?}");
    }

    #[test]
    fn ringed_sources_without_branches_still_export() {
        let mut bench = mach_zehnder();
        // Without branches or folds the trace marks no segment axial.
        bench.branches.clear();
        bench.folds.clear();
        bench.assertions.clear();
        for source in &mut bench.sources {
            source.rings = 2;
        }
        let net = export(&bench, None);
        assert!(net.complete, "{:?}", net.issues);
        assert_eq!(net.network.unwrap().outputs.len(), 4);
    }

    #[test]
    fn oblique_overlap_uses_the_detector_face_gaussian() {
        let mz = mach_zehnder();
        let detector = element(&mz, "D1").unwrap();
        let direction = unit([0.5, 3f64.sqrt() / 2., 0.]).unwrap();
        let w = 0.7;
        let k = 1.;
        let q = Q {
            re: 0.,
            im: w * w / 2.,
        };
        let beam = |point, direction| Detected {
            source: 0,
            detector,
            path: BranchPath::default(),
            field: [C::ZERO; 3],
            opl_mm: 0.,
            delay_fs: 0.,
            point,
            direction,
            gauss: FaceGaussian::new(
                beam_exponent(q, k),
                local(direction, detector.rotation()),
                k,
            ),
        };
        let arrival = |x: &Detected<'_>| Arrival {
            source: 0,
            detector,
            path: BranchPath::default(),
            field: [None, None],
            opl_mm: 0.,
            delay_fs: 0.,
            point: x.point,
            direction: x.direction,
            radius: x.gauss.major_radius(),
            gauss: x.gauss,
            mode: 0,
        };
        // Rotate the incidence plane within the detector to exercise the mixed yz term.
        for angle in [0_f64, 0.73] {
            let (sin, cos) = angle.sin_cos();
            let direction = [direction[0], direction[1] * cos, direction[1] * sin];
            let a = beam([0., 0.], direction);
            for (offset, expected) in [
                ([4. * w * cos, 4. * w * sin], (-4f64).exp()),
                ([-4. * w * sin, 4. * w * cos], (-16f64).exp()),
            ] {
                let b = beam(offset, direction);
                let eta = overlap(&arrival(&a), &arrival(&b));
                assert!((eta - expected).abs() < 1e-12, "{eta} vs {expected}");
                assert!((classical::field_overlap(&a, &b).norm2() - expected).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn elliptical_overlap_uses_both_transverse_axes() {
        let w = 0.5;
        let a = |w: f64| C::new(1. / (w * w), 0.);
        let normal = [1., 0., 0.];
        // Rotating both beams' axes together within the face changes nothing.
        for angle in [0_f64, 0.4] {
            let u = [0., angle.cos(), angle.sin()];
            let first = FaceGaussian::astigmatic([a(w), a(w)], u, normal, 0.);
            let second = FaceGaussian::astigmatic([a(w), a(2. * w)], u, normal, 0.);
            let eta = first.amplitude(second, [0., 0.]).norm2();
            assert!((eta - 0.8).abs() < 1e-12, "{eta}");
            assert!((second.major_radius() - 2. * w).abs() < 1e-12);
        }
        // At 60° incidence in the xy-plane, only v = d × z is stretched, by 1/cos 60°.
        let direction = [0.5, 3f64.sqrt() / 2., 0.];
        let tilted = FaceGaussian::astigmatic([a(w), a(2. * w)], [0., 0., 1.], direction, 0.);
        assert!((tilted.major_radius() - 4. * w).abs() < 1e-12);
        let tilted = FaceGaussian::astigmatic([a(3. * w), a(w)], [0., 0., 1.], direction, 0.);
        assert!((tilted.major_radius() - 3. * w).abs() < 1e-12);
        let tilted = FaceGaussian::astigmatic([a(w), a(w)], [0., 0., 1.], direction, 0.);
        assert!((tilted.major_radius() - 2. * w).abs() < 1e-12);
    }

    #[test]
    fn general_face_gaussian_is_frame_independent() {
        // An astigmatic, curved beam arriving obliquely, written on its own
        // principal axes and on a skewed (even mirrored) transverse frame.
        let direction = unit([0.6, 0.64, 0.48]).unwrap();
        let helper = unit(cross(direction, [0., 0., 1.])).unwrap();
        let along = |angle: f64| {
            let (s, c) = f64::sin_cos(angle);
            let w = cross(direction, helper);
            [0, 1, 2].map(|i| c * helper[i] + s * w[i])
        };
        let (a1, a2) = (C::new(4., 0.7), C::new(0.5, -0.2));
        let (up, vp) = (along(0.3), cross(direction, along(0.3)));
        let principal = FaceGaussian::astigmatic([a1, a2], up, direction, 9.);
        let other = FaceGaussian::astigmatic([C::new(2., 0.1); 2], up, direction, 9.);
        for (angle, mirrored) in [(1.1, false), (-0.7, true)] {
            let u = along(angle);
            let v = cross(direction, u).map(|x| if mirrored { -x } else { x });
            let entry = |x: V3, y: V3| {
                a1.scale(dot(x, up) * dot(y, up)) + a2.scale(dot(x, vp) * dot(y, vp))
            };
            let general = FaceGaussian::general(
                [entry(u, u), entry(u, v), entry(v, v)],
                [u, v],
                direction,
                9.,
            );
            assert!((general.major_radius() - principal.major_radius()).abs() < 1e-12);
            for offset in [[0., 0.], [0.3, -0.2]] {
                let x = general.amplitude(other, offset);
                let y = principal.amplitude(other, offset);
                assert!((x - y).norm2() < 1e-24, "{x:?} vs {y:?}");
            }
            assert!((general.amplitude(general, [0., 0.]).norm2() - 1.).abs() < 1e-12);
        }
    }

    fn axis_overlap(a: C, b: C, d: f64, tilt: f64) -> f64 {
        let first = FaceGaussian::new(a, [1., 0., 0.], 0.);
        let mut second = FaceGaussian::new(b, [1., 0., 0.], 0.);
        second.phase_gradient[0] = tilt;
        first.amplitude(second, [d, 0.]).norm2()
    }

    #[test]
    fn gaussian_overlap_matches_the_closed_form() {
        let w = 0.7;
        let a = C::new(1. / (w * w), 0.3);
        assert!((axis_overlap(a, a, 0., 0.) - 1.).abs() < 1e-12);
        let flat = C::new(1. / (w * w), 0.);
        let d = 0.4;
        assert!((axis_overlap(flat, flat, d, 0.) - (-d * d / (w * w)).exp()).abs() < 1e-12);
        let kappa = 2.;
        let expected = (-kappa * kappa * w * w / 4.).exp();
        assert!((axis_overlap(flat, flat, 0., kappa) - expected).abs() < 1e-12);
        // Curvature, offset and tilt together: a = A − iB for a diverging beam.
        let q = Q { re: 50., im: 2. };
        let a = beam_exponent(q, 1.);
        assert!(a.re > 0. && a.im < 0., "{a:?}");
        let (big_a, big_b) = (4., 400.);
        let curved = C::new(big_a, -big_b);
        let eta = axis_overlap(curved, curved, 0.00025, 0.2);
        assert!((eta - 0.9999997500000313).abs() < 1e-13, "{eta}");
        let wrong = axis_overlap(curved.conj(), curved.conj(), 0.00025, 0.2);
        assert!((wrong - 0.9999997500000313).abs() > 1e-9, "{wrong}");
        assert_eq!(round(0.1 + 0.2, 1e-9), 0.3);
        assert_eq!(round(-1e-12, 1e-9), 0.);
    }
}
