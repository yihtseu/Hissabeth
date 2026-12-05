import type { ProjectListResult } from '../types';
import { emitWebEvent } from './events';
import {
    deleteStoredGlassCatalog,
    getStoredProject,
    kvGet,
    kvSet,
    listStoredGlassCatalogs,
    listStoredProjects,
    putStoredGlassCatalog,
    saveStoredProject,
} from './storage';
import type { WorkerRequestPayload, WorkerResponse } from './wasmWorker';

const WORKSPACE_JSON_KEY = 'workspace_json';
const ACTIVE_PROJECT_KEY = 'active_project_path';
const RECENT_PROJECTS_KEY = 'recent_projects';
const GLASS_DISMISSED_KEY = 'glass_prompt_dismissed';

interface PendingCall {
    resolve: (value: unknown) => void;
    reject: (reason: Error) => void;
}

let worker: Worker | null = null;
let readyPromise: Promise<void> | null = null;
let nextId = 1;
const pending = new Map<number, PendingCall>();

function rawPost(request: WorkerRequestPayload): Promise<unknown> {
    if (!worker) {
        return Promise.reject(new Error('WASM worker is not running'));
    }
    const id = nextId++;
    return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject });
        // oxlint-disable-next-line unicorn/require-post-message-target-origin -- Worker.postMessage has no target origin
        worker!.postMessage({ ...request, id });
    });
}

async function ensureReady(): Promise<void> {
    if (readyPromise) return readyPromise;
    readyPromise = (async () => {
        if (typeof Worker === 'undefined') {
            throw new Error('Web Workers are unavailable in this environment');
        }
        worker = new Worker(new URL('./wasmWorker.ts', import.meta.url), { type: 'module' });
        worker.addEventListener('message', (event: MessageEvent<WorkerResponse>) => {
            const msg = event.data;
            const entry = pending.get(msg.id);
            if (!entry) return;
            pending.delete(msg.id);
            if (msg.ok) entry.resolve(msg.data);
            else entry.reject(new Error(msg.error));
        });
        worker.addEventListener('error', (event) => {
            const err = new Error(event.message || 'WASM worker error');
            for (const entry of pending.values()) entry.reject(err);
            pending.clear();
        });

        const [initialJson, storedCatalogs] = await Promise.all([
            kvGet<string>(WORKSPACE_JSON_KEY),
            listStoredGlassCatalogs(),
        ]);

        await rawPost({
            type: 'init',
            initialJson: initialJson ?? null,
            glassCatalogs: storedCatalogs.map((c) => ({ catalog: c.catalog, text: c.text })),
        });
    })().catch((err) => {
        readyPromise = null;
        if (worker) {
            worker.terminate();
            worker = null;
        }
        throw err;
    });
    return readyPromise;
}

function normalizeProjectPath(raw: string): string {
    const trimmed = raw.trim().replace(/^\/+/, '');
    if (!trimmed) throw new Error('Project path is required');
    const withPrefix = trimmed.startsWith('projects/') ? trimmed : `projects/${trimmed}`;
    return /\.[a-z0-9]+$/i.test(withPrefix) ? withPrefix : `${withPrefix}.hissabeth.json`;
}

async function recordRecentProject(path: string): Promise<void> {
    const recent = (await kvGet<string[]>(RECENT_PROJECTS_KEY)) ?? [];
    const next = [path, ...recent.filter((p) => p !== path)].slice(0, 20);
    await kvSet(RECENT_PROJECTS_KEY, next);
}

async function handleProjectList(): Promise<ProjectListResult> {
    const [activeFile, saved, recent] = await Promise.all([
        kvGet<string | null>(ACTIVE_PROJECT_KEY),
        listStoredProjects(),
        kvGet<string[]>(RECENT_PROJECTS_KEY),
    ]);
    return {
        active_file: activeFile ?? null,
        workspace_file: '/workspace/project.json',
        projects_dir: 'projects',
        saved_projects: saved.map((p) => p.path),
        recent: recent ?? [],
    };
}

async function handleProjectSaveAs(rawPath: string): Promise<{ revision: number; path: string }> {
    const path = normalizeProjectPath(rawPath);
    if (/\.zmx$/i.test(path)) {
        throw new Error('Use project_export to write ZMX; project_save_as writes Hissabeth JSON');
    }
    const json = (await rawPost({ type: 'export_system' })) as string;
    await saveStoredProject({ path, json, updatedAt: Date.now() });
    await kvSet(WORKSPACE_JSON_KEY, json);
    await kvSet(ACTIVE_PROJECT_KEY, path);
    await recordRecentProject(path);
    const status = (await rawPost({
        type: 'optical_call',
        name: 'workspace_status',
        args: {},
    })) as { revision: number };
    emitWebEvent('workspace-changed', { revision: status.revision });
    return { revision: status.revision, path };
}

async function handleProjectOpen(
    rawPath: string,
): Promise<{ revision: number; path: string; linked: boolean }> {
    const path = normalizeProjectPath(rawPath);
    const stored = await getStoredProject(path);
    if (!stored) {
        throw new Error(`Project not found in browser storage: ${path}`);
    }
    const loaded = (await rawPost({ type: 'load_system', json: stored.json })) as {
        revision: number;
        systemJson?: string;
    };
    await kvSet(WORKSPACE_JSON_KEY, loaded.systemJson ?? stored.json);
    await kvSet(ACTIVE_PROJECT_KEY, path);
    await recordRecentProject(path);
    emitWebEvent('workspace-changed', { revision: loaded.revision });
    return { revision: loaded.revision, path, linked: true };
}

