//! The numerical tolerances and decision thresholds of the bench engine, in
//! one immutable value. Each field states why it has its value. The modules
//! read them from [`TOLERANCES`] rather than spelling their own literals, and
//! the hash of the whole value is part of every bench result's input
//! identity (`input_hashes.tolerances`), so a result computed under other
//! thresholds reports itself as stale instead of silently disagreeing.
//!
//! What is not here: physical constants (the speed of light, spectral
//! lines), unit conversions, model assumptions (mount strokes, actuator
//! steps), output rounding that a document already reports (`Resolution` of
//! the network export) or that only formats a number, schema bounds and
//! validity limits on inputs, defaults of user-stated arguments, and the
//! tolerances a user states on assertions, which belong to the bench's
//! targets. The sequential design engine's own solvers (optimization,
//! tolerancing, gap solves and analyses) keep their constants: their results
//! carry no input identity to make stale. What bench results reach through
//! shared code reads from here: the ray trace of lens groups, surface
//! intersection, vector normalisation and coating incidence.
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Tolerances {
    pub geometry: Geometry,
    pub aperture: Aperture,
    pub surface: Surface,
    pub sequential: Sequential,
    pub field: Field,
    pub network: Network,
    pub readout: Readout,
    pub alignment: Alignment,
    pub recovery: Recovery,
    pub lab: Lab,
    pub drawing: Drawing,
}

/// Ray and placement geometry, in bench mm and unit vectors.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Geometry {
    /// Two unit directions are the same direction when their cosine exceeds
    /// 1 − this. 1e-9 in cosine is about 45 µrad: far below any mount's
    /// adjustment, yet well above the ~1e-15 rounding of a renormalised
    /// vector after a chain of reflections.
    pub parallel: f64,
    /// An element sits at a beam's height when the two differ by less than
    /// this (mm). Heights are typed or copied, never computed through long
    /// chains, so 1e-9 mm only absorbs decimal-to-binary rounding.
    pub height_mm: f64,
    /// A ray ignores surface hits nearer than this (mm) to its start, so it
    /// does not hit the surface it just left again. 1e-7 mm is above the
    /// ~1e-12 mm rounding of a hit point on a metre-scale bench and far below
    /// any real element thickness or air gap.
    pub ray_clearance_mm: f64,
    /// Two refractive indices are equal (no refraction at the interface)
    /// below this difference. Indices come from the same formula and
    /// glass, so a true match differs only by rounding (~1e-16); 1e-12 keeps
    /// every physical index step, the smallest catalog ones being ~1e-5.
    pub index_match: f64,
    /// A hit counts as inside a clear aperture up to this beyond the rim
    /// (mm), so a ray aimed exactly at the rim is not lost to rounding.
    pub aperture_mm: f64,
    /// A unit-scale quantity (a direction component, a cosine, a 2×2
    /// determinant, a normal's length) counts as zero below this, or below
    /// this times the operands' scale where they are not unit. 1e-12 is three
    /// orders above the ~1e-15 rounding of unit-vector arithmetic and far
    /// below any physical tilt, so only true degeneracy takes the special case.
    pub zero: f64,
    /// A point lies on a plane, an edge or a face, an outline encloses an
    /// area, or a renormalised vector counts as unit, within this (mm, or
    /// relative to the operands' scale where marked). Like `parallel`, 1e-9
    /// is above the rounding a position gathers along a beam path (~1e-12 mm
    /// on a metre-scale bench) and far below any placement precision.
    pub on_boundary: f64,
    /// A ratio within this below an integer counts as that integer when
    /// counting holes, steps or samples, so a width of exactly three pitches
    /// fits three pitches despite decimal-to-binary rounding.
    pub count_rounding: f64,
    /// A vector's length, a cosine or a radial distance has vanished (no
    /// direction, on axis) below this: the double-precision epsilon scale,
    /// so only an exact or rounding-level zero takes the special case.
    pub vanishing: f64,
}

