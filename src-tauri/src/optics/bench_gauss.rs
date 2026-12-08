//! General astigmatic Gaussian beams for the bench envelope.
//!
//! A beam is a complex symmetric q-matrix Q (mm) in an orthonormal transverse
//! frame (u, v) that is carried along the ray. Its inverse P = Q⁻¹ holds the
//! wavefront curvature in Re P and the width in Im P, so free flight adds
//! distance to Q and a thin element subtracts its power matrix from P. A
//! simple-astigmatic beam is diagonal in its principal axes; an anisotropic
//! element whose axes differ from them couples the two and leaves the beam
//! generally astigmatic, which these matrices carry exactly.
//!
//! Each source principal axis carries its own M²-scaled wavelength (the
//! embedded Gaussian of that axis). The wavelengths form the symmetric matrix
//! L in the same frame and enter only when the beam is read as an intensity,
//! a field or a divergence; a stigmatic M² makes L a multiple of the identity
//! and every reading exact.

use super::super::math::{Matrix, V3, dot};
use std::f64::consts::PI;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cx {
    pub re: f64,
    pub im: f64,
}

impl Cx {
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    const fn real(re: f64) -> Self {
        Self { re, im: 0. }
    }
    fn scale(self, s: f64) -> Self {
        Self::new(self.re * s, self.im * s)
    }
    fn div(self, b: Self) -> Self {
        // Smith's algorithm keeps the quotient in range for large or small b.
        if b.re.abs() >= b.im.abs() {
            let r = b.im / b.re;
            let d = b.re + b.im * r;
            Self::new((self.re + self.im * r) / d, (self.im - self.re * r) / d)
        } else {
            let r = b.re / b.im;
            let d = b.re * r + b.im;
            Self::new((self.re * r + self.im) / d, (self.im * r - self.re) / d)
        }
    }
    fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
}

