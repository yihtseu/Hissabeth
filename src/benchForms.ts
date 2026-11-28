// Pure edits behind the bench inspector forms: defaults for new entries, renames
// that carry their references along, and the conversions a form needs (stage
// reference poses, zone shapes, phase units). Defaults follow the engine's rules,
// so a new entry validates when the bench offers anything valid to point at.
import type {
    Bench,
    BenchAnnotation,
    BenchAssertion,
    BenchAssertionUnit,
    BenchBranch,
    BenchElement,
    BenchKind,
    BenchLayer,
    BenchPeriscope,
    BenchPhasePlate,
    BenchPort,
    BenchRegion,
    BenchRelay,
    BenchStage,
    BenchSubstrate,
    BenchZone,
    Vec3,
} from './bench';
import { benchElementPorts } from './bench';

/** Kinds that may carry a substrate or a phase plate (the engine's rule). */
export const TRANSMISSIVE_KINDS: readonly BenchKind[] = [
    'aperture',
    'lens',
    'splitter',
    'pbs',
    'waveplate',
    'polarizer',
];
/** Kinds whose active area may be split into named regions. */
export const REGION_KINDS: readonly BenchKind[] = ['aperture', 'mirror'];
export const MAX_REGIONS = 16;

export type BenchCollection =
    | 'layers'
    | 'periscopes'
    | 'zones'
    | 'stages'
    | 'branches'
    | 'folds'
    | 'assertions'
    | 'relays'
    | 'annotations';
export const BENCH_COLLECTIONS: readonly BenchCollection[] = [
    'layers',
    'periscopes',
    'zones',
    'stages',
    'branches',
    'folds',
    'assertions',
    'relays',
    'annotations',
];

/** The engine's cap on each collection's length. */
export const COLLECTION_LIMITS: Readonly<Record<BenchCollection, number>> = {
    layers: 16,
    periscopes: 32,
    zones: 32,
    stages: 128,
    branches: 128,
    folds: 64,
    assertions: 128,
    relays: 32,
    annotations: 64,
};
/** The engine's cap on checks per relay. */
export const MAX_RELAY_CHECKS = 8;

/** `prefix` followed by the smallest number not already taken. */
export function uniqueId(prefix: string, taken: Iterable<string>): string {
    const used = new Set(taken);
    for (let i = 1; ; i++) if (!used.has(`${prefix}${i}`)) return `${prefix}${i}`;
}

function ids(items: { id: string }[] | undefined): string[] {
    return (items ?? []).map((item) => item.id);
}

type Output = readonly [element: string, port: string];

/** Outgoing connections of each element or source, in declaration order. */
function edges(bench: Bench): Map<string, [port: string, to: string][]> {
    const out = new Map<string, [string, string][]>();
    for (const c of bench.connections) {
        const list = out.get(c.from) ?? [];
        list.push([c.port, c.to]);
        out.set(c.from, list);
    }
    return out;
}

/**
 * The outputs a branch's nominal route leaves, as the engine walks it: a single
 * continuation is followed, several need the next `via` selection. Null when
 * the route does not reach its destination.
 */
export function branchRoute(bench: Bench, branch: BenchBranch): Output[] | null {
    const graph = edges(bench);
    const via = [...(branch.via ?? [])];
    let output: Output = [branch.from.element, branch.from.port];
    const outputs: Output[] = [];
    const seen = new Set<string>();
    for (;;) {
        const key = output.join('\u0000');
        if (seen.has(key)) return null;
        seen.add(key);
        outputs.push(output);
        const target = graph.get(output[0])?.find(([port]) => port === output[1])?.[1];
        if (target === undefined) return null;
        if (via[0]?.element === target) output = [target, via.shift()!.port];
        else if (target === branch.to.element) return via.length ? null : outputs;
        else {
            const next = graph.get(target);
            if (next?.length !== 1) return null;
            output = [target, next[0]![0]];
        }
    }
}

/** The input name the engine expects at the end of a route: one a branch declared there, else "in". */
function arrivalInput(bench: Bench, last: Output): string {
    for (const branch of bench.branches ?? []) {
        const route = branchRoute(bench, branch);
        const end = route?.[route.length - 1];
        if (end && end[0] === last[0] && end[1] === last[1]) return branch.to.port;
    }
    return 'in';
}

