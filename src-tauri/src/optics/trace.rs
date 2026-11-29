// SPDX-License-Identifier: GPL-3.0-or-later
// Sequential intersections, refraction, and stop aiming share one tracing path.
use super::*;
use crate::optics::epsilon::TOLERANCES;
use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

#[derive(schemars::JsonSchema, Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FailureKind {
    Invalid,
    Intersection,
    Blocked,
    TotalInternalReflection,
    Aiming,
    Image,
}
impl FailureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::Intersection => "intersection",
            Self::Blocked => "blocked",
            Self::TotalInternalReflection => "total_internal_reflection",
            Self::Aiming => "aiming",
            Self::Image => "image",
        }
    }
}
#[derive(Debug)]
pub(super) struct TraceFailure {
    pub kind: FailureKind,
    pub surface: Option<usize>,
    pub point: Option<V3>,
    pub ray: Option<Box<Ray>>,
    pub message: String,
    pub endpoint: Option<&'static str>,
}
impl TraceFailure {
    fn launch(message: String) -> Self {
        Self {
            kind: FailureKind::Aiming,
            surface: None,
            point: None,
            ray: None,
            message,
            endpoint: None,
        }
    }
    fn path(
        kind: FailureKind,
        surface: Option<usize>,
        point: Option<V3>,
        ray: Ray,
        message: String,
    ) -> Self {
        Self {
            kind,
            surface,
            point,
            ray: Some(Box::new(ray)),
            message,
            endpoint: None,
        }
    }
    fn at(mut self, endpoint: &'static str) -> Self {
        self.endpoint = Some(endpoint);
        self
    }
}
impl fmt::Display for TraceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
#[derive(Clone, Copy)]
pub(super) struct TraceOptions {
    pub last: usize,
    pub image: bool,
    pub apertures: bool,
    pub vignetting: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Launch {
    pub point: V3,
    pub direction: V3,
    pub entrance_opl: f64,
    pub object_point: Option<V3>,
}

/// Per-wavelength quantities shared by every ray a [`Tracer`] traces at that wavelength.
struct Spectral {
    object_index: Result<f64, String>,
    /// Indices after refracting surfaces; `None` where the surface does not refract.
    surfaces: Vec<Option<Result<f64, String>>>,
    pupil: OnceLock<PupilData>,
}
/// Paraxial pupil quantities at one wavelength, computed on first use.
#[derive(Clone)]
struct PupilData {
    matrix: Result<Matrix, String>,
    radius: Result<f64, String>,
    shift: Result<f64, String>,
}

/// Traces many rays through one fixed [`System`], computing each wavelength's
/// material indices and pupil, the stop frame, object points and reference
/// chief rays once instead of per ray. Every cached value is the same pure
/// function of the system the per-ray path evaluated, so results are
/// bit-identical. It is `Sync`: parallel workers share one tracer.
pub(super) struct Tracer<'a> {
    system: &'a System,
    stop_frame: OnceLock<coord::Frame>,
    spectra: RwLock<HashMap<u64, Arc<Spectral>>>,
    objects: RwLock<HashMap<[u64; 2], Result<V3, String>>>,
    chiefs: RwLock<HashMap<[u64; 2], Result<Launch, String>>>,
}
impl std::ops::Deref for Tracer<'_> {
    type Target = System;
    fn deref(&self) -> &System {
        self.system
    }
}
/// Returns the cached value for `key`, computing it without holding a lock.
fn memo<K: Eq + Hash + Copy, V: Clone>(
    map: &RwLock<HashMap<K, V>>,
    key: K,
    make: impl FnOnce() -> V,
) -> V {
    if let Some(value) = map.read().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return value.clone();
    }
    let value = make();
    map.write()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(key)
        .or_insert(value)
        .clone()
}
fn field_key(field: &Field) -> [u64; 2] {
    [field.x.to_bits(), field.y.to_bits()]
}
impl<'a> Tracer<'a> {
    pub(super) fn new(system: &'a System) -> Self {
        Self {
            system,
            stop_frame: OnceLock::new(),
            spectra: RwLock::default(),
            objects: RwLock::default(),
            chiefs: RwLock::default(),
        }
    }
    fn spectral(&self, w: f64) -> Arc<Spectral> {
        memo(&self.spectra, w.to_bits(), || {
            Arc::new(Spectral {
                object_index: self.system.object_index(w),
                surfaces: self
                    .system
                    .surfaces
                    .iter()
                    .map(|s| {
                        (s.interaction == Interaction::Refract)
                            .then(|| self.system.material_index(&s.material, w))
                    })
                    .collect(),
                pupil: OnceLock::new(),
            })
        })
    }
    fn pupil(&self, w: f64) -> PupilData {
        let spectral = self.spectral(w);
        spectral
            .pupil
            .get_or_init(|| PupilData {
                matrix: self.system.pupil_matrix(w),
                radius: self.system.pupil_radius(w),
                shift: self.system.entrance_pupil_distance(w),
            })
            .clone()
    }
    fn stop_frame(&self) -> coord::Frame {
        *self
            .stop_frame
            .get_or_init(|| self.system.surface_frames().0[self.system.stop_index])
    }
    /// The object point ignores wavelength, so one entry serves every wavelength.
    fn object_point(&self, field: &Field) -> Result<V3, String> {
        memo(&self.objects, field_key(field), || {
            self.system.object_point(field, self.system.reference())
        })
    }
    /// The reference-wavelength chief ray that centers the reference entrance pupil.
    fn chief(&self, field: &Field) -> Result<Launch, String> {
        memo(&self.chiefs, field_key(field), || {
            self.stop_launch(0., 0., field, self.system.reference(), false)
        })
    }
}
impl System {
    /// A tracer for many rays through this system; see [`Tracer`].
    pub(super) fn tracer(&self) -> Tracer<'_> {
        Tracer::new(self)
    }
    pub(super) fn trace_path(
        &self,
        launch: Launch,
        w: f64,
        field: &Field,
        last: usize,
        check_apertures: bool,
        image: bool,
    ) -> Result<Ray, TraceFailure> {
        self.tracer()
            .trace_path(launch, w, field, last, check_apertures, image)
    }
    pub(super) fn trace_options(
        &self,
        x: f64,
        y: f64,
        field: &Field,
        w: f64,
        options: TraceOptions,
    ) -> Result<Ray, TraceFailure> {
        self.tracer().trace_options(x, y, field, w, options)
    }
    pub fn trace_field(&self, x: f64, y: f64, field: &Field, w: f64) -> Result<Ray, String> {
        self.tracer().trace_field(x, y, field, w)
    }
    pub(super) fn trace_field_to(
        &self,
        x: f64,
        y: f64,
        field: &Field,
        w: f64,
        last: usize,
        image: bool,
    ) -> Result<Ray, String> {
        self.tracer().trace_field_to(x, y, field, w, last, image)
    }
}