impl Add for Cx {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Cx {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Cx {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

/// Symmetric 2×2 matrix [xx, xy, yy].
pub(crate) type Sym = [f64; 3];
/// Complex symmetric 2×2 matrix [xx, xy, yy].
type CSym = [Cx; 3];
/// Real 2×2 matrix, rows first.
pub(crate) type Mat2 = [[f64; 2]; 2];

const RANGE: &str = "Gaussian beam outside the numeric range; check waist, M² and focal length";

fn inverse(m: CSym) -> Result<CSym, String> {
    let out = if m[1] == Cx::real(0.) {
        // Keep a simple-astigmatic beam on its axes without a determinant.
        [Cx::real(1.).div(m[0]), Cx::real(0.), Cx::real(1.).div(m[2])]
    } else {
        let det = m[0] * m[2] - m[1] * m[1];
        [m[2].div(det), Cx::real(0.) - m[1].div(det), m[0].div(det)]
    };
    if out.iter().all(|x| x.is_finite()) {
        Ok(out)
    } else {
        Err(RANGE.into())
    }
}

fn real_inverse(m: Sym) -> Result<Sym, String> {
    let det = m[0] * m[2] - m[1] * m[1];
    let out = [m[2] / det, -m[1] / det, m[0] / det];
    if det.is_finite() && det != 0. && out.iter().all(|x| x.is_finite()) {
        Ok(out)
    } else {
        Err(RANGE.into())
    }
}

/// S M S for symmetric S and M.
fn sandwich(s: Sym, m: Sym) -> Sym {
    let r = [[s[0], s[1]], [s[1], s[2]]];
    congruence(r, m)
}

/// R M Rᵀ.
fn congruence(r: Mat2, m: Sym) -> Sym {
    let mm = [[m[0], m[1]], [m[1], m[2]]];
    let at = |i: usize, j: usize| {
        (0..2)
            .map(|k| (0..2).map(|l| r[i][k] * mm[k][l] * r[j][l]).sum::<f64>())
            .sum::<f64>()
    };
    [at(0, 0), at(0, 1), at(1, 1)]
}

fn complex_congruence(r: Mat2, m: CSym) -> CSym {
    let re = congruence(r, m.map(|x| x.re));
    let im = congruence(r, m.map(|x| x.im));
    std::array::from_fn(|i| Cx::new(re[i], im[i]))
}

/// Square root of a symmetric positive definite matrix.
fn sqrt_spd(m: Sym) -> Result<Sym, String> {
    if m[1] == 0. {
        return Ok([m[0].sqrt(), 0., m[2].sqrt()]);
    }
    let det = (m[0] * m[2] - m[1] * m[1]).sqrt();
    let t = (m[0] + m[2] + 2. * det).sqrt();
    let out = [(m[0] + det) / t, m[1] / t, (m[2] + det) / t];
    if det.is_finite() && t > 0. && out.iter().all(|x| x.is_finite()) {
        Ok(out)
    } else {
        Err(RANGE.into())
    }
}

fn quadratic(m: Sym, e: [f64; 2]) -> f64 {
    m[0] * e[0] * e[0] + 2. * m[1] * e[0] * e[1] + m[2] * e[1] * e[1]
}

/// Rows of the change of basis from frame `from` to frame `to`: coordinates
/// in `from` times this give coordinates in `to`.
pub(crate) fn basis_change(to: [V3; 2], from: [V3; 2]) -> Mat2 {
    [
        [dot(to[0], from[0]), dot(to[0], from[1])],
        [dot(to[1], from[0]), dot(to[1], from[1])],
    ]
}

fn transpose(r: Mat2) -> Mat2 {
    [[r[0][0], r[1][0]], [r[0][1], r[1][1]]]
}

/// e eᵀ scaled, for frame coordinates e.
pub(crate) fn outer(e: [f64; 2], s: f64) -> Sym {
    [s * e[0] * e[0], s * e[0] * e[1], s * e[1] * e[1]]
}

fn sum(a: Sym, b: Sym) -> Sym {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Smallest increase of an intensity matrix (1/w² along its diagonal) that
/// brings both marginal 1/e² radii within `a`, the beam's curvature untouched.
/// A beam on the aperture axes is clamped axis by axis.
fn clamp_marginals(m: Sym, a: [f64; 2]) -> Result<Sym, String> {
    let [a1, a2] = a.map(|x| x * x);
    let fits = |m: Sym| -> Result<bool, String> {
        let inv = real_inverse(m)?;
        Ok(inv[0] <= a1 * (1. + 1e-12) && inv[2] <= a2 * (1. + 1e-12))
    };
    if fits(m)? {
        return Ok(m);
    }
    // One active axis: raise its diagonal until its marginal equals a.
    let first = [1. / a1 + m[1] * m[1] / m[2], m[1], m[2]];
    if first[0] >= m[0] && fits(first)? {
        return Ok(first);
    }
    let second = [m[0], m[1], 1. / a2 + m[1] * m[1] / m[0]];
    if second[2] >= m[2] && fits(second)? {
        return Ok(second);
    }
    // Both active: (M⁻¹)₁₁ = a1 and (M⁻¹)₂₂ = a2 fix det D from
    // a1·a2·D² − D − m₁₂² = 0.
    let d = (1. + (1. + 4. * a1 * a2 * m[1] * m[1]).sqrt()) / (2. * a1 * a2);
    Ok([a2 * d, m[1], a1 * d])
}

/// A Gaussian beam in a transverse frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gauss {
    /// q-matrix (mm).
    q: CSym,
    /// M²-scaled wavelengths (mm).
    lam: Sym,
}

impl Gauss {
    /// Principal q parameters q = z + i·z_R and wavelengths along the frame axes.
    pub fn simple(q: [Cx; 2], lam: [f64; 2]) -> Self {
        Self {
            q: [q[0], Cx::real(0.), q[1]],
            lam: [lam[0], 0., lam[1]],
        }
    }

    /// Flight through a symmetric reduced distance (mm); `d·I` for free space.
    pub fn propagate(self, b: Sym) -> Self {
        Self {
            q: [
                self.q[0] + Cx::real(b[0]),
                self.q[1] + Cx::real(b[1]),
                self.q[2] + Cx::real(b[2]),
            ],
            ..self
        }
    }

    pub fn drift(self, distance: f64) -> Self {
        self.propagate([distance, 0., distance])
    }

