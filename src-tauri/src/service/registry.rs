//! Shared command contract for desktop, broker, and direct engine calls.
use super::*;
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Mutate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// File operation exposed to the caller. Managed workspace persistence is
/// implicit in mutations, including writes to the already linked project.
pub enum FileAccess {
    None,
    Read,
    Write,
    /// The step commands determine the requested file operations.
    Steps,
}

type Handler = dyn Fn(Target<'_>, Value) -> Result<Value, ToolError> + Send + Sync;

pub struct CommandSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub access: Access,
    pub meta: bool,
    pub files: FileAccess,
    pub params_schema: Value,
    pub result_schema: fn() -> Value,
    handler: Box<Handler>,
}

impl CommandSpec {
    pub(super) fn call(&self, target: Target<'_>, mut args: Value) -> Result<Value, ToolError> {
        self.validate(&args)?;
        let Some(id) = super::ops::take(&mut args)? else {
            self.check_revision(&target, &args)?;
            return (self.handler)(target, args);
        };
        let log = target.ops()?;
        let request = super::ops::request(self.name, &args);
        let begun = log.lock().map_err(|e| e.to_string())?.begin(&id, request)?;
        if let super::ops::Begin::Replay(result) = begun {
            return Ok(result);
        }
        let result = self
            .check_revision(&target, &args)
            .and_then(|()| (self.handler)(target, args));
        log.lock()
            .map_err(|e| e.to_string())?
            .finish(&id, result.as_ref().ok());
        result
    }

    /// A `revision_conflict` naming both revisions when an edit names a
    /// revision other than the current one. Previews (`apply` false or left
    /// out where the tool has it) do not edit, so their revision is not held.
    /// The handler checks again under the write lock.
    fn check_revision(&self, target: &Target<'_>, args: &Value) -> Result<(), ToolError> {
        let edits =
            self.params_schema["properties"].get("apply").is_none() || args["apply"] == true;
        match args["revision"].as_u64() {
            Some(expected) if self.access == Access::Mutate && edits => {
                super::revision_matches(target.revision()?, expected)
            }
            _ => Ok(()),
        }
    }

    fn validate(&self, args: &Value) -> Result<(), ToolError> {
        schema::check_schema(args, &self.params_schema, "arguments")?;
        if args.get("field_index").is_some() {
            let conflicts: Vec<_> = ["field", "field_x"]
                .into_iter()
                .filter(|key| args.get(key).is_some())
                .map(|key| format!("arguments.{key}"))
                .collect();
            if !conflicts.is_empty() {
                return Err(
                    schema::ArgError::conflicting("arguments.field_index", conflicts).into(),
                );
            }
        }
        if self.access == Access::Mutate && args["apply"] == true && args.get("revision").is_none()
        {
            return Err(schema::ArgError::missing("arguments.revision").into());
        }
        Ok(())
    }
}

fn command<
    P: DeserializeOwned + JsonSchema + 'static,
    R: Serialize + JsonSchema + 'static,
    E: Into<ToolError>,
>(
    name: &'static str,
    access: Access,
    files: FileAccess,
    description: &'static str,
    run: impl Fn(Target<'_>, P) -> Result<R, E> + Send + Sync + 'static,
) -> CommandSpec {
    CommandSpec {
        name,
        description,
        access,
        meta: false,
        files,
        params_schema: if access == Access::Mutate {
            schema::with_op_id(schema::derived::<P>())
        } else {
            schema::derived::<P>()
        },
        result_schema: schema::result::<R>,
        handler: Box::new(move |target, args| {
            let params = serde_json::from_value(args).map_err(|e| e.to_string())?;
            let result = run(target, params).map_err(Into::into)?;
            Ok(serde_json::to_value(result).map_err(|e| e.to_string())?)
        }),
    }
}

pub fn lookup(name: &str) -> Result<&'static CommandSpec, String> {
    find(name).map_err(String::from)
}

/// The tool named `name`, or an `unknown_tool` error naming it.
pub(super) fn find(name: &str) -> Result<&'static CommandSpec, ToolError> {
    registry()
        .iter()
        .find(|spec| spec.name == name)
        .ok_or_else(|| {
            ToolError::new(
                ErrorCode::UnknownTool,
                format!("Unknown tool {name}"),
                json!({ "tool": name }),
            )
        })
}

#[derive(Serialize, JsonSchema)]
pub(super) struct ToolDescription {
    name: &'static str,
    description: &'static str,
    #[serde(rename = "inputSchema")]
    input_schema: &'static Value,
}

pub(super) fn descriptions() -> Vec<ToolDescription> {
    registry()
        .iter()
        .map(|spec| ToolDescription {
            name: spec.name,
            description: spec.description,
            input_schema: &spec.params_schema,
        })
        .collect()
}

pub fn tools() -> Value {
    json!(descriptions())
}

pub fn validate_args(name: &str, args: &Value) -> Result<(), String> {
    Ok(check_args(name, args)?)
}

pub(super) fn check_args(name: &str, args: &Value) -> Result<(), ToolError> {
    find(name)?.validate(args)
}

