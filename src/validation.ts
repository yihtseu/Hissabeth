import { tr } from './i18n';
import { benchProblems } from './bench';
import { paletteColor } from './color';
import type {
    Field,
    FieldType,
    Glass,
    Interaction,
    OpticalSystem,
    PupilKind,
    Wavelength,
} from './types';

export const FIELD_TYPES: readonly FieldType[] = ['angle', 'object_height', 'image_height'];
export const PUPIL_KINDS: readonly PupilKind[] = [
    'entrance_pupil_diameter',
    'f_number',
    'object_na',
    'image_na',
];
export const INTERACTIONS: readonly Interaction[] = ['refract', 'reflect', 'dummy'];

/**
 * Canonical JSON text: object keys sorted recursively, array order and every primitive kept exactly.
 * Two values that differ only in object property order produce the same text.
 */
export function canonicalJson(value: unknown): string {
    if (Array.isArray(value)) return `[${value.map((v) => canonicalJson(v ?? null)).join(',')}]`;
    if (typeof value === 'object' && value !== null) {
        const o = value as Record<string, unknown>;
        const parts = Object.keys(o)
            .toSorted()
            .filter((k) => o[k] !== undefined)
            .map((k) => `${JSON.stringify(k)}:${canonicalJson(o[k])}`);
        return `{${parts.join(',')}}`;
    }
    return JSON.stringify(value) ?? 'null';
}

export const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

export const newField = (n = 0): Field => ({
    x: 0,
    y: 0,
    weight: 1,
    vignetting: [0, 0, 0, 0],
    color: paletteColor(n),
});
export const newWavelength = (n = 0): Wavelength => ({
    value: 587.5618,
    weight: 1,
    color: paletteColor(n),
});

/** Why an object at infinity cannot have this profile, or '' when it is valid. A conic alone has no shape at radius 0. */
export function infiniteObjectProblem(s: OpticalSystem): string {
    if (s.object_distance !== null) return '';
    const o = s.object_surface;
    const planar = o.radius === 0 && o.even.every((c) => c === 0) && o.odd.every((c) => c === 0);
    if (!planar) return tr('validation.m1');
    if (o.clear_aperture) return tr('validation.m2');
    return '';
}

/** Custom glasses are addressed as NAME_CATALOG, matching the backend's Glass::key. */
export const glassKey = (g: Glass): string => `${g.name}_${g.catalog}`;

/**
 * Required numeric ranges and index bounds only. Physical consistency (materials,
 * ray aiming, pupil feasibility, …) is left to the backend, whose errors are shown as-is.
 */
export function validateSystem(s: OpticalSystem): string[] {
    const p: string[] = benchProblems(s.bench);
    if (s.name.length > 256) p.push(tr('validation.m59'));
    if (s.note.length > 100_000) p.push(tr('validation.m60'));
    if (s.surfaces.length < 1 || s.surfaces.length > 128) p.push(tr('validation.m61'));
    if (s.wavelengths.length < 1 || s.wavelengths.length > 32) p.push(tr('validation.m62'));
    if (s.fields.length < 1 || s.fields.length > 64) p.push(tr('validation.m63'));
    if (s.reference_wavelength >= s.wavelengths.length) p.push(tr('validation.m64'));
    if (s.stop_index >= s.surfaces.length) p.push(tr('validation.m65'));
    if (!(s.pupil.value > 0)) p.push(tr('validation.m66'));
    if (s.object_label.length > 256) p.push(tr('validation.m67'));
    if (s.image_label.length > 256) p.push(tr('validation.m68'));
    if (s.object_material.trim() === '') p.push(tr('validation.m69'));
    for (const [name, e] of [
        ['Object surface', s.object_surface],
        ['Image surface', s.image_surface],
    ] as const) {
        if (!(e.aperture > 0)) p.push(tr('validation.m70', { p0: name }));
        if (e.even.length > 16) p.push(tr('validation.m71', { p0: name }));
        if (e.odd.length > 20) p.push(tr('validation.m72', { p0: name }));
    }
    const infinite = infiniteObjectProblem(s);
    if (infinite) p.push(infinite);
    if (s.object_distance !== null && !(s.object_distance > 0)) p.push(tr('validation.m73'));
    if (s.field_type !== 'angle' && s.object_distance === null) p.push(tr('validation.m74'));
    if (s.custom_glasses.length > 10_000) p.push(tr('validation.m75'));
    const keys = new Set<string>();
    for (const g of s.custom_glasses) {
        const k = glassKey(g);
        if (keys.has(k)) p.push(tr('validation.m76', { p0: k }));
        keys.add(k);
    }
    s.wavelengths.forEach((w, i) => {
        if (w.value < 100 || w.value > 20000) p.push(tr('validation.m77', { p0: i + 1 }));
        if (w.weight < 0) p.push(tr('validation.m78', { p0: i + 1 }));
    });
    if (!s.wavelengths.some((w) => w.weight > 0)) p.push(tr('validation.m79'));
    s.fields.forEach((f, i) => {
        const n = i + 1;
        if (f.weight < 0) p.push(tr('validation.m80', { p0: n }));
        if (s.field_type === 'angle' && (Math.abs(f.x) >= 80 || Math.abs(f.y) >= 80))
            p.push(tr('validation.m81', { p0: n }));
        if (f.vignetting.some((v) => !Number.isFinite(v) || v >= 1))
            p.push(tr('validation.m82', { p0: n }));
    });
    if (!s.fields.some((f) => f.weight > 0)) p.push(tr('validation.m83'));
    s.surfaces.forEach((x, i) => {
        const n = i + 1;
        if (x.label.length > 256) p.push(tr('validation.m84', { p0: n }));
        if (!(x.aperture > 0)) p.push(tr('validation.m85', { p0: n }));
        if (x.even.length > 16) p.push(tr('validation.m86', { p0: n }));
        if (x.odd.length > 20) p.push(tr('validation.m87', { p0: n }));
        const g = x.gap_solve;
        if (g.kind === 'pickup' && g.source >= s.surfaces.length)
            p.push(tr('validation.m88', { p0: n }));
        else if (g.kind === 'pickup' && g.source === i) p.push(tr('validation.m89', { p0: n }));
        if (g.kind === 'overall_length') {
            if (g.first >= g.last || g.last > s.surfaces.length)
                p.push(tr('validation.m90', { p0: n }));
            else if (i < g.first || i >= g.last) p.push(tr('validation.m91', { p0: n }));
        }
    });
    return p;
}

/** Parse a comma/space separated list; null when any entry is not a finite number. */
export function parseNumberList(text: string): number[] | null {
    const parts = text.split(/[\s,;]+/).filter((t) => t !== '');
    const values = parts.map(Number);
    return values.every(Number.isFinite) ? values : null;
}

export function fieldUnit(t: FieldType): string {
    return t === 'angle' ? '°' : 'mm';
}

/** Human label for a stored field number, e.g. "2: (0, 5)°". */
export function fieldLabel(s: OpticalSystem, i: number): string {
    const f = s.fields[i];
    if (!f) return `${i + 1}`;
    const where = f.x === 0 ? `${f.y}` : `(${f.x}, ${f.y})`;
    const kind = s.field_type === 'angle' ? '' : s.field_type === 'object_height' ? ' obj' : ' img';
    return `${i + 1}: ${where}${fieldUnit(s.field_type)}${kind}`;
}
