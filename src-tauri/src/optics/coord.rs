// SPDX-License-Identifier: GPL-3.0-or-later
// Sequential 3D coordinate frames and surface tilt/decenter transforms.
use super::math::*;
use serde::{Deserialize, Serialize};

/// 3D tilt and decenter applied at a sequential surface (coordinate break).
#[derive(schemars::JsonSchema, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoordinateTransform {
    /// Local lateral decenter [dx, dy] in mm.
    #[serde(default)]
    #[schemars(inner(range(min = -1e6, max = 1e6)))]
    pub decenter: [f64; 2],
    /// Local Euler tilt angles [rx, ry, rz] in degrees (about local X, Y, Z).
    #[serde(default)]
    #[schemars(inner(range(min = -360.0, max = 360.0)))]
    pub tilt: [f64; 3],
    /// When false (default, Zemax order 0), decenter is applied first, then
    /// tilts about local X, Y, Z in turn (R = Rx Ry Rz). When true (Zemax
    /// order 1), tilts about local Z, Y, X in turn (R = Rz Ry Rx), then decenter.
    #[serde(default)]
    pub tilt_first: bool,
    /// When true, restore the entering frame after intersecting this surface
    /// (localized surface perturbation, e.g. tolerance error or tilted single face).
    /// When false, subsequent surfaces inherit the transformed optical axis.
    #[serde(default)]
    pub return_after: bool,
}

impl CoordinateTransform {
    pub fn is_identity(&self) -> bool {
        self.decenter == [0., 0.] && self.tilt == [0., 0., 0.]
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self
            .decenter
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1e6)
        {
            return Err("Invalid coordinate decenter".into());
        }
        if !self.tilt.iter().all(|v| v.is_finite() && v.abs() <= 360.) {
            return Err("Coordinate tilt angles must be finite and within ±360 degrees".into());
        }
        Ok(())
    }
}

/// Orthonormal 3D frame: `axes` are local [X, Y, Z] unit vectors in global coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: V3,
    pub axes: [V3; 3],
    pub aligned: bool,
}

impl Frame {
    pub fn identity() -> Self {
        Self {
            origin: [0., 0., 0.],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            aligned: true,
        }
    }

    pub fn is_centered(&self) -> bool {
        self.aligned && self.origin[0] == 0. && self.origin[1] == 0.
    }

    pub fn translate_z(&mut self, thickness: f64) {
        if self.aligned {
            self.origin[2] += thickness;
        } else {
            self.origin = add(self.origin, scale(self.axes[2], thickness));
        }
    }

    pub fn apply(&self, t: &CoordinateTransform) -> Self {
        if t.is_identity() {
            return *self;
        }
        let mut out = *self;
        let rot = rotation(t.tilt, t.tilt_first);
        if t.tilt_first {
            out.axes = compose_axes(out.axes, rot);
            out.origin = add(
                out.origin,
                add(
                    scale(out.axes[0], t.decenter[0]),
                    scale(out.axes[1], t.decenter[1]),
                ),
            );
        } else {
            out.origin = add(
                out.origin,
                add(
                    scale(out.axes[0], t.decenter[0]),
                    scale(out.axes[1], t.decenter[1]),
                ),
            );
            out.axes = compose_axes(out.axes, rot);
        }
        out.aligned = false;
        out
    }

    pub fn to_local_vec(&self, v: V3) -> V3 {
        if self.aligned {
            v
        } else {
            [
                dot(v, self.axes[0]),
                dot(v, self.axes[1]),
                dot(v, self.axes[2]),
            ]
        }
    }

    pub fn to_global_vec(&self, v: V3) -> V3 {
        if self.aligned {
            v
        } else {
            add(
                add(scale(self.axes[0], v[0]), scale(self.axes[1], v[1])),
                scale(self.axes[2], v[2]),
            )
        }
    }

    pub fn to_local_point(&self, p: V3) -> V3 {
        self.to_local_vec(sub(p, self.origin))
    }

    pub fn to_global_point(&self, p: V3) -> V3 {
        add(self.origin, self.to_global_vec(p))
    }
}

/// Columns [X', Y', Z'] of the intrinsic rotation, angles in degrees:
/// R = Rx Ry Rz for order 0 and R = Rz Ry Rx for order 1 (`reverse`).
fn rotation(tilt_deg: [f64; 3], reverse: bool) -> [V3; 3] {
    let (sx, cx) = tilt_deg[0].to_radians().sin_cos();
    let (sy, cy) = tilt_deg[1].to_radians().sin_cos();
    let (sz, cz) = tilt_deg[2].to_radians().sin_cos();
    let x = [[1., 0., 0.], [0., cx, sx], [0., -sx, cx]];
    let y = [[cy, 0., -sy], [0., 1., 0.], [sy, 0., cy]];
    let z = [[cz, sz, 0.], [-sz, cz, 0.], [0., 0., 1.]];
    if reverse {
        compose_axes(compose_axes(z, y), x)
    } else {
        compose_axes(compose_axes(x, y), z)
    }
}

/// Rotation of an order-0 transform (R = Rx Ry Rz) as column axes.
pub(crate) fn order_zero_rotation(tilt_deg: [f64; 3]) -> [V3; 3] {
    rotation(tilt_deg, false)
}