/// Ray–surface intersection, shared by the sequential trace and bench
/// elements' curved faces.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Surface {
    /// The Newton iteration for a hit on a sag profile stops once the sag
    /// error is below this (mm): 0.1 pm, near the rounding of a sag
    /// evaluated at metre-scale radii.
    pub intersect_mm: f64,
    /// The iteration fails when the derivative along the ray is below this:
    /// the ray runs tangent to the surface, and a Newton step would diverge.
    pub derivative_zero: f64,
    /// A hit found by the fallback search is accepted when its sag error is
    /// within this fraction of (1 + |z|): looser than `intersect_mm`, since
    /// the fallback brackets rather than converges, yet 2e-8 mm (0.02 nm)
    /// at |z| = 1 mm and 1e-5 mm (10 nm) only at |z| = 1 m.
    pub residual_relative: f64,
}

/// Sequential vignetting.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Aperture {
    /// The vignetting fixed-point iteration stops once no factor changes by
    /// more than this (relative to 1 + |factor|) between rounds: 1e-9 is
    /// three orders below the precision any report prints.
    pub vignetting_factor: f64,
    /// The bisection for a pupil's aperture boundary stops once its bracket
    /// is within this fraction of the boundary: 1e-10 is near the limit a
    /// traced ray can resolve, and well below any printed pupil coordinate.
    pub pupil_relative: f64,
}

/// Sequential ray tracing through lens groups (bench lens groups trace
/// through it, so these decide bench results too).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Sequential {
    /// A direction's axial component, or a pupil matrix's `a` term, counts
    /// as zero below this: then a ray runs parallel to a plane surface or the
    /// entrance pupil lies at infinity. 1e-14 sits just above the rounding of
    /// unit components, since any larger value is a valid steep geometry.
    pub axial_zero: f64,
    /// Ray aiming has converged once the ray lands within this (mm) of its
    /// target on the stop: 1 pm, far below any reported coordinate.
    pub aim_mm: f64,
    /// Smallest finite-difference step (mm) of the aiming Jacobian: above
    /// the ~1e-12 mm rounding of a traced hit, still linear in the response.
    pub aim_step_mm: f64,
    /// The aiming step grows as this fraction of the pupil radius, so a large
    /// pupil keeps its step well above rounding.
    pub aim_step_relative: f64,
    /// The aiming Jacobian is singular below this determinant: the rounding
    /// floor of a 2×2 product of unit-order derivatives.
    pub aim_singular: f64,
}

/// The linear optical network export and its classical self-check.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Network {
    /// Two beams on one detector are one mode when their overlap |η|² is at
    /// least 1 − this. 1e-6 is a tilt of ~1 µrad on a 1 mm waist: below
    /// mechanical stability, above the rounding of the beam parameters.
    pub same_mode: f64,
    /// Two beams on one detector are distinct modes at an overlap |η|² of at
    /// most this; a cross term of amplitude √1e-6 = 1e-3 shifts a power by
    /// at most 2e-3 of the product of the amplitudes, which the classical
    /// check budgets for. Anything between is reported as a partial overlap.
    pub distinct_mode: f64,
    /// Sources within this many nm of the requested wavelength are inputs.
    /// Wavelengths are typed values, so 1e-6 nm only absorbs rounding.
    pub wavelength_nm: f64,
    /// The classical check passes when coherent and path powers agree to
    /// this fraction of the source power: three orders above the 1e-9
    /// rounding of the matrix entries, three below a measurable power.
    pub classical_power: f64,
}

/// Detector readout ports.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Readout {
    /// Share of an arm's power above which it lights a port's ROI. 1e-12 is
    /// the power of a round Gaussian beyond ~3.7 beam radii, so a spot
    /// straddling two ROIs lights both and a distant one lights neither.
    pub lit: f64,
    /// Narrowest ROI, in field-grid samples. A convex region free of grid
    /// points is at most 1 + 2/√3 ≈ 2.15 samples wide (Hurkens 1990), so 2.5
    /// guarantees every grid offset puts samples inside it.
    pub wide_samples: f64,
    /// An ROI's edges are shifted by this (mm, 1 pm), so a sample on an edge
    /// shared by two abutting ROIs counts once despite rounding.
    pub edge_mm: f64,
}

