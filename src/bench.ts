import { tr } from './i18n';
export type Vec3 = [number, number, number];
export const BENCH_KINDS = [
    'mirror',
    'curved_mirror',
    'lens',
    'lens_group',
    'splitter',
    'pbs',
    'waveplate',
    'polarizer',
    'detector',
    'aperture',
    'blocker',
] as const;
export type BenchKind = (typeof BENCH_KINDS)[number];
export type BenchPolarization =
    | { kind: 'unpolarized' }
    | { kind: 'horizontal' }
    | { kind: 'vertical' }
    | { kind: 'diagonal45' }
    | { kind: 'right_circular' }
    | { kind: 'left_circular' }
    | { kind: 'linear'; angle_deg: number };
export interface BenchMount {
    part: string;
    base_size: [number, number];
    height_range: [number, number];
}
export interface BenchCoating {
    layers: { index: number; thickness: number }[];
    substrate_index: number;
}
export type BenchScatter =
    | { model: 'lambertian'; fraction: number; rays: number }
    | { model: 'abg'; a: number; b: number; g: number; rays: number };
/** Sub-aperture shape in element-local [y, z] coordinates (mm). */
export type BenchRegionShape =
    | { kind: 'circle'; center: [number, number]; radius: number }
    | { kind: 'rect'; center: [number, number]; size: [number, number] };
/** Named active region: a mask hole (aperture) or a prism facet (mirror). */
export interface BenchRegion {
    port: string;
    shape: BenchRegionShape;
    /** Power fraction passed through the region, 0..1 (default 1). */
    transmittance?: number;
    /** Mirror facet normal in element-local coordinates (default [1, 0, 0]). */
    normal?: Vec3 | null;
}
export interface BenchElement {
    id: string;
    label: string;
    kind: BenchKind;
    position: Vec3;
    /** Angles [roll, pitch, yaw] in degrees. Null leaves the rotation unresolved. */
    rotation: Vec3 | null;
    /** Allow auto-aim to adjust numeric angles. Stage rotations are fixed. */
    aim_rotation?: boolean;
    aperture: number;
    body_radius: number;
    focal_length: number;
    reflectance: number;
    transmittance: number;
    mount: BenchMount | null;
    /** Splitter substrate index: Fresnel splitting replaces scalar R/T. */
    index?: number | null;
    /** Thin-film stack on a mirror or splitter face, replacing scalar R/T. */
    coating?: BenchCoating | null;
    /** Surface scatter on mirrors, splitters and thin lenses. */
    scatter?: BenchScatter | null;
    /** Lens group internal Fresnel ghost bounces (0-2). */
    ghosts?: number;
    /** Detector irradiance map resolution [columns, rows]. */
    pixels?: [number, number] | null;
    /** Waveplate retardance in waves (0.25 = QWP, 0.5 = HWP). */
    retardance_waves?: number | null;
    /** Waveplate fast axis or polarizer transmission axis (deg). */
    fast_axis_deg?: number | null;
    /** Extinction ratio for PBS / polarizer (default 1000). */
    extinction_ratio?: number | null;
    /** Kinematic mount screw pitch (turns per inch, e.g. 100). */
    screw_tpi?: number | null;
    /** Kinematic mount pivot lever arm (mm, e.g. 25.4). */
    lever_arm_mm?: number | null;
    /** Sub-apertures on apertures and mirrors; each region is an output port. First match wins. */
    regions?: BenchRegion[];
    /** Glass slab behind the element plane (apertures, splitters, PBS, waveplates, polarizers). */
    substrate?: BenchSubstrate | null;
    /** Lens cross-section on drawings; plano puts the flat face on the element's −X side. */
    lens_form?: 'symmetric' | 'plano' | null;
    /** Scalar phase on transmitted outputs: exactly one of radians or waves. */
    phase?: BenchPhasePlate | null;
    /** Declared splitter field phases (rad); without them π/2 on reflection, 0 on
     * transmission. The engine rejects a non-passive pair. */
    splitter_phase?: { reflected_rad: number; transmitted_rad: number } | null;
    /** Height layer ID. Its height fixes Z, except on periscope mirrors. */
    layer?: string | null;
    /** Field action on apertures and mirrors. Only `nd` changes traced power; the rest act in bench_field. */
    action?: BenchAction | null;
    /** Modal camera readout of a detector: ROI ports, a mode basis and balanced pairs. */
    readout?: BenchReadout | null;
    /** What the element does in the experiment, e.g. "reference_arm_mirror". Descriptive only. */
    role?: string | null;
    /** Free extension properties (at most 32), keyed like roles. Descriptive only. */
    metadata?: Record<string, BenchMetaValue>;
    /** Optional chromatic focal-length scaling on a thin lens. */
    dispersion?: BenchLensDispersion | null;
    /** Optional downstream acceptance cone f/# on a detector or aperture slit. */
    acceptance_f_number?: number | null;
}
export interface BenchLensDispersion {
    material: string;
    reference_wavelength_nm: number;
}
/** A flag, a finite number or text up to 256 characters. */
export type BenchMetaValue = boolean | number | string;
/** 1–64 lowercase letters, digits, `_`, `.` and `-`, starting with a letter or digit. */
export const META_KEY = /^[a-z0-9][a-z0-9_.-]{0,63}$/;
/** An inspector entry read as a flag, a finite number, or else text. */
export function metaValue(raw: string): BenchMetaValue {
    const text = raw.trim();
    if (text === 'true' || text === 'false') return text === 'true';
    const number = Number(text);
    return text !== '' && Number.isFinite(number) ? number : raw;
}
export interface BenchReadout {
    /** 1–16 ROIs: [y, z, width, height] in mm along the detector-local y and z axes. */
    ports: { id: string; roi: [number, number, number, number] }[];
    modes: {
        basis: 'hermite_gauss' | 'laguerre_gauss' | 'custom';
        /** [m, n] for Hermite–Gauss or [p, l] for Laguerre–Gauss; empty for custom. */
        indices?: [number, number][];
        /** Hermite–Gauss superpositions, normalised on use. */
        custom?: {
            label: string;
            terms: { hg: [number, number]; coefficient: [number, number] }[];
        }[];
        /** 1/e² intensity radius (um). */
        waist_um: number;
        normalization?: 'power' | 'amplitude';
    };
    /** plus − minus forms the real or imaginary part of `signal` (default "balanced"). */
    balanced_pairs?: {
        signal?: string;
        plus: string;
        minus: string;
        quadrature: 'real' | 'imag';
    }[];
}
export type BenchAction =
    | { kind: 'nd'; od: number }
    | {
          kind: 'mask';
          shape?: BenchRegionShape | null;
          /** Grey-level intensity rows from local +z downward, columns along +y. */
          matrix?: number[][] | null;
          pitch_um?: number | null;
          inside?: number;
          outside?: number;
      }
    | {
          kind: 'slm';
          /** [columns along +y, rows from +z downward]. */
          segments: [number, number];
          size_mm: [number, number];
          phases_rad: number[];
          tilts_mrad?: [number, number][];
      }
    | { kind: 'tip_tilt'; tilt_mrad: [number, number] }
    | { kind: 'rgg'; correlation_um: number; roughness_waves: number; seed: number };
