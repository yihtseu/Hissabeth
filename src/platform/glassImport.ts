/**
 * PWA glass catalog import. A browser cannot fetch the manufacturers' files
 * itself (their sites send no CORS headers), so the user downloads them from
 * each vendor's page and hands them back in one go: dropped on the window,
 * chosen together in one picker, or opened with the installed app from the
 * file manager (`file_handlers` in the manifest). Each file is matched to its
 * vendor by name; only files no name identifies ask which catalog they are.
 */
import { ref } from 'vue';
import type { CatalogWarning } from '../types';
import { openWebGlassCatalogs } from './modals';
import { wasmIdentifyGlassCatalogs, wasmInstallGlassCatalogBytes } from './wasmClient';

export const GLASS_FILE_ACCEPT = '.agf,.AGF,.zip';

export type GlassFileOutcome =
    | {
          file: string;
          kind: 'installed';
          catalog: string;
          glasses: number;
          warnings: CatalogWarning[];
      }
    | { file: string; kind: 'failed'; catalog?: string; message: string }
    /** No name says whose it is; the user picks the catalog. */
    | { file: string; kind: 'unknown'; bytes: Uint8Array };

function message(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
}

export async function installGlassFileAs(
    catalog: string,
    file: string,
    bytes: Uint8Array,
): Promise<GlassFileOutcome> {
    try {
        const done = await wasmInstallGlassCatalogBytes(catalog, file, bytes);
        return { file, kind: 'installed', catalog, glasses: done.glasses, warnings: done.warnings };
    } catch (error) {
        return { file, kind: 'failed', catalog, message: message(error) };
    }
}

/** Installs every catalog the files hold, one at a time, in the order given. */
export async function importGlassFiles(files: readonly File[]): Promise<GlassFileOutcome[]> {
    // Catalogs install one at a time so a later file replaces an earlier one deterministically.
    /* oxlint-disable no-await-in-loop */
    const outcomes: GlassFileOutcome[] = [];
    for (const file of files) {
        let bytes: Uint8Array;
        try {
            bytes = new Uint8Array(await file.arrayBuffer());
        } catch (error) {
            outcomes.push({ file: file.name, kind: 'failed', message: message(error) });
            continue;
        }
        const catalogs = await wasmIdentifyGlassCatalogs(file.name, bytes).catch(() => []);
        if (!catalogs.length) {
            outcomes.push({ file: file.name, kind: 'unknown', bytes });
            continue;
        }
        for (const catalog of catalogs)
            outcomes.push(await installGlassFileAs(catalog, file.name, bytes));
    }
    /* oxlint-enable no-await-in-loop */
    return outcomes;
}

/** Files the OS opened the installed app with, waiting for the Glass Catalogs dialog. */
export const launchedGlassFiles = ref<File[]>([]);

interface LaunchParams {
    files: readonly FileSystemFileHandle[];
}
interface LaunchQueueWindow extends Window {
    launchQueue?: { setConsumer(consumer: (params: LaunchParams) => void): void };
}

/** Receives AGF files opened with the installed PWA (Chromium `file_handlers`). */
export function registerGlassFileLaunches(): void {
    const queue = (window as LaunchQueueWindow).launchQueue;
    if (!queue) return;
    queue.setConsumer((params) => {
        if (!params.files.length) return;
        void Promise.all(params.files.map((handle) => handle.getFile())).then((files) => {
            launchedGlassFiles.value = [...launchedGlassFiles.value, ...files];
            openWebGlassCatalogs();
        });
    });
}
