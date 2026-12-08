// A small meridional ray tracer for the landing page hero. It traces the 100 mm f/2
// double Gauss (the lens in the app screenshots) with Snell's law at each
// spherical surface, so the rays on the page are traced, not drawn. The F and C indices are
// approximated (see `index`), so the colour spread is illustrative, not catalog dispersion.

/** Glass by catalog nd and Abbe number. */
const GLASS: Record<string, { nd: number; vd: number }> = {
    'N-SSK2': { nd: 1.62229, vd: 53.27 },
    'N-SK2': { nd: 1.60738, vd: 56.65 },
    F5: { nd: 1.60342, vd: 38.03 },
    'N-SK16': { nd: 1.62041, vd: 60.32 },
};

/** Fraunhofer lines the app traces by default: F (blue), d (yellow), C (red). */
export const WAVELENGTHS = [
    { name: 'F', nm: 486.1, stroke: 'tw:stroke-line-f', fill: 'tw:bg-line-f' },
    { name: 'd', nm: 587.6, stroke: 'tw:stroke-line-d', fill: 'tw:bg-line-d' },
    { name: 'C', nm: 656.3, stroke: 'tw:stroke-line-c', fill: 'tw:bg-line-c' },
] as const;
export type Line = (typeof WAVELENGTHS)[number]['name'];

function index(material: string | null, line: Line): number {
    if (!material) return 1;
    const { nd, vd } = GLASS[material]!;
    // Vd fixes only nF − nC. The 70/30 split around nd is an empirical assumption standing in
    // for the glass's partial dispersion; it is not derived from the catalog nd and Vd.
    const dispersion = (nd - 1) / vd; // nF − nC
    if (line === 'F') return nd + 0.7 * dispersion;
    if (line === 'C') return nd - 0.3 * dispersion;
    return nd;
}

/** Curvature (1/mm), the glass after the surface (null for air), and the gap after it (mm). */
const PRESCRIPTION: [number, string | null, number][] = [
    [0.017792840801403784, 'N-SSK2', 8.75],
    [0.006566600431556981, null, 0.5],
    [0.026537432906735253, 'N-SK2', 12.5],
    [0, 'F5', 3.8],
    [0.041268937283596006, null, 16.369445],
    [0, null, 13.747957], // aperture stop
    [-0.03523942191842708, 'F5', 3.8],
    [0, 'N-SK16', 11],
    [-0.026367511428997827, null, 0.5],
    [0.005636604924047876, 'N-SK16', 7],
    [-0.012592645668262114, null, 61.487536],
];
const STOP = 5;
const ENTRANCE_PUPIL_RADIUS = 25;
export const MAX_FIELD = 14;

export interface Surface {
    z: number;
    c: number;
    glass: string | null;
}

export const SURFACES: Surface[] = (() => {
    let z = 0;
    return PRESCRIPTION.map(([c, glass, gap]) => {
        const surface = { z, c, glass };
        z += gap;
        return surface;
    });
})();
export const IMAGE_Z = SURFACES.at(-1)!.z + PRESCRIPTION.at(-1)![2];
export const STOP_Z = SURFACES[STOP]!.z;

/** Sag of a sphere with curvature c at height y. */
export function sag(c: number, y: number): number {
    if (c === 0) return 0;
    return (c * y * y) / (1 + Math.sqrt(Math.max(0, 1 - c * c * y * y)));
}

type Point = [z: number, y: number];

/**
 * Trace one ray that starts at height y0 on the plane z = 0 travelling at angle θ (rad).
 * Returns the points it passes through, from `start` to the image plane, or null if it
 * misses a surface or is totally internally reflected.
 */
