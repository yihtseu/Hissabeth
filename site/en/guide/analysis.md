# Analysis

Open an analysis view from the optical workspace. Every result names the project revision
it was computed from; results become stale when the saved project changes.

## First-order and prescription data

- **First-order data:** effective focal length, back focal length, image conjugate,
  magnification, pupils and working F-number.
- **Prescription report:** endpoints, first-order quantities, actual media, signed gaps,
  profiles, solves and spectral data as structured tables and canonical text.
- **Paraxial trace:** per-vertex axial and field chief-ray tables in global coordinates.
- **Ray inspection:** a normalized pupil ray or a finite source ray with partial paths
  and physical failure reasons.

## Geometric analysis

- Spot diagrams with grid or hexapolar pupil sampling, centroid/RMS radius, geometric
  radius and rejected-ray counts.
- Polychromatic spot diagrams weighted by area, spectrum and sampled transmission.
- Tangential and sagittal ray fans relative to the chief ray.
- Longitudinal spherical aberration, spherochromatism, astigmatism, distortion and
  chromatic focus shift.
- Encircled energy about the transmitted-ray centroid.
- Field curvature from a continuous radial field sweep.

## Wavefront and diffraction

- OPD fans relative to the chief reference sphere, in waves.
- Masked pupil wavefront maps with RMS and peak-to-valley values.
- Noll Zernike decomposition of the traced wavefront, normalized to unit RMS on the
  pupil disk.
- Geometric MTF and diffraction MTF on one physical frequency grid.
- FFT Fraunhofer PSF with sampled Strehl ratio.
- Direct Huygens-Fresnel PSF and the matching Huygens MTF.

## Beams and coupling

- Paraxial Gaussian beam propagation with per-surface 1/e² radii and image-plane waist,
  curvature, Rayleigh range and divergence.
- Fiber coupling efficiency from Gaussian overlap, plus the optimum mode field diameter.

## Sampling and mapping

Pupil sampling supports grid and hexapolar patterns. The pupil mapping and vignetting
factors stored in the system are used for pupil rays. Analyses that sweep have explicit
endpoints or frequency grids, so a result can be reproduced.

## Reproducibility

Results are computed from the saved revision. The engine does not use random sampling
unless a tool says so; Monte Carlo tolerancing takes a seed. If inputs change, the old
result is kept and marked stale rather than being replaced silently.
