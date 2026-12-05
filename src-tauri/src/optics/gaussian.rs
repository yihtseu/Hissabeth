// SPDX-License-Identifier: GPL-3.0-or-later
// Paraxial Gaussian beam (q parameter) propagation through the system matrix
// and Gaussian overlap fiber coupling. Unclipped, unaberrated, on-axis model.
use super::{ParaxialAxis, System, math::Matrix};
use serde_json::Value;

#[derive(Clone, Copy)]
struct Q {
    re: f64,
    im: f64,
}
impl Q {
    // Reduced-coordinate matrix [a,b;c,d] between media n1 and n2 maps to the
    // geometrical ABCD law q2 = (A q + B)/(C q + D) with A=a, B=b n1, C=c/n2, D=d n1/n2.
    fn transform(self, m: Matrix, n1: f64, n2: f64) -> Self {
        let a = m.a;
        let b = m.b * n1;
        let c = m.c / n2;
        let d = m.d * n1 / n2;
        let num_re = a * self.re + b;
        let num_im = a * self.im;
        let den_re = c * self.re + d;
        let den_im = c * self.im;
        let norm = den_re * den_re + den_im * den_im;
        Self {
            re: (num_re * den_re + num_im * den_im) / norm,
            im: (num_im * den_re - num_re * den_im) / norm,
        }
    }
    fn transfer(self, t: f64) -> Self {
        Self {
            re: self.re + t,
            im: self.im,
        }
    }
    fn radius(self, n: f64, wavelength_mm: f64) -> f64 {
        let squared = self.re * self.re + self.im * self.im;
        (wavelength_mm * squared / (std::f64::consts::PI * n.abs() * self.im)).sqrt()
    }
    fn curvature(self) -> Option<f64> {
        if self.re.abs() < 1e-15 {
            None
        } else {
            Some((self.re * self.re + self.im * self.im) / self.re)
        }
    }
}
struct Beam {
    q: Q,
    index: f64,
    wavelength_mm: f64,
}
fn beam_f_number(divergence: f64) -> Option<f64> {
    if !divergence.is_finite() || divergence <= 1e-12 || divergence >= std::f64::consts::FRAC_PI_2 {
        return None;
    }
    let tan = divergence.tan();
    (tan.is_finite() && tan > 0.).then_some(0.5 / tan)
}

fn acceptance_f_number(na: f64) -> Option<f64> {
    if !na.is_finite() || na <= 0. || na >= 1. {
        return None;
    }
    let tan = na / (1. - na * na).sqrt();
    (tan.is_finite() && tan > 0.).then_some(0.5 / tan)
}

pub(crate) fn cone_comparison(beam_f: Option<f64>, accept_f: Option<f64>) -> Option<&'static str> {
    let (bf, af) = (beam_f?, accept_f?);
    if !bf.is_finite() || !af.is_finite() || bf <= 0. || af <= 0. {
        return None;
    }
    let ratio = af / bf;
    if (ratio - 1.).abs() < 1e-6 {
        Some("matched")
    } else if ratio > 1. {
        Some("overfilled")
    } else {
        Some("underfilled")
    }
}