export interface BenchCoherence {
    /** Sources sharing a group interfere with each other. */
    group: string;
    /** Gaussian coherence length (mm); omitted means fully coherent. */
    length_mm?: number | null;
}
export interface BenchFieldSampling {
    /** Powers of two in 8..256: [columns, rows]. */
    grid: [number, number];
    pitch_um: number;
    profile: 'gaussian' | 'flat';
    /** Gaussian 1/e amplitude radius or flat-top radius (um). */
    waist_um: number;
    /** Launch Jones vector [[re, im], [re, im]]; exclusive with the source polarization. */
    polarization?: [[number, number], [number, number]] | null;
}
export interface BenchSubstrate {
    material: string;
    thickness_mm: number;
    /** Back-face tilt about the local z axis (deg). */
    wedge_deg?: number | null;
    /** Required on splitters and PBS, forbidden elsewhere: face carrying the reflective coating. */
    coated_face?: 'front' | 'back' | null;
}
export interface BenchPhasePlate {
    radians?: number | null;
    waves?: number | null;
    at_wavelength_nm: number;
}
type DefaultedElementFields =
    | 'label'
    | 'rotation'
    | 'aperture'
    | 'body_radius'
    | 'focal_length'
    | 'reflectance'
    | 'transmittance'
    | 'mount';
export type BenchElementInput = Omit<BenchElement, DefaultedElementFields> & {
    [Field in DefaultedElementFields]?: BenchElement[Field] | null;
};
export interface BenchSource {
    id: string;
    position: Vec3;
    direction: Vec3;
    /** Explicitly permit auto-aim to adjust this launch direction. */
    aim_direction?: boolean;
    wavelength: number;
    power: number;
    beam_radius: number;
    /** 1/e² intensity radius (mm) weighting the sampled disk; omitted means flat-top. */
    gaussian_radius?: number | null;
    rings: number;
    waist?: number | null;
    waist_offset?: number | null;
    m2?: number | null;
    waist_v?: number | null;
    waist_offset_v?: number | null;
    m2_v?: number | null;
    polarization?: BenchPolarization | null;
    coherence?: BenchCoherence | null;
    /** Transverse field sampling read by bench_field. */
    field?: BenchFieldSampling | null;
    /** Optional wavelength sweep band [min_nm, max_nm] for tunable/broadband sources. */
    sweep_band_nm?: [number, number] | null;
}
export interface BenchConnection {
    from: string;
    port: string;
    to: string;
}
export interface BenchStagePose {
    position: Vec3;
    rotation: Vec3;
}
export interface BenchStage {
    id: string;
    members: string[];
    reference_pose: Record<string, BenchStagePose>;
    /** Unit direction in table X, Y and height coordinates. */
    axis: Vec3;
    travel: [number, number];
    position_mm: number;
    pzt?: { range_um: [number, number]; value_um: number } | null;
}
export interface BenchPort {
    element: string;
    port: string;
}
export interface BenchBranch {
    id: string;
    /** Output at which measurement begins. */
    from: BenchPort;
    /** Named input at which measurement ends. "in" is the generic input. */
    to: BenchPort;
    /** Ordered output selections at intermediate elements with multiple nominal continuations. */
    via?: BenchPort[];
    /** Drawing style: a #rrggbb colour in place of the palette colour, and dots along the branch's beams. */
    style?: { color?: string; dash?: boolean };
}
export type BenchAssertionUnit = 'mm' | 'um' | 'mrad' | 'fs' | 'rad' | 'count';
export interface BenchAssertion {
    id: string;
    /** parity: reflection count modulo 2 of a branch listed twice, or the parity difference of two branches (unit count, target 0 or 1); image_rotation: signed rotation of the first branch's image relative to the second (rad or mrad). */
    kind: 'equal_opl' | 'colinear' | 'dispersion' | 'parity' | 'image_rotation';
    /** Two distinct branch IDs. Equal OPL takes the first branch minus the second. */
    branches: [string, string];
    target: number;
    unit: BenchAssertionUnit;
    tolerance: number;
    /** Dispersion only: working band [λmin, λmax] in nm. */
    band_nm?: [number, number] | null;
    /** Dispersion only: phase (rad) or group_delay (fs). */
    quantity?: 'phase' | 'group_delay' | null;
}
export interface Bench {
    name: string;
    table_size: [number, number];
    hole_pitch: number;
    origin: Vec3;
    elements: BenchElement[];
    sources: BenchSource[];
    connections: BenchConnection[];
    stages?: BenchStage[];
    branches?: BenchBranch[];
    assertions?: BenchAssertion[];
    /** Named beam heights (table-frame Z, mm). */
    layers?: BenchLayer[];
    /** Mirror pairs carrying the beam between heights through a vertical leg. */
    periscopes?: BenchPeriscope[];
    /** Table areas in table-frame XY (mm). */
    zones?: BenchZone[];
    /** Folded sections, measured along the trace like branches. */
    folds?: BenchBranch[];
    /** Paraxial ABCD relays checked along branches. */
    relays?: BenchRelay[];
    /** Model notes placed on the drawing by element/source or named branch. */
    annotations?: BenchAnnotation[];
    /** Placeholder parameters awaiting the user's value (from a reference image). */
    pending?: BenchPendingInput[];
    /** Alignment recoverability: a misalignment to align away and a seeded Monte Carlo. */
    recovery?: BenchRecoverySpec;
    max_interactions: number;
    min_power: number;
}
/** A numeric parameter a pending input marks (mirrors bench.rs PendingField). */
export type BenchPendingField =
    | 'position_x'
    | 'position_y'
    | 'position_z'
    | 'aperture'
    | 'body_radius'
    | 'focal_length'
    | 'reflectance'
    | 'transmittance'
    | 'index'
    | 'retardance_waves'
    | 'fast_axis_deg'
    | 'extinction_ratio'
    | 'substrate_thickness_mm'
    | 'substrate_wedge_deg'
    | 'wavelength'
    | 'power'
    | 'beam_radius'
    | 'waist';
/**
 * Actuators are `<element>:pitch` / `:yaw` (mounts with screw_tpi, quarter
 * turns), `<stage>:position` (mm) and `<stage>:pzt` (µm).
 */