/// Inverse of [`order_zero_rotation`]: the [rx, ry, rz] degrees with
/// Rx Ry Rz = `axes`, for |ry| < 90°.
pub(crate) fn order_zero_angles(axes: [V3; 3]) -> [f64; 3] {
    // Column Z of Rx Ry Rz is (sin y, −sin x cos y, cos x cos y); row X is
    // (cos y cos z, −cos y sin z, sin y).
    let cos_y = axes[2][1].hypot(axes[2][2]);
    let y = axes[2][0].atan2(cos_y).to_degrees();
    if cos_y < 1e-12 {
        // Gimbal lock at y = ±90°: only x ± z is defined. Put it all in z,
        // read from row Y, which is (·, cos(z ± x), sin(z ± x)) transposed.
        return [0., y, axes[0][1].atan2(axes[1][1]).to_degrees()];
    }
    [
        (-axes[2][1]).atan2(axes[2][2]).to_degrees(),
        y,
        (-axes[1][0]).atan2(axes[0][0]).to_degrees(),
    ]
}

/// Express `v`, given in the frame of `axes`, in the parent frame.
pub(crate) fn rotate(axes: [V3; 3], v: V3) -> V3 {
    add(
        add(scale(axes[0], v[0]), scale(axes[1], v[1])),
        scale(axes[2], v[2]),
    )
}

pub(crate) fn compose_axes(parent: [V3; 3], local: [V3; 3]) -> [V3; 3] {
    let map = |v: V3| {
        add(
            add(scale(parent[0], v[0]), scale(parent[1], v[1])),
            scale(parent[2], v[2]),
        )
    };
    [map(local[0]), map(local[1]), map(local[2])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_zero_angles_invert_the_rotation() {
        let tilt = [12., -33., 71.];
        let back = order_zero_angles(order_zero_rotation(tilt));
        for i in 0..3 {
            assert!((back[i] - tilt[i]).abs() < 1e-12, "{back:?}");
        }
        // At y = ±90° the same rotation must come back, even if not the same angles.
        for tilt in [[0., 90., 30.], [20., -90., 35.]] {
            let axes = order_zero_rotation(tilt);
            let back = order_zero_rotation(order_zero_angles(axes));
            for i in 0..3 {
                for j in 0..3 {
                    assert!((back[i][j] - axes[i][j]).abs() < 1e-12, "{tilt:?}");
                }
            }
        }
    }

    #[test]
    fn frame_roundtrip_preserves_vectors_and_points() {
        let mut f = Frame::identity();
        f.translate_z(10.);
        let f2 = f.apply(&CoordinateTransform {
            decenter: [1.5, -2.0],
            tilt: [15., -20., 30.],
            tilt_first: false,
            return_after: false,
        });
        let p = [3.2, -4.1, 18.7];
        let back = f2.to_global_point(f2.to_local_point(p));
        for i in 0..3 {
            assert!((back[i] - p[i]).abs() < 1e-12);
        }
        let v = unit([0.2, -0.5, 0.8]).unwrap();
        let vback = f2.to_global_vec(f2.to_local_vec(v));
        for i in 0..3 {
            assert!((vback[i] - v[i]).abs() < 1e-12);
        }
    }

    #[test]
    fn forty_five_degree_mirror_tilt_rotates_z_axis() {
        let f = Frame::identity().apply(&CoordinateTransform {
            decenter: [0., 0.],
            tilt: [45., 0., 0.],
            tilt_first: false,
            return_after: false,
        });
        let expected_z = [
            0.,
            -std::f64::consts::FRAC_1_SQRT_2,
            std::f64::consts::FRAC_1_SQRT_2,
        ];
        for (a, e) in f.axes[2].iter().zip(expected_z) {
            assert!((a - e).abs() < 1e-12);
        }
    }

    #[test]
    fn order_one_reverses_the_rotation_sequence() {
        let tilt = [15., -20., 30.];
        let frame = |tilt_first| {
            Frame::identity().apply(&CoordinateTransform {
                decenter: [1.5, -2.],
                tilt,
                tilt_first,
                return_after: false,
            })
        };
        let (sx, cx) = tilt[0].to_radians().sin_cos();
        let (sy, cy) = tilt[1].to_radians().sin_cos();
        let (sz, cz) = tilt[2].to_radians().sin_cos();
        // Row-major elementary matrices; local axes are the columns of R.
        let rx = [[1., 0., 0.], [0., cx, -sx], [0., sx, cx]];
        let ry = [[cy, 0., sy], [0., 1., 0.], [-sy, 0., cy]];
        let rz = [[cz, -sz, 0.], [sz, cz, 0.], [0., 0., 1.]];
        let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| {
            let mut m = [[0.; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
                }
            }
            m
        };
        for (tilt_first, r) in [(false, mul(mul(rx, ry), rz)), (true, mul(mul(rz, ry), rx))] {
            let f = frame(tilt_first);
            for (j, axis) in f.axes.iter().enumerate() {
                for i in 0..3 {
                    assert!((axis[i] - r[i][j]).abs() < 1e-12);
                }
            }
            // Order 0 decenters along the entering axes, order 1 along the tilted ones.
            let d = if tilt_first {
                add(scale(f.axes[0], 1.5), scale(f.axes[1], -2.))
            } else {
                [1.5, -2., 0.]
            };
            for i in 0..3 {
                assert!((f.origin[i] - d[i]).abs() < 1e-12);
            }
        }
        assert!(frame(false).axes != frame(true).axes);
    }
}
