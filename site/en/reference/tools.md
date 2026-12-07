# Tool catalog

Every tool is available to the in-app assistant, the MCP server and a batch script. The
schema returned by `capabilities` is authoritative; this page groups the tools by purpose.

`Read` tools do not change the project. `Write` tools require the current revision (and
`apply: true` where the tool supports a preview).

## Workspace and history

| Tool                            | Access | Purpose                                                |
| ------------------------------- | ------ | ------------------------------------------------------ |
| `workspace_status`              | Read   | Workspace state, recovery, active file and revision.   |
| `workspace_retry`               | Write  | Reread a user-repaired saved file during recovery.     |
| `workspace_recover`             | Write  | Validate a replacement project or create a new system. |
| `history_list`                  | Read   | Revision snapshots and undo/redo availability.         |
| `history_undo` / `history_redo` | Write  | Move through workspace history.                        |
| `history_restore`               | Write  | Restore a snapshot by index.                           |
| `history_compare`               | Read   | Metric deltas and per-surface prescription diffs.      |
| `capabilities`                  | Read   | Implemented tools, units, backend and physical scope.  |

## Prescription

| Tool                     | Access | Purpose                                                         |
| ------------------------ | ------ | --------------------------------------------------------------- |
| `system_get`             | Read   | Entire prescription and revision.                               |
| `system_set`             | Write  | Atomically save a complete prescription.                        |
| `system_validate`        | Read   | Validate without changing the workspace.                        |
| `system_resolved`        | Read   | Prescription with the active configuration applied.             |
| `configuration_activate` | Write  | Select a multi-configuration index.                             |
| `surface_edit`           | Read   | Stage inserted or removed surface rows in a draft.              |
| `design_summary`         | Read   | First-order, RMS spot, distortion, color and thickness summary. |
| `prescription_report`    | Read   | Structured tables and canonical text.                           |
| `paraxial`               | Read   | First-order matrix, focal lengths, conjugates and pupils.       |
| `paraxial_trace`         | Read   | Per-vertex axial and chief-ray tables.                          |
| `trace_inspect`          | Read   | One pupil or finite-source ray with failure reasons.            |
| `trace_ray`              | Read   | Trace a pupil ray at a stored or arbitrary field.               |
| `layout`                 | Read   | Global 3D ray paths for stored fields.                          |
| `surface_sag`            | Read   | Radial sag and its derivative.                                  |

## Geometry and materials

| Tool              | Access | Purpose                                               |
| ----------------- | ------ | ----------------------------------------------------- |
| `materials_list`  | Read   | Qualified glass keys.                                 |
| `catalog_list`    | Read   | Vendor catalog install status and links.              |
| `material_search` | Read   | Catalog metadata search.                              |
| `material_index`  | Read   | Index at a wavelength with environmental corrections. |
| `air_index`       | Read   | Absolute air index.                                   |
| `catalog_import`  | Write  | Replace a named project catalog from AGF text.        |

## Analysis

| Tool                      | Access | Purpose                                                       |
| ------------------------- | ------ | ------------------------------------------------------------- |
| `spot_diagram`            | Read   | Grid or hexapolar spot diagram with RMS and rejection counts. |
| `polychromatic_spot`      | Read   | Spectrum- and area-weighted spot diagram.                     |
| `geometric_mtf`           | Read   | Geometric OTF/MTF on a physical frequency grid.               |
| `ray_fan`                 | Read   | Tangential and sagittal ray fans.                             |
| `opd_fan`                 | Read   | OPD fans in waves.                                            |
| `longitudinal_aberration` | Read   | Axial spherical aberration versus pupil radius.               |
| `spherochromatism`        | Read   | Spherical aberration per wavelength.                          |
| `astigmatism`             | Read   | Sagittal and tangential focus separation.                     |
| `distortion`              | Read   | Chief-ray distortion at the image plane.                      |
| `field_curvature`         | Read   | Continuous radial field sweep.                                |
| `wavefront`               | Read   | Masked pupil wavefront, RMS and PV.                           |
| `wavefront_zernike`       | Read   | Noll Zernike decomposition.                                   |
| `diffraction_psf`         | Read   | FFT PSF and sampled Strehl ratio.                             |
| `diffraction_mtf`         | Read   | Diffraction MTF from the FFT path.                            |
| `huygens_psf`             | Read   | Direct Huygens-Fresnel PSF.                                   |
| `huygens_mtf`             | Read   | MTF from the Huygens PSF.                                     |
| `encircled_energy`        | Read   | Geometric encircled energy.                                   |
| `gaussian_beam`           | Read   | Paraxial Gaussian beam propagation.                           |
| `gaussian_sweep`          | Read   | Gaussian beam, coupling and slit sweep across wavelengths.    |
| `fiber_coupling`          | Read   | Gaussian overlap coupling efficiency.                         |
| `chromatic_focus`         | Read   | Paraxial focus shift over a wavelength interval.              |
| `aperture_report`         | Read   | Reference-wavelength drawing envelopes.                       |