impl Beam {
    fn radius(&self) -> f64 {
        self.q.radius(self.index, self.wavelength_mm)
    }
    fn radius_at(&self, z_rel: f64) -> f64 {
        self.q
            .transfer(z_rel)
            .radius(self.index, self.wavelength_mm)
    }
    fn image(&self) -> ImageBeam {
        let q = self.q;
        let waist = (self.wavelength_mm * q.im / (std::f64::consts::PI * self.index.abs())).sqrt();
        let divergence = self.wavelength_mm / (std::f64::consts::PI * self.index.abs() * waist);
        ImageBeam {
            radius: self.radius(),
            curvature: q.curvature(),
            waist,
            waist_offset: -q.re,
            rayleigh_range: q.im,
            confocal_length: 2. * q.im,
            divergence,
            beam_f_number: beam_f_number(divergence),
        }
    }
    /// Axial 1/e² beam radius profile near the image plane (`z_rel = 0` at image).
    fn axial_profile(&self) -> Vec<AxialSample> {
        let waist_z = -self.q.re;
        let zr = self.q.im.max(1e-9);
        let span_lo = 0_f64.min(waist_z - zr);
        let span_hi = 0_f64.max(waist_z + zr);
        let pad = (span_hi - span_lo).max(2. * zr) * 0.08;
        let lo = span_lo - pad;
        let hi = span_hi + pad;
        const N: usize = 81;
        let mut zs: Vec<f64> = (0..N)
            .map(|i| lo + (hi - lo) * (i as f64) / ((N - 1) as f64))
            .collect();
        // Guarantee exact samples at the image plane and minimum waist.
        zs.push(0.);
        if waist_z >= lo && waist_z <= hi {
            zs.push(waist_z);
        }
        zs.sort_by(f64::total_cmp);
        zs.dedup_by(|a, b| (*a - *b).abs() <= (hi - lo) * 1e-9);
        zs.into_iter()
            .map(|z_rel| AxialSample {
                z_rel,
                radius: self.radius_at(z_rel),
            })
            .collect()
    }
}
fn propagate_axis(
    s: &System,
    w: f64,
    waist: f64,
    waist_z: f64,
    axis: ParaxialAxis,
) -> Result<(Vec<BeamSurface>, Beam), String> {
    if !waist.is_finite() || waist <= 0. {
        return Err("Input waist must be positive".into());
    }
    if !waist_z.is_finite() {
        return Err("Invalid waist position".into());
    }
    let wavelength_mm = w * 1e-6;
    let n0 = s.object_index(w)?;
    let q0 = Q {
        re: -waist_z,
        im: std::f64::consts::PI * waist * waist * n0 / wavelength_mm,
    };
    let mut table = vec![];
    for i in 0..s.surfaces.len() {
        // matrix_axis(0, i + 1) ends just past refraction at surface i, on its vertex plane.
        let (m, n) = s.matrix_axis(w, 0, i + 1, axis)?;
        let beam = Beam {
            q: q0.transform(m, n0, n),
            index: n,
            wavelength_mm,
        };
        let z: f64 = s.surfaces.iter().take(i).map(|s| s.thickness).sum();
        table.push(BeamSurface {
            surface: i,
            z,
            radius: beam.radius(),
            curvature: beam.q.curvature(),
        });
    }
    let (m, n) = s.matrix_axis(w, 0, s.surfaces.len(), axis)?;
    let last = s.surfaces.last().unwrap();
    let image = Beam {
        q: q0.transform(m, n0, n).transfer(last.thickness),
        index: n,
        wavelength_mm,
    };
    Ok((table, image))
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct InputWaist {
    waist: f64,
    waist_z: f64,
    rayleigh_range: f64,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct BeamSurface {
    surface: usize,
    z: f64,
    radius: f64,
    curvature: Option<f64>,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct AxialSample {
    /// Axial coordinate relative to the image plane (mm); negative is upstream.
    z_rel: f64,
    /// 1/e² beam radius (mm).
    radius: f64,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct ImageBeam {
    radius: f64,
    curvature: Option<f64>,
    waist: f64,
    waist_offset: f64,
    rayleigh_range: f64,
    confocal_length: f64,
    divergence: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    beam_f_number: Option<f64>,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct AxisBeam {
    input: InputWaist,
    surfaces: Vec<BeamSurface>,
    image: ImageBeam,
    image_profile: Vec<AxialSample>,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
struct GaussianAxes {
    x: AxisBeam,
    y: AxisBeam,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct GaussianBeam {
    wavelength: f64,
    input: InputWaist,
    surfaces: Vec<BeamSurface>,
    image: ImageBeam,
    image_profile: Vec<AxialSample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    axes: Option<GaussianAxes>,
    units: &'static str,
    model: &'static str,
}

pub fn gaussian_beam(s: &System, w: f64, waist: f64, waist_z: f64) -> Result<Value, String> {
    serde_json::to_value(gaussian_beam_report(s, w, waist, waist_z)?).map_err(|e| e.to_string())
}
pub(crate) fn gaussian_beam_report(
    s: &System,
    w: f64,
    waist: f64,
    waist_z: f64,
) -> Result<GaussianBeam, String> {
    gaussian_beam_report_elliptical(s, w, waist, waist_z, None, None)
}
pub(crate) fn gaussian_beam_report_elliptical(
    s: &System,
    w: f64,
    waist: f64,
    waist_z: f64,
    waist_x: Option<f64>,
    waist_z_x: Option<f64>,
) -> Result<GaussianBeam, String> {
    let wx = waist_x.unwrap_or(waist);
    let wzx = waist_z_x.unwrap_or(waist_z);
    let has_toroid = s.surfaces.iter().any(|surf| surf.toroid.is_some());
    let elliptical = waist_x.is_some() || waist_z_x.is_some() || has_toroid;
    let (table_y, image_y) = propagate_axis(s, w, waist, waist_z, ParaxialAxis::Y)?;
    let n0 = s.object_index(w)?;
    let input_y = InputWaist {
        waist,
        waist_z,
        rayleigh_range: std::f64::consts::PI * waist * waist * n0 / (w * 1e-6),
    };
    let axes = if elliptical {
        let (table_x, image_x) = propagate_axis(s, w, wx, wzx, ParaxialAxis::X)?;
        // Share one axial span across X and Y so plots align on identical z_rel bounds.
        let zr_max = image_x.q.im.max(image_y.q.im).max(1e-9);
        let lo = 0_f64
            .min(-image_x.q.re - image_x.q.im)
            .min(-image_y.q.re - image_y.q.im);
        let hi = 0_f64
            .max(-image_x.q.re + image_x.q.im)
            .max(-image_y.q.re + image_y.q.im);
        let pad = (hi - lo).max(2. * zr_max) * 0.08;
        let sample_axis = |beam: &Beam| {
            let (z_lo, z_hi) = (lo - pad, hi + pad);
            let mut zs: Vec<f64> = (0..81)
                .map(|i| z_lo + (z_hi - z_lo) * (i as f64) / 80.)
                .collect();
            zs.push(0.);
            let wz = -beam.q.re;
            if wz >= z_lo && wz <= z_hi {
                zs.push(wz);
            }
            zs.sort_by(f64::total_cmp);
            zs.dedup_by(|a, b| (*a - *b).abs() <= (z_hi - z_lo) * 1e-9);
            zs.into_iter()
                .map(|z_rel| AxialSample {
                    z_rel,
                    radius: beam.radius_at(z_rel),
                })
                .collect()
        };
        let input_x = InputWaist {
            waist: wx,
            waist_z: wzx,
            rayleigh_range: std::f64::consts::PI * wx * wx * n0 / (w * 1e-6),
        };
        Some(GaussianAxes {
            x: AxisBeam {
                input: input_x,
                surfaces: table_x,
                image: image_x.image(),
                image_profile: sample_axis(&image_x),
            },
            y: AxisBeam {
                input: InputWaist {
                    waist: input_y.waist,
                    waist_z: input_y.waist_z,
                    rayleigh_range: input_y.rayleigh_range,
                },
                surfaces: table_y
                    .iter()
                    .map(|r| BeamSurface {
                        surface: r.surface,
                        z: r.z,
                        radius: r.radius,
                        curvature: r.curvature,
                    })
                    .collect(),
                image: image_y.image(),
                image_profile: sample_axis(&image_y),
            },
        })
    } else {
        None
    };
    Ok(GaussianBeam {
        wavelength: w,
        input: input_y,
        surfaces: table_y,
        image: image_y.image(),
        image_profile: image_y.axial_profile(),
        axes,
        units: "mm",
        model: if elliptical {
            "unclipped paraxial separable X/Y q-parameter propagation through centered system matrices; no aberration or aperture truncation"
        } else {
            "unclipped paraxial q-parameter propagation through the reduced system matrix; no aberration or aperture truncation"
        },
    })
}

#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct FiberCoupling {
    wavelength: f64,
    mode_field_diameter: f64,
    beam_radius: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    beam_radii_xy: Option<[f64; 2]>,
    wavefront_curvature: Option<f64>,
    offset_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset_xy_mm: Option<[f64; 2]>,
    efficiency: f64,
    optimal_mode_field_diameter: f64,
    optimal_efficiency: f64,
    beam_divergence: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    beam_f_number: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beam_f_numbers_xy: Option<[Option<f64>; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    acceptance_na: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    acceptance_f_number: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cone_status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cone_status_xy: Option<[Option<&'static str>; 2]>,
    units: &'static str,
    model: &'static str,
}

fn overlap_1d(
    beam: f64,
    fiber: f64,
    wavelength_mm: f64,
    curvature: Option<f64>,
    offset: f64,
) -> f64 {
    let phase_term = match curvature {
        Some(r) => (std::f64::consts::PI * beam * fiber / (wavelength_mm * r)).powi(2),
        None => 0.,
    };
    let on_axis = 2. / ((beam / fiber + fiber / beam).powi(2) + phase_term).sqrt();
    if offset == 0. {
        return on_axis;
    }
    let inv_wb2 = 1. / (beam * beam);
    let inv_wf2 = 1. / (fiber * fiber);
    let im_b = match curvature {
        Some(r) => std::f64::consts::PI / (wavelength_mm * r),
        None => 0.,
    };
    let sum_re = inv_wb2 + inv_wf2;
    let sum_norm2 = sum_re * sum_re + im_b * im_b;
    let exp_coeff = 2. * inv_wf2 * (inv_wb2 * sum_re + im_b * im_b) / sum_norm2;
    on_axis * (-exp_coeff * offset * offset).exp()
}

#[derive(Clone, Copy, Default)]
pub(crate) struct FiberCouplingOptions {
    pub waist_x: Option<f64>,
    pub waist_z_x: Option<f64>,
    pub offset_mm: f64,
    pub offset_x_mm: Option<f64>,
    pub offset_y_mm: Option<f64>,
    pub acceptance_na: Option<f64>,
}

pub fn fiber_coupling(
    s: &System,
    w: f64,
    waist: f64,
    waist_z: f64,
    mode_field_diameter: f64,
) -> Result<Value, String> {
    serde_json::to_value(fiber_coupling_report(
        s,
        w,
        waist,
        waist_z,
        mode_field_diameter,
    )?)
    .map_err(|e| e.to_string())
}
pub(crate) fn fiber_coupling_report(
    s: &System,
    w: f64,
    waist: f64,
    waist_z: f64,
    mode_field_diameter: f64,
) -> Result<FiberCoupling, String> {
    fiber_coupling_report_with_options(
        s,
        w,
        waist,
        waist_z,
        mode_field_diameter,
        FiberCouplingOptions::default(),
    )
}
pub(crate) fn fiber_coupling_report_with_options(
    s: &System,
    w: f64,
    waist: f64,
    waist_z: f64,
    mode_field_diameter: f64,
    opts: FiberCouplingOptions,
) -> Result<FiberCoupling, String> {
    if !mode_field_diameter.is_finite() || mode_field_diameter <= 0. {
        return Err("Mode field diameter must be positive".into());
    }
    if !opts.offset_mm.is_finite() || opts.offset_mm < 0. {
        return Err("Lateral offset must be finite and non-negative".into());
    }
    if opts.offset_x_mm.is_some_and(|v| !v.is_finite())
        || opts.offset_y_mm.is_some_and(|v| !v.is_finite())
    {
        return Err("Lateral X/Y offset must be finite".into());
    }
    if let Some(na) = opts.acceptance_na
        && (!na.is_finite() || na <= 0. || na >= 1.)
    {
        return Err("Fiber acceptance NA must be between 0 and 1".into());
    }
    let wx = opts.waist_x.unwrap_or(waist);
    let wzx = opts.waist_z_x.unwrap_or(waist_z);
    let has_toroid = s.surfaces.iter().any(|surf| surf.toroid.is_some());
    let elliptical = opts.waist_x.is_some()
        || opts.waist_z_x.is_some()
        || opts.offset_x_mm.is_some()
        || opts.offset_y_mm.is_some()
        || has_toroid;

    let (_, image_y) = propagate_axis(s, w, waist, waist_z, ParaxialAxis::Y)?;
    let (_, image_x) = propagate_axis(s, w, wx, wzx, ParaxialAxis::X)?;
    let img_y = image_y.image();
    let img_x = image_x.image();
    let wavelength_mm = w * 1e-6 / image_y.index.abs();
    let beam_x = image_x.radius();
    let beam_y = image_y.radius();
    let fiber = mode_field_diameter / 2.;
    let (dx, dy) = if opts.offset_x_mm.is_some() || opts.offset_y_mm.is_some() {
        (
            opts.offset_x_mm.unwrap_or(0.),
            opts.offset_y_mm.unwrap_or(0.),
        )
    } else {
        (opts.offset_mm, 0.)
    };
    let offset_mag = dx.hypot(dy);
    let eff_x = overlap_1d(beam_x, fiber, wavelength_mm, image_x.q.curvature(), dx);
    let eff_y = overlap_1d(beam_y, fiber, wavelength_mm, image_y.q.curvature(), dy);
    let efficiency = eff_x * eff_y;

    let optimal_fiber = if !elliptical || (beam_x - beam_y).abs() < 1e-12 * beam_y.max(1.) {
        beam_y
            / (1.
                + (std::f64::consts::PI * beam_y * beam_y
                    / (wavelength_mm * image_y.q.curvature().unwrap_or(f64::INFINITY)))
                .powi(2))
            .sqrt()
            .sqrt()
    } else {
        // Golden-section search over log(w_f) around the geometric mean of beam_x and beam_y.
        let center = (beam_x * beam_y).sqrt();
        let (mut lo, mut hi) = ((center * 0.1).ln(), (center * 10.).ln());
        let phi = 0.5 * (5_f64.sqrt() - 1.);
        let eval = |log_wf: f64| {
            let wf = log_wf.exp();
            overlap_1d(beam_x, wf, wavelength_mm, image_x.q.curvature(), 0.)
                * overlap_1d(beam_y, wf, wavelength_mm, image_y.q.curvature(), 0.)
        };
        for _ in 0..48 {
            let m1 = hi - phi * (hi - lo);
            let m2 = lo + phi * (hi - lo);
            if eval(m1) < eval(m2) {
                lo = m1;
            } else {
                hi = m2;
            }
        }
        (0.5 * (lo + hi)).exp()
    };
    let optimal_efficiency = overlap_1d(
        beam_x,
        optimal_fiber,
        wavelength_mm,
        image_x.q.curvature(),
        0.,
    ) * overlap_1d(
        beam_y,
        optimal_fiber,
        wavelength_mm,
        image_y.q.curvature(),
        0.,
    );

    let accept_f = opts.acceptance_na.and_then(acceptance_f_number);
    let min_beam_f = match (img_x.beam_f_number, img_y.beam_f_number) {
        (Some(fx), Some(fy)) => Some(fx.min(fy)),
        (a, b) => a.or(b),
    };
    let cone_status = cone_comparison(min_beam_f, accept_f);
    let cone_status_xy = elliptical.then(|| {
        [
            cone_comparison(img_x.beam_f_number, accept_f),
            cone_comparison(img_y.beam_f_number, accept_f),
        ]
    });
    Ok(FiberCoupling {
        wavelength: w,
        mode_field_diameter,
        beam_radius: beam_y,
        beam_radii_xy: elliptical.then_some([beam_x, beam_y]),
        wavefront_curvature: image_y.q.curvature(),
        offset_mm: offset_mag,
        offset_xy_mm: elliptical.then_some([dx, dy]),
        efficiency,
        optimal_mode_field_diameter: 2. * optimal_fiber,
        optimal_efficiency,
        beam_divergence: img_y.divergence.max(img_x.divergence),
        beam_f_number: min_beam_f,
        beam_f_numbers_xy: elliptical.then_some([img_x.beam_f_number, img_y.beam_f_number]),
        acceptance_na: opts.acceptance_na,
        acceptance_f_number: accept_f,
        cone_status,
        cone_status_xy,
        units: "mm",
        model: "Gaussian overlap at the stored image plane; fiber mode is a flat-phase Gaussian; supports elliptical X/Y beams and transverse offset; no tilt or aberration",
    })
}

#[derive(Clone, Copy)]
pub(crate) struct GaussianSweepRequest {
    pub wavelength_min_nm: f64,
    pub wavelength_max_nm: f64,
    pub samples: usize,
    pub waist: f64,
    pub waist_z: f64,
    pub waist_x: Option<f64>,
    pub waist_z_x: Option<f64>,
    pub mode_field_diameter: Option<f64>,
    pub slit_width_mm: Option<f64>,
    pub offset_mm: f64,
    pub acceptance_na: Option<f64>,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct GaussianSweepPoint {
    pub wavelength_nm: f64,
    pub image_radius_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_radii_xy_mm: Option<[f64; 2]>,
    pub waist_mm: f64,
    pub waist_offset_mm: f64,
    pub rayleigh_range_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beam_f_number: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coupling_efficiency: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slit_throughput: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cone_status: Option<&'static str>,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct RangeBounds {
    pub min: f64,
    pub max: f64,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct GaussianSweepSummary {
    pub image_diameter_mm: RangeBounds,
    pub waist_offset_mm: RangeBounds,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beam_f_number: Option<RangeBounds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coupling_efficiency: Option<RangeBounds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slit_throughput: Option<RangeBounds>,
    pub overfilled_any: bool,
}

#[derive(serde::Serialize, schemars::JsonSchema)]
pub(crate) struct GaussianSweep {
    pub wavelength_min_nm: f64,
    pub wavelength_max_nm: f64,
    pub reference_index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode_field_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slit_width_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acceptance_na: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acceptance_f_number: Option<f64>,
    pub offset_mm: f64,
    pub points: Vec<GaussianSweepPoint>,
    pub summary: GaussianSweepSummary,
    pub units: &'static str,
    pub model: &'static str,
}

fn bounds_of(values: impl Iterator<Item = f64>) -> Option<RangeBounds> {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut any = false;
    for v in values {
        if v.is_finite() {
            min = min.min(v);
            max = max.max(v);
            any = true;
        }
    }
    any.then_some(RangeBounds { min, max })
}

pub(crate) fn gaussian_sweep_report(
    s: &System,
    req: GaussianSweepRequest,
) -> Result<GaussianSweep, String> {
    if !req.wavelength_min_nm.is_finite()
        || !req.wavelength_max_nm.is_finite()
        || req.wavelength_min_nm < 100.
        || req.wavelength_max_nm > 20000.
        || req.wavelength_min_nm >= req.wavelength_max_nm
    {
        return Err("Sweep wavelengths must satisfy 100 <= min < max <= 20000 nm".into());
    }
    if !(2..=241).contains(&req.samples) {
        return Err("Sweep samples must be between 2 and 241".into());
    }
    if let Some(w) = req.slit_width_mm
        && (!w.is_finite() || w <= 0.)
    {
        return Err("Slit width must be positive".into());
    }
    let accept_f = match req.acceptance_na {
        Some(na) => Some(
            acceptance_f_number(na)
                .ok_or_else(|| "Fiber acceptance NA must be between 0 and 1".to_string())?,
        ),
        None => None,
    };
    let n = req.samples;
    let results: Vec<Result<GaussianSweepPoint, String>> =
        super::parallel::par_map_index(n, 8, |i| {
            let w = req.wavelength_min_nm
                + (req.wavelength_max_nm - req.wavelength_min_nm) * (i as f64) / ((n - 1) as f64);
            let beam = gaussian_beam_report_elliptical(
                s,
                w,
                req.waist,
                req.waist_z,
                req.waist_x,
                req.waist_z_x,
            )?;
            let radii_xy = beam
                .axes
                .as_ref()
                .map(|a| [a.x.image.radius, a.y.image.radius]);
            let coupling_efficiency = match req.mode_field_diameter {
                Some(mfd) => Some(
                    fiber_coupling_report_with_options(
                        s,
                        w,
                        req.waist,
                        req.waist_z,
                        mfd,
                        FiberCouplingOptions {
                            waist_x: req.waist_x,
                            waist_z_x: req.waist_z_x,
                            offset_mm: req.offset_mm,
                            acceptance_na: req.acceptance_na,
                            ..Default::default()
                        },
                    )?
                    .efficiency,
                ),
                None => None,
            };
            let slit_throughput = req.slit_width_mm.map(|sw| {
                super::bench_lab::gaussian_slit_transmission(beam.image.radius, req.offset_mm, sw)
            });
            let cone_status = cone_comparison(beam.image.beam_f_number, accept_f);
            Ok(GaussianSweepPoint {
                wavelength_nm: w,
                image_radius_mm: beam.image.radius,
                image_radii_xy_mm: radii_xy,
                waist_mm: beam.image.waist,
                waist_offset_mm: beam.image.waist_offset,
                rayleigh_range_mm: beam.image.rayleigh_range,
                beam_f_number: beam.image.beam_f_number,
                coupling_efficiency,
                slit_throughput,
                cone_status,
            })
        });
    let mut points = Vec::with_capacity(n);
    for item in results {
        points.push(item?);
    }
    let summary = GaussianSweepSummary {
        image_diameter_mm: bounds_of(points.iter().map(|p| 2. * p.image_radius_mm))
            .ok_or("Empty sweep")?,
        waist_offset_mm: bounds_of(points.iter().map(|p| p.waist_offset_mm))
            .ok_or("Empty sweep")?,
        beam_f_number: bounds_of(points.iter().filter_map(|p| p.beam_f_number)),
        coupling_efficiency: bounds_of(points.iter().filter_map(|p| p.coupling_efficiency)),
        slit_throughput: bounds_of(points.iter().filter_map(|p| p.slit_throughput)),
        overfilled_any: points.iter().any(|p| p.cone_status == Some("overfilled")),
    };
    Ok(GaussianSweep {
        wavelength_min_nm: req.wavelength_min_nm,
        wavelength_max_nm: req.wavelength_max_nm,
        reference_index: n / 2,
        mode_field_diameter: req.mode_field_diameter,
        slit_width_mm: req.slit_width_mm,
        acceptance_na: req.acceptance_na,
        acceptance_f_number: accept_f,
        offset_mm: req.offset_mm,
        points,
        summary,
        units: "mm",
        model: "paraxial Gaussian q-parameter sweep across wavelength band; optional fiber overlap and ideal slit integral",
    })
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    #[test]
    fn free_space_matches_analytic_waist_growth() {
        let mut s = System::default();
        for surface in &mut s.surfaces {
            surface.radius = 0.;
            surface.material = "AIR".into();
        }
        s.surfaces[0].thickness = 10.;
        s.surfaces[1].thickness = 40.;
        s.update().unwrap();
        let w = s.reference();
        let waist = 0.2;
        let r = gaussian_beam(&s, w, waist, -15.).unwrap();
        let lambda = w * 1e-6;
        let n0 = s.object_index(w).unwrap();
        let z_r = std::f64::consts::PI * waist * waist * n0 / lambda;
        let analytic = |z: f64| waist * (1. + (z / z_r).powi(2)).sqrt();
        for row in r["surfaces"].as_array().unwrap() {
            let z = row["z"].as_f64().unwrap();
            let expected = analytic(z + 15.);
            let got = row["radius"].as_f64().unwrap();
            assert!(
                (got - expected).abs() / expected < 1e-9,
                "z={z}: {got} vs {expected}"
            );
        }
        assert!((r["image"]["radius"].as_f64().unwrap() - analytic(65.)).abs() < 1e-9);
        assert!((r["image"]["waist"].as_f64().unwrap() - waist).abs() < 1e-12);
        assert!((r["image"]["waist_offset"].as_f64().unwrap() + 65.).abs() < 1e-9);
    }
    #[test]
    fn single_surface_matches_analytic_q_law() {
        let mut s = System::default();
        s.surfaces.truncate(1);
        s.surfaces[0].radius = 50.;
        s.surfaces[0].material = "N-BK7_SCHOTT".into();
        s.surfaces[0].thickness = 30.;
        s.update().unwrap();
        let w = 587.5618;
        let n1 = s.object_index(w).unwrap();
        let n2 = s.material_index("N-BK7_SCHOTT", w).unwrap();
        let lambda = w * 1e-6;
        let waist = 0.5;
        let waist_z = -100.;
        let z_r = std::f64::consts::PI * waist * waist * n1 / lambda;
        let power = (n2 - n1) / 50.;
        // q2 = n2 q1/(1 - Phi q1) at the vertex, then free propagation in glass.
        let (a, b) = (-waist_z, z_r);
        let den_re = 1. - power * a;
        let den_im = -power * b;
        let norm = den_re * den_re + den_im * den_im;
        let q2_re = n2 * (a * den_re + b * den_im) / norm;
        let q2_im = n2 * (b * den_re - a * den_im) / norm;
        let q_img_re = q2_re + 30.;
        let squared = q_img_re * q_img_re + q2_im * q2_im;
        let expected_radius = (lambda * squared / (std::f64::consts::PI * n2 * q2_im)).sqrt();
        let r = gaussian_beam(&s, w, waist, waist_z).unwrap();
        let got = r["image"]["radius"].as_f64().unwrap();
        assert!((got - expected_radius).abs() / expected_radius < 1e-9);
        let waist_expected = (lambda * q2_im / (std::f64::consts::PI * n2)).sqrt();
        assert!((r["image"]["waist"].as_f64().unwrap() - waist_expected).abs() < 1e-12);
        assert!((r["image"]["waist_offset"].as_f64().unwrap() + q_img_re).abs() < 1e-9);
    }
    #[test]
    fn coupling_limits() {
        let mut s = System::default();
        let w = s.reference();
        // Move the stored image plane onto the Gaussian focus so the phase is flat.
        let focus = gaussian_beam(&s, w, 1., 0.).unwrap()["image"]["waist_offset"]
            .as_f64()
            .unwrap();
        s.surfaces.last_mut().unwrap().thickness += focus;
        s.update().unwrap();
        let beam = gaussian_beam(&s, w, 1., 0.).unwrap()["image"]["radius"]
            .as_f64()
            .unwrap();
        let matched = fiber_coupling(&s, w, 1., 0., 2. * beam).unwrap();
        assert!((matched["efficiency"].as_f64().unwrap() - 1.).abs() < 1e-9);
        let wide = fiber_coupling(&s, w, 1., 0., 8. * beam).unwrap();
        let expected = 4. / (0.25 + 4_f64).powi(2);
        assert!((wide["efficiency"].as_f64().unwrap() - expected).abs() < 1e-9);
        assert!(
            wide["efficiency"].as_f64().unwrap() < wide["optimal_efficiency"].as_f64().unwrap()
        );
        // Flat wavefront shifted by w drops efficiency by exp(-1).
        let shifted = fiber_coupling_report_with_options(
            &s,
            w,
            1.,
            0.,
            2. * beam,
            FiberCouplingOptions {
                offset_mm: beam,
                acceptance_na: Some(0.14),
                ..Default::default()
            },
        )
        .unwrap();
        assert!((shifted.efficiency - (-1_f64).exp()).abs() < 1e-9);
        assert!(shifted.acceptance_f_number.is_some());
        assert!(shifted.cone_status.is_some());
    }
    #[test]
    fn cylindrical_toroid_propagates_distinct_x_and_y_waists() {
        let mut s = System::default();
        s.surfaces.truncate(1);
        s.surfaces[0].radius = 50.;
        s.surfaces[0].toroid = Some(Toroid {
            revolution: 0.,
            even_y: vec![],
        });
        s.surfaces[0].material = "N-BK7_SCHOTT".into();
        s.surfaces[0].thickness = 30.;
        s.update().unwrap();
        let report = gaussian_beam_report(&s, 587.5618, 0.5, 0.).unwrap();
        let axes = report.axes.expect("toroid should populate dual X/Y axes");
        // X is flat (no focusing power), Y focuses at radius 50 mm.
        assert!((axes.x.image.waist - 0.5).abs() < 1e-12);
        assert!(axes.y.image.waist < 0.05);
        assert!((axes.y.image.radius - report.image.radius).abs() < 1e-12);
    }
    #[test]
    fn axial_profile_includes_image_and_waist_and_confocal_length() {
        let mut s = System::default();
        s.update().unwrap();
        let report = gaussian_beam_report(&s, s.reference(), 1., 0.).unwrap();
        assert!((report.image.confocal_length - 2. * report.image.rayleigh_range).abs() < 1e-12);
        assert!(report.image.beam_f_number.is_some());
        assert!(report.image_profile.len() >= 81);
        assert!(report.image_profile.iter().any(|p| p.z_rel.abs() < 1e-12));
        let min_r = report
            .image_profile
            .iter()
            .map(|p| p.radius)
            .fold(f64::INFINITY, f64::min);
        assert!((min_r - report.image.waist).abs() / report.image.waist < 1e-6);
    }
    #[test]
    fn gaussian_sweep_matches_single_wavelength_endpoints() {
        let mut s = System::default();
        s.update().unwrap();
        let sweep = gaussian_sweep_report(
            &s,
            GaussianSweepRequest {
                wavelength_min_nm: 486.1327,
                wavelength_max_nm: 656.2725,
                samples: 11,
                waist: 1.0,
                waist_z: 0.0,
                waist_x: None,
                waist_z_x: None,
                mode_field_diameter: Some(0.05),
                slit_width_mm: Some(0.1),
                offset_mm: 0.0,
                acceptance_na: Some(0.14),
            },
        )
        .unwrap();
        assert_eq!(sweep.points.len(), 11);
        let first = gaussian_beam_report(&s, 486.1327, 1.0, 0.0).unwrap();
        assert!((sweep.points[0].image_radius_mm - first.image.radius).abs() < 1e-12);
        let last_fc = fiber_coupling_report(&s, 656.2725, 1.0, 0.0, 0.05).unwrap();
        assert!((sweep.points[10].coupling_efficiency.unwrap() - last_fc.efficiency).abs() < 1e-12);
        assert!(sweep.summary.slit_throughput.is_some());
    }
}