interface Route {
    from: BenchPort;
    to: string;
    via: BenchPort[];
    last: Output;
}

/** Nominal routes from each source to a part with no further connection, at most `limit`. */
function routes(bench: Bench, limit = 64): Route[] {
    const graph = edges(bench);
    const found: Route[] = [];
    const walk = (from: BenchPort, output: Output, via: BenchPort[], seen: Set<string>): void => {
        if (found.length >= limit) return;
        const target = graph.get(output[0])?.find(([port]) => port === output[1])?.[1];
        if (target === undefined || seen.has(target)) return;
        const next = graph.get(target) ?? [];
        if (!next.length) {
            found.push({ from, to: target, via, last: output });
            return;
        }
        const inside = new Set(seen).add(target);
        for (const [port] of next) {
            const step = next.length > 1 ? [...via, { element: target, port }] : via;
            walk(from, [target, port], step, inside);
        }
    };
    for (const source of bench.sources)
        for (const [port] of graph.get(source.id) ?? [])
            walk({ element: source.id, port }, [source.id, port], [], new Set([source.id]));
    return found;
}

function routeKey(r: { from: BenchPort; to: { element: string } | string; via?: BenchPort[] }) {
    const to = typeof r.to === 'string' ? r.to : r.to.element;
    return JSON.stringify([r.from, to, r.via ?? []]);
}

/** A branch or fold along a route the collection does not cover yet, else the first route. */
function defaultBranch(bench: Bench, collection: 'branches' | 'folds'): BenchBranch | null {
    const all = routes(bench);
    const used = new Set((bench[collection] ?? []).map(routeKey));
    const route = all.find((r) => !used.has(routeKey(r))) ?? all[0];
    if (!route) return null;
    const branch: BenchBranch = {
        id: uniqueId(collection === 'branches' ? 'B' : 'F', ids(bench[collection])),
        from: route.from,
        to: { element: route.to, port: arrivalInput(bench, route.last) },
    };
    if (route.via.length) branch.via = route.via;
    return branch;
}

/** The units the engine accepts for an assertion, the default first. */
export function assertionUnits(
    assertion: Pick<BenchAssertion, 'kind' | 'quantity'>,
): BenchAssertionUnit[] {
    switch (assertion.kind) {
        case 'equal_opl':
            return ['mm', 'um'];
        case 'colinear':
            return ['mrad', 'mm', 'um'];
        case 'parity':
            return ['count'];
        case 'image_rotation':
            return ['mrad', 'rad'];
        case 'dispersion':
            return assertion.quantity === 'phase' ? ['rad'] : ['fs'];
    }
}

/** Keep the unit, and the parity target, within what the assertion's kind accepts. */
function fitUnit(assertion: BenchAssertion): void {
    const units = assertionUnits(assertion);
    if (!units.includes(assertion.unit)) assertion.unit = units[0]!;
    if (assertion.kind === 'parity' && assertion.target !== 0 && assertion.target !== 1)
        assertion.target = 0;
}

/** A branch other than `id`, if the bench has one. */
function otherBranch(bench: Bench, id: string): string | undefined {
    return ids(bench.branches).find((b) => b !== id);
}

/** Whether `assertion` may take `kind`: all but parity compare two distinct branches. */
export function canSetAssertionKind(
    bench: Bench,
    assertion: BenchAssertion,
    kind: BenchAssertion['kind'],
): boolean {
    const [a, b] = assertion.branches;
    return kind === 'parity' || a !== b || otherBranch(bench, a) !== undefined;
}

/**
 * Change an assertion's kind; false, with nothing changed, when the kind needs
 * a second branch the bench lacks. Dispersion gains a band and quantity, the
 * others lose them; a branch compared with itself takes a second branch.
 */
export function setAssertionKind(
    bench: Bench,
    assertion: BenchAssertion,
    kind: BenchAssertion['kind'],
): boolean {
    if (!canSetAssertionKind(bench, assertion, kind)) return false;
    assertion.kind = kind;
    if (kind === 'dispersion') {
        assertion.band_nm ??= [600, 700];
        assertion.quantity ??= 'group_delay';
    } else {
        delete assertion.band_nm;
        delete assertion.quantity;
    }
    const [a, b] = assertion.branches;
    if (kind !== 'parity' && a === b) assertion.branches = [a, otherBranch(bench, a)!];
    fitUnit(assertion);
    return true;
}