export interface BenchRecoverySpec {
    /** Physical setting minus knob reading, per actuator. */
    misalignment?: Record<string, number>;
    /** Actuators searched when the beam is lost (≤ 8; default every mount axis). */
    scan?: string[];
    monte_carlo?: {
        seed: number;
        samples: number;
        sigma_quarter_turns: number;
        sigma_stage_mm?: number;
        sigma_pzt_um?: number;
    };
}
/** Recoverability of the declared actuators from detector centroids and power. */
export interface BenchRecovery {
    centroid_sigma_mm: number;
    power_sigma: number;
    mount_stroke_mm: number;
    actuators: {
        id: string;
        unit: string;
        scale: number;
        travel: [number, number];
        nominal: number;
        difference: 'central' | 'forward' | 'backward' | 'none' | 'lost';
        hidden: number;
    }[];
    readouts: { id: string; unit: string; sigma: number; nominal: number }[];
    jacobian: number[][];
    singular_values: number[];
    rank: number;
    resolvable_rank: number;
    condition_number: number | null;
    observable_condition_number: number | null;
    unobservable: { singular_value: number; components: [string, number][] }[];
    unresolved: string[];
    simulation?: {
        misalignment: Record<string, number>;
        scan?: { actuators: string[]; steps: number[]; points: number; found: boolean };
        found: boolean;
        iterations: number;
        knobs: Record<string, number>;
        residual: Record<string, number>;
        readout_rms: number | null;
        saturated: string[];
    };
    monte_carlo?: {
        seed: number;
        samples: number;
        recovered: number;
        scanned: number;
        lost: number;
        residual: { id: string; rms: number; max_abs: number; saturated: number }[];
        readout_rms_p50: number | null;
        readout_rms_p90: number | null;
        readout_rms_max: number | null;
    };
}
/** A placeholder on an element or source the user still has to supply. */
export interface BenchPendingInput {
    target: string;
    field: BenchPendingField;
    note?: string;
}
export const PENDING_UNITS: Record<BenchPendingField, string> = {
    position_x: 'mm',
    position_y: 'mm',
    position_z: 'mm',
    aperture: 'mm',
    body_radius: 'mm',
    focal_length: 'mm',
    reflectance: '',
    transmittance: '',
    index: '',
    retardance_waves: 'waves',
    fast_axis_deg: 'deg',
    extinction_ratio: '',
    substrate_thickness_mm: 'mm',
    substrate_wedge_deg: 'deg',
    wavelength: 'nm',
    power: 'W',
    beam_radius: 'mm',
    waist: 'mm',
};
const AXES = { position_x: 0, position_y: 1, position_z: 2 } as const;
type Numbers = Record<string, number | null | undefined>;
/** The placeholder the bench holds for a pending input, if any. */
export function pendingValue(bench: Bench, input: BenchPendingInput): number | undefined {
    const item =
        bench.sources.find((s) => s.id === input.target) ??
        bench.elements.find((e) => e.id === input.target);
    if (!item) return undefined;
    if (input.field in AXES) return item.position[AXES[input.field as keyof typeof AXES]];
    if (input.field === 'substrate_thickness_mm' || input.field === 'substrate_wedge_deg') {
        const substrate = 'substrate' in item ? item.substrate : undefined;
        if (!substrate) return undefined;
        return input.field === 'substrate_thickness_mm'
            ? substrate.thickness_mm
            : (substrate.wedge_deg ?? 0);
    }
    return (item as unknown as Numbers)[input.field] ?? undefined;
}
/** The height layer that fixes a pending Z: the target's layer. Auto-aim
 * places every layer member at the layer height, periscope mirrors included. */
export function pendingLayer(bench: Bench, input: BenchPendingInput): BenchLayer | undefined {
    if (input.field !== 'position_z') return undefined;
    const element = bench.elements.find((e) => e.id === input.target);
    return element?.layer ? bench.layers?.find((layer) => layer.id === element.layer) : undefined;
}
/** Moves one coordinate of a source or element. A stage member's pose is its
 * reference pose moved along the stage, and saving recomputes it, so the
 * reference pose takes the change. */
function moveTo(
    bench: Bench,
    item: { id: string; position: Vec3 },
    axis: number,
    value: number,
): void {
    const pose = bench.stages?.find((stage) => stage.members.includes(item.id))?.reference_pose[
        item.id
    ];
    if (pose) pose.position[axis] += value - item.position[axis];
    item.position[axis] = value;
}
/** Sets the value of a pending input and drops the entry. Returns false when
 * the target or field no longer exists. */
export function supplyPending(bench: Bench, index: number, value: number): boolean {
    const input = bench.pending?.[index];
    if (!input || !Number.isFinite(value)) return false;
    const item =
        bench.sources.find((s) => s.id === input.target) ??
        bench.elements.find((e) => e.id === input.target);
    if (!item) return false;
    const layer = pendingLayer(bench, input);
    if (layer) {
        // A layer fixes the Z of its elements, so the confirmed height is the
        // layer's and moves all of them.
        layer.height_mm = value;
        for (const element of bench.elements)
            if (element.layer === layer.id) moveTo(bench, element, 2, value);
    } else if (input.field in AXES)
        moveTo(bench, item, AXES[input.field as keyof typeof AXES], value);
    else if (input.field === 'substrate_thickness_mm' || input.field === 'substrate_wedge_deg') {
        const substrate = 'substrate' in item ? item.substrate : undefined;
        if (!substrate) return false;
        if (input.field === 'substrate_thickness_mm') substrate.thickness_mm = value;
        else substrate.wedge_deg = value;
    } else (item as unknown as Numbers)[input.field] = value;
    bench.pending!.splice(index, 1);
    if (!bench.pending!.length) delete bench.pending;
    return true;
}
/** A drawing note: 1–256 characters on one element/source or one named branch. */
export interface BenchAnnotation {
    target: { element: string } | { branch: string };
    text: string;
}
export type BenchRelayCheckKind = 'conjugate' | 'magnification' | 'afocal' | 'strict_4f';
export interface BenchRelay {
    id: string;
    branch: string;
    /** Object plane before the branch's starting element (mm). */
    object_distance_mm?: number;
    /** Image plane after the branch's end element (mm). */
    image_distance_mm?: number;
    /** Aperture stop element (or source) on the branch; defaults to the first powered element. */
    pupil_stop?: string;
    /** Element at or after the stop the conjugate pupil is measured from; defaults to the branch end. */
    pupil_target?: string;
    /** `target` is used by magnification only; the other checks always target 0. */
    checks: { kind: BenchRelayCheckKind; target?: number; tolerance: number }[];
}
export interface BenchLayer {
    id: string;
    height_mm: number;
}
export interface BenchPeriscope {
    id: string;
    /** Lower mirror: turns the beam vertical. */
    lower: string;
    /** Upper mirror directly above: turns it back to horizontal. */
    upper: string;
}
/** Exactly one of polygon_mm and rect. */
export interface BenchZone {
    id: string;
    label?: string;
    polygon_mm?: [number, number][] | null;
    rect?: { min: [number, number]; max: [number, number] } | null;
    /** Elements that must lie inside; when empty, the elements centred inside. */
    members?: string[];
}
export type BenchInput = Omit<Bench, 'elements'> & { elements: BenchElementInput[] };

