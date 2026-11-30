# Laser bench

## The free-space model

The bench is a separate optical model stored in the same project. It traces rays through
table space in millimetres, starting at sources and following every branch to detectors,
dumps or escapes.

The 2D table and 3D bench views share one scene. Elements have positions, orientations,
mounts and table holes. Staged members translate along a unit table-frame axis by
`position_mm` plus `pzt.value_um / 1000`.

## Elements

The bench catalog includes representative lab optics and mounting assemblies:

- Mirrors and curved mirrors.
- Plate and cube beamsplitters, polarizing beamsplitters and Fresnel splitters.
- Thin lenses and lens groups instantiated from the current prescription.
- Detectors, apertures, masks, irises and beam traps.
- Wave plates, polarizers, filters and diffusers.
- Sources with power, wavelength, beam radius, field sampling and polarization.
- Stages, posts and mounts with clamping metadata.

`bench_catalog` searches the catalog, including model parameters and approximate planning
prices. `bench_template` previews a complete mounted bench; set `apply` with the current
revision to save it.

## Branches and power

`bench_trace` follows nearest surface and mount hits, intended port connections, ideal
thin lenses and lens groups. It reports bounded ray trees and complete power accounting
for every branch. Mirrors, splitters and thin lenses can scatter into deterministic
hemisphere samples; scattered power leaves the specular child.

Branches use `from` and `to` ports and optional intermediate selections via `via`. Named
branches are what drawings, path lengths and assertions refer to.

## Aiming

`bench_auto_aim` solves omitted or null rotations and rotations marked `aim_rotation`.
Sources can have their launch direction adjusted with `aim_direction`. At a combiner, two
incident branches must align to a shared reflected or transmitted output within 1e-6 mm
and 1e-6 mrad. A conflict returns the input ports and the original bench instead of a
half-aimed scene.

## Lab checks

`bench_lab_check` reads:

- Delay stages and their positions.
- Named branch paths and optical path lengths.
- Assertions.
- Diagnostics for optical terminations, Gaussian aperture clearance, mount collisions
  and hole access.
- Recommended dump positions for escaped beams.

Assertions can compare branch path length differences, spot separation or angular
separation with a target and tolerance. `require_pass` turns a failed check into an error,
which is useful in CI.

## Fields and readouts

The bench carries complex fields, not only ray powers:

- `bench_field` propagates a sampled field through a branch or superposes every branch at
  one port. It applies clear apertures, thin-lens and curved-mirror phases, masks, SLMs,
  tip-tilt and rotating ground glass, and scales by traced power and Jones vectors.
- `bench_readout` projects detector arms onto Hermite-Gauss or Laguerre-Gauss modes and
  returns modal camera readouts with balanced pairs.
- `bench_network` exports the bench at one wavelength as a complex transfer matrix from
  source polarizations to detector modes.
- `result_freshness` checks whether a bench report still matches the project.

## Assembly and drawings

`bench_assembly` returns coordinates, surface normals, holes and offsets, mounts, a bill
of materials and clearance diagnostics. `bench_drawing` returns the shared plan-view
drawing with symbols, beams, labels, ruler and zone outlines.

`bench_export_blueprint` writes a lab blueprint, alignment SOP, PNG or a shaded 3D layout
SVG. `artifact_start` generates large deliverables in the background and `artifact_fetch`
or `artifact_export` retrieves them.