/// The coherent field model (interference, transfer through faces).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Field {
    /// Directions closer than 1 − this in cosine leave a face unchanged, so
    /// the face transfer is the identity; it is the `zero` of a cosine's
    /// complement, the rounding of a renormalised direction.
    pub same_direction: f64,
    /// Below this cosine of incidence a beam grazes a face: the transfer of
    /// its field there diverges as 1/cos, so the beam is not transferred.
    pub grazing: f64,
    /// Two arms interfere only when their wavelengths agree within this (nm).
    /// Wavelengths are typed values, so 1e-9 nm only absorbs rounding.
    pub coherent_nm: f64,
    /// Fringe contrast is read over samples brighter than this fraction of
    /// the peak, so the rounding noise of dark samples does not set it.
    pub lit_fraction: f64,
    /// A lens group surface is centred for the scalar transfer matrix when
    /// its vertex curvature matches 1/R about both axes, with no twist, to
    /// this fraction of |1/R| (floored at `flat_curvature`): the rounding of
    /// a profile's Hessian, not a real toroid or Zernike term.
    pub vertex_relative: f64,
    /// Curvature (1/mm) below which a surface counts as flat for
    /// `vertex_relative`: a radius of 1 km, beyond any bench element.
    pub flat_curvature: f64,
    /// A splitter's declared phases are passive when the power excess they
    /// imply is at most this: a unitary 2×2 rounds to ~1e-16, and any real
    /// violation is orders of magnitude larger.
    pub passive_excess: f64,
    /// Lens groups traced as a scalar paraxial matrix accept a chief ray up
    /// to this tilt (rad) off the group axis: the sagittal and tangential
    /// gaps then differ by a fraction of order θ², below 1e-6.
    pub tilt_limit_rad: f64,
    /// The band edges of an angular spectrum are where its cumulative power
    /// passes this fraction from either side, ignoring the far tails.
    pub spectrum_tail: f64,
    /// Two carriers couple when the amplitude weight between them exceeds
    /// this; it is `geometry.zero` for an amplitude, so only rounding is
    /// treated as no coupling.
    pub coupling: f64,
    /// A branch is mapped onto another's plane only above this cosine
    /// between them (about 87°): beyond it the projection stretches a
    /// sample twentyfold and the mapped field no longer means anything.
    pub steep_cos: f64,
    /// A field result warns when more than this fraction of the power
    /// reaches the window edge or falls outside the band limit: 0.1 % is
    /// where wrapped or dropped power starts to show in a printed figure.
    pub warn_fraction: f64,
}

/// Alignment solver.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Alignment {
    /// Aligned when the separation is below this in both mm and mrad: 1 nm
    /// and 1 nrad are far below what any reported figure shows.
    pub converged: f64,
    /// Finite-difference step of the alignment Jacobian (mm or mrad): large
    /// enough that the measured change dwarfs the ~1e-12 trace rounding,
    /// small enough that the response is still linear.
    pub derivative_step: f64,
    /// Smallest Levenberg–Marquardt damping, here and in the recovery study:
    /// low enough to reach Gauss–Newton steps, high enough to keep the
    /// normal equations invertible in floating point.
    pub damping_floor: f64,
    /// Starting Levenberg–Marquardt damping of the alignment solve: small,
    /// since a bench starts near alignment and Gauss–Newton steps work there.
    pub damping_start: f64,
}