export interface BenchFlight {
    from_element: string;
    from_port: string;
    to_element: string;
    to_port: string;
    length_mm: number;
    medium: string;
    index: number;
    opl_mm: number;
    wavelength_nm: number;
    previous_segment: number | null;
}
/** Display segments carry flight fields when they connect real endpoints. */
export interface BenchSegment extends Partial<BenchFlight> {
    source: string;
    branch: string;
    from: Vec3;
    to: Vec3;
    power: number;
    element: string | null;
    status: string;
}
export interface BenchDetectorMap {
    id: string;
    bins: [number, number];
    /** Clear half-width (mm); the map spans the inscribed square. */
    extent: number;
    /** Row-major bin power: rows are local height, columns local transverse. */
    power: number[];
    total: number;
    /** Power-weighted centroid and RMS in local (transverse, height) mm. */
    centroid: [number, number];
    rms: [number, number];
}
export interface BenchPathBreak extends BenchPort {
    reason: string;
    detail?: string;
}
export interface BenchBranchReport {
    id: string;
    paths: {
        source: string;
        wavelength_nm: number;
        start_segment: number | null;
        length_mm: number;
        opl_mm: number;
        ports: BenchPort[];
        nominal_match: boolean;
        break?: BenchPathBreak;
    }[];
    break?: BenchPathBreak;
}
/** Content hashes of what a bench report or artifact was computed from. */
export interface InputHashes {
    physical: string;
    targets: string;
    budget: string;
    /** Absent on results recorded before the tolerances were hashed. */
    tolerances?: string;
}
export type FreshnessPart = 'physical' | 'targets' | 'budget' | 'tolerances';
export interface ResultFreshness {
    current: boolean;
    changed: FreshnessPart[];
    revision: number;
    saved: boolean;
    input_hashes: InputHashes;
}
export interface BenchTrace {
    revision: number;
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    segments: BenchSegment[];
    branches: BenchBranchReport[];
    folds?: BenchBranchReport[];
    stage_poses?: Record<string, BenchStagePose>;
    terminations: {
        source: string;
        branch: string;
        element: string | null;
        position: Vec3;
        power: number;
        reason: string;
        /** Index of the last real flight in segments. */
        last_segment: number | null;
    }[];
    power: Record<
        'launched' | 'detected' | 'absorbed' | 'blocked' | 'escaped' | 'truncated',
        number
    >;
    detectors: BenchDetectorMap[];
    balance_error: number;
    warnings: string[];
    /** Power leaving each sub-aperture port (physical trace only). */
    port_power?: { element: string; port: string; power: number }[];
}
export interface BenchAssembly {
    revision: number;
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    name: string;
    warnings: string[];
    items: {
        id: string;
        label: string;
        kind: BenchKind;
        position: Vec3;
        rotation: Vec3;
        normal: Vec3;
        hole: [number, number];
        hole_offset: [number, number];
        mount: BenchMount | null;
        lens_model: string | null;
    }[];
    sources: {
        id: string;
        position: Vec3;
        direction: Vec3;
        wavelength: number;
        power: number;
        mount: null;
    }[];
    bom: [string, number][];
    connections: (BenchConnection & { distance_mm: number })[];
}
export interface BenchCatalogItem {
    part: string;
    /** Lens cross-section to copy onto a placed lens. */
    lens_form?: 'symmetric' | 'plano';
    name: string;
    category: string;
    kind: BenchKind;
    aperture: number;
    body_radius: number;
    focal_length: number;
    reflectance: number;
    transmittance: number;
    retardance_waves?: number | null;
    fast_axis_deg?: number | null;
    extinction_ratio?: number | null;
    screw_tpi?: number | null;
    lever_arm_mm?: number | null;
    clamping_style: 'direct_hole' | 'clamping_fork' | 'slotted_base';
    fork_reach_mm: number;
    mount: BenchMount;
    typical_price_usd: number;
    notes: string;
}
export interface BenchGaussianSegment {
    source: string;
    branch: string;
    from: Vec3;
    to: Vec3;
    w_from: number;
    w_to: number;
    w_from_uv?: [number, number] | null;
    w_to_uv?: [number, number] | null;
}
export interface BenchGaussianHit {
    element_id: string;
    branch: string;
    source?: string;
    beam_radius_mm: number;
    beam_diameter_mm: number;
    beam_radii_mm?: [number, number];
    footprint_radii_mm?: [number, number];
    incidence_deg?: number;
    local_hit_mm?: [number, number];
    aperture_radius_mm: number;
    clearance_ratio: number;
    status: 'ok' | 'tight' | 'clipped';
}
export interface BenchSurfaceOverlap {
    element_id: string;
    sources: [string, string];
    branches: [string, string];
    footprint_diameters_mm: [[number, number], [number, number]];
    diameter_ratio: [number, number];
    centroid_separation_mm: number;
    first_covers_second: boolean;
    second_covers_first: boolean;
}
export interface BenchCouplingReading {
    element_id: string;
    branch: string;
    source: string;
    region_port?: string | null;
    spot_diameters_mm: [number, number];
    center_offset_mm: [number, number];
    slit_size_mm?: [number, number] | null;
    throughput?: number | null;
    beam_f_numbers: [number | null, number | null];
    acceptance_f_number?: number | null;
    cone_status?:
        | [
              ('underfilled' | 'matched' | 'overfilled') | null,
              ('underfilled' | 'matched' | 'overfilled') | null,
          ]
        | null;
    basis: BenchValueBasis;
}
export type SolveLensMode = 'collimate' | 'focus_at';
export type SolveLensAxis = 'mean' | 'tangential' | 'sagittal';
export type SolveLensBranch = 'far' | 'near';
export interface BenchSolveLensResult {
    ok: boolean;
    applied?: boolean;
    revision?: number | null;
    lens_id: string;
    mode: SolveLensMode;
    branch: string;
    source: string;
    effective_focal_mm: number;
    old_position: Vec3;
    new_position: Vec3;
    delta_mm: number;
    solved_distance_mm: number;
    approximate: boolean;
    output_waist_mm: [number, number];
    output_divergence_mrad: [number, number];
    basis: BenchValueBasis;
    bench: Bench;
}
export interface BenchSweepRange {
    min: number;
    max: number;
}
export interface BenchSweepPoint {
    wavelength_nm: number;
    spot_diameters_mm?: [number, number] | null;
    footprint_diameters_mm?: [number, number] | null;
    local_hit_mm?: [number, number] | null;
    centroid_shift_mm?: [number, number] | null;
    incidence_deg?: number | null;
    angular_offset_deg?: number | null;
    slit_throughput?: number | null;
    beam_f_numbers?: [number | null, number | null] | null;
    cone_status?:
        | [
              ('underfilled' | 'matched' | 'overfilled') | null,
              ('underfilled' | 'matched' | 'overfilled') | null,
          ]
        | null;
    min_clearance_ratio?: number | null;
    segments: [Vec3, Vec3][];
}
export interface BenchSweepSummary {
    spot_diameter_t_mm?: BenchSweepRange | null;
    spot_diameter_s_mm?: BenchSweepRange | null;
    centroid_shift_mag_mm?: BenchSweepRange | null;
    slit_throughput?: BenchSweepRange | null;
    beam_f_number_min?: BenchSweepRange | null;
    min_clearance_ratio?: BenchSweepRange | null;
    max_angular_offset_deg: number;
    off_axis_warning: boolean;
    overfilled_any: boolean;
}
export interface BenchWavelengthSweep {
    revision?: number;
    source_id: string;
    target_element_id?: string | null;
    wavelength_min_nm: number;
    wavelength_max_nm: number;
    reference_index: number;
    slit_size_mm?: [number, number] | null;
    acceptance_f_number?: number | null;
    points: BenchSweepPoint[];
    summary: BenchSweepSummary;
    basis: BenchValueBasis;
    units: 'mm';
}
export interface BenchLabIssue {
    severity: 'error' | 'warning' | 'info';
    code: string;
    element_id?: string | null;
    branch?: string | null;
    message: string;
}
/** What a reported value is: the model's exact value, a bound the real value
 * cannot cross (lower_bound: at least this; upper_bound: at most this), or an
 * estimate. Absent on a result, it is a model value with no stated assumption. */