function trace(
    y0: number,
    theta: number,
    line: Line,
    start: number,
    until = Infinity,
): Point[] | null {
    let L = Math.sin(theta); // direction cosine along y
    let M = Math.cos(theta); // along z
    let y = y0;
    let z = 0;
    let n1 = 1;
    const points: Point[] = [[start, y0 + (start * L) / M]];
    for (const [i, s] of SURFACES.entries()) {
        if (i > until) break;
        // Move to the vertex plane, then onto the sphere c(y² + z²) − 2z = 0.
        y += ((s.z - z) * L) / M;
        z = s.z;
        const H = s.c * y * y;
        const G = M - s.c * y * L;
        const disc = G * G - s.c * H;
        if (disc < 0) return null;
        const t = H / (G + Math.sqrt(disc));
        y += t * L;
        const zl = t * M;
        z += zl;
        points.push([z, y]);
        if (Math.abs(s.c * y) >= 1) return null;
        // Refract with the vector form of Snell's law; the normal points along +z.
        const n2 = index(s.glass, line);
        let Ny = -s.c * y;
        let Nz = 1 - s.c * zl;
        const norm = Math.hypot(Ny, Nz);
        Ny /= norm;
        Nz /= norm;
        const cosI = L * Ny + M * Nz;
        const mu = n1 / n2;
        const k = 1 - mu * mu * (1 - cosI * cosI);
        if (k < 0) return null;
        const g = Math.sqrt(k) - mu * cosI;
        L = mu * L + g * Ny;
        M = mu * M + g * Nz;
        n1 = n2;
    }
    if (until < SURFACES.length) return points;
    y += ((IMAGE_Z - z) * L) / M;
    points.push([IMAGE_Z, y]);
    return points;
}

/** Height at the stop of a d-line ray launched at height y0 and angle θ. */
function stopHeight(y0: number, theta: number): number {
    const points = trace(y0, theta, 'd', 0, STOP);
    return points ? points.at(-1)![1] : Number.NaN;
}

/** Find the launch height whose ray crosses the stop at `target` (secant method). */
function aim(theta: number, target: number, guess: number): number {
    let a = guess;
    let b = guess + 1;
    let fa = stopHeight(a, theta) - target;
    let fb = stopHeight(b, theta) - target;
    for (let i = 0; i < 30 && Math.abs(fb) > 1e-9; i++) {
        const next = b - (fb * (b - a)) / (fb - fa);
        a = b;
        fa = fb;
        b = next;
        fb = stopHeight(b, theta) - target;
    }
    return b;
}

const STOP_RADIUS = stopHeight(ENTRANCE_PUPIL_RADIUS, 0);

export interface Fan {
    rays: { line: Line; points: Point[] }[];
    /** Where the d-line chief ray lands on the image plane (mm). */
    imageHeight: number;
}

/** A meridional fan of `count` rays per wavelength for a field angle in degrees. */
export function fan(fieldDeg: number, count: number, start: number): Fan {
    const theta = (-fieldDeg * Math.PI) / 180;
    const chief = aim(theta, 0, 0);
    const rays: Fan['rays'] = [];
    let imageHeight = 0;
    for (let i = 0; i < count; i++) {
        const pupil = -1 + (2 * i) / (count - 1);
        const y0 = aim(theta, pupil * STOP_RADIUS, chief + pupil * ENTRANCE_PUPIL_RADIUS);
        for (const { name } of WAVELENGTHS) {
            const points = trace(y0, theta, name, start);
            if (points) rays.push({ line: name, points });
        }
    }
    const chiefPoints = trace(chief, theta, 'd', start);
    if (chiefPoints) imageHeight = chiefPoints.at(-1)![1];
    return { rays, imageHeight };
}

/** Clear semi-diameter of each surface: the largest height any ray reaches across the field. */
export const SEMI_DIAMETERS: number[] = (() => {
    const heights = SURFACES.map(() => 0);
    for (const field of [0, MAX_FIELD / 2, MAX_FIELD]) {
        for (const ray of fan(field, 9, 0).rays) {
            // points[0] is the launch point; points[i + 1] lies on surface i.
            for (const [i, [, y]] of ray.points.slice(1, -1).entries())
                heights[i] = Math.max(heights[i]!, Math.abs(y));
        }
    }
    return heights.map((h) => h * 1.04);
})();