/** Branches slot `slot` of an assertion may name: not the other slot's, except for parity. */
export function assertionBranchChoices(
    bench: Bench,
    assertion: BenchAssertion,
    slot: 0 | 1,
): string[] {
    const other = assertion.branches[1 - slot];
    return ids(bench.branches).filter((id) => assertion.kind === 'parity' || id !== other);
}

export function setAssertionQuantity(
    assertion: BenchAssertion,
    quantity: NonNullable<BenchAssertion['quantity']>,
): void {
    assertion.quantity = quantity;
    fitUnit(assertion);
}

/**
 * Mirror pairs a periscope may join: two plane mirrors without regions, the
 * lower reflecting into the upper, neither on a periscope other than `except`.
 */
export function periscopePairs(bench: Bench, except?: BenchPeriscope): [string, string][] {
    const used = new Set(
        (bench.periscopes ?? []).flatMap((p) => (p === except ? [] : [p.lower, p.upper])),
    );
    const free = (id: string) =>
        !used.has(id) &&
        bench.elements.some((e) => e.id === id && e.kind === 'mirror' && !e.regions?.length);
    const pairs = new Map<string, [string, string]>();
    for (const c of bench.connections)
        if (c.port === 'reflected' && c.from !== c.to && free(c.from) && free(c.to))
            pairs.set(`${c.from}\u0000${c.to}`, [c.from, c.to]);
    return [...pairs.values()];
}

/**
 * A new entry of `collection` with a free ID, or null at the collection's
 * limit or when the bench offers nothing it could validly refer to (no route for a branch, no free element for
 * a stage, no branch for a relay or assertion, no mirror pair for a periscope).
 */
export function newEntry(bench: Bench, collection: BenchCollection): unknown {
    if (
        ((bench[collection] as unknown[] | undefined)?.length ?? 0) >= COLLECTION_LIMITS[collection]
    )
        return null;
    switch (collection) {
        case 'layers': {
            const top = Math.max(0, ...(bench.layers ?? []).map((l) => l.height_mm));
            return {
                id: uniqueId('H', ids(bench.layers)),
                height_mm: top + 50,
            } satisfies BenchLayer;
        }
        case 'periscopes': {
            const pair = periscopePairs(bench)[0];
            if (!pair) return null;
            return {
                id: uniqueId('P', ids(bench.periscopes)),
                lower: pair[0],
                upper: pair[1],
            } satisfies BenchPeriscope;
        }
        case 'zones': {
            const [w, h] = bench.table_size;
            return {
                id: uniqueId('Z', ids(bench.zones)),
                rect: { min: [0, 0], max: [w / 2, h / 2] },
            } satisfies BenchZone;
        }
        case 'stages': {
            const staged = new Set((bench.stages ?? []).flatMap((s) => s.members));
            const free = bench.elements.find((e) => !staged.has(e.id));
            if (!free) return null;
            const stage: BenchStage = {
                id: uniqueId('ST', ids(bench.stages)),
                members: [],
                reference_pose: {},
                axis: [1, 0, 0],
                travel: [-10, 10],
                position_mm: 0,
            };
            setStageMembers(bench, stage, [free.id]);
            return stage;
        }
        case 'branches':
        case 'folds':
            return defaultBranch(bench, collection);
        case 'assertions': {
            const branches = ids(bench.branches);
            if (!branches.length) return null;
            const id = uniqueId('A', ids(bench.assertions));
            return (
                branches.length > 1
                    ? {
                          id,
                          kind: 'equal_opl',
                          branches: [branches[0]!, branches[1]!],
                          target: 0,
                          unit: 'mm',
                          tolerance: 0.1,
                      }
                    : {
                          id,
                          kind: 'parity',
                          branches: [branches[0]!, branches[0]!],
                          target: 0,
                          unit: 'count',
                          tolerance: 0,
                      }
            ) satisfies BenchAssertion;
        }
        case 'relays': {
            const branch = bench.branches?.[0]?.id;
            if (!branch) return null;
            return {
                id: uniqueId('R', ids(bench.relays)),
                branch,
                checks: [{ kind: 'conjugate', tolerance: 1 }],
            } satisfies BenchRelay;
        }
        case 'annotations': {
            const target = bench.elements[0]?.id ?? bench.sources[0]?.id;
            if (!target) return null;
            return { target: { element: target }, text: 'Note' } satisfies BenchAnnotation;
        }
    }
}