export interface BenchValueBasis {
    kind: 'model' | 'lower_bound' | 'upper_bound' | 'estimate';
    assumptions?: {
        code:
            | 'thin_splitter'
            | 'thin_lens'
            | 'thin_plate'
            | 'paraxial'
            | 'in_phase_launch'
            | 'thin_filter'
            | 'symmetric_splitter'
            | 'dispersive_thin_lens'
            | 'ideal_slit_integral'
            | 'approximate_collimation';
        elements?: string[];
    }[];
    omitted?: { code: 'band_enclosure'; detail: string }[];
}
export interface BenchAssertionResult {
    assertion: string;
    kind: BenchAssertion['kind'];
    branches: [string, string];
    /** Input endpoint of the second arm, at the comparison element. */
    at: BenchPort;
    value: number | BenchSeparation | BenchDispersion | BenchParity | null;
    unit: BenchAssertionUnit;
    target: number;
    tolerance: number;
    /** [target − tolerance, target + tolerance] in `unit`; image rotation compares modulo a full turn. */
    allowed_range: [number, number];
    residual: number | null;
    /** indeterminate: the value's basis can neither prove nor refute the target. */
    status: 'pass' | 'fail' | 'indeterminate' | 'unreachable';
    basis?: BenchValueBasis;
    break?: BenchPathBreak;
}
export interface BenchParity {
    reflections: [number, number];
    parity: number;
}
export interface BenchHandednessReading {
    branch: string;
    reflections: number;
    parity: number;
    /** +1 unmirrored, −1 mirrored. */
    handedness: 1 | -1;
    direction: Vec3;
    basis: [Vec3, Vec3];
}
export interface BenchRelayReading {
    id: string;
    branch: string;
    wavelength_nm: number | null;
    /** [A, B (mm), C (1/mm), D]. */
    abcd: [number, number, number, number] | null;
    powered: { element: string; focal_mm: number; distance_mm: number }[];
    image_gap_mm: number | null;
    pupil_stop: string | null;
    pupil_target: string | null;
    /** Image of the stop plane measured from the target element (reduced mm, downstream positive). */
    pupil_image_mm: number | null;
    checks: {
        kind: BenchRelayCheckKind;
        value: number | null;
        /** Unit of value, target, tolerance, allowed_range and residual. */
        unit: 'mm' | 'ratio' | 'per_mm';
        target: number;
        tolerance: number;
        allowed_range: [number, number];
        residual: number | null;
        passed: boolean;
        deviations_mm?: [number, number, number];
        basis?: BenchValueBasis;
        break?: BenchPathBreak;
    }[];
    /** Basis of abcd and the values read from it; absent without a matrix. */
    basis?: BenchValueBasis;
    break?: BenchPathBreak;
}
export interface BenchGlassPass {
    element: string;
    material: string;
    thickness_mm: number;
    length_mm: number;
}
export interface BenchDispersion {
    /** First branch minus second, in the assertion unit, at wavelength_nm. */
    difference: number;
    wavelength_nm: number;
    /** Upper estimate of max |Δ − target| over the band; the assertion passes only if it is within tolerance. */
    deviation_bound: number;
    glass: [BenchGlassPass[], BenchGlassPass[]];
}
export interface BenchSeparation {
    position_mm: number;
    angle_mrad: number;
}
export interface BenchAimResidual {
    branch: string;
    position_mm: number | null;
    angle_mrad: number | null;
    break?: BenchPathBreak;
}
export interface BenchPeriscopeReading {
    id: string;
    exit_height_mm: number | null;
    exit_direction: Vec3 | null;
    /** Smallest gap between the two legs and another element's body disc or mount (mm). */
    min_clearance_mm: number | null;
    nearest_element: string | null;
    /** Elements within the source's beam radius of a leg. */
    conflicts: string[];
    break?: BenchPathBreak;
}
export interface BenchZoneReading {
    id: string;
    label: string;
    area_mm2: number;
    bounds_mm: [[number, number], [number, number]];
    members: string[];
    out_of_bounds: string[];
}
export interface BenchFoldReading {
    id: string;
    /** Elements the fold starts and ends at. */
    from: string;
    to: string;
    paths: {
        source: string;
        wavelength_nm: number;
        length_mm: number;
        opl_mm: number;
        break?: BenchPathBreak;
    }[];
    break?: BenchPathBreak;
}
export interface BenchLabCheck {
    revision: number;
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    readiness_score: number;
    passed: boolean;
    counts: { errors: number; warnings: number; info: number };
    issues: BenchLabIssue[];
    stages: { id: string; position_mm: number; pzt_um: number | null }[];
    branches: {
        id: string;
        stage_ids: string[];
        /** Shared with this branch's beams in bench_drawing and the blueprint. */
        color: string;
        paths: {
            source: string;
            wavelength_nm: number;
            /** Accumulated only up to the interruption for an incomplete path. */
            opl_mm: number;
            break?: BenchPathBreak;
        }[];
        break?: BenchPathBreak;
    }[];
    assertions: BenchAssertionResult[];
    periscopes?: BenchPeriscopeReading[];
    zones?: BenchZoneReading[];
    folds?: BenchFoldReading[];
    handedness?: BenchHandednessReading[];
    relays?: BenchRelayReading[];
    gaussian: {
        segments: BenchGaussianSegment[];
        hits: BenchGaussianHit[];
        overlaps?: BenchSurfaceOverlap[];
        couplings?: BenchCouplingReading[];
        units: 'mm';
    };
    recommended_beam_dumps: {
        branch: string;
        source: string;
        position: Vec3;
        direction: Vec3;
        power: number;
    }[];
    clamping: {
        element_id: string;
        hole: [number, number];
        offset_mm: number;
        style: 'direct_hole' | 'clamping_fork' | 'unreachable';
        clamping_hole?: [number, number] | null;
        clamping_offset_mm?: number | null;
    }[];
}
export interface BenchAlignmentGuide {
    revision?: number;
    saved?: boolean;
    input_hashes?: InputHashes;
    steps: {
        step: number;
        id: string;
        kind: string;
        label: string;
        position: Vec3;
        hole: [number, number];
        hole_offset: number;
        mount_part: string | null;
        beam_height_z: number;
        expected_beam_radius_mm: number | null;
        target_next: string | null;
        instruction: string;
    }[];
    sensitivities: {
        element_id: string;
        screw_tpi: number;
        lever_arm_mm: number;
        mrad_per_quarter_turn: number;
        targets: {
            target_id: string;
            distance_mm: number;
            spot_shift_mm_per_quarter_turn: number;
        }[];
    }[];
    recovery?: BenchRecovery;
    safety_notes: string[];
}
/** Blueprint file formats of bench_export_blueprint and artifact_start. */
export type BlueprintFormat = 'svg' | 'pdf' | 'png' | 'dxf' | 'stl' | 'alignment_md' | 'layout3d';
/**
 * Options of the 3-D layout, given beside `format`: they set up format
 * layout3d, and with pdf/png any of them (or layout3d true) delivers the 3-D
 * layout instead of the plan.
 */
