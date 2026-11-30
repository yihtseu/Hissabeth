import {
    IMAGE_Z,
    MAX_FIELD,
    SEMI_DIAMETERS,
    STOP_Z,
    SURFACES,
    WAVELENGTHS,
    fan,
    sag,
} from './optics';

const SVG = 'http://www.w3.org/2000/svg';
const START = -42;
const VIEW = { z0: -44, z1: IMAGE_Z + 8, y: 40 };

function element<K extends keyof HTMLElementTagNameMap>(
    tag: K,
    className = '',
    text = '',
): HTMLElementTagNameMap[K] {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text) node.textContent = text;
    return node;
}

function svgElement(tag: string, attributes: Record<string, string | number>): SVGElement {
    const node = document.createElementNS(SVG, tag);
    for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, String(value));
    return node;
}

/** Outline of the glass between surface i and i + 1, in SVG coordinates (y down). */
function glassPath(i: number): string {
    const front = SURFACES[i]!;
    const back = SURFACES[i + 1]!;
    const hf = SEMI_DIAMETERS[i]!;
    const hb = SEMI_DIAMETERS[i + 1]!;
    const edge = Math.max(hf, hb);
    const steps = 24;
    const points: [number, number][] = [];
    for (let k = 0; k <= steps; k++) {
        const y = -hf + (2 * hf * k) / steps;
        points.push([front.z + sag(front.c, y), y]);
    }
    const zf = front.z + sag(front.c, hf);
    const zb = back.z + sag(back.c, hb);
    points.push([zf, edge], [zb, edge], [zb, hb]);
    for (let k = 0; k <= steps; k++) {
        const y = hb - (2 * hb * k) / steps;
        points.push([back.z + sag(back.c, y), y]);
    }
    points.push([zb, -edge], [zf, -edge]);
    return `M${points.map(([z, y]) => `${z.toFixed(3)},${(-y).toFixed(3)}`).join('L')}Z`;
}

/**
 * Draw the live double-Gauss trace into the landing page and wire its field slider
 * and drag gesture. Idempotent per mounted element; returns a cleanup function.
 */