/** Append a new entry to `collection` and return its index, or -1 when none is possible. */
export function addEntry(bench: Bench, collection: BenchCollection): number {
    const entry = newEntry(bench, collection);
    if (entry === null) return -1;
    const list = (bench[collection] ??= []) as unknown[];
    list.push(entry);
    return list.length - 1;
}

/**
 * What refers to entry `index` and would dangle without it: assertions,
 * relays and annotations naming a branch, elements standing on a layer.
 */
export function entryUsers(bench: Bench, collection: BenchCollection, index: number): string[] {
    const entry = (bench[collection] as unknown[] | undefined)?.[index] as { id?: string };
    const id = entry?.id;
    if (id === undefined) return [];
    if (collection === 'branches')
        return [
            ...(bench.assertions ?? []).filter((a) => a.branches.includes(id)).map((a) => a.id),
            ...(bench.relays ?? []).filter((r) => r.branch === id).map((r) => r.id),
            ...(bench.annotations ?? [])
                .filter((n) => 'branch' in n.target && n.target.branch === id)
                .map((n) => `“${n.text}”`),
        ];
    if (collection === 'layers')
        return bench.elements.filter((e) => e.layer === id).map((e) => e.id);
    return [];
}

/**
 * Remove entry `index`; an emptied collection is dropped from the bench.
 * Refused, returning false, while something still refers to the entry.
 */
export function removeEntry(bench: Bench, collection: BenchCollection, index: number): boolean {
    const list = bench[collection] as unknown[] | undefined;
    if (!list?.[index] || entryUsers(bench, collection, index).length) return false;
    list.splice(index, 1);
    if (!list.length) delete bench[collection];
    if (collection === 'branches') syncFoldInputs(bench);
    // Mirrors leaving a periscope lose its height exemption.
    if (collection === 'periscopes') seatOnLayers(bench);
    return true;
}

/**
 * Rename entry `index` of an ID-keyed collection and the references to it
 * (branch IDs in assertions, relays and annotations; layer IDs on elements).
 * Refused, returning false, for an empty, overlong or already used ID.
 */
export function renameEntry(
    bench: Bench,
    collection: Exclude<BenchCollection, 'annotations'>,
    index: number,
    id: string,
): boolean {
    const list = (bench[collection] ?? []) as { id: string }[];
    const entry = list[index];
    if (!entry || !id || id.length > 64 || list.some((e, i) => i !== index && e.id === id))
        return false;
    const old = entry.id;
    entry.id = id;
    if (collection === 'branches') {
        for (const a of bench.assertions ?? [])
            a.branches = a.branches.map((b) => (b === old ? id : b)) as [string, string];
        for (const r of bench.relays ?? []) if (r.branch === old) r.branch = id;
        for (const n of bench.annotations ?? [])
            if ('branch' in n.target && n.target.branch === old) n.target = { branch: id };
    } else if (collection === 'layers') {
        for (const e of bench.elements) if (e.layer === old) e.layer = id;
    }
    return true;
}

/**
 * Seat the members of `layer` (every layer when omitted) at its height, as the
 * engine expects; periscope mirrors keep their own heights. A staged member's
 * reference pose is set from the stage's current reading, so the stage puts it
 * at the layer height.
 */
export function seatOnLayers(bench: Bench, layer?: BenchLayer): void {
    const periscope = new Set((bench.periscopes ?? []).flatMap((p) => [p.lower, p.upper]));
    for (const e of bench.elements) {
        const height = (bench.layers ?? []).find((l) => l.id === e.layer)?.height_mm;
        if (height === undefined || periscope.has(e.id) || (layer && e.layer !== layer.id))
            continue;
        e.position = [e.position[0], e.position[1], height];
        for (const stage of bench.stages ?? []) {
            const pose = stage.reference_pose[e.id];
            if (pose)
                pose.position = [
                    pose.position[0],
                    pose.position[1],
                    height - stage.axis[2] * stageDisplacement(stage),
                ];
        }
    }
}