export interface Layout3dOptions {
    layout3d?: boolean;
    /** Same angles as the workbench 3D mode; exclusive with preset. */
    view?: { azimuth_deg: number; elevation_deg: number; zoom?: number; pan_mm?: [number, number] };
    preset?: 'iso' | 'top' | 'side';
    rays_per_source?: number;
    color_by?: 'branch' | 'wavelength' | 'field';
    background?: 'gradient' | 'white';
    show?: { table?: boolean; holes?: boolean; mounts?: boolean };
    /** Shaded style only. */
    stroke?: boolean;
    /** Shaded faces (the default) or a hidden-line engineering drawing on white. */
    style?: 'shaded' | 'hidden_line';
    /** With style hidden_line: hidden edges dashed (the default) or omitted. */
    hidden_lines?: 'dashed' | 'omitted';
    thickness_mm?: Record<string, number>;
    /** Surface radii (positive convex, 0 flat; front on +X) and centre thickness by lens id. */
    lens_shape?: Record<
        string,
        { front_radius_mm?: number; back_radius_mm?: number; center_thickness_mm?: number }
    >;
}
export interface BenchBlueprintExport {
    revision: number;
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    format: BlueprintFormat;
    filename: string;
    mime: string;
    /** Text, or standard base64 when `encoding` is base64 (pdf, png). */
    content: string;
    encoding?: 'base64';
}
export type ArtifactState = 'queued' | 'running' | 'done' | 'failed' | 'cancelled';
/** A background deliverable job; see artifact_start. */
export interface ArtifactStatus {
    id: string;
    kind: 'blueprint';
    format: string;
    state: ArtifactState;
    /** Project revision the artifact was generated from. */
    revision: number;
    saved: boolean;
    /** Absent for artifacts started before input hashes were recorded. */
    input_hashes?: InputHashes;
    progress?: number;
    error?: string;
    filename?: string;
    mime?: string;
    bytes?: number;
}
export interface ArtifactFetch {
    id: string;
    filename: string;
    mime: string;
    bytes: number;
    revision: number;
    saved: boolean;
    /** Absent for artifacts started before input hashes were recorded. */
    input_hashes?: InputHashes;
    encoding: 'base64';
    data: string;
}
/** Rotation order matches Rust: Rz(yaw) Ry(pitch) Rx(roll). */
export function benchRotate(v: Vec3, a: Vec3): Vec3 {
    const [r, p, y] = a.map((x) => (x * Math.PI) / 180) as Vec3;
    const b: Vec3 = [
        v[0],
        Math.cos(r) * v[1] - Math.sin(r) * v[2],
        Math.sin(r) * v[1] + Math.cos(r) * v[2],
    ];
    const c: Vec3 = [
        Math.cos(p) * b[0] + Math.sin(p) * b[2],
        b[1],
        -Math.sin(p) * b[0] + Math.cos(p) * b[2],
    ];
    return [Math.cos(y) * c[0] - Math.sin(y) * c[1], Math.sin(y) * c[0] + Math.cos(y) * c[1], c[2]];
}
/** Output ports of a placed element: its region ports when it has sub-apertures. */
export function benchElementPorts(e: { kind: BenchKind; regions?: BenchRegion[] }): string[] {
    return e.regions?.length ? e.regions.map((r) => r.port) : benchPorts(e.kind);
}
export function benchPorts(kind: BenchKind | 'source'): string[] {
    return kind === 'source' ||
        kind === 'lens' ||
        kind === 'lens_group' ||
        kind === 'aperture' ||
        kind === 'waveplate' ||
        kind === 'polarizer'
        ? ['out']
        : kind === 'mirror' || kind === 'curved_mirror'
          ? ['reflected']
          : kind === 'splitter' || kind === 'pbs'
            ? ['reflected', 'transmitted']
            : [];
}
const vector = (v: unknown, n = 3): boolean =>
    Array.isArray(v) &&
    v.length === n &&
    v.every((x) => typeof x === 'number' && Number.isFinite(x));

