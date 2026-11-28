// Small benches for the bench form tests.
import type { Bench, BenchElement, BenchKind } from './bench';

export function element(id: string, kind: BenchKind, x = 0): BenchElement {
    return {
        id,
        label: id,
        kind,
        position: [x, 100, 50],
        rotation: [0, 0, 45],
        aperture: 12.7,
        body_radius: 15,
        focal_length: 0,
        reflectance: 1,
        transmittance: 0,
        mount: null,
    };
}

/** S → M1 → M2 → D, each mirror reflecting into the next. */
export function bench(): Bench {
    return {
        name: 'test',
        table_size: [600, 300],
        hole_pitch: 25,
        origin: [0, 0, 0],
        elements: [
            element('M1', 'mirror', 100),
            element('M2', 'mirror', 200),
            element('D', 'detector', 300),
        ],
        sources: [
            {
                id: 'S',
                position: [0, 100, 50],
                direction: [1, 0, 0],
                wavelength: 633,
                power: 1,
                beam_radius: 1,
                rings: 1,
            },
        ],
        connections: [
            { from: 'S', port: 'out', to: 'M1' },
            { from: 'M1', port: 'reflected', to: 'M2' },
            { from: 'M2', port: 'reflected', to: 'D' },
        ],
        max_interactions: 64,
        min_power: 1e-6,
    };
}

/** S → BS, which reflects to D1 and transmits through M1 to D2. */
export function splitBench(): Bench {
    const b = bench();
    b.elements = [
        element('BS', 'splitter', 100),
        element('M1', 'mirror', 200),
        element('D1', 'detector', 300),
        element('D2', 'detector', 400),
    ];
    b.connections = [
        { from: 'S', port: 'out', to: 'BS' },
        { from: 'BS', port: 'reflected', to: 'D1' },
        { from: 'BS', port: 'transmitted', to: 'M1' },
        { from: 'M1', port: 'reflected', to: 'D2' },
    ];
    return b;
}