/** Set a layer's height and seat its members there. */
export function setLayerHeight(bench: Bench, layer: BenchLayer, height: number): void {
    layer.height_mm = height;
    seatOnLayers(bench, layer);
}

/** Join a periscope to another mirror pair; a mirror it lets go returns to its layer height. */
export function setPeriscopePair(
    bench: Bench,
    periscope: BenchPeriscope,
    [lower, upper]: [string, string],
): void {
    periscope.lower = lower;
    periscope.upper = upper;
    seatOnLayers(bench);
}

/**
 * Point every fold whose route is whole at the input its route arrives at: one
 * a branch declares for the same last output, else "in". Run after branches
 * change, since folds follow their declarations.
 */
export function syncFoldInputs(bench: Bench): void {
    for (const fold of bench.folds ?? []) {
        const route = branchRoute(bench, fold);
        if (route) fold.to.port = arrivalInput(bench, route[route.length - 1]!);
    }
}

function stageDisplacement(stage: BenchStage): number {
    return stage.position_mm + (stage.pzt ? stage.pzt.value_um / 1000 : 0);
}

/**
 * Set a stage's members. A new member's reference pose is its current pose
 * moved back along the axis by the stage displacement, so it stays where it is;
 * members that stay keep their pose and removed ones lose it. Elements on
 * another stage are left out, since a part rides one stage only. A stage needs
 * a member: false, with nothing changed, when none of `members` qualifies.
 */
export function setStageMembers(bench: Bench, stage: BenchStage, members: string[]): boolean {
    const elsewhere = new Set(
        (bench.stages ?? []).filter((s) => s !== stage).flatMap((s) => s.members),
    );
    const shift = stageDisplacement(stage);
    const poses: BenchStage['reference_pose'] = {};
    for (const id of new Set(members)) {
        const element = bench.elements.find((e) => e.id === id);
        if (!element || elsewhere.has(id)) continue;
        poses[id] = stage.reference_pose[id] ?? {
            position: element.position.map((x, i) => x - stage.axis[i]! * shift) as Vec3,
            rotation: [...(element.rotation ?? [0, 0, 0])] as Vec3,
        };
    }
    if (!Object.keys(poses).length) return false;
    stage.members = Object.keys(poses);
    stage.reference_pose = poses;
    return true;
}

/** Switch a zone between a rectangle and a polygon, keeping its extent. */
export function setZoneShape(zone: BenchZone, shape: 'rect' | 'polygon'): void {
    if (shape === 'polygon' && zone.rect) {
        const { min, max } = zone.rect;
        zone.polygon_mm = [
            [min[0], min[1]],
            [max[0], min[1]],
            [max[0], max[1]],
            [min[0], max[1]],
        ];
        delete zone.rect;
    } else if (shape === 'rect' && zone.polygon_mm) {
        const xs = zone.polygon_mm.map((p) => p[0]);
        const ys = zone.polygon_mm.map((p) => p[1]);
        zone.rect = {
            min: [Math.min(...xs), Math.min(...ys)],
            max: [Math.max(...xs), Math.max(...ys)],
        };
        delete zone.polygon_mm;
    }
}

/** "x, y; x, y; …" → points, or null when any pair is not two finite numbers. */
export function parsePoints(text: string): [number, number][] | null {
    const pairs = text
        .split(';')
        .map((pair) => pair.trim())
        .filter(Boolean);
    const points: [number, number][] = [];
    for (const pair of pairs) {
        const numbers = pair
            .split(/[\s,]+/)
            .filter(Boolean)
            .map(Number);
        if (numbers.length !== 2 || !numbers.every(Number.isFinite)) return null;
        points.push([numbers[0]!, numbers[1]!]);
    }
    return points;
}
export function formatPoints(points: [number, number][]): string {
    return points.map(([x, y]) => `${x}, ${y}`).join('; ');
}

/** Comma- or space-separated IDs, deduplicated in order. */
export function parseIds(text: string): string[] {
    return [...new Set(text.split(/[\s,]+/).filter(Boolean))];
}

