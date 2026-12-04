import { describe, expect, it } from 'vitest';
import type { Bench, BenchElement, BenchSegment, Vec3 } from './bench';
import { elementSolid, litSide, type SolidView } from './bench3d';

function mirror(id: string, position: Vec3, yaw: number): BenchElement {
    return {
        id,
        label: id,
        kind: 'mirror',
        position,
        rotation: [0, 0, yaw],
        aperture: 12.5,
        body_radius: 15,
        focal_length: 0,
        reflectance: 1,
        transmittance: 0,
        mount: null,
    };
}

function segment(from: Vec3, to: Vec3, element: string, power = 1, status = 'hit'): BenchSegment {
    return { source: 'S1', branch: 'S1', from, to, element, power, status };
}

describe('bench3d litSide and one-sided orientation', () => {
    it('flips mirrors and detectors when light travels along +normal', () => {
        // Default example M1 at (300, 400), yaw +45° -> normal (+0.707, +0.707, 0);
        // incoming beam from (300, 200) travels along +Y -> dot(d, n) > 0 -> flip (-1).
        const m1 = mirror('M1', [300, 400, 75], 45);
        expect(litSide(m1, [segment([300, 200, 75], [300, 400, 75], 'M1')])).toBe(-1);

        // Mach-Zehnder M2 at (450, 200), yaw 135° -> normal (-0.707, +0.707, 0);
        // incoming beam from (250, 200) travels along +X -> dot(d, n) < 0 -> keep (+1).
        const m2 = mirror('M2', [450, 200, 75], 135);
        expect(litSide(m2, [segment([250, 200, 75], [450, 200, 75], 'M2')])).toBe(1);
    });

    it('uses the strongest non-substrate segment and falls back to connections when unlit', () => {
        const m1 = mirror('M1', [300, 400, 75], 45);
        const segs = [
            segment([500, 400, 75], [300, 400, 75], 'M1', 0.05),
            segment([300, 200, 75], [300, 400, 75], 'M1', 0.9),
            segment([500, 400, 75], [300, 400, 75], 'M1', 2.0, 'substrate'),
        ];
        expect(litSide(m1, segs)).toBe(-1);

        const bench: Pick<Bench, 'sources' | 'elements' | 'connections'> = {
            sources: [],
            elements: [mirror('BS1', [300, 200, 75], -45), m1],
            connections: [{ from: 'BS1', port: 'reflected', to: 'M1' }],
        };
        expect(litSide(m1, [], bench)).toBe(-1);
    });

    it('places the glossy silver face toward the viewer when a mirror is flipped to face the beam', () => {
        // Mirror at origin with yaw 0 (+normal = +X). Viewer looks from -X toward +X.
        // Pass tableZ = 75 to isolate the mirror head from its pedestal.
        // Without flip (side = +1), the silver reflective face (+X) is backface-culled and
        // the brass thumbscrews sit nearest the viewer; with flip (side = -1), the bright
        // cool-silver reflective face faces -X and paints on top.
        const m = mirror('M', [0, 0, 75], 0);
        const view: SolidView = {
            toViewer: [-1, 0, 0],
            project: (p) => [p[1], -p[2]],
        };
        const unflipped = elementSolid(m, 75, view, 1);
        const flipped = elementSolid(m, 75, view, -1);
        const parseRgb = (s: string) => s.match(/\d+/g)!.map(Number) as [number, number, number];
        const isSilver = ([r, g, b]: [number, number, number]) => b > r && (r + g + b) / 3 > 140;
        const isBrass = ([r, _g, b]: [number, number, number]) => r > b + 40;

        const topFlipped = parseRgb(flipped[flipped.length - 1]!.fill);
        const topUnflipped = parseRgb(unflipped[unflipped.length - 1]!.fill);

        expect(isSilver(topFlipped)).toBe(true);
        expect(isBrass(topUnflipped)).toBe(true);
        expect(unflipped.some((f) => isSilver(parseRgb(f.fill)))).toBe(false);
    });
});