/// Alignment recoverability study.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Recovery {
    /// Centroid readout noise (mm) that weights the Jacobian rows: 10 µm,
    /// a quadrant detector or camera centroid on a lab bench.
    pub centroid_sigma_mm: f64,
    /// Power readout noise as a fraction of the source power: 0.1 %, a
    /// photodiode with ordinary amplifier noise.
    pub power_sigma: f64,
    /// A detector counts as lit at this fraction of its nominal power: 1 %
    /// keeps a centroid readable over the noise above.
    pub lit: f64,
    /// A direction is resolvable when one actuator step moves the readout by
    /// at least this many noise σ.
    pub resolvable: f64,
    /// An actuator is unresolved when this share of its step lies in the
    /// unobservable directions.
    pub hidden: f64,
    /// The recovery converges when the weighted readout RMS falls below this
    /// many σ: deep inside the noise, so the residual is not the limit.
    pub converged: f64,
    /// Singular values below this fraction of the largest count as zero when
    /// ranking the Jacobian: the rounding floor of finite differences whose
    /// steps are 1e-4 against ~1e-12 trace rounding.
    pub rank: f64,
    /// A knob is at a travel limit within this fraction of the limit (at
    /// least 1 unit): the clamp sets it exactly, so only rounding remains.
    pub bound: f64,
    /// The Jacobi SVD skips a rotation whose off-diagonal term is below this
    /// fraction of the column norms: the double-precision epsilon scale.
    pub jacobi: f64,
    /// A bound knob is held when the descent direction pushes past its
    /// limit by more than this; smaller gradients are rounding.
    pub gradient: f64,
    /// A detector is a readout only when its nominal power exceeds this
    /// fraction of the source: below, its centroid is undefined.
    pub dark: f64,
    /// Starting damping of the recovery's Levenberg–Marquardt solve: larger
    /// than the alignment's, since a perturbed bench starts farther off.
    pub damping_start: f64,
    /// The solve stops once the damping reaches this (a rejected step
    /// multiplies it by 10): the step is then about 1/damping of a unit
    /// gradient step in scaled actuator units, 1e-8 of each actuator's
    /// scale, below any actuator resolution, so more rejections cannot move
    /// the bench.
    pub damping_cap: f64,
    /// An actuator is listed in an unobservable direction when its share of
    /// the unit direction is at least this: 5 % keeps the leading actuators
    /// and drops rounding-level ones.
    pub component_share: f64,
}

/// Lab readiness checks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Lab {
    /// A post may reach a table hole up to this far (mm) through a clamping
    /// fork: the slot reach of a common pedestal fork.
    pub fork_reach_mm: f64,
    /// A post screws directly into a free hole within this distance (mm) of
    /// its position; farther ones need a fork. 1.5 mm is placement slop, not
    /// a deliberate offset.
    pub direct_reach_mm: f64,
    /// The dispersion band search stops once the best bound is within this
    /// relative distance of the best sample: below the 1e-9 resolution of
    /// any reported delay.
    pub dispersion_relative: f64,
    /// Band cells narrower than this (nm) are not split further: a band of
    /// even 1 nm then needs ~30 halvings, within the evaluation cap.
    pub dispersion_cell_nm: f64,
    /// A beam dump sits at least this far (mm) above the tabletop: just
    /// off the surface, so the dump position is strictly above it.
    pub dump_clearance_mm: f64,
    /// The compass search for an element's minimum clearance stops when its
    /// step is below this fraction of the element radius: 1e-13 of a 25 mm
    /// optic is far below any reported clearance.
    pub clearance_search: f64,
    /// Smallest beam radius (mm) a clearance is compared with, so a zero-
    /// width beam that touches an element still conflicts with it.
    pub beam_floor_mm: f64,
}

/// Drawings and 3D layout rendering (artifact content, not pass/fail).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Drawing {
    /// A beam whose mean height is this far (mm) from the base height is
    /// drawn dashed as another layer: half a millimetre is beyond placement
    /// slop and below any deliberate periscope step.
    pub layer_mm: f64,
    /// Faces meeting at more than this angle (degrees) draw their shared
    /// edge: above the 11.25° between neighbouring facets of a revolved
    /// surface, well below the right angles of caps, rims and boxes.
    pub crease_deg: f64,
    /// Page spacing (mm) of the visibility samples along an edge: about
    /// twice a line width, so a narrower occluder is below drawing resolution.
    pub sample_mm: f64,
    /// Visibility switches are located to this page distance (mm), far
    /// below a line width.
    pub locate_mm: f64,
    /// A surface hides a point only when nearer by more than this (bench
    /// mm), so faces through the point itself do not hide it, while hole
    /// decals 0.02 mm above the table still show over it.
    pub depth_mm: f64,
    /// Vertex positions are matched after rounding to this (bench mm).
    /// 1e-7 mm is above the ~1e-12 mm rounding of a mesh vertex computed
    /// twice from the same part and far below the smallest modelled feature
    /// (~0.01 mm), so it joins shared vertices and never distinct ones.
    pub weld_mm: f64,
    /// Ray segments below this fraction of their source's strongest segment
    /// are not drawn: dimmer than a line can show.
    pub min_power_fraction: f64,
    /// Smallest overlap (page mm²) that orders two faces. 1e-6 mm² is a
    /// square 1 µm on a side, a thousandth of a line width, so faces that
    /// merely touch along an edge are not ordered by a rounding sliver.
    pub min_overlap_mm2: f64,
    /// Plane-distance tolerance (bench mm) when splitting faces. 1e-6 mm is
    /// above the rounding of a plane fitted through mesh vertices and below
    /// any real gap between faces, so coplanar faces are not split.
    pub split_mm: f64,
    /// Two faces are ordered by depth only when their depths at the shared
    /// centroid differ by more than this fraction of (1 + depth): coplanar
    /// faces then keep their mesh order instead of flickering on rounding.
    pub depth_order: f64,
    /// Faces with a smaller area (bench mm², as the Newell normal's length)
    /// are dropped after splitting: rounding slivers, not geometry.
    pub min_face_mm2: f64,
    /// An opaque face whose normal points away from the camera by less than
    /// this cosine is edge-on or back-facing and is culled.
    pub edge_on: f64,
}