/** Point an annotation at an element/source or a branch. */
export function setAnnotationTarget(
    annotation: BenchAnnotation,
    kind: 'element' | 'branch',
    id: string,
): void {
    annotation.target = kind === 'element' ? { element: id } : { branch: id };
}
export function annotationTarget(annotation: BenchAnnotation): ['element' | 'branch', string] {
    return 'element' in annotation.target
        ? ['element', annotation.target.element]
        : ['branch', annotation.target.branch];
}

/** Turn an element's substrate on or off; splitters and PBS name their coated face. */
export function setSubstrate(element: BenchElement, on: boolean): void {
    if (!on) {
        delete element.substrate;
        return;
    }
    const substrate: BenchSubstrate = { material: 'N-BK7', thickness_mm: 3 };
    if (element.kind === 'splitter' || element.kind === 'pbs') substrate.coated_face = 'front';
    element.substrate = substrate;
}

/** Turn an element's phase plate on or off (a half wave at 633 nm). */
export function setPhase(element: BenchElement, on: boolean): void {
    if (on) element.phase = { waves: 0.5, at_wavelength_nm: 633 };
    else delete element.phase;
}

/** Declare the splitter's output phases, starting from the symmetric π/2 the engine assumes. */
export function setSplitterPhase(element: BenchElement, on: boolean): void {
    if (on) element.splitter_phase = { reflected_rad: Math.PI / 2, transmitted_rad: 0 };
    else delete element.splitter_phase;
}

/**
 * Whether the splitter stays passive, as the engine checks (bench.rs):
 * R + T + 2√(RT)·|cos(φr − φt)| ≤ 1 at each source wavelength, with R = T = ½
 * for a lossless PBS, coated or Fresnel splitter. φr, φt are the declared
 * phases or the symmetric π/2, 0; a phase plate on the element adds to φt.
 */
export function splitterPassive(element: BenchElement, wavelengths: number[] = []): boolean {
    const plate = element.phase;
    if (!element.splitter_phase && !plate) return true;
    const phase = element.splitter_phase ?? { reflected_rad: Math.PI / 2, transmitted_rad: 0 };
    const lossless = element.kind === 'pbs' || !!element.coating || element.index != null;
    const [r, t] = lossless ? [0.5, 0.5] : [element.reflectance, element.transmittance];
    const design = plate ? (plate.radians ?? 2 * Math.PI * (plate.waves ?? 0)) : 0;
    const at = wavelengths.length ? wavelengths : [plate?.at_wavelength_nm ?? 1000];
    return at.every((wavelength) => {
        const added = plate ? (design * plate.at_wavelength_nm) / wavelength : 0;
        const cos = Math.abs(Math.cos(phase.reflected_rad - phase.transmitted_rad - added));
        return r + t + 2 * Math.sqrt(r * t) * cos - 1 <= 1e-9;
    });
}

/** The engine's phase plate ranges (bench.rs, element validation). */
export const PHASE_LIMITS = { radians: 1e6, waves: 1e5 } as const;

/** The phase restated in `unit`, or null when it falls outside the engine's range there. */
function phaseIn(phase: BenchPhasePlate, unit: 'radians' | 'waves'): number | null {
    const value =
        unit === 'radians'
            ? (phase.radians ?? (phase.waves ?? 0) * 2 * Math.PI)
            : (phase.waves ?? (phase.radians ?? 0) / (2 * Math.PI));
    return Math.abs(value) <= PHASE_LIMITS[unit] ? value : null;
}

/** Whether the phase can be restated in `unit` within the engine's range. */
export function canSetPhaseUnit(phase: BenchPhasePlate, unit: 'radians' | 'waves'): boolean {
    return phaseIn(phase, unit) !== null;
}

/**
 * Restate a phase plate in radians or waves, keeping its phase: false, with
 * nothing changed, when the phase falls outside the engine's range in `unit`.
 */
export function setPhaseUnit(phase: BenchPhasePlate, unit: 'radians' | 'waves'): boolean {
    const value = phaseIn(phase, unit);
    if (value === null) return false;
    delete phase.radians;
    delete phase.waves;
    phase[unit] = value;
    return true;
}

/**
 * Rename output `old` of part `id` in the connections leaving it and in the
 * branches and folds that start at it or select it along the way.
 */