    /// Thin element of power matrix Φ (1/mm) in the frame.
    pub fn lens(self, power: Sym) -> Result<Self, String> {
        let p = inverse(self.q)?;
        let q = inverse([
            p[0] - Cx::real(power[0]),
            p[1] - Cx::real(power[1]),
            p[2] - Cx::real(power[2]),
        ])?;
        Ok(Self { q, ..self })
    }

    /// Reduced-coordinate ABCD matrices along each frame axis, from index
    /// `n_in` to `n_out` along that axis.
    pub fn abcd(self, m: [Matrix; 2], n_in: f64, n_out: [f64; 2]) -> Result<Self, String> {
        // Geometric slopes, as `Q::transform` uses.
        let g: [[f64; 4]; 2] = std::array::from_fn(|i| {
            let m = m[i];
            [m.a, m.b * n_in, m.c / n_out[i], m.d * n_in / n_out[i]]
        });
        let q = [[self.q[0], self.q[1]], [self.q[1], self.q[2]]];
        // N = A Q + B, D = C Q + D, row i scaled by axis i.
        let num: [[Cx; 2]; 2] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                q[i][j].scale(g[i][0]) + Cx::real(if i == j { g[i][1] } else { 0. })
            })
        });
        let den: [[Cx; 2]; 2] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                q[i][j].scale(g[i][2]) + Cx::real(if i == j { g[i][3] } else { 0. })
            })
        });
        let det = den[0][0] * den[1][1] - den[0][1] * den[1][0];
        let inv = [
            [den[1][1].div(det), Cx::real(0.) - den[0][1].div(det)],
            [Cx::real(0.) - den[1][0].div(det), den[0][0].div(det)],
        ];
        let at = |i: usize, j: usize| num[i][0] * inv[0][j] + num[i][1] * inv[1][j];
        let off = (at(0, 1) + at(1, 0)).scale(0.5);
        let out = [at(0, 0), off, at(1, 1)];
        if out.iter().all(|x| x.is_finite()) {
            Ok(Self { q: out, ..self })
        } else {
            Err(RANGE.into())
        }
    }

    /// The same beam in another frame: `r` from `basis_change(to, from)`.
    pub fn rotated(self, r: Mat2) -> Self {
        Self {
            q: complex_congruence(r, self.q),
            lam: congruence(r, self.lam),
        }
    }

    /// L^{±1/2}.
    fn lam_root(self, inverse: bool) -> Result<Sym, String> {
        let s = sqrt_spd(self.lam)?;
        if inverse { real_inverse(s) } else { Ok(s) }
    }

    /// Intensity matrix M, |E|² ∝ exp(−2 xᵀ M x): πn·L^{-½}(−Im P)L^{-½}.
    fn intensity(self, index: f64) -> Result<Sym, String> {
        let p = inverse(self.q)?;
        let s = self.lam_root(true)?;
        let m = sandwich(s, p.map(|x| -x.im * PI * index));
        if m[0] > 0. && m[2] > 0. && m[0] * m[2] > m[1] * m[1] && m.iter().all(|x| x.is_finite()) {
            Ok(m)
        } else {
            Err(RANGE.into())
        }
    }

    /// 1/e² intensity radius of the marginal along unit frame direction `e`.
    pub fn radius_along(self, e: [f64; 2], index: f64) -> Result<f64, String> {
        let w = quadratic(real_inverse(self.intensity(index)?)?, e).sqrt();
        if w.is_finite() && w > 0. {
            Ok(w)
        } else {
            Err(RANGE.into())
        }
    }

    /// Principal 1/e² radii [major, minor] of the intensity ellipse.
    pub fn radii(self, index: f64) -> Result<[f64; 2], String> {
        let c = real_inverse(self.intensity(index)?)?;
        let mean = 0.5 * (c[0] + c[2]);
        let half = (0.5 * (c[0] - c[2])).hypot(c[1]);
        let out = [(mean + half).sqrt(), (mean - half).max(0.).sqrt()];
        if out.iter().all(|w| w.is_finite() && *w > 0.) {
            Ok(out)
        } else {
            Err(RANGE.into())
        }
    }

    /// Field exponent matrix A, E ∝ exp(−xᵀ A x) under exp(−iωt):
    /// conj(iπn·L^{-½} P L^{-½}), so Re A is the intensity matrix and a
    /// diverging beam's phase grows outward.
    pub fn exponent(self, index: f64) -> Result<[Cx; 3], String> {
        let p = inverse(self.q)?;
        let s = self.lam_root(true)?;
        let re = sandwich(s, p.map(|x| x.re));
        let im = sandwich(s, p.map(|x| x.im));
        Ok(std::array::from_fn(|i| {
            Cx::new(-im[i] * PI * index, -re[i] * PI * index)
        }))
    }

    /// Far-field 1/e² half-angle divergence (rad) along unit frame direction `e`:
    /// θ² = eᵀ L^{½}(Im Q)⁻¹L^{½} e / (πn).
    pub fn divergence_along(self, e: [f64; 2], index: f64) -> Option<f64> {
        let s = self.lam_root(false).ok()?;
        let spread = sandwich(s, real_inverse(self.q.map(|x| x.im)).ok()?);
        let theta = (quadratic(spread, e) / (PI * index.abs())).sqrt();
        theta.is_finite().then_some(theta)
    }

    /// Footprint 1/e² radii along the two unit surface directions `g`, for a
    /// beam travelling in frame `frame` and met by the surface they span.
    pub fn footprint(self, frame: [V3; 2], g: [V3; 2], index: f64) -> Result<[f64; 2], String> {
        // Surface coordinates map to frame coordinates by J = basis_change(frame, g):
        // the on-surface intensity matrix is Jᵀ M J.
        let j = basis_change(frame, g);
        let on_surface = congruence(transpose(j), self.intensity(index)?);
        let c = real_inverse(on_surface)?;
        let out = [c[0].sqrt(), c[2].sqrt()];
        if out.iter().all(|w| w.is_finite() && *w > 0.) {
            Ok(out)
        } else {
            Err(RANGE.into())
        }
    }

    /// Truncate by an aperture of half-widths `a` along the unit surface
    /// directions `g`: the footprint marginals are clamped to `a` and the
    /// wavefront kept.
    pub fn clamp(
        self,
        frame: [V3; 2],
        g: [V3; 2],
        a: [f64; 2],
        index: f64,
    ) -> Result<Self, String> {
        let j = basis_change(frame, g);
        let m = self.intensity(index)?;
        let on_surface = congruence(transpose(j), m);
        let clamped = clamp_marginals(on_surface, a)?;
        if clamped == on_surface {
            return Ok(self);
        }
        // Back to the frame: M = J⁻ᵀ M_s J⁻¹.
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        if !det.is_finite() || det.abs() < 1e-12 {
            return Err("Aperture seen edge-on by the Gaussian beam".into());
        }
        let j_inv = [
            [j[1][1] / det, -j[0][1] / det],
            [-j[1][0] / det, j[0][0] / det],
        ];
        let m = congruence(transpose(j_inv), clamped);
        let root = self.lam_root(false)?;
        let width = sandwich(root, m).map(|x| -x / (PI * index));
        let p = inverse(self.q)?;
        let q = inverse(std::array::from_fn(|i| Cx::new(p[i].re, width[i])))?;
        Ok(Self { q, ..self })
    }

    /// Principal q parameters and wavelengths along the axes of frame change
    /// `r`, when the beam is simple astigmatic on them.
    pub fn on_axes(self, r: Mat2) -> Option<([Cx; 2], [f64; 2])> {
        let b = self.rotated(r);
        let small = |off: f64, a: f64, c: f64| off.abs() <= 1e-9 * (a.abs() + c.abs());
        (small(
            b.q[1].re,
            b.q[0].re.hypot(b.q[0].im),
            b.q[2].re.hypot(b.q[2].im),
        ) && small(b.q[1].im, b.q[0].im, b.q[2].im)
            && small(b.lam[1], b.lam[0], b.lam[2]))
        .then_some(([b.q[0], b.q[2]], [b.lam[0], b.lam[2]]))
    }

    /// Frame change onto the beam's principal axes (rows), the first nearer
    /// the frame's first axis: the eigenvectors of Im Q.
    pub fn principal(self) -> Mat2 {
        let m = self.q.map(|x| x.im);
        let angle = 0.5 * (2. * m[1]).atan2(m[0] - m[2]);
        let (s, c) = angle.sin_cos();
        let (s, c) = if c.abs() >= s.abs() { (s, c) } else { (c, -s) };
        [[c, s], [-s, c]]
    }

    /// Power matrix along frame axes `e` scaled by powers `p`, for an element
    /// whose principal directions are given in frame coordinates.
    pub fn power(axes: [[f64; 2]; 2], p: [f64; 2]) -> Sym {
        sum(outer(axes[0], p[0]), outer(axes[1], p[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(w: f64, z: f64, lam: f64) -> Cx {
        Cx::new(z, PI * w * w / lam)
    }

    #[test]
    fn simple_beam_matches_scalar_q() {
        let lam = 1e-3;
        let g = Gauss::simple([q(0.5, -20., lam), q(1., 10., lam)], [lam, lam]);
        let moved = g.drift(30.).lens([1. / 50., 0., 1. / 50.]).unwrap();
        let scalar = |w: f64, z: f64| {
            let q = Cx::new(z + 30., PI * w * w / lam);
            let p = Cx::real(1.).div(q) - Cx::real(1. / 50.);
            let q = Cx::real(1.).div(p);
            q.re.hypot(q.im) * (lam / PI / q.im).sqrt()
        };
        let r = |e| moved.radius_along(e, 1.).unwrap();
        assert!((r([1., 0.]) - scalar(0.5, -20.)).abs() < 1e-12);
        assert!((r([0., 1.]) - scalar(1., 10.)).abs() < 1e-12);
    }

    #[test]
    fn rotated_astigmatic_lens_couples_the_axes() {
        // A cylinder at 30° to a round beam: the result is simple astigmatic
        // on the cylinder axes, and its widths match the scalar beam along each.
        let lam = 1e-3;
        let round = Gauss::simple([q(1., 0., lam); 2], [lam, lam]);
        let (s, c) = 30f64.to_radians().sin_cos();
        let axes = [[c, s], [-s, c]];
        let out = round
            .lens(Gauss::power(axes, [1. / 100., 0.]))
            .unwrap()
            .drift(100.);
        let (qs, _) = out.on_axes(axes).expect("simple on the cylinder axes");
        let focused = Cx::real(1.).div(Cx::real(1.).div(q(1., 0., lam)) - Cx::real(0.01));
        assert!((qs[0] - (focused + Cx::real(100.))).re.abs() < 1e-9);
        assert!((qs[1] - (q(1., 0., lam) + Cx::real(100.))).re.abs() < 1e-9);
        assert!(out.on_axes([[1., 0.], [0., 1.]]).is_none());
    }

    #[test]
    fn clamp_reduces_to_axis_clamp_on_aligned_beams() {
        let lam = 1e-3;
        let g = Gauss::simple([q(2., 5., lam), q(0.5, 5., lam)], [lam, lam]);
        let frame = [[0., 1., 0.], [0., 0., 1.]];
        let out = g.clamp(frame, frame, [1., 1.], 1.).unwrap();
        assert!((out.radius_along([1., 0.], 1.).unwrap() - 1.).abs() < 1e-12);
        let minor = g.radius_along([0., 1.], 1.).unwrap();
        assert!(minor < 1.);
        assert!((out.radius_along([0., 1.], 1.).unwrap() - minor).abs() < 1e-12);
        // Curvature is kept: Re P unchanged.
        let before = inverse(g.q).unwrap();
        let after = inverse(out.q).unwrap();
        assert!((before[0].re - after[0].re).abs() < 1e-15);
        // A rotated ellipse ends with both marginals inside the aperture.
        let (s, c) = 40f64.to_radians().sin_cos();
        let tilted = g.rotated([[c, -s], [s, c]]);
        let out = tilted.clamp(frame, frame, [1., 0.8], 1.).unwrap();
        assert!(out.radius_along([1., 0.], 1.).unwrap() <= 1. + 1e-9);
        assert!(out.radius_along([0., 1.], 1.).unwrap() <= 0.8 + 1e-9);
    }
}