export async function wasmCallTool<T>(name: string, args: unknown): Promise<T> {
    await ensureReady();
    if (name === 'project_list') {
        return (await handleProjectList()) as T;
    }
    if (name === 'project_save_as') {
        const { path } = (args ?? {}) as { path: string };
        return (await handleProjectSaveAs(path)) as T;
    }
    if (name === 'project_open') {
        const { path } = (args ?? {}) as { path: string };
        return (await handleProjectOpen(path)) as T;
    }

    const res = (await rawPost({ type: 'optical_call', name, args })) as {
        result: T;
        changed: boolean;
        revision: number;
        systemJson?: string;
    };

    if (res.changed) {
        if (res.systemJson) {
            await kvSet(WORKSPACE_JSON_KEY, res.systemJson);
            const activePath = await kvGet<string | null>(ACTIVE_PROJECT_KEY);
            if (activePath) {
                await saveStoredProject({
                    path: activePath,
                    json: res.systemJson,
                    updatedAt: Date.now(),
                });
            }
        }
        emitWebEvent('workspace-changed', { revision: res.revision });
    }

    return res.result;
}

export async function wasmToolsSchema(): Promise<unknown> {
    await ensureReady();
    return rawPost({ type: 'tools_schema' });
}

interface RawVendor {
    catalog: string;
    name: string;
    terms: string | null;
    page: string;
    download: string | null;
}

export interface WebGlassCatalogStatus {
    prompt: boolean;
    vendors: {
        catalog: string;
        name: string;
        terms: string | null;
        page: string;
        download: string | null;
        installed: {
            origin: { file: { name: string } };
            installed_at: number;
            glasses: number;
        } | null;
        warnings: unknown[];
        error: string | null;
    }[];
    error: string | null;
}

export async function wasmGlassCatalogsStatus(): Promise<WebGlassCatalogStatus> {
    await ensureReady();
    const [vendors, stored, dismissed] = await Promise.all([
        rawPost({ type: 'glass_vendors' }) as Promise<RawVendor[]>,
        listStoredGlassCatalogs(),
        kvGet<boolean>(GLASS_DISMISSED_KEY),
    ]);
    const byCatalog = new Map(stored.map((c) => [c.catalog, c]));
    return {
        prompt: !dismissed && stored.length === 0,
        vendors: vendors.map((v) => {
            const installed = byCatalog.get(v.catalog);
            return Object.assign(v, {
                // Browser CORS blocks direct cross-origin vendor downloads; users import AGF files locally.
                download: null,
                installed: installed
                    ? {
                          origin: { file: { name: installed.filename } },
                          installed_at: installed.installedAt,
                          glasses: installed.glasses,
                      }
                    : null,
                warnings: [],
                error: null,
            });
        }),
        error: null,
    };
}

export async function wasmInstallGlassCatalogBytes(
    catalog: string,
    filename: string,
    bytes: Uint8Array,
): Promise<{ glasses: number; warnings: import('../types').CatalogWarning[] }> {
    await ensureReady();
    const decoded = (await rawPost({
        type: 'decode_glass_catalog_bytes',
        catalog,
        bytes,
    })) as {
        catalog: string;
        text: string;
        glasses: number;
        warnings: import('../types').CatalogWarning[];
    };
    const existing = await listStoredGlassCatalogs();
    const nextEntries = [
        ...existing
            .filter((c) => c.catalog !== decoded.catalog)
            .map((c) => ({
                catalog: c.catalog,
                text: c.text,
            })),
        { catalog: decoded.catalog, text: decoded.text },
    ];
    await rawPost({
        type: 'set_glass_catalogs',
        entries: nextEntries,
    });
    await putStoredGlassCatalog({
        catalog: decoded.catalog,
        filename,
        text: decoded.text,
        glasses: decoded.glasses,
        installedAt: Math.floor(Date.now() / 1000),
    });
    await kvSet(GLASS_DISMISSED_KEY, true);
    emitWebEvent('glass-catalogs-changed');
    return { glasses: decoded.glasses, warnings: decoded.warnings };
}

/** The vendor catalogs an AGF or zip holds, judged by its file and member names. */
export async function wasmIdentifyGlassCatalogs(
    filename: string,
    bytes: Uint8Array,
): Promise<string[]> {
    await ensureReady();
    return (await rawPost({ type: 'identify_glass_catalogs', filename, bytes })) as string[];
}

export async function wasmRemoveGlassCatalog(catalog: string): Promise<void> {
    await ensureReady();
    await deleteStoredGlassCatalog(catalog);
    const remaining = await listStoredGlassCatalogs();
    await rawPost({
        type: 'set_glass_catalogs',
        entries: remaining.map((c) => ({ catalog: c.catalog, text: c.text })),
    });
    emitWebEvent('glass-catalogs-changed');
}

export async function wasmDismissGlassPrompt(): Promise<void> {
    await kvSet(GLASS_DISMISSED_KEY, true);
}
