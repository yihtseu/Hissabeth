import './site.css';
import { MESSAGES, format, initialLocale, saveLocale, type Key, type Locale } from './i18n';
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

const REPO = 'yihtseu/Hissabeth';
const SVG = 'http://www.w3.org/2000/svg';

let locale: Locale = initialLocale();
const t = (key: Key) => MESSAGES[locale][key];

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

// ---------------------------------------------------------------- the ray trace hero

const START = -42;
const VIEW = { z0: -44, z1: IMAGE_Z + 8, y: 40 };
const svg = document.querySelector<SVGSVGElement>('#trace')!;
const fieldInput = document.querySelector<HTMLInputElement>('#field')!;
const fieldOutput = document.querySelector<HTMLOutputElement>('#field-value')!;
const imageOutput = document.querySelector<HTMLOutputElement>('#image-height')!;
svg.setAttribute('viewBox', `${VIEW.z0} ${-VIEW.y} ${VIEW.z1 - VIEW.z0} ${2 * VIEW.y}`);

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

const rays = svgElement('g', { fill: 'none', 'stroke-width': 1.1, 'stroke-linejoin': 'round' });
rays.setAttribute('class', 'tw:mix-blend-multiply');

// A magnifier on the image point: at full scale the three colors land on one point, so
// the inset enlarges the last few millimetres to show the lens's real chromatic spread.
const INSET = { z: IMAGE_Z - 16, y: -25, r: 13, zoom: 30 };
const inset = svgElement('g', {});
const insetRays = svgElement('g', {
    fill: 'none',
    'stroke-width': 1.1,
    'clip-path': 'url(#inset-clip)',
});
insetRays.setAttribute('class', 'tw:mix-blend-multiply');
const leader = svgElement('line', {
    'stroke-width': 1,
    'stroke-dasharray': '2 2',
    'vector-effect': 'non-scaling-stroke',
});
leader.setAttribute('class', 'tw:stroke-graphite');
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
    disc.setAttribute('class', 'tw:fill-white tw:stroke-graphite');
    const plane = svgElement('line', {
        x1: INSET.z,
        x2: INSET.z,
        y1: INSET.y - INSET.r,
        y2: INSET.y + INSET.r,
        'stroke-width': 1,
        'vector-effect': 'non-scaling-stroke',
        'clip-path': 'url(#inset-clip)',
    });
    plane.setAttribute('class', 'tw:stroke-ink/50');
    const label = svgElement('text', {
        x: INSET.z,
        y: INSET.y - INSET.r - 2,
        'text-anchor': 'middle',
        'font-size': 3.2,
    });
    label.setAttribute('class', 'tw:fill-graphite');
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
    axis.setAttribute('class', 'tw:stroke-rule');
    svg.append(axis);
    const glass = svgElement('g', { 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke' });
    glass.setAttribute('class', 'tw:fill-glass tw:stroke-ink/60');
    for (const [i, surface] of SURFACES.entries()) {
        if (!surface.glass) continue;
        const path = svgElement('path', { d: glassPath(i), 'vector-effect': 'non-scaling-stroke' });
        glass.append(path);
    }
    svg.append(glass);
    const stopRadius = SEMI_DIAMETERS[5]!;
    const marks = svgElement('g', { 'stroke-width': 2, 'vector-effect': 'non-scaling-stroke' });
    marks.setAttribute('class', 'tw:stroke-ink');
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
    svg.append(rays, marks, inset);

    const legend = document.querySelector('#legend')!;
    for (const line of WAVELENGTHS) {
        const item = element('span', 'tw:flex tw:items-center tw:gap-1.5');
        item.append(element('span', `tw:inline-block tw:h-0.5 tw:w-4 ${line.fill}`));
        item.append(element('span', '', `${line.name} ${line.nm} nm`));
        legend.append(item);
    }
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
fieldInput.addEventListener('input', () => drawField(Number(fieldInput.value)));

// Dragging across the drawing sweeps the field: the full width covers the full field.
let drag: { x: number; field: number } | null = null;
svg.addEventListener('pointerdown', (event) => {
    drag = { x: event.clientX, field };
    svg.setPointerCapture(event.pointerId);
});
svg.addEventListener('pointermove', (event) => {
    if (!drag) return;
    const width = svg.getBoundingClientRect().width;
    drawField(drag.field + ((event.clientX - drag.x) / width) * MAX_FIELD * 1.6);
});
const endDrag = () => (drag = null);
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
        if (progress < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
}

// ---------------------------------------------------------------- downloads

type Os = 'windows' | 'mac' | 'linux';
type Kind = 'exe' | 'msi' | 'dmgArm' | 'dmgIntel' | 'appImage' | 'deb' | 'rpm';

interface Asset {
    kind: Kind;
    url: string;
    size: number;
}

type ReleaseState =
    | { state: 'loading' }
    | { state: 'none' }
    | { state: 'error' }
    | { state: 'ready'; version: string; date: string; page: string; assets: Asset[] };

const KINDS: [Kind, RegExp, Key, Os][] = [
    ['exe', /setup\.exe$/i, 'assetExe', 'windows'],
    ['msi', /\.msi$/i, 'assetMsi', 'windows'],
    ['dmgArm', /(aarch64|arm64)\.dmg$/i, 'assetDmgArm', 'mac'],
    ['dmgIntel', /(x64|x86_64)\.dmg$/i, 'assetDmgIntel', 'mac'],
    ['appImage', /\.AppImage$/, 'assetAppImage', 'linux'],
    ['deb', /\.deb$/i, 'assetDeb', 'linux'],
    ['rpm', /\.rpm$/i, 'assetRpm', 'linux'],
];

function detectOs(): Os | null {
    const platform =
        (navigator as Navigator & { userAgentData?: { platform: string } }).userAgentData
            ?.platform ?? navigator.userAgent;
    if (/android|iphone|ipad/i.test(navigator.userAgent)) return null;
    if (/win/i.test(platform)) return 'windows';
    if (/mac/i.test(platform)) return 'mac';
    if (/linux|x11/i.test(platform)) return 'linux';
    return null;
}

const os = detectOs();
/** Chromium reports the CPU; elsewhere assume Apple silicon, which every new Mac is. */
let macIntel = false;
const userAgentData = (
    navigator as Navigator & {
        userAgentData?: {
            getHighEntropyValues(hints: string[]): Promise<{ architecture?: string }>;
        };
    }
).userAgentData;
if (os === 'mac' && userAgentData) {
    userAgentData
        .getHighEntropyValues(['architecture'])
        .then(({ architecture }) => {
            macIntel = architecture === 'x86';
            renderRelease();
        })
        .catch(() => {});
}

let release: ReleaseState = { state: 'loading' };
const releaseBox = document.querySelector('#release')!;

const LINK =
    'tw:underline tw:decoration-paper/40 tw:underline-offset-4 tw:hover:decoration-paper tw:focus-visible:outline-2 tw:focus-visible:outline-offset-2 tw:focus-visible:outline-paper tw:rounded-sm';

function megabytes(bytes: number): string {
    return `${(bytes / 1024 / 1024).toFixed(0)} MB`;
}

function renderRelease(): void {
    const current = release;
    const nodes: Node[] = [];
    if (current.state === 'loading') {
        nodes.push(element('p', 'tw:text-paper/75', t('downloadLoading')));
    } else if (current.state === 'none' || current.state === 'error') {
        if (current.state === 'error')
            nodes.push(
                element('p', 'tw:mb-6 tw:max-w-[52ch] tw:text-paper/85', t('downloadError')),
            );
        const links = element('p', 'tw:flex tw:flex-wrap tw:gap-3');
        if (current.state === 'none') {
            const build = element(
                'a',
                'tw:rounded-md tw:bg-paper tw:px-5 tw:py-3 tw:font-medium tw:text-ink tw:hover:bg-white tw:focus-visible:outline-2 tw:focus-visible:outline-offset-2 tw:focus-visible:outline-paper',
                t('downloadNoneLink'),
            );
            build.href = `https://github.com/${REPO}#quick-start`;
            links.append(build);
        }
        const page = element(
            'a',
            'tw:rounded-md tw:border tw:border-paper/30 tw:px-5 tw:py-3 tw:font-medium tw:hover:border-paper tw:focus-visible:outline-2 tw:focus-visible:outline-offset-2 tw:focus-visible:outline-paper',
            t('downloadReleases'),
        );
        page.href = `https://github.com/${REPO}/releases`;
        links.append(page);
        nodes.push(links);
    } else {
        const preferred: Record<Os, Kind[]> = {
            windows: ['exe', 'msi'],
            mac: macIntel ? ['dmgIntel', 'dmgArm'] : ['dmgArm', 'dmgIntel'],
            linux: ['appImage', 'deb'],
        };
        const primary = os
            ? preferred[os].map((kind) => current.assets.find((a) => a.kind === kind)).find(Boolean)
            : undefined;
        if (primary && os) {
            const label = KINDS.find(([kind]) => kind === primary.kind)![2];
            const button = element(
                'a',
                'tw:inline-flex tw:flex-col tw:rounded-md tw:bg-paper tw:px-6 tw:py-3.5 tw:text-ink tw:hover:bg-white tw:focus-visible:outline-2 tw:focus-visible:outline-offset-2 tw:focus-visible:outline-paper',
            );
            button.href = primary.url;
            button.append(
                element(
                    'span',
                    'tw:text-lg tw:font-semibold',
                    format(t('downloadFor'), {
                        os: t(os === 'windows' ? 'osWindows' : os === 'mac' ? 'osMac' : 'osLinux'),
                    }),
                ),
                element('span', 'tw:text-sm tw:text-graphite', t(label)),
            );
            nodes.push(button);
        }
        const date = new Intl.DateTimeFormat(locale, { dateStyle: 'long' }).format(
            new Date(current.date),
        );
        nodes.push(
            element(
                'p',
                'tw:mt-4 tw:text-sm tw:text-paper/70',
                format(t('downloadVersion'), { version: current.version, date }),
            ),
        );
        nodes.push(element('h3', 'tw:mt-10 tw:font-semibold', t('downloadOther')));
        const list = element(
            'ul',
            'tw:mt-3 tw:divide-y tw:divide-paper/15 tw:border-y tw:border-paper/15',
        );
        for (const [kind, , label] of KINDS) {
            const asset = current.assets.find((a) => a.kind === kind);
            if (!asset) continue;
            const item = element('li');
            const link = element(
                'a',
                'tw:flex tw:justify-between tw:gap-4 tw:py-3 tw:hover:text-white tw:focus-visible:outline-2 tw:focus-visible:outline-paper',
            );
            link.href = asset.url;
            link.append(
                element('span', '', t(label)),
                element('span', 'tw:text-paper/60 tw:tabular-nums', megabytes(asset.size)),
            );
            item.append(link);
            list.append(item);
        }
        nodes.push(list);
        const page = element(
            'a',
            `tw:mt-4 tw:inline-block tw:text-sm ${LINK}`,
            t('downloadReleases'),
        );
        page.href = current.page;
        nodes.push(page);
    }
    releaseBox.replaceChildren(...nodes);
}

async function loadRelease(): Promise<void> {
    try {
        const response = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
            headers: { Accept: 'application/vnd.github+json' },
        });
        if (response.status === 404) {
            release = { state: 'none' };
        } else if (!response.ok) {
            release = { state: 'error' };
        } else {
            const data: {
                tag_name: string;
                published_at: string;
                html_url: string;
                assets: { name: string; browser_download_url: string; size: number }[];
            } = await response.json();
            const assets: Asset[] = [];
            for (const asset of data.assets) {
                const match = KINDS.find(([, pattern]) => pattern.test(asset.name));
                if (match)
                    assets.push({
                        kind: match[0],
                        url: asset.browser_download_url,
                        size: asset.size,
                    });
            }
            release = {
                state: 'ready',
                version: data.tag_name.replace(/^v/, ''),
                date: data.published_at,
                page: data.html_url,
                assets,
            };
        }
    } catch {
        release = { state: 'error' };
    }
    renderRelease();
}

// ---------------------------------------------------------------- language

function applyLocale(): void {
    document.documentElement.lang = locale;
    document.title = t('title');
    document.querySelector('meta[name="description"]')!.setAttribute('content', t('description'));
    for (const node of document.querySelectorAll<HTMLElement>('[data-i18n]'))
        node.textContent = t(node.dataset.i18n as Key);
    const toggle = document.querySelector<HTMLButtonElement>('#locale')!;
    toggle.setAttribute('aria-label', t('switchLocaleLabel'));
    toggle.lang = locale === 'en-US' ? 'zh-CN' : 'en';
    for (const image of document.querySelectorAll<HTMLImageElement>('[data-shot]'))
        image.src = `screenshots/${image.dataset.shot}-${locale}.png`;
    renderRelease();
}

document.querySelector('#locale')!.addEventListener('click', () => {
    locale = locale === 'en-US' ? 'zh-CN' : 'en-US';
    saveLocale(locale);
    applyLocale();
});

applyLocale();
void loadRelease();
