/**
 * Shaded solid models of bench parts for the interactive 3D view.
 *
 * Every part is built from convex primitives (boxes, cylinders, ring
 * segments, solids of revolution). The view culls back faces, shades each
 * face from a fixed light, and paints primitives far to near, so plain SVG
 * polygons read as solid hardware without a WebGL context.
 */
import {
    benchRotate,
    type Bench,
    type BenchElement,
    type BenchSegment,
    type BenchSource,
    type Vec3,
} from './bench';

type Rgb = [number, number, number];
interface Face {
    pts: Vec3[];
    color: Rgb;
    /** Shine of the face: 0 for matte anodising, up to 1 for a mirror coating. */
    gloss: number;
}
interface Prim {
    faces: Face[];
    /** Below 1 the primitive is glass: back faces show and nothing is culled. */
    opacity: number;
}
export interface SolidFace {
    points: string;
    fill: string;
    opacity: number;
}
export interface SolidView {
    /** Unit vector from the scene toward the viewer. */
    toViewer: Vec3;
    project: (p: Vec3) => [number, number];
}

const BLACK: Rgb = [44, 47, 54];
const STEEL: Rgb = [178, 184, 192];
const PLATE: Rgb = [72, 77, 86];
const BRASS: Rgb = [196, 162, 92];
const LIGHT: Vec3 = norm([-0.38, -0.52, 0.76]);

function add(a: Vec3, b: Vec3): Vec3 {
    return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}
