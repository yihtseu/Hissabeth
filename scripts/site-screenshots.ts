// Capture the landing page screenshots from the real production bundle and Rust engine.
// Needs `bun run build` and the headless engine (`cargo build --no-default-features --bin hissabeth`).
// Usage: bun scripts/site-screenshots.ts   → site/public/screenshots/<view>-<locale>.png
import { chromium, expect, type Page } from '@playwright/test';
import { spawn, type ChildProcess } from 'node:child_process';
import { createServer } from 'node:http';
import { createConnection, type AddressInfo } from 'node:net';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { dirname, extname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defaultPreferences } from '../src-tauri/tests/ui_preferences';
import enUS from '../src/i18n/en-US';
import zhCN from '../src/i18n/zh-CN';
import { TABS, type Tab } from '../src/types';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const target = resolve(root, 'src-tauri/target');
const workspace = resolve(target, `site-shots-${Date.now()}`);
const out = resolve(root, 'site/public/screenshots');
const executable = resolve(target, 'debug/hissabeth');

await mkdir(resolve(workspace, 'glass'), { recursive: true });
await mkdir(out, { recursive: true });
await writeFile(
    resolve(workspace, 'glass/SCHOTT.agf'),
    await readFile(resolve(root, 'src-tauri/tests/fixtures/glass/SCHOTT.agf')),
);
await writeFile(
    resolve(workspace, 'glass/catalogs.json'),
    JSON.stringify({
        dismissed: true,
        catalogs: {
            SCHOTT: { origin: { file: { name: 'SCHOTT.agf' } }, installed_at: 0, glasses: 0 },
        },
    }),
);

const engine: ChildProcess = spawn(executable, ['--engine'], {
    env: { ...process.env, HISSABETH_DATA_DIR: workspace },
    stdio: ['ignore', 'ignore', 'inherit'],
});
const endpointFile = resolve(workspace, 'endpoint.json');
interface Endpoint {
    address: string;
    token: string;
}
const readEndpoint = async (): Promise<Endpoint> =>
    JSON.parse(await readFile(endpointFile, 'utf8')) as Endpoint;
/** Poll every 50 ms until the engine has written its endpoint file. */
async function waitForEngine(attempt = 0): Promise<void> {
    try {
        await readEndpoint();
    } catch {
        if (attempt > 200 || engine.exitCode !== null) throw new Error('Engine did not start');
        await new Promise((r) => setTimeout(r, 50));
        return waitForEngine(attempt + 1);
    }
}
await waitForEngine();

interface Snapshot {
    revision: number;
    system: { name: string; bench: unknown };
}

let id = 0;
/** One engine tool call; `T` is the shape of the reply this script reads. */
async function optical<T>(name: string, args: unknown = {}): Promise<T> {
    const endpoint = await readEndpoint();
    const [host, port] = endpoint.address.split(':');
    return new Promise((resolveResult, reject) => {
        const socket = createConnection({ host, port: Number(port) });
        let response = '';
        socket.on('error', reject);
        socket.on('data', (chunk) => {
            response += chunk;
            if (!response.includes('\n')) return;
            socket.end();
            const reply = JSON.parse(response.split('\n')[0]!);
            if (reply.error || reply.result.isError) {
                reject(new Error(JSON.stringify(reply.error ?? reply.result.content)));
                return;
            }
            resolveResult(JSON.parse(reply.result.content[0].text));
        });
        socket.on('connect', () =>
            socket.write(
                JSON.stringify({
                    token: endpoint.token,
                    request: {
                        jsonrpc: '2.0',
                        id: ++id,
                        method: 'tools/call',
                        params: { name, arguments: args },
                    },
                }) + '\n',
            ),
        );
    });
}

// A 100 mm f/2 double Gauss plus the example free-space bench.
const status = await optical<{ state: string; revision: number }>('workspace_status');
if (status.state === 'recovery')
    await optical('workspace_recover', { revision: status.revision, source: { kind: 'default' } });
const plane = {
    radius: 0,
    conic: 0,
    even: [],
    odd: [],
    aperture: 1,
    clear_aperture: false,
    semi_diameter: 0,
};
const color = [0, 0, 0, 1];
// Radius (mm, 0 for a plane), the medium after the surface and the gap after it (mm).
const rows: [number, string, number][] = [
    [56.20238, 'N-SSK2_SCHOTT', 8.75],
    [152.2858, 'AIR', 0.5],
    [37.68262, 'N-SK2_SCHOTT', 12.5],
    [0, 'F5_SCHOTT', 3.8],
    [24.2313, 'AIR', 16.369445],
    [0, 'AIR', 13.747957],
    [-28.37731, 'F5_SCHOTT', 3.8],
    [0, 'N-SK16_SCHOTT', 11],
    [-37.92546, 'AIR', 0.5],
    [177.41176, 'N-SK16_SCHOTT', 7],
    [-79.41143, 'AIR', 61.487536],
];
const lens = {
    bench: null,
    name: 'Double Gauss 100 mm f/2',
    note: '',
    surfaces: rows.map(([radius, material, thickness], i) => ({
        radius,
        conic: 0,
        even: [],
        odd: [],
        aperture: 1,
        clear_aperture: false,
        semi_diameter: 0,
        label: i === 5 ? 'Stop' : '',
        thickness,
        material,
        interaction: 'refract',
        gap_solve: { kind: 'fixed' },
    })),
    fields: [
        [0, 0, 0],
        [10, 0.2, 0.25],
        [14, 0.4, 0.4],
    ].map(([y, upper, lower]) => ({ x: 0, y, weight: 1, vignetting: [upper, lower, 0, 0], color })),
    wavelengths: [
        { value: 656.273, weight: 1, color: [1, 0, 0, 1] },
        { value: 587.6, weight: 1, color },
        { value: 486.133, weight: 1, color: [0, 1, 1, 1] },
    ],
    reference_wavelength: 1,
    field_type: 'angle',
    pupil: { kind: 'entrance_pupil_diameter', value: 50 },
    pupil_mapping: 'reference_entrance_pupil',
    object_distance: null,
    object_material: 'AIR',
    object_label: 'Object',
    image_label: 'Image',
    object_surface: plane,
    image_surface: plane,
    stop_index: 5,
    temperature: 25,
    pressure: 101325,
    custom_glasses: [],
};
await optical('project_import', {
    format: 'hissabeth',
    text: JSON.stringify(lens),
    revision: (await optical<Snapshot>('system_get')).revision,
});
const initial = await optical<Snapshot>('system_get');
initial.system.bench = (await optical<{ bench: unknown }>('bench_example')).bench;
const named = await optical<{ revision: number }>('system_set', {
    system: initial.system,
    revision: initial.revision,
});
// Focus for the smallest polychromatic RMS spot, as a designer would before showing the lens.
await optical('autofocus', { revision: named.revision });