/** Structural input guard. The engine owns geometric and graph validation. */
export function benchProblems(value: unknown): string[] {
    if (value == null) return [];
    try {
        const b = value as BenchInput;
        if (
            typeof b.name !== 'string' ||
            !vector(b.table_size, 2) ||
            !vector(b.origin) ||
            !Number.isFinite(b.hole_pitch) ||
            b.hole_pitch <= 0 ||
            !Number.isInteger(b.max_interactions) ||
            b.max_interactions < 1 ||
            b.max_interactions > 128 ||
            !Number.isFinite(b.min_power) ||
            b.min_power < 0 ||
            b.min_power > 1 ||
            !Array.isArray(b.elements) ||
            b.elements.length > 128 ||
            !Array.isArray(b.sources) ||
            !b.sources.length ||
            b.sources.length > 16 ||
            !Array.isArray(b.connections) ||
            b.connections.length > 384
        )
            throw Error();
        const ids = new Set<string>();
        for (const e of [...b.elements, ...b.sources]) {
            if (typeof e.id !== 'string' || !e.id || ids.has(e.id) || !vector(e.position))
                throw Error();
            ids.add(e.id);
        }
        for (const e of b.elements) {
            if (
                !BENCH_KINDS.includes(e.kind) ||
                (e.label != null && typeof e.label !== 'string') ||
                (e.rotation != null && !vector(e.rotation)) ||
                (e.aim_rotation !== undefined && typeof e.aim_rotation !== 'boolean') ||
                ![e.aperture, e.body_radius, e.focal_length, e.reflectance, e.transmittance].every(
                    (v) => v == null || Number.isFinite(v),
                ) ||
                (e.aperture != null && e.aperture <= 0) ||
                (e.body_radius != null && e.body_radius < (e.aperture ?? 0)) ||
                (e.reflectance != null && e.reflectance < 0) ||
                (e.transmittance != null && e.transmittance < 0) ||
                (e.reflectance ?? 0) + (e.transmittance ?? 0) > 1 ||
                ((e.kind === 'lens' || e.kind === 'curved_mirror') &&
                    e.focal_length != null &&
                    Math.abs(e.focal_length) < 1e-6)
            )
                throw Error();
            if (
                e.mount != null &&
                (typeof e.mount.part !== 'string' ||
                    !vector(e.mount.base_size, 2) ||
                    !vector(e.mount.height_range, 2))
            )
                throw Error();
            if (
                (e.index != null && !Number.isFinite(e.index)) ||
                (e.ghosts !== undefined &&
                    (!Number.isInteger(e.ghosts) || e.ghosts < 0 || e.ghosts > 2)) ||
                (e.pixels != null &&
                    (!Array.isArray(e.pixels) ||
                        e.pixels.length !== 2 ||
                        !e.pixels.every((p) => Number.isInteger(p) && p >= 2 && p <= 128))) ||
                (e.coating != null &&
                    (!Array.isArray(e.coating.layers) ||
                        e.coating.layers.length > 32 ||
                        !Number.isFinite(e.coating.substrate_index) ||
                        e.coating.layers.some(
                            (l) => !l || !Number.isFinite(l.index) || !Number.isFinite(l.thickness),
                        ))) ||
                (e.scatter != null &&
                    (typeof e.scatter !== 'object' ||
                        (e.scatter.model !== 'lambertian' && e.scatter.model !== 'abg') ||
                        !Number.isInteger(e.scatter.rays) ||
                        e.scatter.rays < 1 ||
                        e.scatter.rays > 64)) ||
                (e.substrate != null &&
                    (typeof e.substrate.material !== 'string' ||
                        !e.substrate.material ||
                        !Number.isFinite(e.substrate.thickness_mm) ||
                        e.substrate.thickness_mm <= 0 ||
                        (e.substrate.wedge_deg != null &&
                            !(Math.abs(e.substrate.wedge_deg) <= 45)) ||
                        (e.kind === 'splitter' || e.kind === 'pbs'
                            ? !['front', 'back'].includes(e.substrate.coated_face ?? '')
                            : e.substrate.coated_face != null))) ||
                (e.phase != null &&
                    ((e.phase.radians == null) === (e.phase.waves == null) ||
                        (e.phase.radians != null && !Number.isFinite(e.phase.radians)) ||
                        (e.phase.waves != null && !Number.isFinite(e.phase.waves)) ||
                        !Number.isFinite(e.phase.at_wavelength_nm) ||
                        e.phase.at_wavelength_nm <= 0))
            )
                throw Error();
        }
        for (const s of b.sources)
            if (
                !vector(s.direction) ||
                (s.aim_direction !== undefined && typeof s.aim_direction !== 'boolean') ||
                Math.hypot(...s.direction) < 1e-15 ||
                ![s.wavelength, s.power, s.beam_radius].every(Number.isFinite) ||
                s.power <= 0 ||
                s.beam_radius < 0 ||
                !Number.isInteger(s.rings) ||
                s.rings < 0 ||
                s.rings > 8 ||
                (s.gaussian_radius != null &&
                    (!Number.isFinite(s.gaussian_radius) || s.gaussian_radius <= 0))
            )
                throw Error();
        for (const c of b.connections)
            if (
                typeof c.from !== 'string' ||
                typeof c.to !== 'string' ||
                typeof c.port !== 'string'
            )
                throw Error();
        if (
            b.stages !== undefined &&
            (!Array.isArray(b.stages) ||
                b.stages.length > 128 ||
                b.stages.some(
                    (stage) =>
                        typeof stage.id !== 'string' ||
                        !vector(stage.axis) ||
                        !vector(stage.travel, 2) ||
                        !Number.isFinite(stage.position_mm) ||
                        !Array.isArray(stage.members) ||
                        stage.members.length < 1 ||
                        stage.members.length > 128 ||
                        stage.members.some((member) => typeof member !== 'string') ||
                        !stage.reference_pose ||
                        typeof stage.reference_pose !== 'object' ||
                        Array.isArray(stage.reference_pose) ||
                        Object.values(stage.reference_pose).some(
                            (pose) => !vector(pose.position) || !vector(pose.rotation),
                        ) ||
                        (stage.pzt != null &&
                            (!vector(stage.pzt.range_um, 2) ||
                                !Number.isFinite(stage.pzt.value_um))),
                ))
        )
            throw Error();
        const isPort = (p: BenchPort): boolean =>
            typeof p.element === 'string' && typeof p.port === 'string';
        if (
            b.branches !== undefined &&
            (!Array.isArray(b.branches) ||
                b.branches.some(
                    (branch) =>
                        typeof branch.id !== 'string' ||
                        !isPort(branch.from) ||
                        !isPort(branch.to) ||
                        (branch.via !== undefined &&
                            (!Array.isArray(branch.via) || !branch.via.every(isPort))) ||
                        (branch.style !== undefined &&
                            (typeof branch.style !== 'object' ||
                                branch.style === null ||
                                (branch.style.color !== undefined &&
                                    !/^#[0-9a-fA-F]{6}$/.test(branch.style.color)) ||
                                (branch.style.dash !== undefined &&
                                    typeof branch.style.dash !== 'boolean'))),
                ))
        )
            throw Error();
        if (
            b.assertions !== undefined &&
            (!Array.isArray(b.assertions) ||
                b.assertions.some(
                    (a) =>
                        typeof a.id !== 'string' ||
                        ![
                            'equal_opl',
                            'colinear',
                            'dispersion',
                            'parity',
                            'image_rotation',
                        ].includes(a.kind) ||
                        !['mm', 'um', 'mrad', 'fs', 'rad', 'count'].includes(a.unit) ||
                        (a.band_nm != null &&
                            (!Array.isArray(a.band_nm) ||
                                a.band_nm.length !== 2 ||
                                !a.band_nm.every(Number.isFinite))) ||
                        (a.quantity != null && !['phase', 'group_delay'].includes(a.quantity)) ||
                        !Number.isFinite(a.target) ||
                        !Number.isFinite(a.tolerance) ||
                        a.tolerance < 0 ||
                        !Array.isArray(a.branches) ||
                        a.branches.length !== 2 ||
                        a.branches.some((branch) => typeof branch !== 'string'),
                ))
        )
            throw Error();
        if (
            b.annotations !== undefined &&
            (!Array.isArray(b.annotations) ||
                b.annotations.length > 64 ||
                b.annotations.some(
                    (a) =>
                        typeof a.text !== 'string' ||
                        a.text.length < 1 ||
                        [...a.text].length > 256 ||
                        typeof a.target !== 'object' ||
                        a.target === null ||
                        Object.keys(a.target).length !== 1 ||
                        typeof Object.values(a.target)[0] !== 'string' ||
                        !('element' in a.target || 'branch' in a.target),
                ))
        )
            throw Error();
        if (
            b.relays !== undefined &&
            (!Array.isArray(b.relays) ||
                b.relays.some(
                    (r) =>
                        typeof r.id !== 'string' ||
                        typeof r.branch !== 'string' ||
                        (r.object_distance_mm !== undefined &&
                            !Number.isFinite(r.object_distance_mm)) ||
                        (r.image_distance_mm !== undefined &&
                            !Number.isFinite(r.image_distance_mm)) ||
                        (r.pupil_stop !== undefined && typeof r.pupil_stop !== 'string') ||
                        (r.pupil_target !== undefined && typeof r.pupil_target !== 'string') ||
                        !Array.isArray(r.checks) ||
                        r.checks.some(
                            (c) =>
                                !['conjugate', 'magnification', 'afocal', 'strict_4f'].includes(
                                    c.kind,
                                ) ||
                                (c.target !== undefined &&
                                    (!Number.isFinite(c.target) ||
                                        (c.kind !== 'magnification' && c.target !== 0))) ||
                                !Number.isFinite(c.tolerance) ||
                                c.tolerance < 0,
                        ),
                ))
        )
            throw Error();
        return [];
    } catch {
        return [tr('bench.invalid')];
    }
}
export interface BenchFieldArm {
    branch: string;
    source: string;
    power: number;
    centroid_mm: [number, number];
    phase_rad: number;
    opl_mm: number;
    geometric_tilt_mrad: [number, number] | null;
}
export interface BenchModeReading {
    index: string;
    /** Power-normalized: coupled power; amplitude-normalized: overlap over the mode's peak intensity. */
    intensity: number;
    /** Coupled power over the ROI power. */
    fraction: number;
}
type BenchPoint2 = [number, number];
export type BenchSymbolRole = 'body' | 'fill' | 'face' | 'hatch';
export type BenchLabelKind =
    | 'element'
    | 'source'
    | 'periscope'
    | 'stage'
    | 'zone'
    | 'assertion'
    | 'annotation';
/** Plan-view drawing shared by the 2D workbench and the SVG blueprint (table-frame XY mm, Y up). */
export interface BenchDrawing {
    revision: number;
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    origin: BenchPoint2;
    size: BenchPoint2;
    hole_pitch: number;
    /** Table-frame XY of every breadboard hole; empty above 25,000 holes. */
    holes: BenchPoint2[];
    hole_radius: number;
    text_mm: number;
    rulers: { axis: 'x' | 'y'; value_mm: number; major: boolean }[];
    zones: { id: string; label: string; outline: BenchPoint2[] }[];
    stages: { id: string; outline: BenchPoint2[]; travel: [BenchPoint2, BenchPoint2] }[];
    symbols: {
        id: string;
        kind: string;
        center: BenchPoint2;
        strokes: { role: BenchSymbolRole; closed: boolean; points: BenchPoint2[] }[];
    }[];
    beams: {
        branch: string | null;
        /** Ray split path of the traced segment, as in bench_trace. */
        path: string;
        color: string;
        dashed: boolean;
        /** Dash pattern in mm; empty for solid. */
        dash: number[];
        layer: string | null;
        from: BenchPoint2;
        to: BenchPoint2;
        arrow: [BenchPoint2, BenchPoint2, BenchPoint2] | null;
    }[];
    periscopes: { id: string; at: BenchPoint2; rise_mm: number }[];
    labels: {
        kind: BenchLabelKind;
        target: string;
        text: string;
        anchor: BenchPoint2;
        /** Lower-left corner and size of the text box. */
        corner: BenchPoint2;
        size: BenchPoint2;
        leader: boolean;
        overlaps: number;
    }[];
    legend: {
        kind: 'branch' | 'beam' | 'layer' | 'symbol';
        key: string;
        text: string;
        color: string;
        dashed: boolean;
        dash: number[];
    }[];
    assertions: { id: string; passed: boolean; text: string; element: string | null }[];
    /** Result cards: stage positions, branch path lengths, assertion results. */
    cards: {
        kind: 'stage' | 'branch' | 'assertion' | 'zone' | 'fold' | 'relay';
        id: string;
        color: string;
        lines: string[];
    }[];
    /** Every part's position as drawn, after stage motion. */
    positions: { id: string; position: Vec3 }[];
}
export interface BenchReadoutReading {
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    revision: number;
    detector: string;
    wavelength_nm: number;
    realizations: number;
    normalization: 'power' | 'amplitude';
    ports: { id: string; arms: string[]; power: number; modes: BenchModeReading[] }[];
    signals: {
        pair: string;
        real: number;
        imag: number;
        modes: { index: string; real: number; imag: number }[];
    }[];
    /** Basis of the interference between arms; absent for a plain model value. */
    phase_basis?: BenchValueBasis;
    warnings: string[];
}
export interface BenchFieldReading {
    saved: boolean;
    /** Pass to result_freshness to learn whether the report still matches the project. */
    input_hashes: InputHashes;
    revision: number;
    branch?: string;
    port?: BenchPort;
    wavelength_nm: number;
    realizations: number;
    grid: [number, number];
    pitch_um: number;
    center: Vec3;
    direction: Vec3;
    basis: [Vec3, Vec3];
    power: number;
    centroid_mm: [number, number];
    far_field_centroid_mrad: [number, number];
    mean_phase_rad: number;
    contrast: number;
    arms: BenchFieldArm[];
    pairs: { arms: [number, number]; coherence: number; correlation: number }[];
    /** Basis of the interference between arms; absent for a plain model value. */
    phase_basis?: BenchValueBasis;
    sampling: {
        window_mm: [number, number];
        max_angle_mrad: number;
        band_limit_mrad: number;
        edge_fraction: number;
        warnings: string[];
    };
    intensity?: number[][];
    phase_rad?: number[][];
    array_pitch_um?: number;
}