export function renamePort(bench: Bench, id: string, old: string, port: string): void {
    for (const c of bench.connections) if (c.from === id && c.port === old) c.port = port;
    const fix = (p: BenchPort) => {
        if (p.element === id && p.port === old) p.port = port;
    };
    for (const branch of [...(bench.branches ?? []), ...(bench.folds ?? [])]) {
        fix(branch.from);
        branch.via?.forEach(fix);
    }
}

/** A region port name the engine accepts on `element`, other than `except`'s own. */
export function validRegionPort(
    element: BenchElement,
    port: string,
    except?: BenchRegion,
): boolean {
    return (
        port.length >= 1 &&
        port.length <= 32 &&
        port !== 'in' &&
        port !== 'mount' &&
        !(element.regions ?? []).some((r) => r !== except && r.port === port)
    );
}

/**
 * Why `element` cannot take another region, as a `benchForms` message key, or
 * null: periscope mirrors stay whole, coated or scattering parts take no
 * regions, and there are at most MAX_REGIONS.
 */
export function regionBlock(bench: Bench, element: BenchElement): string | null {
    if ((bench.periscopes ?? []).some((p) => p.lower === element.id || p.upper === element.id))
        return 'regionInPeriscope';
    if (element.coating || element.scatter) return 'regionCoated';
    if ((element.regions?.length ?? 0) >= MAX_REGIONS) return 'regionLimit';
    return null;
}

/**
 * A new region with a free port name, centred on the element, or null when
 * `regionBlock` refuses. The first region replaces the element's nominal
 * output, so what left that output now leaves the region.
 */
export function addRegion(bench: Bench, element: BenchElement): BenchRegion | null {
    if (regionBlock(bench, element)) return null;
    const nominal = element.regions?.length ? [] : benchElementPorts(element);
    const region: BenchRegion = {
        port: uniqueId(
            'r',
            (element.regions ?? []).map((r) => r.port),
        ),
        shape: { kind: 'circle', center: [0, 0], radius: Math.max(0.5, element.aperture / 4) },
    };
    (element.regions ??= []).push(region);
    for (const old of nominal) renamePort(bench, element.id, old, region.port);
    return region;
}

/**
 * What leaves region `index` and would break without it: its connections and
 * the branches and folds that start at or select it. The last region has none,
 * since removing it hands everything back to the nominal output.
 */
export function regionUsers(bench: Bench, element: BenchElement, index: number): string[] {
    const port = element.regions?.[index]?.port;
    if (port === undefined || element.regions!.length === 1) return [];
    const at = (p: BenchPort) => p.element === element.id && p.port === port;
    return [
        ...bench.connections
            .filter((c) => c.from === element.id && c.port === port)
            .map((c) => `→${c.to}`),
        ...[...(bench.branches ?? []), ...(bench.folds ?? [])]
            .filter((b) => at(b.from) || b.via?.some(at))
            .map((b) => b.id),
    ];
}

/**
 * Remove region `index`; false, with nothing changed, while `regionUsers`
 * lists anything. Removing the last region hands its connections and
 * references back to the element's nominal output.
 */
export function removeRegion(bench: Bench, element: BenchElement, index: number): boolean {
    const region = element.regions?.[index];
    if (!region || regionUsers(bench, element, index).length) return false;
    element.regions!.splice(index, 1);
    if (element.regions!.length) return true;
    delete element.regions;
    renamePort(bench, element.id, region.port, benchElementPorts(element)[0]!);
    return true;
}

/** Rename a region's port and its references; false (no change) for a name the engine refuses. */
export function renameRegion(
    bench: Bench,
    element: BenchElement,
    region: BenchRegion,
    port: string,
): boolean {
    if (!validRegionPort(element, port, region)) return false;
    renamePort(bench, element.id, region.port, port);
    region.port = port;
    return true;
}

/** Switch a region between a circle and a rectangle of the same centre and extent. */
export function setRegionShape(region: BenchRegion, kind: 'circle' | 'rect'): void {
    const shape = region.shape;
    if (shape.kind === kind) return;
    region.shape =
        shape.kind === 'circle'
            ? { kind: 'rect', center: shape.center, size: [2 * shape.radius, 2 * shape.radius] }
            : { kind: 'circle', center: shape.center, radius: Math.min(...shape.size) / 2 };
}