pub(super) fn call(target: Target<'_>, name: &str, args: Value) -> Result<Value, String> {
    Ok(find(name)?.call(target, args)?)
}

pub(super) enum Target<'a> {
    Shared(&'a SharedWorkspace, Option<&'a ChangeNotifier>),
    Workspace(&'a mut Workspace),
    Engine(&'a mut Engine),
}

pub(super) enum Store<'a> {
    Workspace(&'a mut Workspace),
    Engine(&'a mut Engine),
}

impl<'a> Store<'a> {
    pub(super) fn engine(self) -> Result<&'a mut Engine, String> {
        match self {
            Self::Workspace(w) => w.engine_mut(),
            Self::Engine(e) => Ok(e),
        }
    }
    pub fn workspace(self, name: &str) -> Result<&'a mut Workspace, String> {
        match self {
            Self::Workspace(w) => Ok(w),
            Self::Engine(_) => Err(format!("Unknown tool {name}")),
        }
    }
}

impl Target<'_> {
    /// The workspace revision, in recovery too.
    pub fn revision(&self) -> Result<u64, String> {
        Ok(match self {
            Self::Shared(shared, _) => shared.read().map_err(|e| e.to_string())?.revision(),
            Self::Workspace(w) => w.revision(),
            Self::Engine(e) => e.revision,
        })
    }

    // Shared dispatch permits standalone bench previews even during recovery.
    // Direct Workspace calls have always required a ready engine for optical tools.
    pub fn standalone(&self) -> Result<(), String> {
        if let Self::Workspace(w) = self {
            w.engine()?;
        }
        Ok(())
    }

    pub fn read<R>(&self, f: impl FnOnce(&Engine) -> Result<R, String>) -> Result<R, String> {
        match self {
            Self::Shared(shared, _) => f(shared.read().map_err(|e| e.to_string())?.engine()?),
            Self::Workspace(w) => f(w.engine()?),
            Self::Engine(e) => f(e),
        }
    }

    /// The session's log of `op_id` operations. Steps inside a batch share
    /// the batch's fate, so only the batch itself carries an id.
    fn ops(&self) -> Result<super::ops::Shared, String> {
        match self {
            Self::Shared(shared, _) => Ok(shared.read().map_err(|e| e.to_string())?.ops()),
            Self::Workspace(w) => Ok(w.ops()),
            Self::Engine(e) if e.batch.is_some() => {
                Err("op_id belongs on the batch, not on its steps".into())
            }
            Self::Engine(e) => Ok(e.ops.clone()),
        }
    }

    /// The workspace file and the session's artifact store. Artifacts belong
    /// to a workspace session, so batches (which run on the bare engine)
    /// cannot reach them.
    pub(super) fn artifacts(
        &self,
        name: &str,
    ) -> Result<(PathBuf, super::artifacts::Shared), String> {
        match self {
            Self::Shared(shared, _) => {
                let w = shared.read().map_err(|e| e.to_string())?;
                Ok((w.file().to_path_buf(), w.artifacts()))
            }
            Self::Workspace(w) => Ok((w.file().to_path_buf(), w.artifacts())),
            Self::Engine(_) => Err(format!("{name} is not allowed inside a batch")),
        }
    }

    // Clone under the shared lock, then release it before optical computation.
    pub fn system<R>(
        &self,
        f: impl FnOnce(&System, u64) -> Result<R, String>,
    ) -> Result<R, String> {
        match self {
            Self::Shared(_, _) => {
                let (system, revision) = self.read(|e| Ok((e.system.clone(), e.revision)))?;
                f(&system, revision)
            }
            _ => self.read(|e| f(&e.system, e.revision)),
        }
    }

    pub fn write<R>(self, f: impl FnOnce(Store<'_>) -> Result<R, String>) -> Result<R, String> {
        Ok(self.write_with(|store| Ok(f(store)?))?)
    }

    /// `write` for a closure whose errors carry a code and fields.
    pub fn write_with<R>(
        self,
        f: impl FnOnce(Store<'_>) -> Result<R, ToolError>,
    ) -> Result<R, ToolError> {
        match self {
            Self::Engine(e) => f(Store::Engine(e)),
            Self::Workspace(w) => f(Store::Workspace(w)),
            Self::Shared(shared, notify) => {
                let mut guard = shared.write().map_err(|e| e.to_string())?;
                let before = guard.revision();
                let result = f(Store::Workspace(&mut guard))?;
                let after = guard.revision();
                drop(guard);
                if let Some(notify) = notify.filter(|_| before != after) {
                    notify(after);
                }
                Ok(result)
            }
        }
    }

    pub fn edit<R>(
        self,
        revision: u64,
        f: impl FnOnce(&mut Engine) -> Result<R, String>,
    ) -> Result<R, String> {
        self.write(|store| {
            let engine = store.engine()?;
            engine.check_revision(revision)?;
            f(engine)
        })
    }
}

macro_rules! tool {
    (Meta, $handler:ident, $access:ident, $files:ident, $description:literal) => {
        CommandSpec {
            meta: true,
            ..tool!($handler, $access, $files, $description)
        }
    };
    ($handler:ident, Read, $files:ident, $description:literal) => {
        command(
            stringify!($handler),
            Access::Read,
            FileAccess::$files,
            $description,
            |target, params| commands::$handler(&target, params),
        )
    };
    ($handler:ident, Mutate, $files:ident, $description:literal) => {
        command(
            stringify!($handler),
            Access::Mutate,
            FileAccess::$files,
            $description,
            commands::$handler,
        )
    };
}

pub fn registry() -> &'static [CommandSpec] {
    static TOOLS: LazyLock<Vec<CommandSpec>> = LazyLock::new(|| {
        vec![
            tool!(
                Meta,
                batch,
                Mutate,
                Steps,
                "Run ordered optical commands under one workspace lock. Supply an optional starting revision. Mutations inherit the current step revision. Stop at the first error; rollback defaults to true. History, workspace control, capabilities, artifact and nested batch commands are excluded."
            ),
            tool!(
                bench_get,
                Read,
                None,
                "Read the saved free-space laser bench and shared project revision. Table XY; Z height; mm; rotations [roll,pitch,yaw] in degrees."
            ),
            tool!(
                bench_example,
                Read,
                None,
                "Get a read-only two-arm laser bench example. Nothing is saved until bench_set or system_set."
            ),
            tool!(
                bench_set,
                Mutate,
                None,
                "Atomically save a free-space bench at the current shared project revision. Stage members use fixed reference poses and translate along a unit table-frame axis by position_mm + pzt.value_um/1000. Set travel in mm and the optional PZT range in um. Staged benches return a fresh trace. Other elements with omitted or null rotation require bench_auto_aim before saving. Branches use output from, input to, and optional intermediate output selections via."
            ),
            tool!(
                bench_trace,
                Read,
                None,
                "Trace the saved bench or supplied draft without writing. Nearest surface/mount hits, optional intended port connections, ideal thin lenses and lens_group instances of the current prescription, bounded ray trees and complete power accounting. A lens_group position is its first vertex; local +X is prescription +Z. Groups require forward refractive positive-gap prescriptions with air at both boundaries; their scalar transmittance is applied once. Splitters may set index for polarization-averaged Fresnel splitting; mirrors and splitters may carry a thin-film coating stack. Mirrors, splitters and thin lenses may scatter (lambertian or ABg) into deterministic hemisphere samples; scattered power leaves the specular child. Group ghosts enumerate internal Fresnel bounces (0-2) per surface; shares beyond the bounce budget are truncated to conserve power, and ghost segments skip internal obstruction checks. Detectors with pixels record irradiance maps. Physical segments record ports, media, wavelength and OPL and link to their preceding segment by index. Named branches aggregate on-axis specular paths between their declared ports. Jones polarization drives waveplates, polarizers and PBS outputs. Curved mirrors use a paraxial focusing reflection. The geometric ledger adds branch powers incoherently."
            ),
            tool!(
                bench_assembly,
                Read,
                None,
                "Read assembly coordinates, surface normals, holes/offsets, mounts, BOM and clearance diagnostics from the saved bench or supplied draft. Missing hardware is unresolved. No writes."
            ),
            tool!(
                bench_catalog,
                Read,
                None,
                "Search representative lab optics and mounting assemblies. Includes model parameters, clamping metadata and approximate planning prices."
            ),
            tool!(
                bench_template,
                Mutate,
                None,
                "Preview a mounted lab bench template. Set apply=true with the current revision to save it as the project bench."
            ),
            tool!(
                bench_auto_aim,
                Mutate,
                None,
                "Solve omitted or null rotations and rotations with aim_rotation=true. Stage rotations are fixed; source directions are adjustable with aim_direction=true. Align two incident branches at each combiner using a shared reflected/transmitted output. Both separation measures must be below 1e-6 in mm and mrad. Residuals are relative to the first incoming branch. On conflict, return ok=false, the input ports, and the original bench. Optional hole snapping and uniform Z move elements outside stages. Set apply=true with the current revision to save a successful result."
            ),
            tool!(
                bench_solve_lens,
                Mutate,
                None,
                "Solve a bench lens or curved mirror position along the incident beam axis to collimate an incoming dual-axis Gaussian beam (mode=collimate, far or near branch) or place its waist on a target element or axial distance (mode=focus_at). Uses effective dispersive focal length when lens dispersion is declared; flags approximate fallback when no exact positive solution exists. Set apply=true with the current revision to save the solved bench."
            ),
            tool!(
                bench_wavelength_sweep,
                Read,
                None,
                "Sweep one bench source across a wavelength interval (2-241 samples) in parallel, returning per-wavelength footprints, centroid walk-off, slit transmission, beam f/#, clearance margin, center-ray polylines and full-band min/max summaries."
            ),
            tool!(
                bench_lab_check,
                Read,
                None,
                "Read the delay stages (position_mm, optional pzt_um), named branch paths (opl_mm, stage_ids, drawing color shared with bench_drawing), assertions and lab diagnostics for one project revision. Checks optical terminations, Gaussian aperture clearance, mount collisions and hole access. Evaluate equal_opl as the first named branch minus the second in mm or um, each counted from the last segment the arms share, or from the launches of two sources of one coherence group (assumed in phase). Evaluate colinear at a common splitter, returning spot separation in mm and output angular separation in mrad. The assertion unit selects which measure is compared with target and tolerance. Recommends dump positions for escaped beams. A bench with pending inputs (placeholder parameters awaiting the user's value, each reported as a pending_input warning) or indeterminate assertions (whose value's basis, a bound or an estimate, cannot decide the target; each reported as an assertion_indeterminate warning) does not pass. Set require_pass=true to fail the command when the check reports errors, pending inputs or indeterminate assertions."
            ),
            tool!(
                bench_drawing,
                Read,
                None,
                "Read the plan-view bench drawing shared by the SVG blueprint and the GUI 2D view, in table millimetres. Returns the table origin, size and hole pitch, ruler ticks, zone outlines, stage outlines with travel axes, one schematic symbol per element and source (stroke polylines with body, fill, face and hatch roles), beam segments coloured per named branch with direction arrows, dashed off the base layer with their height layer, periscope rises, labels placed clear of symbols, beams and each other (overlaps counts any remaining conflicts, leader set when the label sits away from its target), bench annotations, assertion pass/fail marks and the legend. text_mm sets the label height (default 4)."
            ),
            tool!(
                bench_field,
                Read,
                None,
                "Read the transverse complex field at the end of one named branch, or the superposed field of every named branch ending at one input port. Sources need field sampling (grid, pitch_um, profile, waist_um) and a polarization. Each arm launches that field, propagates it by the band-limited angular spectrum through its traced flights, applies clear apertures, region outlines, thin lens and curved mirror quadratic phases and element actions (mask, SLM, tip_tilt, rotating ground glass), and scales by the traced power and Jones vector, so ND filters, splitters and coatings act through the trace. Arms of one source, or of sources sharing a coherence group, interfere with a Gaussian coherence-length factor. Returns power, near-field centroid, far-field centroid in mrad, mean phase, speckle contrast averaged over ground-glass realizations, per-arm readings, pair coherence and correlation, sampling warnings (window edge power and band limit), and optional block-averaged intensity and phase arrays. A lens group clips at its entry aperture and acts through the prescription's paraxial ABCD matrix (rotationally symmetric prescriptions, one on-axis direct pass); boundaries are periodic."
            ),
            tool!(
                bench_readout,
                Read,
                None,
                "Read a detector's modal camera readout. The detector's readout lists ROI ports ([y, z, width, height] mm on the detector face), a mode basis (hermite_gauss [m, n], laguerre_gauss [p, l] or custom Hermite-Gauss superpositions, waist_um, power or amplitude normalization) and balanced pairs (plus, minus, real or imag quadrature, grouped by signal). Every named branch ending at the detector feeds each port whose ROI it lights; each port maps its arms, with their spatial carriers, onto the detector face, superposes them coherently as in bench_field and projects the field inside the ROI on the modes centred on the ROI along the detector-local y and z axes. Errors ask for a finer pitch_um when a carrier or the mode basis is under-sampled. Returns per-port ROI power and mode intensities and fractions, and per-signal balanced real and imaginary differences of the ROI powers and of each mode, with the revision."
            ),
            tool!(
                bench_network,
                Read,
                None,
                "Export the bench at one wavelength as a linear optical network: the complex transfer matrix T[out][in] in sqrt(W) amplitude from each source's H and V launch polarization to each polarized spatial mode on the detector faces. The bench is traced with every source launched H and then V; every chief ray detected on a detector is one path, phased by 2 pi OPL / lambda, plate and reflection phases and its traced Jones vector and power. Beams on one detector whose Gaussian overlap is 1 share a mode and add; distinct modes are separate outputs. Returns the stated conventions (time factor, phase sign, bases, reference planes, reflection phase model, mode identity), rounding resolution, inputs, outputs, the matrix, per-path ports, OPL, group delay and Jones blocks, pairwise OPL and delay differences of paths into one output, the coherent phase basis, and a SHA-256 hash of the document. Without a single wavelength, or with a cavity, budget-cut light, partial mode overlap, an element behind an output plane, or paths into one output differing in thin elements whose phase is not modelled, complete is false, issues names the cause and elements, and no matrix is given."
            ),
            tool!(
                result_freshness,
                Read,
                None,
                "Check whether a bench report or artifact still matches the project: pass the `input_hashes` it returned (and the draft bench it was computed from, if any). Reports which parts changed: physical inputs, assertion targets, computation budget or the engine's numerical tolerances."
            ),
            tool!(
                bench_alignment_guide,
                Read,
                None,
                "Read ordered installation steps, expected beam radii, and quarter-turn screw and spot-shift estimates."
            ),
            tool!(
                bench_export_blueprint,
                Read,
                None,
                "Return a lab blueprint or alignment SOP with its filename, MIME type and content: text, or base64 with encoding base64 for pdf and png. SVG and PDF share one millimetre drawing; the PDF page is its physical size, so printing at 100% keeps hole pitch and rulers 1:1. PNG is rasterised at px_per_mm (default 4). The drawing shows the project revision, stage readings, branch OPL, assertion results and highlighted stage-controlled arms. Format layout3d returns a shaded axonometric 3-D layout SVG (A3) with solid parts, sampled ray bundles, scale bar and axis triad; options beside format choose the view (azimuth/elevation, zoom and pan as the workbench 3D mode, or preset iso, top, side), rays_per_source, color_by branch, wavelength or field, background, optional table, holes and mounts, stroke, thickness_mm and lens_shape; with pdf or png, any of them (or layout3d true) delivers that layout instead of the plan. DXF (R12, table millimetres) carries the plan's element symbols with faces and hatching on their own layers, branch-coloured beams with arrows, zones, stages, periscopes and placed labels; STL meshes the 3-D layout's solids with the table and mounts in the table frame. Prefer artifact_start for pdf and png."
            ),
            tool!(
                Meta,
                artifact_start,
                Read,
                None,
                "Start generating a deliverable on a background thread and return its id at once. kind blueprint takes the bench blueprint formats of bench_export_blueprint; params.bench optionally supplies an unsaved bench draft; params.px_per_mm sets the png resolution; params also takes the 3-D layout options of bench_export_blueprint. Poll artifact_status, then artifact_fetch or artifact_export. Artifacts live for this session only: one may hold 16 MB, and the oldest finished ones are evicted once all exceed 64 MB."
            ),
            tool!(
                Meta,
                artifact_status,
                Read,
                None,
                "Read an artifact job: queued, running, done, failed (with error) or cancelled, the project revision it was generated from, and when done its filename, MIME type and byte size."
            ),
            tool!(
                Meta,
                artifact_fetch,
                Read,
                None,
                "Return a finished artifact's bytes. Over MCP an image arrives as image content and other files as an embedded resource (text, or base64 blob for binary data); the app receives base64 data with filename and MIME type."
            ),
            tool!(
                Meta,
                artifact_export,
                Read,
                Write,
                "Write a finished artifact to a file path that includes its extension. Relative paths resolve inside the workspace projects directory; the parent directory must exist, and an existing file is replaced atomically."
            ),
            tool!(
                Meta,
                artifact_cancel,
                Read,
                None,
                "Cancel a queued or running artifact; its result is discarded."
            ),
            tool!(
                Meta,
                workspace_status,
                Read,
                None,
                "Read the workspace state before requesting optical data. A recovery state is connected but has no active optical system."
            ),
            tool!(
                Meta,
                workspace_retry,
                Mutate,
                Read,
                "While recovery is active, reread a user-repaired saved file under the current workspace lease. A missing or invalid file stays in recovery. Requires its current recovery revision."
            ),
            tool!(
                Meta,
                workspace_recover,
                Mutate,
                Write,
                "While recovery is active, validate a chosen native/Geopter/ZMX project or create a new system. Preserve the original file before installing the chosen system; reject changed disk contents and stale recovery revisions. No optical tool can write through recovery."
            ),
            tool!(
                system_get,
                Read,
                None,
                "Read the entire current optical prescription and revision"
            ),
            tool!(
                system_set,
                Mutate,
                None,
                "Atomically save the complete prescription; revision must match system_get"
            ),
            tool!(
                system_validate,
                Read,
                None,
                "Validate a complete prescription without changing the workspace"
            ),
            tool!(
                system_resolved,
                Read,
                None,
                "Read the prescription with the active configuration's overrides applied: the exact system every analysis tool evaluates. Read-only; authoring fields stay on system_get"
            ),
            tool!(
                configuration_activate,
                Mutate,
                None,
                "Select the active multi-configuration by zero-based index and save atomically. All analysis tools then evaluate that configuration. Requires the current revision"
            ),
            tool!(
                surface_edit,
                Read,
                None,
                "Stage inserted or removed internal surface rows in a supplied draft without saving, solving or tracing. Zero-based before may equal the row count (before Image). Remaps stop and retained gap references; rejects deletion of gaps referenced by retained solves. Returns the transformed system, old_to_new indices, inserted indices and stop_reassigned."
            ),
            tool!(
                design_summary,
                Read,
                None,
                "High-density optical summary returning first-order metrics, polychromatic per-field RMS spot radii, distortion, axial color, and minimum center/edge thicknesses in one call."
            ),
            tool!(
                optimize,
                Mutate,
                None,
                "Run the native Damped Least Squares (Levenberg-Marquardt) sequential optical optimizer over chosen variables (radius, thickness, conic, asphere, model glass, tilt/decenter, configuration overrides) and merit function operands (RMS spot, wavefront, EFL, BFL, F/#, track, center/edge thickness, distortion, color, chief ray angle, ray intercept). Set apply=true with the current revision to commit the optimized system atomically; otherwise returns a dry-run preview."
            ),
            tool!(
                tolerance_sensitivity,
                Read,
                None,
                "Evaluate per-operand plus/minus tolerance sensitivities (radius, thickness, decenter, tilt, index, Abbe, element decenter/tilt) with optional autofocus compensation, sorted by worst offenders plus RSS estimate."
            ),
            tool!(
                tolerance_monte_carlo,
                Read,
                None,
                "Run parallel seeded Monte Carlo tolerance trials with optional autofocus compensator, returning distribution statistics (mean, std_dev, min/max, p50/p80/p90/p95/p98), pass yield rate, compensator stroke range, and histogram."
            ),
            tool!(
                Meta,
                history_list,
                Read,
                None,
                "List the in-memory revision history snapshots of the current workspace, including undo/redo availability."
            ),
            tool!(
                Meta,
                history_undo,
                Mutate,
                None,
                "Undo the latest workspace mutation by restoring the previous prescription and project link. Requires the current revision."
            ),
            tool!(
                Meta,
                history_redo,
                Mutate,
                None,
                "Redo a previously undone workspace mutation atomically. Requires the current revision."
            ),
            tool!(
                Meta,
                history_restore,
                Mutate,
                None,
                "Restore a historical prescription and project link by its zero-based index from history_list. The restore is undoable and requires the current revision."
            ),
            tool!(
                Meta,
                history_compare,
                Read,
                None,
                "Compare two revision history snapshots (default: previous vs current), returning optical metric deltas (EFL, BFL, F/#, RMS spot) and per-surface prescription diffs."
            ),
            tool!(
                project_list,
                Read,
                Read,
                "List the active linked project file, saved projects in the workspace projects directory, and recent project paths."
            ),
            tool!(
                project_open,
                Mutate,
                Read,
                "Open a native Hissabeth JSON or ZMX project file from disk, validate it, link native JSON files for subsequent saves, and update recent projects. Requires the current revision."
            ),
            tool!(
                project_save_as,
                Mutate,
                Write,
                "Atomically save the current prescription as Hissabeth JSON and link future saves to it. Relative paths resolve inside the workspace projects directory. Use project_export for ZMX. Requires the current revision."
            ),
            tool!(
                materials_list,
                Read,
                None,
                "List qualified product_catalog keys for installed vendor and project glass catalogs"
            ),
            tool!(
                catalog_list,
                Read,
                None,
                "Report each vendor glass catalog with its install status, page and direct link. Vendor catalogs are not bundled; the user installs them in the desktop Glass Catalogs window. This engine cannot download them; catalog_import adds AGF text to the project instead"
            ),
            tool!(
                material_search,
                Read,
                None,
                "Search catalog metadata; wavelengths in metadata are micrometers"
            ),
            tool!(
                material_index,
                Read,
                None,
                "Compute refractive index at wavelength nm with environmental corrections"
            ),
            tool!(
                air_index,
                Read,
                None,
                "Compute absolute air index from wavelength nm, temperature C and pressure Pa"
            ),
            tool!(
                catalog_import,
                Mutate,
                None,
                "Parse an AGF catalog and replace that named project catalog, preserving all other catalogs"
            ),
            tool!(
                layout,
                Read,
                None,
                "Get global 3D ray paths for stored fields, including explicit trace rejection reasons"
            ),
            tool!(
                trace_inspect,
                Read,
                None,
                "Inspect a normalized pupil ray or a finite source XY / (dx/dz,dy/dz) launch with positive initial z direction; return partial paths and physical failures. Pupil rays use saved mapping and vignetting; object rays use the actual curved source without pupil aiming."
            ),
            tool!(
                paraxial_trace,
                Read,
                None,
                "Per-vertex linearized axial and stored-field chief ray tables in global x/y; signed reduced angles include centered reflections. No aperture clipping. The image row uses its vertex plane."
            ),
            tool!(
                field_curvature,
                Read,
                None,
                "Continuous radial field sweep of analytic sagittal/tangential chief-ray foci for every stored wavelength, including zero weights and duplicates. Default endpoint is +Y at the maximum stored field radius; optional field_end selects a 2D slice. Shifts reference the stored image vertex; retain per-branch failures."
            ),
            tool!(
                prescription_report,
                Read,
                None,
                "Assemble selected saved-prescription sections as structured tables and the same canonical text. Includes endpoints, first-order/cardinal quantities, actual media, signed gaps, profiles and gap relations. Per-cell errors preserve other data; no sections returns header only. Does not mutate the system."
            ),
            tool!(
                paraxial,
                Read,
                None,
                "Compute first-order matrix, focal lengths, image conjugate, magnification and pupils. Afocal systems retain defined quantities; absent finite focal lengths, image conjugate and working F-number are null."
            ),
            tool!(
                trace_ray,
                Read,
                None,
                "Trace x/y in pupil mm, normalized by the wavelength's paraxial entrance-pupil radius using the saved pupil mapping; stored field_index or arbitrary field/field_x"
            ),
            tool!(
                spot_diagram,
                Read,
                None,
                "Trace a grid or hexapolar pupil quadrature; report area-weighted centroid/RMS, geometric radius and rejected-ray counts"
            ),
            tool!(
                polychromatic_spot,
                Read,
                None,
                "Area- and spectrum-weighted spot diagram for positive-weight wavelengths, retaining lateral color and sampled transmission"
            ),
            tool!(
                geometric_mtf,
                Read,
                None,
                "Geometric MTF from a complex OTF sum over weighted real intercepts on one physical frequency grid; selected or weighted wavelengths"
            ),
            tool!(
                ray_fan,
                Read,
                None,
                "Field-local tangential/sagittal transverse ray aberrations relative to chief ray in mm"
            ),
            tool!(
                opd_fan,
                Read,
                None,
                "Field-local tangential/sagittal optical path difference relative to chief reference sphere, in waves"
            ),
            tool!(
                longitudinal_aberration,
                Read,
                None,
                "Longitudinal spherical aberration as axis intercept versus pupil radius"
            ),
            tool!(
                spherochromatism,
                Read,
                None,
                "Longitudinal spherical aberration for every stored wavelength"
            ),
            tool!(
                astigmatism,
                Read,
                None,
                "Differential sagittal/tangential focal positions about the chief ray"
            ),
            tool!(
                distortion,
                Read,
                None,
                "Actual chief image intercept relative to the paraxial chief intercept at the stored image plane"
            ),
            tool!(
                wavefront,
                Read,
                None,
                "Masked pupil wavefront map, RMS and peak-to-valley in waves"
            ),
            tool!(
                diffraction_psf,
                Read,
                None,
                "Unit-energy Fraunhofer diffraction intensity and sampled Strehl ratio; paraxial exit pupil mapping"
            ),
            tool!(
                diffraction_mtf,
                Read,
                None,
                "Field-local diffraction MTF from a complex OTF sum at common physical frequencies, with spectral/transmission weights and real-chief lateral color"
            ),
            tool!(
                encircled_energy,
                Read,
                None,
                "Geometric encircled energy about the transmitted-ray centroid"
            ),
            tool!(
                wavefront_zernike,
                Read,
                None,
                "Least-squares Noll Zernike decomposition of the traced pupil wavefront; unit-RMS disk normalization, coefficients in waves"
            ),
            tool!(
                huygens_psf,
                Read,
                None,
                "Unit-energy PSF from a direct Huygens-Fresnel sum over traced pupil samples at arbitrary image sampling; paraxial exit pupil mapping"
            ),
            tool!(
                huygens_mtf,
                Read,
                None,
                "Field-local diffraction MTF from the direct Huygens PSF with the same complex OTF composition as the FFT path"
            ),
            tool!(
                gaussian_beam,
                Read,
                None,
                "Paraxial Gaussian beam q-parameter propagation through the reduced system matrix: per-surface 1/e^2 radii plus image-plane waist, curvature, Rayleigh range and divergence. Input waist_z is the global z of the input waist (first vertex at 0). Unclipped, unaberrated, on-axis"
            ),
            tool!(
                fiber_coupling,
                Read,
                None,
                "Gaussian overlap coupling efficiency at the stored image plane from the propagated beam into a flat-phase fiber mode of given mode field diameter; also reports the optimum MFD and its efficiency. No offsets, tilt or aberration"
            ),
            tool!(
                gaussian_sweep,
                Read,
                None,
                "Sweep paraxial Gaussian beam propagation (and optional fiber coupling, ideal slit transmission and acceptance-cone f/# match) across a wavelength interval, returning sampled points and full-band min/max summaries."
            ),
            tool!(
                chromatic_focus,
                Read,
                None,
                "Paraxial image focus shift across a wavelength interval"
            ),
            tool!(
                surface_sag,
                Read,
                None,
                "Evaluate radial sag and its first derivative, including even and odd terms"
            ),
            tool!(
                autofocus,
                Mutate,
                None,
                "Set final image distance to the finite or infinite conjugate paraxial focus"
            ),
            tool!(
                solve,
                Mutate,
                None,
                "Store a persistent gap solve and recalculate all constraints atomically. Fixed removes the relationship and retains thickness. Indices are zero-based; overall length sums the half-open gap interval [first,last)"
            ),
            tool!(
                solve_recalculate,
                Mutate,
                None,
                "Recalculate all saved gap constraints atomically and return their definitions and resolved thicknesses"
            ),
            tool!(
                aperture_report,
                Read,
                None,
                "Reference-wavelength drawing envelopes from chief and four field-local pupil rim rays, ignoring physical clipping; includes reached prefixes and geometric failures"
            ),
            tool!(
                vignetting_update,
                Mutate,
                None,
                "Compute four global-axis aperture boundaries per field, store directional vignetting factors, and resolve gap constraints atomically at the reference wavelength"
            ),
            tool!(
                project_new,
                Mutate,
                None,
                "Replace the saved project with a minimum blank prescription: one plane air stop, unclipped plane endpoints, infinity source, one on-axis field, d-line and a 10 mm entrance pupil. Clears prior project data. Requires the current revision; creation is atomic and resolves the new model before saving."
            ),
            tool!(
                project_import,
                Mutate,
                None,
                "Import native or Geopter project text and atomically replace current prescription"
            ),
            tool!(
                project_export,
                Read,
                None,
                "Export the current prescription as native or Geopter JSON text"
            ),
            tool!(
                Meta,
                capabilities,
                Read,
                None,
                "Describe all implemented tools and physical scope"
            ),
        ]
    });
    &TOOLS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registered_commands_have_unique_names_serializable_contracts_and_access_levels() {
        let mut names = HashSet::new();
        for spec in registry() {
            assert!(names.insert(spec.name), "Duplicate command {}", spec.name);
            assert!(std::ptr::eq(lookup(spec.name).unwrap(), spec));
            let schema: Value =
                serde_json::from_slice(&serde_json::to_vec(&spec.params_schema).unwrap()).unwrap();
            let result = (spec.result_schema)();
            assert!(result.is_object(), "{}", spec.name);
            assert!(serde_json::to_vec(&result).is_ok());
            assert_eq!(schema["type"], "object", "{}", spec.name);
            // Every existing mutation participates in the workspace revision protocol.
            assert_eq!(
                spec.access == Access::Mutate,
                schema["properties"].get("revision").is_some(),
                "{}",
                spec.name
            );
            let files = match spec.name {
                "batch" => FileAccess::Steps,
                "project_list" | "project_open" | "workspace_retry" => FileAccess::Read,
                "project_save_as" | "workspace_recover" | "artifact_export" => FileAccess::Write,
                _ => FileAccess::None,
            };
            assert_eq!(spec.files, files, "{}", spec.name);
        }
    }

    #[test]
    fn registry_preserves_mcp_argument_errors() {
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::open(dir.path().join("system.json")).unwrap();
        for (name, args, error) in [
            ("missing_tool", json!({}), "Unknown tool missing_tool"),
            (
                "air_index",
                json!({"wavelength":500,"extra":1}),
                "Unknown argument arguments.extra",
            ),
            (
                "air_index",
                json!({"wavelength":"500"}),
                "Invalid type at arguments.wavelength",
            ),
            (
                "air_index",
                json!({"wavelength":99}),
                "Value outside range at arguments.wavelength",
            ),
            (
                "bench_template",
                json!({"apply":true,"name":"michelson"}),
                "Missing arguments.revision",
            ),
        ] {
            assert_eq!(validate_args(name, &args).unwrap_err(), error);
            let response = rpc(
                json!({"id":1, "method":"tools/call","params":{"name":name,"arguments":args}}),
                &mut workspace,
            )
            .unwrap();
            assert_eq!(response["result"]["isError"], true);
            assert_eq!(response["result"]["content"][0]["text"], error);
        }
    }

    /// A repository file, read from the workspace root above this crate.
    fn repo_file(path: &str) -> String {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(path);
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
    }

    /// Every `…` span in `text`.
    fn backticks(text: &str) -> Vec<&str> {
        let mut spans = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('`') else { break };
            spans.push(&after[..close]);
            rest = &after[close + 1..];
        }
        spans
    }

    /// Identifiers the agent instructions use that are arguments, kinds,
    /// formats or warning codes rather than tool names.
    const NOT_TOOLS: [&str; 9] = [
        "op_id",
        "input_hashes",
        "pending_input",
        "lens_group",
        "hidden_line",
        "layout3d",
        "field_index",
        "element_id",
        "modal_hybrid",
    ];

    fn assert_names_are_tools(text: &str) {
        let registered: HashSet<&str> = registry().iter().map(|spec| spec.name).collect();
        for token in
            text.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        {
            if !token.contains('_') || token.is_empty() {
                continue;
            }
            assert!(
                registered.contains(token) || NOT_TOOLS.contains(&token),
                "agent instructions name `{token}`, which is neither a tool nor a known argument/kind"
            );
        }
    }

    #[test]
    fn tool_catalog_matches_registry() {
        let registered: HashSet<&str> = registry().iter().map(|spec| spec.name).collect();

        let en = repo_file("site/en/reference/tools.md");
        let documented: std::collections::BTreeSet<String> = backticks(&en)
            .into_iter()
            .map(str::to_string)
            // Non-tool spans in this page: access labels and an argument example.
            .filter(|token| !["Read", "Write", "apply", "apply: true"].contains(&token.as_str()))
            .collect();

        let missing: Vec<_> = registered
            .iter()
            .filter(|name| !documented.contains(**name))
            .collect();
        let stale: Vec<_> = documented
            .iter()
            .filter(|token| !registered.contains(token.as_str()))
            .collect();
        assert!(
            missing.is_empty() && stale.is_empty(),
            "tools.md drifted from registry(): missing {missing:?}, not tools {stale:?}"
        );

        // The zh page must name every tool; only the prose is translated.
        let zh = repo_file("site/zh/reference/tools.md");
        for name in &registered {
            assert!(
                zh.contains(&format!("`{name}`")),
                "zh tools.md lost `{name}`"
            );
        }
    }

    #[test]
    fn bridge_instructions_name_registered_tools() {
        let bridge = repo_file("scripts/agent-bridge.ts");
        let start = bridge
            .find("const instructions")
            .expect("instructions const");
        let end = bridge[start..]
            .find(";\n")
            .expect("instructions terminator")
            + start;
        assert_names_are_tools(&bridge[start..end]);
    }
}