pub const TOLERANCES: Tolerances = Tolerances {
    geometry: Geometry {
        parallel: 1e-9,
        height_mm: 1e-9,
        ray_clearance_mm: 1e-7,
        index_match: 1e-12,
        aperture_mm: 1e-9,
        zero: 1e-12,
        on_boundary: 1e-9,
        count_rounding: 1e-9,
        vanishing: 1e-15,
    },
    aperture: Aperture {
        vignetting_factor: 1e-9,
        pupil_relative: 1e-10,
    },
    surface: Surface {
        intersect_mm: 1e-10,
        derivative_zero: 1e-14,
        residual_relative: 1e-8,
    },
    sequential: Sequential {
        axial_zero: 1e-14,
        aim_mm: 1e-9,
        aim_step_mm: 1e-5,
        aim_step_relative: 1e-6,
        aim_singular: 1e-15,
    },
    field: Field {
        same_direction: 1e-12,
        grazing: 1e-9,
        coherent_nm: 1e-9,
        lit_fraction: 1e-6,
        vertex_relative: 1e-9,
        flat_curvature: 1e-6,
        passive_excess: 1e-9,
        tilt_limit_rad: 1e-3,
        spectrum_tail: 1e-4,
        coupling: 1e-12,
        steep_cos: 0.05,
        warn_fraction: 1e-3,
    },
    network: Network {
        same_mode: 1e-6,
        distinct_mode: 1e-6,
        wavelength_nm: 1e-6,
        classical_power: 1e-6,
    },
    readout: Readout {
        lit: 1e-12,
        wide_samples: 2.5,
        edge_mm: 1e-9,
    },
    alignment: Alignment {
        converged: 1e-6,
        derivative_step: 1e-4,
        damping_floor: 1e-10,
        damping_start: 1e-4,
    },
    recovery: Recovery {
        centroid_sigma_mm: 0.01,
        power_sigma: 1e-3,
        lit: 0.01,
        resolvable: 1.,
        hidden: 0.01,
        converged: 1e-3,
        rank: 1e-9,
        bound: 1e-9,
        jacobi: 1e-15,
        gradient: 1e-12,
        dark: 1e-9,
        damping_start: 1e-3,
        damping_cap: 1e8,
        component_share: 0.05,
    },
    lab: Lab {
        fork_reach_mm: 22.,
        direct_reach_mm: 1.5,
        dispersion_relative: 1e-10,
        dispersion_cell_nm: 1e-9,
        dump_clearance_mm: 1e-6,
        clearance_search: 1e-13,
        beam_floor_mm: 1e-9,
    },
    drawing: Drawing {
        layer_mm: 0.5,
        crease_deg: 30.,
        sample_mm: 0.5,
        locate_mm: 1e-4,
        depth_mm: 1e-6,
        weld_mm: 1e-7,
        min_power_fraction: 1e-3,
        min_overlap_mm2: 1e-6,
        split_mm: 1e-6,
        depth_order: 1e-7,
        min_face_mm2: 1e-9,
        edge_on: 1e-9,
    },
};