impl Tracer<'_> {
    pub(super) fn trace_path(
        &self,
        launch: Launch,
        w: f64,
        field: &Field,
        last: usize,
        check_apertures: bool,
        image: bool,
    ) -> Result<Ray, TraceFailure> {
        let Launch {
            point: p,
            direction: v,
            entrance_opl,
            object_point,
        } = launch;
        let mut ray = Ray {
            object_point,
            image_hit: None,
            points: vec![p],
            segments: vec![],
            opl: 0.,
            wavelength: w,
            field: field.y,
            field_x: field.x,
            direction: v,
            entrance_opl,
            launch_direction: v,
        };
        if check_apertures
            && self.object_surface.clear_aperture
            && let Some(point) = object_point
            && point[0].hypot(point[1])
                > self.object_surface.aperture + TOLERANCES.geometry.aperture_mm
        {
            return Err(TraceFailure::path(
                FailureKind::Blocked,
                None,
                Some(point),
                ray,
                "Ray blocked at object aperture".into(),
            )
            .at("object"));
        }
        let spectral = self.spectral(w);
        let n0 = spectral
            .object_index
            .clone()
            .map_err(TraceFailure::launch)?;
        let (mut p, mut v, mut n) = (p, v, n0);
        let mut frame = coord::Frame::identity();
        for (i, s) in self.surfaces.iter().enumerate().take(last + 1) {
            let saved_frame = frame;
            if let Some(t) = &s.transform {
                frame = frame.apply(t);
            }
            let (hit, normal, distance) = if frame.is_centered() {
                if v[2].abs() < TOLERANCES.sequential.axial_zero {
                    return Err(TraceFailure::path(
                        FailureKind::Intersection,
                        Some(i),
                        None,
                        ray,
                        format!("Ray parallel to surface {i}"),
                    ));
                }
                let intersection = match s.profile().intersect(p, v, frame.origin[2]) {
                    Ok(hit) => hit,
                    Err(e) => {
                        return Err(TraceFailure::path(
                            FailureKind::Intersection,
                            Some(i),
                            None,
                            ray,
                            format!("Surface {i}: {e}"),
                        ));
                    }
                };
                if check_apertures
                    && s.clear_aperture
                    && intersection.point[0].hypot(intersection.point[1])
                        > s.aperture + TOLERANCES.geometry.aperture_mm
                {
                    return Err(TraceFailure::path(
                        FailureKind::Blocked,
                        Some(i),
                        Some(intersection.point),
                        ray,
                        format!("Ray blocked at surface {i}"),
                    ));
                }
                (
                    intersection.point,
                    intersection.normal,
                    intersection.distance,
                )
            } else {
                let pl = frame.to_local_point(p);
                let vl = frame.to_local_vec(v);
                if vl[2].abs() < TOLERANCES.sequential.axial_zero {
                    return Err(TraceFailure::path(
                        FailureKind::Intersection,
                        Some(i),
                        None,
                        ray,
                        format!("Ray parallel to surface {i}"),
                    ));
                }
                let intersection = match s.profile().intersect(pl, vl, 0.) {
                    Ok(hit) => hit,
                    Err(e) => {
                        return Err(TraceFailure::path(
                            FailureKind::Intersection,
                            Some(i),
                            None,
                            ray,
                            format!("Surface {i}: {e}"),
                        ));
                    }
                };
                let global_hit = frame.to_global_point(intersection.point);
                if check_apertures
                    && s.clear_aperture
                    && intersection.point[0].hypot(intersection.point[1])
                        > s.aperture + TOLERANCES.geometry.aperture_mm
                {
                    return Err(TraceFailure::path(
                        FailureKind::Blocked,
                        Some(i),
                        Some(global_hit),
                        ray,
                        format!("Ray blocked at surface {i}"),
                    ));
                }
                let global_normal = frame.to_global_vec(intersection.normal);
                (global_hit, global_normal, intersection.distance)
            };
            ray.opl += distance * n;
            ray.points.push(hit);
            let incoming = v;
            let before = n;
            match s.interaction {
                Interaction::Refract => {
                    let next = match spectral.surfaces[i]
                        .clone()
                        .unwrap_or_else(|| self.material_index(&s.material, w))
                    {
                        Ok(n) => n,
                        Err(e) => {
                            return Err(TraceFailure::path(
                                FailureKind::Invalid,
                                Some(i),
                                Some(hit),
                                ray,
                                e,
                            ));
                        }
                    };
                    let ci = dot(v, normal).clamp(-1., 1.);
                    let disc = next * next - n * n * (1. - ci * ci);
                    if disc < 0. {
                        return Err(TraceFailure::path(
                            FailureKind::TotalInternalReflection,
                            Some(i),
                            Some(hit),
                            ray,
                            format!("Total internal reflection at surface {i}"),
                        ));
                    }
                    let alpha = disc.sqrt() * if ci >= 0. { 1. } else { -1. } - n * ci;
                    v = match unit(scale(add(scale(v, n), scale(normal, alpha)), 1. / next)) {
                        Ok(v) => v,
                        Err(e) => {
                            return Err(TraceFailure::path(
                                FailureKind::Intersection,
                                Some(i),
                                Some(hit),
                                ray,
                                e,
                            ));
                        }
                    };
                    n = next;
                }
                Interaction::Reflect => {
                    v = unit(sub(v, scale(normal, 2. * dot(v, normal))))
                        .map_err(TraceFailure::launch)?
                }
                Interaction::Dummy => {}
            }
            ray.segments.push(Segment {
                point: hit,
                incoming,
                direction: v,
                normal,
                n_before: before,
                n_after: n,
                opl: ray.opl,
            });
            ray.direction = v;
            p = hit;
            if s.transform.as_ref().is_some_and(|t| t.return_after) {
                frame = saved_frame;
            }
            frame.translate_z(s.thickness);
        }
        if image {
            let (hit_point, hit_normal, hit_distance) = if frame.is_centered() {
                let hit = match self
                    .image_surface
                    .profile()
                    .intersect(p, v, frame.origin[2])
                {
                    Ok(hit) => hit,
                    Err(e) => {
                        return Err(TraceFailure::path(
                            FailureKind::Image,
                            None,
                            None,
                            ray,
                            format!("Image surface: {e}"),
                        )
                        .at("image"));
                    }
                };
                if check_apertures
                    && self.image_surface.clear_aperture
                    && hit.point[0].hypot(hit.point[1])
                        > self.image_surface.aperture + TOLERANCES.geometry.aperture_mm
                {
                    return Err(TraceFailure::path(
                        FailureKind::Blocked,
                        None,
                        Some(hit.point),
                        ray,
                        "Ray blocked at image aperture".into(),
                    )
                    .at("image"));
                }
                (hit.point, hit.normal, hit.distance)
            } else {
                let pl = frame.to_local_point(p);
                let vl = frame.to_local_vec(v);
                let hit = match self.image_surface.profile().intersect(pl, vl, 0.) {
                    Ok(hit) => hit,
                    Err(e) => {
                        return Err(TraceFailure::path(
                            FailureKind::Image,
                            None,
                            None,
                            ray,
                            format!("Image surface: {e}"),
                        )
                        .at("image"));
                    }
                };
                let global_hit = frame.to_global_point(hit.point);
                if check_apertures
                    && self.image_surface.clear_aperture
                    && hit.point[0].hypot(hit.point[1])
                        > self.image_surface.aperture + TOLERANCES.geometry.aperture_mm
                {
                    return Err(TraceFailure::path(
                        FailureKind::Blocked,
                        None,
                        Some(global_hit),
                        ray,
                        "Ray blocked at image aperture".into(),
                    )
                    .at("image"));
                }
                (global_hit, frame.to_global_vec(hit.normal), hit.distance)
            };
            ray.opl += hit_distance * n;
            ray.points.push(hit_point);
            ray.image_hit = Some(Segment {
                point: hit_point,
                incoming: v,
                direction: v,
                normal: hit_normal,
                n_before: n,
                n_after: n,
                opl: ray.opl,
            });
        }
        Ok(ray)
    }
    fn stop_launch(
        &self,
        x: f64,
        y: f64,
        field: &Field,
        w: f64,
        apply_vignetting: bool,
    ) -> Result<Launch, String> {
        if ![x, y, field.x, field.y, w].iter().all(|v| v.is_finite()) {
            return Err("Nonfinite ray input".into());
        }
        if self.field_type == FieldType::Angle && (field.x.abs() >= 80. || field.y.abs() >= 80.) {
            return Err("Field angle outside ±80 degrees".into());
        }
        let spectral_pupil = self.pupil(w);
        let ep = spectral_pupil.matrix?;
        if ep.a.abs() < TOLERANCES.sequential.axial_zero {
            return Err("Entrance pupil lies at infinity".into());
        }
        let radius = spectral_pupil.radius?;
        let mut pupil = [x / radius, y / radius];
        if apply_vignetting {
            pupil[0] *= 1.
                - if pupil[0] >= 0. {
                    field.vignetting[2]
                } else {
                    field.vignetting[3]
                };
            pupil[1] *= 1.
                - if pupil[1] >= 0. {
                    field.vignetting[0]
                } else {
                    field.vignetting[1]
                };
        }
        let effective = [pupil[0] * radius, pupil[1] * radius];
        // Signed stop magnification preserves an inverted pupil orientation.
        let target = [effective[0] * ep.a, effective[1] * ep.a];
        let shift = spectral_pupil.shift?;
        let mut first = if self.object_distance.is_some() {
            let obj = self.object_point(field)?;
            let d = -obj[2];
            let den = d + shift;
            if den.abs() < TOLERANCES.geometry.zero {
                return Err("Object lies at entrance pupil".into());
            }
            [
                obj[0] + d * (effective[0] - obj[0]) / den,
                obj[1] + d * (effective[1] - obj[1]) / den,
            ]
        } else {
            [
                effective[0] - shift * field.x.to_radians().tan(),
                effective[1] - shift * field.y.to_radians().tan(),
            ]
        };
        let stop_frame = self.stop_frame();
        let hit_at_stop = |first: [f64; 2]| -> Result<[f64; 2], String> {
            let launch = self.launch(first, field, w)?;
            let r = self
                .trace_path(launch, w, field, self.stop_index, false, false)
                .map_err(|e| e.to_string())?;
            let p = stop_frame.to_local_point(r.last().point);
            Ok([p[0], p[1]])
        };
        for _ in 0..20 {
            let h = hit_at_stop(first)?;
            let error = [h[0] - target[0], h[1] - target[1]];
            if error[0].hypot(error[1]) < TOLERANCES.sequential.aim_mm {
                return self.launch(first, field, w);
            }
            let delta = TOLERANCES
                .sequential
                .aim_step_mm
                .max(radius * TOLERANCES.sequential.aim_step_relative);
            let hx = hit_at_stop([first[0] + delta, first[1]])?;
            let hy = hit_at_stop([first[0], first[1] + delta])?;
            let (a, b, c, d) = (
                (hx[0] - h[0]) / delta,
                (hy[0] - h[0]) / delta,
                (hx[1] - h[1]) / delta,
                (hy[1] - h[1]) / delta,
            );
            let det = a * d - b * c;
            if det.abs() < TOLERANCES.sequential.aim_singular {
                break;
            }
            first[0] -= (d * error[0] - b * error[1]) / det;
            first[1] -= (-c * error[0] + a * error[1]) / det;
        }
        Err("Pupil ray aiming did not converge".into())
    }
    fn aimed_launch(
        &self,
        x: f64,
        y: f64,
        field: &Field,
        w: f64,
        apply_vignetting: bool,
    ) -> Result<Launch, String> {
        if self.pupil_mapping == PupilMapping::RealStop {
            return self.stop_launch(x, y, field, w, apply_vignetting);
        }
        if ![x, y, w, field.x, field.y].iter().all(|v| v.is_finite()) {
            return Err("Nonfinite ray input".into());
        }
        // A reference chief ray defines the center of the reference entrance
        // pupil. Its offset and plane are held fixed across the spectrum.
        let reference = self.reference();
        let chief = self.chief(field)?;
        let direction = chief.direction;
        let radius = self.pupil(w).radius?;
        let mut pupil = [x / radius, y / radius];
        if apply_vignetting {
            pupil[0] *= 1.
                - if pupil[0] >= 0. {
                    field.vignetting[2]
                } else {
                    field.vignetting[3]
                };
            pupil[1] *= 1.
                - if pupil[1] >= 0. {
                    field.vignetting[0]
                } else {
                    field.vignetting[1]
                };
        }
        let reference_pupil = self.pupil(reference);
        let reference_radius = reference_pupil.radius?;
        let scale = if self.object_distance.is_some() {
            let distance = -self.object_point(field)?[2];
            let ep = reference_pupil.matrix?;
            if ep.a.abs() < TOLERANCES.sequential.axial_zero {
                return Err("Entrance pupil lies at infinity".into());
            }
            let den = distance + reference_pupil.shift?;
            if den.abs() < TOLERANCES.geometry.zero {
                return Err("Object lies at entrance pupil".into());
            }
            distance / den
        } else {
            1.
        };
        let first = [0, 1].map(|axis| {
            chief.point[axis] - chief.point[2] * direction[axis] / direction[2]
                + reference_radius * scale * pupil[axis]
        });
        self.launch(first, field, w)
    }
    fn launch(&self, first: [f64; 2], field: &Field, w: f64) -> Result<Launch, String> {
        let radial = first[0].hypot(first[1]);
        let first_profile = self.surfaces[0].profile();
        let sag_at_vertex = if first_profile.is_radial() {
            sag(&self.surfaces[0], radial)?.0
        } else {
            first_profile.sag2(first[0], first[1])?.0
        };
        let plane = sag_at_vertex.min(0.) - radial.clamp(1., 100.) * 2.;
        if self.object_distance.is_some() {
            let obj = self.object_point(field)?;
            let object_distance = -obj[2];
            if object_distance.abs() < 1e-12 {
                return Err("Object point lies in the first vertex plane".into());
            }
            let direction = unit([
                (first[0] - obj[0]) / object_distance,
                (first[1] - obj[1]) / object_distance,
                1.,
            ])?;
            let z = plane.max(obj[2]);
            let distance = (z - obj[2]) / direction[2];
            let p = [
                first[0] + z * direction[0] / direction[2],
                first[1] + z * direction[1] / direction[2],
                z,
            ];
            Ok(Launch {
                point: p,
                direction,
                entrance_opl: distance * self.spectral(w).object_index.clone()?,
                object_point: Some(obj),
            })
        } else {
            let v = unit([field.x.to_radians().tan(), field.y.to_radians().tan(), 1.])?;
            let p = [
                first[0] + plane * v[0] / v[2],
                first[1] + plane * v[1] / v[2],
                plane,
            ];
            Ok(Launch {
                point: p,
                direction: v,
                entrance_opl: dot(p, v) * self.spectral(w).object_index.clone()?,
                object_point: None,
            })
        }
    }
    pub(super) fn trace_options(
        &self,
        x: f64,
        y: f64,
        field: &Field,
        w: f64,
        options: TraceOptions,
    ) -> Result<Ray, TraceFailure> {
        if options.last >= self.surfaces.len() {
            return Err(TraceFailure::launch(
                "Surface index outside prescription".into(),
            ));
        }
        if self.object_distance.is_some() {
            self.object_point(field)
                .map_err(|e| TraceFailure::launch(e).at("object"))?;
        }
        let launch = self
            .aimed_launch(x, y, field, w, options.vignetting)
            .map_err(TraceFailure::launch)?;
        self.trace_path(
            launch,
            w,
            field,
            options.last,
            options.apertures,
            options.image,
        )
    }
    pub(super) fn trace_field(&self, x: f64, y: f64, field: &Field, w: f64) -> Result<Ray, String> {
        let last = self
            .surfaces
            .len()
            .checked_sub(1)
            .ok_or("Empty prescription")?;
        self.trace_field_to(x, y, field, w, last, true)
    }
    pub(super) fn trace_field_to(
        &self,
        x: f64,
        y: f64,
        field: &Field,
        w: f64,
        last: usize,
        image: bool,
    ) -> Result<Ray, String> {
        self.trace_options(
            x,
            y,
            field,
            w,
            TraceOptions {
                last,
                image,
                apertures: true,
                vignetting: true,
            },
        )
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inverted_entrance_pupil_keeps_signed_stop_orientation() {
        let mut s = System {
            surfaces: vec![
                Surface::sphere(1., 5., "N-BK7_SCHOTT", 0.5),
                Surface::sphere(-10., 10., "AIR", 2.),
            ],
            stop_index: 1,
            ..Default::default()
        };
        s.pupil.value = 0.2;
        s.fields = vec![Field::meridional(0.)];
        s.update().unwrap();
        let ep = s.pupil_matrix(s.reference()).unwrap();
        assert!(ep.a < 0.);
        let ray = s
            .trace_field(0., 0.05, &s.fields[0], s.reference())
            .unwrap();
        assert!(ray.segments[0].point[1] > 0.);
        assert!((ray.segments[1].point[1] - 0.05 * ep.a).abs() < 1e-9);
    }
    #[test]
    fn negative_gaps_and_virtual_image_keep_signed_optical_path() {
        let mut s = System {
            surfaces: vec![
                Surface::sphere(0., 5., "AIR", 2.),
                Surface::sphere(0., -3., "AIR", 2.),
                Surface::sphere(0., -1., "AIR", 2.),
            ],
            fields: vec![Field::meridional(0.)],
            ..Default::default()
        };
        s.pupil.value = 1.;
        s.update().unwrap();
        let ray = s.trace_field(0., 0., &s.fields[0], s.reference()).unwrap();
        assert_eq!(
            ray.segments.iter().map(|p| p.point[2]).collect::<Vec<_>>(),
            vec![0., 5., 2.]
        );
        assert_eq!(ray.image()[2], 1.);
        assert!((ray.opl - 3.).abs() < 1e-12);
        assert!((ray.segments[2].opl - 4.).abs() < 1e-12);
    }
    #[test]
    fn negative_glass_gap_uses_prescribed_medium_and_signed_path() {
        let mut s = System {
            surfaces: vec![
                Surface::sphere(0., -3., "N-BK7_SCHOTT", 2.),
                Surface::sphere(0., 1., "AIR", 2.),
            ],
            fields: vec![Field::meridional(0.)],
            ..Default::default()
        };
        s.pupil.value = 1.;
        s.update().unwrap();
        let n = s.material_index("N-BK7_SCHOTT", s.reference()).unwrap();
        let ray = s.trace_field(0., 0., &s.fields[0], s.reference()).unwrap();
        assert_eq!(ray.segments[1].point[2], -3.);
        assert!((ray.segments[1].n_before - n).abs() < 1e-12);
        assert!((ray.segments[1].opl - (2. - 3. * n)).abs() < 1e-12);
        assert!((ray.opl - (3. - 3. * n)).abs() < 1e-12);
    }
    #[test]
    fn reference_entrance_mapping_keeps_incident_geometry_across_wavelengths() {
        let mut s = System {
            stop_index: 1,
            pupil_mapping: PupilMapping::ReferenceEntrancePupil,
            fields: vec![Field::meridional(3.)],
            ..Default::default()
        };
        s.update().unwrap();
        let f = &s.fields[0];
        let w = s.reference();
        let ray = s
            .trace_field(0., 0.8 * s.pupil_radius(w).unwrap(), f, w)
            .unwrap();
        let other = s
            .trace_field(0., 0.8 * s.pupil_radius(486.1327).unwrap(), f, 486.1327)
            .unwrap();
        for axis in 0..3 {
            assert!((ray.points[0][axis] - other.points[0][axis]).abs() < 1e-12);
            assert!((ray.launch_direction[axis] - other.launch_direction[axis]).abs() < 1e-12);
        }
        let mut aimed = s.clone();
        aimed.pupil_mapping = PupilMapping::RealStop;
        aimed.update().unwrap();
        let real = aimed
            .trace_field(0., 0.8 * aimed.pupil_radius(w).unwrap(), f, w)
            .unwrap();
        let target = s.pupil_matrix(w).unwrap().a * s.pupil_radius(w).unwrap() * 0.8;
        assert!((real.segments[1].point[1] - target).abs() < 1e-9);
        assert!((ray.segments[1].point[1] - target).abs() > 1e-5);
        let a = s.trace_field(0., 0., f, w).unwrap();
        let b = aimed.trace_field(0., 0., f, w).unwrap();
        for axis in 0..2 {
            assert!((a.image()[axis] - b.image()[axis]).abs() < 1e-9);
        }
    }
    #[test]
    fn finite_reference_entrance_mapping_matches_plane_projection() {
        let mut s = System {
            object_distance: Some(200.),
            stop_index: 1,
            field_type: FieldType::ObjectHeight,
            fields: vec![Field::meridional(0.4)],
            pupil_mapping: PupilMapping::ReferenceEntrancePupil,
            ..Default::default()
        };
        s.update().unwrap();
        let f = &s.fields[0];
        let w = s.reference();
        let ep = s.pupil_matrix(w).unwrap();
        let chief = s.trace_field(0., 0., f, w).unwrap();
        let first = |ray: &Ray, axis: usize| {
            ray.points[0][axis]
                - ray.points[0][2] * ray.launch_direction[axis] / ray.launch_direction[2]
        };
        let scale = s.pupil_radius(w).unwrap() * 200. / (200. + ep.b / ep.a);
        for wavelength in [w, 656.2725] {
            let radius = s.pupil_radius(wavelength).unwrap();
            let ray = s
                .trace_field(0.5 * radius, -0.25 * radius, f, wavelength)
                .unwrap();
            assert!((first(&ray, 0) - first(&chief, 0) - 0.5 * scale).abs() < 1e-11);
            assert!((first(&ray, 1) - first(&chief, 1) + 0.25 * scale).abs() < 1e-11);
        }
    }
    #[test]
    fn tilted_fold_mirror_redirects_beam_90_degrees_into_folded_frame() {
        let mut s = System::default();
        let mut fold = Surface::sphere(0., -20., "AIR", 20.);
        fold.interaction = Interaction::Reflect;
        // Tilt mirror 45 deg about X so local Z points along (0, -sin45, cos45), reflecting +Z -> +Y.
        // Then a coordinate break tilts another 45 deg (total 90 deg) so -Z in folded frame points along +Y.
        fold.transform = Some(CoordinateTransform {
            decenter: [0., 0.],
            tilt: [45., 0., 0.],
            tilt_first: false,
            return_after: false,
        });
        let mut post_cb = Surface::sphere(0., -30., "AIR", 20.);
        post_cb.interaction = Interaction::Dummy;
        post_cb.transform = Some(CoordinateTransform {
            decenter: [0., 0.],
            tilt: [45., 0., 0.],
            tilt_first: false,
            return_after: false,
        });
        fold.thickness = 0.;
        s.surfaces = vec![fold, post_cb];
        s.stop_index = 0;
        s.fields = vec![Field::meridional(0.)];
        s.pupil.value = 4.;
        s.update().unwrap();
        let ray = s.trace_field(0., 0., &s.fields[0], s.reference()).unwrap();
        // After 45 deg reflection, outgoing direction is (0, +1, 0) and image sits at (0, +30, 0).
        assert!(ray.segments[0].direction[0].abs() < 1e-12);
        assert!((ray.segments[0].direction[1] - 1.).abs() < 1e-12);
        assert!(ray.segments[0].direction[2].abs() < 1e-12);
        let img = ray.image();
        assert!(img[0].abs() < 1e-12);
        assert!((img[1] - 30.).abs() < 1e-12);
        assert!(img[2].abs() < 1e-12);
    }
    #[test]
    fn return_after_decenter_shifts_only_perturbed_surface() {
        let mut s = System {
            fields: vec![Field::meridional(0.)],
            ..Default::default()
        };
        s.surfaces[0].transform = Some(CoordinateTransform {
            decenter: [0., 0.5],
            tilt: [0., 0., 0.],
            tilt_first: false,
            return_after: true,
        });
        s.update().unwrap();
        let (frames, img_frame) = s.surface_frames();
        assert!((frames[0].origin[1] - 0.5).abs() < 1e-12);
        assert!(frames[1].origin[1].abs() < 1e-12);
        assert!(img_frame.origin[1].abs() < 1e-12);
        let ray = s.trace_field(0., 0., &s.fields[0], s.reference()).unwrap();
        assert!(ray.image()[1].abs() > 1e-3);
    }
}