const server = createServer(async (req, res) => {
    try {
        const pathname = new URL(req.url ?? '/', 'http://localhost').pathname;
        const file = resolve(root, 'dist', pathname === '/' ? 'index.html' : pathname.slice(1));
        if (!file.startsWith(resolve(root, 'dist') + '/')) return void res.writeHead(403).end();
        const mime: Record<string, string> = {
            '.html': 'text/html',
            '.js': 'text/javascript',
            '.css': 'text/css',
            '.svg': 'image/svg+xml',
        };
        res.setHeader('Content-Type', mime[extname(file)] ?? 'application/octet-stream');
        res.end(await readFile(file));
    } catch {
        res.writeHead(404).end();
    }
});
await new Promise<void>((r) => server.listen(0, '127.0.0.1', () => r()));
const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
const browser = await chromium.launch({ headless: true });

/** What the page's stubbed Tauri bridge sends to the script. */
interface InvokeArgs {
    name: string;
    args?: unknown;
    preferences?: unknown;
    handler?: unknown;
}
/** The window globals the app reads to detect Tauri, plus the binding this script exposes. */
type BridgedWindow = Window & {
    isTauri: boolean;
    opticalInvoke(command: string, args: unknown): Promise<unknown>;
    __TAURI_INTERNALS__: unknown;
    __TAURI_EVENT_PLUGIN_INTERNALS__: unknown;
};

async function open(locale: string): Promise<Page> {
    const base = structuredClone(defaultPreferences);
    base.workspace.showPrescriptionDock = false;
    const preferences = { preferences: { ...base, locale }, revision: 0 };
    const page = await browser.newPage({
        viewport: { width: 1440, height: 900 },
        deviceScaleFactor: 1,
    });
    page.setDefaultTimeout(20000);
    await page.exposeFunction('opticalInvoke', async (command: string, args: InvokeArgs) => {
        if (command === 'optical_call') return optical<unknown>(args.name, args.args);
        if (command === 'get_preferences') return preferences;
        if (command === 'set_preferences') return { preferences: args.preferences, revision: 1 };
        if (command === 'plugin:event|listen') return args.handler;
        if (
            command === 'detect_agents' ||
            command === 'configure_agents' ||
            command === 'chat_models'
        )
            return [];
        if (command === 'chat_runtime') return { node: '/node', agents: [] };
        if (command === 'chat_history')
            return { conversations: [], activeId: null, activeConversationId: null };
        return null;
    });
    await page.addInitScript(() => {
        localStorage.setItem('hissabeth.assistantOpen', 'false');
        let callbackId = 0;
        const bridged = window as unknown as BridgedWindow;
        bridged.isTauri = true;
        bridged.__TAURI_INTERNALS__ = {
            invoke: (command: string, args: unknown) => bridged.opticalInvoke(command, args),
            transformCallback: () => ++callbackId,
            unregisterCallback: () => {},
        };
        bridged.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
    });
    await page.goto(url);
    await expect(page.locator('.command-toolbar')).toBeVisible();
    return page;
}

/** Wait for running analyses to settle before the picture is taken. */
async function settle(page: Page): Promise<void> {
    await page.waitForLoadState('networkidle');
    await expect(page.locator('[aria-busy="true"]')).toHaveCount(0);
    await page.waitForTimeout(600);
}

/** Shoot every view in one locale. */
async function capture(locale: string, words: typeof enUS): Promise<void> {
    const page = await open(locale);
    const tab = (name: Tab) => page.locator(`#view-${TABS.indexOf(name)}`).click();
    const button = (name: string) =>
        page.getByRole('button', { name, exact: true }).first().click();
    const shoot = async (name: string) => {
        await settle(page);
        await page.screenshot({ path: resolve(out, `${name}-${locale}.png`) });
    };
    await button(words.app.modeSequential);
    await tab('Layout');
    await shoot('layout');
    await tab('Spot diagram');
    await shoot('spot');
    await tab('Layout');
    await button(words.app.modeBench);
    await expect(page.locator('.bench-viewport')).toBeVisible();
    const spatial = page.getByText(words.bench.spatial, { exact: true }).first();
    await spatial.click();
    await expect(page.locator('.bench-viewport polygon').first()).toBeAttached();
    await shoot('bench-3d');
    await page.close();
}

try {
    // The locales share one engine workspace and switch its mode, so they run one after the other.
    await capture('en-US', enUS);
    await capture('zh-CN', zhCN);
    console.log(`Screenshots written to ${out}`);
} finally {
    await browser.close();
    server.close();
    engine.kill();
    await rm(workspace, { recursive: true, force: true });
}