## Optimization and tolerancing

| Tool                    | Access | Purpose                                                     |
| ----------------------- | ------ | ----------------------------------------------------------- |
| `optimize`              | Write  | DLS optimization; preview unless `apply` is true.           |
| `tolerance_sensitivity` | Read   | Plus/minus sensitivities, RSS estimate, optional autofocus. |
| `tolerance_monte_carlo` | Read   | Seeded parallel trials, percentiles, yield and histogram.   |
| `autofocus`             | Write  | Set the final image distance to paraxial focus.             |
| `solve`                 | Write  | Store a gap solve and recalculate constraints.              |
| `solve_recalculate`     | Write  | Recalculate all saved gap constraints.                      |
| `vignetting_update`     | Write  | Compute and store directional vignetting factors.           |

## Projects

| Tool              | Access | Purpose                                               |
| ----------------- | ------ | ----------------------------------------------------- |
| `project_list`    | Read   | Active file, saved projects and recent paths.         |
| `project_open`    | Write  | Open and link a native or ZMX file.                   |
| `project_save_as` | Write  | Save native JSON and link future saves.               |
| `project_new`     | Write  | Replace the project with a blank prescription.        |
| `project_import`  | Write  | Replace the prescription from native or Geopter text. |
| `project_export`  | Read   | Export native or Geopter JSON text.                   |

## Laser bench

| Tool                     | Access | Purpose                                                     |
| ------------------------ | ------ | ----------------------------------------------------------- |
| `bench_get`              | Read   | Saved bench and revision.                                   |
| `bench_example`          | Read   | Read-only two-arm example.                                  |
| `bench_set`              | Write  | Save a bench at the current revision.                       |
| `bench_trace`            | Read   | Trace a saved or draft bench without writing.               |
| `bench_assembly`         | Read   | Assembly coordinates, mounts, BOM and clearances.           |
| `bench_catalog`          | Read   | Lab optics and mounting assemblies.                         |
| `bench_template`         | Write  | Preview or save a mounted bench template.                   |
| `bench_auto_aim`         | Write  | Solve rotations and launch directions.                      |
| `bench_solve_lens`       | Write  | Solve a lens or curved mirror position for a Gaussian beam. |
| `bench_wavelength_sweep` | Read   | Per-wavelength footprints, walk-off and transmission sweep. |
| `bench_lab_check`        | Read   | Stages, branch paths, assertions and diagnostics.           |
| `bench_drawing`          | Read   | Shared plan-view drawing.                                   |
| `bench_field`            | Read   | Complex field at a branch or port.                          |
| `bench_readout`          | Read   | Modal camera readout for a detector.                        |
| `bench_network`          | Read   | Complex transfer matrix at one wavelength.                  |
| `bench_alignment_guide`  | Read   | Installation steps and alignment estimates.                 |
| `bench_export_blueprint` | Read   | Blueprint, SOP, PNG or 3D layout.                           |
| `result_freshness`       | Read   | Whether a bench report still matches the project.           |

## Batches and artifacts

| Tool              | Access | Purpose                                         |
| ----------------- | ------ | ----------------------------------------------- |
| `batch`           | Write  | Ordered commands under one lock, with rollback. |
| `artifact_start`  | Read   | Start a background deliverable.                 |
| `artifact_status` | Read   | Poll a deliverable job.                         |
| `artifact_fetch`  | Read   | Fetch finished bytes.                           |
| `artifact_export` | Write  | Write a finished artifact to a path in scope.   |
| `artifact_cancel` | Read   | Cancel a queued or running job.                 |