function sub(a: Vec3, b: Vec3): Vec3 {
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}
function scale(a: Vec3, k: number): Vec3 {
    return [a[0] * k, a[1] * k, a[2] * k];
}
function dot(a: Vec3, b: Vec3): number {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}
function cross(a: Vec3, b: Vec3): Vec3 {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}
function norm(a: Vec3): Vec3 {
    const n = Math.hypot(a[0], a[1], a[2]) || 1;
    return [a[0] / n, a[1] / n, a[2] / n];
}
function mean(points: Vec3[]): Vec3 {
    const s = points.reduce(add, [0, 0, 0]);
    return scale(s, 1 / points.length);
}
/** Two unit vectors perpendicular to `axis` and to each other. */
function across(axis: Vec3): [Vec3, Vec3] {
    const a = norm(axis);
    const helper: Vec3 = Math.abs(a[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0];
    const u = norm(cross(helper, a));
    return [u, cross(a, u)];
}

/** A box from its centre and three half-extent vectors. */
function box(c: Vec3, ex: Vec3, ey: Vec3, ez: Vec3, color: Rgb, opacity = 1, gloss = 0.1): Prim {
    const v = (i: number, j: number, k: number) =>
        add(add(add(c, scale(ex, i)), scale(ey, j)), scale(ez, k));
    const quads: Vec3[][] = [
        [v(1, -1, -1), v(1, 1, -1), v(1, 1, 1), v(1, -1, 1)],
        [v(-1, -1, -1), v(-1, -1, 1), v(-1, 1, 1), v(-1, 1, -1)],
        [v(-1, 1, -1), v(-1, 1, 1), v(1, 1, 1), v(1, 1, -1)],
        [v(-1, -1, -1), v(1, -1, -1), v(1, -1, 1), v(-1, -1, 1)],
        [v(-1, -1, 1), v(1, -1, 1), v(1, 1, 1), v(-1, 1, 1)],
        [v(-1, -1, -1), v(-1, 1, -1), v(1, 1, -1), v(1, -1, -1)],
    ];
    return { faces: quads.map((pts) => ({ pts, color, gloss })), opacity };
}

/** A cylinder between two points; the caps can carry their own colour and gloss. */
function cylinder(
    p0: Vec3,
    p1: Vec3,
    r: number,
    color: Rgb,
    options: { cap0?: Rgb; cap1?: Rgb; gloss1?: number; opacity?: number; n?: number } = {},
): Prim {
    const n = options.n ?? 24;
    const [u, w] = across(sub(p1, p0));
    const rim = (c: Vec3) =>
        Array.from({ length: n }, (_, i) => {
            const a = (2 * Math.PI * i) / n;
            return add(c, add(scale(u, r * Math.cos(a)), scale(w, r * Math.sin(a))));
        });
    const a = rim(p0);
    const b = rim(p1);
    const faces: Face[] = a.map((_, i) => ({
        pts: [a[i]!, a[(i + 1) % n]!, b[(i + 1) % n]!, b[i]!],
        color,
        gloss: 0.25,
    }));
    faces.push({ pts: a, color: options.cap0 ?? color, gloss: 0.1 });
    faces.push({ pts: b, color: options.cap1 ?? color, gloss: options.gloss1 ?? 0.1 });
    return { faces, opacity: options.opacity ?? 1 };
}

/** A flat ring (lens cell, rotation mount, iris) as convex segments. */
function ring(p0: Vec3, p1: Vec3, rIn: number, rOut: number, color: Rgb, n = 24): Prim[] {
    const [u, w] = across(sub(p1, p0));
    const at = (c: Vec3, r: number, i: number) => {
        const a = (2 * Math.PI * i) / n;
        return add(c, add(scale(u, r * Math.cos(a)), scale(w, r * Math.sin(a))));
    };
    return Array.from({ length: n }, (_, i) => {
        const [ai, ao, bi, bo] = [at(p0, rIn, i), at(p0, rOut, i), at(p1, rIn, i), at(p1, rOut, i)];
        const [ai2, ao2, bi2, bo2] = [
            at(p0, rIn, i + 1),
            at(p0, rOut, i + 1),
            at(p1, rIn, i + 1),
            at(p1, rOut, i + 1),
        ];
        return {
            opacity: 1,
            faces: [
                { pts: [ao, ao2, bo2, bo], color, gloss: 0.25 },
                { pts: [ai, bi, bi2, ai2], color, gloss: 0.1 },
                { pts: [ai, ai2, ao2, ao], color, gloss: 0.15 },
                { pts: [bi, bo, bo2, bi2], color, gloss: 0.15 },
                { pts: [ai, ao, bo, bi], color, gloss: 0.1 },
                { pts: [ai2, bi2, bo2, ao2], color, gloss: 0.1 },
            ],
        };
    });
}

/** A solid of revolution about `axis` through `c`, from a profile of [along, radius]. */
function revolve(c: Vec3, axis: Vec3, profile: [number, number][], color: Rgb, opacity: number) {
    const n = 24;
    const ax = norm(axis);
    const [u, w] = across(ax);
    const at = ([x, r]: [number, number], i: number) => {
        const a = (2 * Math.PI * i) / n;
        return add(add(c, scale(ax, x)), add(scale(u, r * Math.cos(a)), scale(w, r * Math.sin(a))));
    };
    const faces: Face[] = [];
    for (let k = 0; k + 1 < profile.length; k++) {
        for (let i = 0; i < n; i++) {
            faces.push({
                pts: [
                    at(profile[k]!, i),
                    at(profile[k]!, i + 1),
                    at(profile[k + 1]!, i + 1),
                    at(profile[k + 1]!, i),
                ],
                color,
                gloss: 0.9,
            });
        }
    }
    return { faces, opacity };
}

/** Profile of a lens: domed or dished faces, exaggerated so its form reads at bench scale. */
function lensProfile(r: number, focal: number, plano: boolean): [number, number][] {
    const edge = focal < 0 ? 0.32 * r : 0.1 * r;
    const sag = (focal < 0 ? -0.12 : 0.2) * r;
    const steps = 6;
    const side = (sign: 1 | -1, flat: boolean) =>
        Array.from({ length: steps + 1 }, (_, i) => {
            const t = sign > 0 ? i / steps : 1 - i / steps;
            const rad = t * r;
            const bulge = flat ? 0 : sag * (1 - t * t);
            return [sign * (edge / 2 + bulge), rad] as [number, number];
        });
    return [...side(-1, plano), ...side(1, false)];
}

const ONE_SIDED: ReadonlySet<BenchElement['kind']> = new Set([
    'mirror',
    'curved_mirror',
    'detector',
    'blocker',
]);

/**
 * Which side of an element the light arrives from: `-1` when the dominant
 * incoming ray travels along the element's +X normal (so a one-sided optic's
 * active face flips 180° around local Z to face the beam), else `1`.
 * Matches `bench_layout3d.rs::lit_side`, falling back to nominal connections
 * when no traced segment currently strikes the element.
 */
export function litSide(
    e: BenchElement,
    segments?: readonly BenchSegment[],
    bench?: Pick<Bench, 'sources' | 'elements' | 'connections'>,
): 1 | -1 {
    const normal = benchRotate([1, 0, 0], e.rotation ?? [0, 0, 0]);
    if (segments?.length) {
        let best: BenchSegment | null = null;
        for (const s of segments) {
            if (s.status !== 'substrate' && s.element === e.id) {
                if (!best || s.power > best.power) best = s;
            }
        }
        if (best) {
            return dot(sub(best.to, best.from), normal) > 0 ? -1 : 1;
        }
    }
    if (bench) {
        const link = bench.connections.find((c) => c.to === e.id);
        if (link) {
            const origin =
                bench.sources.find((s) => s.id === link.from)?.position ??
                bench.elements.find((el) => el.id === link.from)?.position;
            if (origin) {
                return dot(sub(e.position, origin), normal) > 0 ? -1 : 1;
            }
        }
    }
    return 1;
}

/** Map from element-local coordinates (x along the optic normal) to world. */
function frameOf(e: BenchElement, side: 1 | -1 = 1): (v: Vec3) => Vec3 {
    const rotation = e.rotation ?? [0, 0, 0];
    return (v) => add(e.position, benchRotate([v[0] * side, v[1] * side, v[2]], rotation));
}

/** Pedestal under a part: base plate, post holder and post, up to `top` (world z). */
function pedestal(at: Vec3, top: number, tableZ: number, yaw: number, base: [number, number]) {
    if (top - tableZ < 8) return [];
    const a = (yaw * Math.PI) / 180;
    const ex: Vec3 = [(Math.cos(a) * base[0]) / 2, (Math.sin(a) * base[0]) / 2, 0];
    const ey: Vec3 = [(-Math.sin(a) * base[1]) / 2, (Math.cos(a) * base[1]) / 2, 0];
    const plate = 4;
    const prims: Prim[] = [
        box([at[0], at[1], tableZ + plate / 2], ex, ey, [0, 0, plate / 2], PLATE),
    ];
    const height = top - tableZ - plate;
    const holderTop = tableZ + plate + Math.min(height * 0.45, 60);
    if (height > 30) {
        prims.push(
            cylinder([at[0], at[1], tableZ + plate], [at[0], at[1], holderTop], 8, BLACK, {
                n: 20,
            }),
        );
        prims.push(
            cylinder(
                [at[0], at[1], holderTop - 6],
                [at[0] + 11, at[1], holderTop - 6],
                2.2,
                BRASS,
                {
                    n: 10,
                },
            ),
        );
    }
    prims.push(
        cylinder(
            [at[0], at[1], height > 30 ? holderTop : tableZ + plate],
            [at[0], at[1], top],
            6.35,
            STEEL,
            {
                n: 20,
            },
        ),
    );
    return prims;
}

const WAVE: Record<string, Rgb> = {
    splitter: [168, 140, 214],
    pbs: [150, 120, 210],
    waveplate: [88, 196, 180],
    polarizer: [232, 168, 72],
};

/** Shaded primitives of one bench element, its pedestal included. */
function elementPrims(e: BenchElement, tableZ: number, side: 1 | -1 = 1): Prim[] {
    const r = Math.max(2, e.body_radius);
    const flip: 1 | -1 = !e.substrate && ONE_SIDED.has(e.kind) ? side : 1;
    const at = frameOf(e, flip);
    const p = (x: number, y = 0, z = 0) => at([x, y, z]);
    const axisX = sub(p(1), p(0));
    const axisY = sub(p(0, 1), p(0));
    const axisZ = sub(p(0, 0, 1), p(0));
    const prims: Prim[] = [];
    let bottom = r;
    switch (e.kind) {
        case 'mirror':
        case 'curved_mirror': {
            const t = 0.45 * r;
            const face: Rgb = e.kind === 'mirror' ? [206, 222, 238] : [222, 180, 104];
            prims.push(cylinder(p(-t), p(0), r, [150, 160, 172], { cap1: face, gloss1: 1 }));
            const d = 0.35 * r;
            const half = 1.3 * r;
            prims.push(
                box(
                    p(-t - d / 2),
                    scale(axisX, d / 2),
                    scale(axisY, half),
                    scale(axisZ, half),
                    BLACK,
                ),
            );
            prims.push(...ring(p(-t), p(-0.1 * t), r, 1.12 * r, BLACK, 20));
            for (const [y, z] of [
                [0.95, 0.95],
                [-0.95, 0.95],
                [0.95, -0.95],
            ] as const)
                prims.push(
                    cylinder(
                        p(-t - d, y * r, z * r),
                        p(-t - d - 0.55 * r, y * r, z * r),
                        0.13 * r,
                        BRASS,
                        {
                            n: 10,
                        },
                    ),
                );
            bottom = half;
            break;
        }
        case 'lens': {
            const plano = e.lens_form === 'plano';
            prims.push(
                revolve(p(0), axisX, lensProfile(r, e.focal_length, plano), [120, 196, 226], 0.42),
            );
            const t = 0.24 * r;
            prims.push(...ring(p(-t), p(t), 0.98 * r, 1.24 * r, BLACK, 20));
            bottom = 1.24 * r;
            break;
        }
        case 'lens_group':
            break;
        case 'splitter': {
            const t = 0.22 * r;
            prims.push(cylinder(p(-t), p(0), r, WAVE.splitter!, { opacity: 0.45, gloss1: 0.9 }));
            prims.push(...ring(p(-t * 1.6), p(t * 0.6), r, 1.18 * r, BLACK, 20));
            bottom = 1.18 * r;
            break;
        }
        case 'pbs': {
            const s = 0.72 * r;
            const c = Math.SQRT1_2;
            const e1 = add(scale(axisX, c * s), scale(axisY, c * s));
            const e2 = add(scale(axisX, -c * s), scale(axisY, c * s));
            prims.push(box(p(0), e1, e2, scale(axisZ, s), WAVE.pbs!, 0.38, 0.9));
            prims.push({
                opacity: 0.55,
                faces: [
                    {
                        pts: [
                            p(0, -Math.SQRT2 * s, -s),
                            p(0, Math.SQRT2 * s, -s),
                            p(0, Math.SQRT2 * s, s),
                            p(0, -Math.SQRT2 * s, s),
                        ],
                        color: [110, 80, 170],
                        gloss: 0.6,
                    },
                ],
            });
            prims.push(
                box(
                    p(0, 0, -s - 2),
                    scale(axisX, 1.1 * s),
                    scale(axisY, 1.1 * s),
                    scale(axisZ, 2),
                    BLACK,
                ),
            );
            bottom = s + 4;
            break;
        }
        case 'waveplate':
        case 'polarizer': {
            const t = 0.3 * r;
            const inner = Math.min(0.8 * r, Math.max(e.aperture, 0.4 * r));
            prims.push(
                cylinder(p(-0.04 * r), p(0.04 * r), inner, WAVE[e.kind]!, {
                    opacity: 0.5,
                    gloss1: 0.8,
                }),
            );
            prims.push(...ring(p(-t), p(t), inner, 1.3 * r, BLACK, 24));
            prims.push(
                cylinder(p(0, 0, 1.3 * r), p(0, 0, 1.3 * r + 0.25 * r), 0.1 * r, [236, 238, 242], {
                    n: 8,
                }),
            );
            bottom = 1.3 * r;
            break;
        }
        case 'detector': {
            const depth = 0.9 * r;
            prims.push(
                box(
                    p(-depth / 2),
                    scale(axisX, depth / 2),
                    scale(axisY, r),
                    scale(axisZ, r),
                    [58, 62, 70],
                ),
            );
            prims.push(
                box(
                    p(0.02 * r),
                    scale(axisX, 0.02 * r),
                    scale(axisY, 0.5 * r),
                    scale(axisZ, 0.5 * r),
                    [36, 120, 96],
                    1,
                    0.9,
                ),
            );
            prims.push(
                cylinder(p(-depth / 2, 0, r), p(-depth / 2, 0, 1.35 * r), 0.16 * r, STEEL, {
                    n: 12,
                }),
            );
            break;
        }
        case 'aperture': {
            const inner = Math.min(0.95 * r, Math.max(0.5, e.aperture));
            const t = 0.12 * r;
            prims.push(
                ...ring(p(-t), p(t), inner, inner + 0.25 * (1.2 * r - inner), [104, 110, 120], 24),
            );
            prims.push(
                ...ring(
                    p(-t * 1.6),
                    p(t * 1.6),
                    inner + 0.25 * (1.2 * r - inner),
                    1.2 * r,
                    BLACK,
                    24,
                ),
            );
            bottom = 1.2 * r;
            break;
        }
        case 'blocker':
            prims.push(cylinder(p(-1.2 * r), p(0), r, [34, 35, 40], { cap1: [22, 22, 26], n: 20 }));
            prims.push(...ring(p(-0.15 * r), p(0.05 * r), 0.7 * r, r * 1.02, [70, 72, 80], 20));
            break;
    }
    const yaw = e.rotation?.[2] ?? 0;
    const base: [number, number] = e.mount?.base_size ?? [25.4, 50.8];
    prims.push(...pedestal(e.position, e.position[2] - bottom, tableZ, yaw, base));
    return prims;
}

/** A laser head behind its launch point, with its exit aperture lit in the beam colour. */
function sourcePrims(s: BenchSource, tableZ: number): Prim[] {
    const dir = norm(s.direction);
    const [u, w] = across(dir);
    const half = 16;
    const length = 110;
    const back = add(s.position, scale(dir, -14));
    const centre = add(back, scale(dir, -length / 2));
    const up: Vec3 =
        Math.abs(w[2]) >= Math.abs(u[2])
            ? w[2] < 0
                ? scale(w, -1)
                : w
            : u[2] < 0
              ? scale(u, -1)
              : u;
    const side = norm(cross(dir, up));
    const prims: Prim[] = [
        box(
            centre,
            scale(dir, length / 2),
            scale(side, half),
            scale(up, half),
            [226, 229, 234],
            1,
            0.3,
        ),
        box(
            add(back, scale(dir, -length + 4)),
            scale(dir, 4),
            scale(side, half + 1),
            scale(up, half + 1),
            BLACK,
        ),
        cylinder(back, add(back, scale(dir, 10)), 7, BLACK, {
            cap1: beamRgb(s.wavelength),
            gloss1: 1,
            n: 18,
        }),
    ];
    const bottom = s.position[2] - half;
    if (bottom - tableZ > 6) {
        // A clamp plate under the head on two posts, one near each end.
        const flatDir = norm([dir[0], dir[1], 0]);
        const yaw = (Math.atan2(flatDir[1], flatDir[0]) * 180) / Math.PI;
        prims.push(
            box(
                [centre[0], centre[1], bottom - 2],
                scale(flatDir, length * 0.42),
                scale(side, half + 3),
                [0, 0, 2],
                BLACK,
            ),
        );
        for (const k of [-0.3, 0.3]) {
            const at = add(centre, scale(flatDir, k * length));
            prims.push(...pedestal(at, bottom - 4, tableZ, yaw, [25.4, 50.8]));
        }
    }
    return prims;
}

/** Approximate visible colour of a wavelength given in nm or um. */
export function beamRgb(wavelength: number): Rgb {
    const nm = wavelength < 10 ? wavelength * 1000 : wavelength;
    if (nm < 450) return [130, 80, 230];
    if (nm < 495) return [60, 140, 255];
    if (nm < 570) return [60, 220, 90];
    if (nm < 590) return [240, 220, 60];
    if (nm < 750) return [255, 60, 50];
    return [220, 70, 140];
}

function shade(face: Face, n: Vec3, view: Vec3): string {
    const lambert = Math.max(0, dot(n, LIGHT));
    const halfway = norm(add(LIGHT, view));
    const spec = Math.pow(Math.max(0, dot(n, halfway)), 6 + 40 * face.gloss) * face.gloss * 0.8;
    const k = 0.5 + 0.55 * lambert;
    const c = face.color.map((x) => Math.round(Math.min(255, x * k + 255 * spec)));
    return `rgb(${c[0]},${c[1]},${c[2]})`;
}

function paint(prims: Prim[], view: SolidView): SolidFace[] {
    const w = view.toViewer;
    const ordered = prims
        .map((prim) => ({ prim, centre: mean(prim.faces.flatMap((f) => f.pts)) }))
        .toSorted((a, b) => dot(a.centre, w) - dot(b.centre, w));
    const out: SolidFace[] = [];
    for (const { prim, centre } of ordered) {
        const glass = prim.opacity < 1;
        const faces = prim.faces
            .map((face) => {
                const mid = mean(face.pts);
                let n = norm(
                    cross(sub(face.pts[1]!, face.pts[0]!), sub(face.pts[2]!, face.pts[0]!)),
                );
                if (dot(n, sub(mid, centre)) < 0) n = scale(n, -1);
                return { face, n, depth: dot(mid, w), facing: dot(n, w) };
            })
            .filter((f) => glass || f.facing > 1e-3);
        if (glass) faces.sort((a, b) => a.depth - b.depth);
        for (const { face, n, facing } of faces) {
            out.push({
                points: face.pts
                    .map((pt) =>
                        view
                            .project(pt)
                            .map((v) => v.toFixed(1))
                            .join(','),
                    )
                    .join(' '),
                fill: shade(face, facing < 0 ? scale(n, -1) : n, w),
                opacity: glass ? prim.opacity * (facing < 0 ? 0.6 : 1) : 1,
            });
        }
    }
    return out;
}

/** Painted faces of an element and its pedestal, far to near. */
export function elementSolid(
    e: BenchElement,
    tableZ: number,
    view: SolidView,
    side: 1 | -1 = 1,
): SolidFace[] {
    return paint(elementPrims(e, tableZ, side), view);
}
/** Painted faces of a laser head, far to near. */
export function sourceSolid(s: BenchSource, tableZ: number, view: SolidView): SolidFace[] {
    return paint(sourcePrims(s, tableZ), view);
}
/** Front edges of the table slab that face the viewer. */
export function tableEdges(origin: Vec3, size: [number, number], view: SolidView): SolidFace[] {
    const thick = Math.min(60, Math.max(12, 0.05 * Math.min(size[0], size[1])));
    const c: Vec3 = [origin[0] + size[0] / 2, origin[1] + size[1] / 2, origin[2] - thick / 2];
    const slab = box(
        c,
        [size[0] / 2, 0, 0],
        [0, size[1] / 2, 0],
        [0, 0, thick / 2],
        [96, 102, 112],
        1,
        0.05,
    );
    slab.faces = slab.faces.slice(0, 4);
    return paint([slab], view);
}
/** Unit vector toward the viewer for the bench camera's yaw and pitch (degrees). */
export function towardViewer(yawDeg: number, pitchDeg: number): Vec3 {
    const a = (yawDeg * Math.PI) / 180;
    const p = (pitchDeg * Math.PI) / 180;
    return [-Math.sin(a) * Math.cos(p), -Math.cos(a) * Math.cos(p), Math.sin(p)];
}