export function initTrace(root: HTMLElement): () => void {
    const svg = root.querySelector<SVGSVGElement>('#trace')!;
    const fieldInput = root.querySelector<HTMLInputElement>('#field')!;
    const fieldOutput = root.querySelector<HTMLOutputElement>('#field-value')!;
    const imageOutput = root.querySelector<HTMLOutputElement>('#image-height')!;
    svg.setAttribute('viewBox', `${VIEW.z0} ${-VIEW.y} ${VIEW.z1 - VIEW.z0} ${2 * VIEW.y}`);

    const rays = svgElement('g', { fill: 'none', 'stroke-width': 1.1, 'stroke-linejoin': 'round' });
    rays.setAttribute('class', 'trace-rays');

    // A magnifier on the image point: at full scale the three colors land on one point, so
    // the inset enlarges the last few millimetres to show the lens's real chromatic spread.
    const INSET = { z: IMAGE_Z - 16, y: -25, r: 13, zoom: 30 };
    const inset = svgElement('g', {});
    const insetRays = svgElement('g', {
        fill: 'none',
        'stroke-width': 1.1,
        'clip-path': 'url(#inset-clip)',
    });
    insetRays.setAttribute('class', 'trace-rays');
    const leader = svgElement('line', {
        'stroke-width': 1,
        'stroke-dasharray': '2 2',
        'vector-effect': 'non-scaling-stroke',
    });
    leader.setAttribute('class', 'trace-leader');
    {
        const clip = svgElement('clipPath', { id: 'inset-clip' });
        clip.append(svgElement('circle', { cx: INSET.z, cy: INSET.y, r: INSET.r }));
        const disc = svgElement('circle', {
            cx: INSET.z,
            cy: INSET.y,
            r: INSET.r,
            'stroke-width': 1,
            'vector-effect': 'non-scaling-stroke',
        });
        disc.setAttribute('class', 'trace-disc');
        const plane = svgElement('line', {
            x1: INSET.z,
            x2: INSET.z,
            y1: INSET.y - INSET.r,
            y2: INSET.y + INSET.r,
            'stroke-width': 1,
            'vector-effect': 'non-scaling-stroke',
            'clip-path': 'url(#inset-clip)',
        });
        plane.setAttribute('class', 'trace-plane');
        const label = svgElement('text', {
            x: INSET.z,
            y: INSET.y - INSET.r - 2,
            'text-anchor': 'middle',
            'font-size': 3.2,
        });
        label.setAttribute('class', 'trace-label');
        label.textContent = `×${INSET.zoom}`;
        inset.append(clip, leader, disc, plane, insetRays, label);
    }

    function drawStatic(): void {
        const axis = svgElement('line', {
            x1: VIEW.z0,
            x2: VIEW.z1,
            y1: 0,
            y2: 0,
            'stroke-dasharray': '6 3 1 3',
            'stroke-width': 1,
            'vector-effect': 'non-scaling-stroke',
        });
        axis.setAttribute('class', 'trace-axis');
        const glass = svgElement('g', { 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke' });
        glass.setAttribute('class', 'trace-glass');
        for (const [i, surface] of SURFACES.entries()) {
            if (!surface.glass) continue;
            const path = svgElement('path', {
                d: glassPath(i),
                'vector-effect': 'non-scaling-stroke',
            });
            glass.append(path);
        }
        const stopRadius = SEMI_DIAMETERS[5]!;
        const marks = svgElement('g', { 'stroke-width': 2, 'vector-effect': 'non-scaling-stroke' });
        marks.setAttribute('class', 'trace-marks');
        for (const sign of [-1, 1]) {
            marks.append(
                svgElement('line', {
                    x1: STOP_Z,
                    x2: STOP_Z,
                    y1: sign * stopRadius,
                    y2: sign * (stopRadius + 6),
                    'vector-effect': 'non-scaling-stroke',
                }),
            );
        }
        marks.append(
            svgElement('line', {
                x1: IMAGE_Z,
                x2: IMAGE_Z,
                y1: -30,
                y2: 30,
                'stroke-width': 1.5,
                'vector-effect': 'non-scaling-stroke',
            }),
        );
        svg.replaceChildren(axis, glass, rays, marks, inset);

        const legend = root.querySelector('#legend')!;
        legend.replaceChildren(
            ...WAVELENGTHS.map((line) => {
                const item = element('span', 'tw:flex tw:items-center tw:gap-1.5');
                item.append(element('span', `tw:inline-block tw:h-0.5 tw:w-4 ${line.fill}`));
                item.append(element('span', '', `${line.name} ${line.nm} nm`));
                return item;
            }),
        );
    }

    let field = Number(fieldInput.value);

    function drawField(value: number): void {
        field = Math.min(MAX_FIELD, Math.max(0, value));
        const { rays: traced, imageHeight } = fan(field, 7, START);
        rays.replaceChildren(
            ...traced.map(({ line, points }) => {
                const path = svgElement('polyline', {
                    points: points.map(([z, y]) => `${z.toFixed(3)},${(-y).toFixed(3)}`).join(' '),
                    'vector-effect': 'non-scaling-stroke',
                    'stroke-opacity': 0.8,
                });
                path.setAttribute('class', WAVELENGTHS.find((w) => w.name === line)!.stroke);
                return path;
            }),
        );
        // Carry each ray's last segment past the image plane so the inset shows it cross focus.
        const throughFocus = (points: [number, number][]): [number, number][] => {
            const [z0, y0] = points.at(-2)!;
            const [z1, y1] = points.at(-1)!;
            const z = IMAGE_Z + INSET.r / INSET.zoom;
            return [
                [z0, y0],
                [z, y1 + ((y1 - y0) * (z - z1)) / (z1 - z0)],
            ];
        };
        // Each ray's last segment, magnified about the d-line chief ray's image point.
        const zoom = ([z, y]: [number, number]) =>
            `${(INSET.z + (z - IMAGE_Z) * INSET.zoom).toFixed(3)},${(INSET.y - (y - imageHeight) * INSET.zoom).toFixed(3)}`;
        insetRays.replaceChildren(
            ...traced.map(({ line, points }) => {
                const path = svgElement('polyline', {
                    points: throughFocus(points).map(zoom).join(' '),
                    'vector-effect': 'non-scaling-stroke',
                    'stroke-opacity': 0.85,
                });
                path.setAttribute('class', WAVELENGTHS.find((w) => w.name === line)!.stroke);
                return path;
            }),
        );
        const angle = Math.atan2(-imageHeight - INSET.y, IMAGE_Z - INSET.z);
        leader.setAttribute('x1', String(INSET.z + INSET.r * Math.cos(angle)));
        leader.setAttribute('y1', String(INSET.y + INSET.r * Math.sin(angle)));
        leader.setAttribute('x2', String(IMAGE_Z));
        leader.setAttribute('y2', String(-imageHeight));
        fieldInput.value = field.toFixed(1);
        fieldOutput.textContent = `${field.toFixed(1)}°`;
        imageOutput.textContent = `${Math.abs(imageHeight).toFixed(2)} mm`;
    }

    drawStatic();
    const onInput = () => drawField(Number(fieldInput.value));
    fieldInput.addEventListener('input', onInput);

    // Dragging across the drawing sweeps the field: the full width covers the full field.
    let drag: { x: number; field: number } | null = null;
    let frame = 0;
    const onDown = (event: PointerEvent) => {
        drag = { x: event.clientX, field };
        svg.setPointerCapture(event.pointerId);
    };
    const onMove = (event: PointerEvent) => {
        if (!drag) return;
        const width = svg.getBoundingClientRect().width;
        if (width <= 0) return;
        drawField(drag.field + ((event.clientX - drag.x) / width) * MAX_FIELD * 1.6);
    };
    const endDrag = () => {
        drag = null;
    };
    svg.addEventListener('pointerdown', onDown);
    svg.addEventListener('pointermove', onMove);
    svg.addEventListener('pointerup', endDrag);
    svg.addEventListener('pointercancel', endDrag);

    // One opening move: the field opens from on-axis to 10°, unless motion is reduced.
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
        drawField(field);
    } else {
        const target = field;
        const startTime = performance.now();
        const step = (now: number) => {
            const progress = Math.min(1, (now - startTime) / 1400);
            if (drag) return;
            drawField(target * (1 - (1 - progress) ** 3));
            if (progress < 1) frame = requestAnimationFrame(step);
        };
        frame = requestAnimationFrame(step);
    }

    return () => {
        cancelAnimationFrame(frame);
        fieldInput.removeEventListener('input', onInput);
        svg.removeEventListener('pointerdown', onDown);
        svg.removeEventListener('pointermove', onMove);
        svg.removeEventListener('pointerup', endDrag);
        svg.removeEventListener('pointercancel', endDrag);
    };
}
