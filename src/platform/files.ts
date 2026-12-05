import { isTauri } from '@tauri-apps/api/core';
import { save as saveDialog } from '@tauri-apps/plugin-dialog';
import { writeFile, writeTextFile } from '@tauri-apps/plugin-fs';
import { openUrl } from '@tauri-apps/plugin-opener';

export interface WebFileSystemWritable {
    write(data: BufferSource | Blob | string): Promise<void>;
    close(): Promise<void>;
}

export interface WebFileSystemFileHandle {
    readonly name: string;
    createWritable(): Promise<WebFileSystemWritable>;
}

interface SavePickerWindow extends Window {
    showSaveFilePicker?: (options?: {
        suggestedName?: string;
        types?: {
            description?: string;
            accept: Record<string, string[]>;
        }[];
    }) => Promise<WebFileSystemFileHandle>;
}

export async function openExternalUrl(url: string): Promise<void> {
    if (isTauri()) {
        await openUrl(url);
        return;
    }
    window.open(url, '_blank', 'noopener,noreferrer');
}

export function pickTextFile(accept: string): Promise<{ name: string; text: string } | null> {
    return new Promise((resolve) => {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = accept;
        input.style.display = 'none';
        const cleanup = () => {
            input.remove();
        };
        input.addEventListener('change', () => {
            const file = input.files?.[0];
            if (!file) {
                cleanup();
                resolve(null);
                return;
            }
            file.text().then(
                (text) => {
                    cleanup();
                    resolve({ name: file.name, text });
                },
                () => {
                    cleanup();
                    resolve(null);
                },
            );
        });
        input.addEventListener('cancel', () => {
            cleanup();
            resolve(null);
        });
        document.body.appendChild(input);
        input.click();
    });
}

export function pickBinaryFile(
    accept: string,
): Promise<{ name: string; bytes: Uint8Array } | null> {
    return new Promise((resolve) => {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = accept;
        input.style.display = 'none';
        const cleanup = () => {
            input.remove();
        };
        input.addEventListener('change', () => {
            const file = input.files?.[0];
            if (!file) {
                cleanup();
                resolve(null);
                return;
            }
            file.arrayBuffer().then(
                (buf) => {
                    cleanup();
                    resolve({ name: file.name, bytes: new Uint8Array(buf) });
                },
                () => {
                    cleanup();
                    resolve(null);
                },
            );
        });
        input.addEventListener('cancel', () => {
            cleanup();
            resolve(null);
        });
        document.body.appendChild(input);
        input.click();
    });
}

export function downloadBlob(filename: string, content: BlobPart, mime: string): void {
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function fileExtension(filename: string): string {
    const dot = filename.lastIndexOf('.');
    return dot > 0 ? filename.slice(dot + 1).toLowerCase() : '';
}

function cleanMimeType(mime: string): string {
    return mime.split(';')[0]?.trim() || 'application/octet-stream';
}

export function supportsWebSavePicker(): boolean {
    return (
        typeof window !== 'undefined' &&
        typeof (window as SavePickerWindow).showSaveFilePicker === 'function'
    );
}

/**
 * Opens the browser's native Save-As picker immediately inside a user gesture.
 * Returns `null` if the user cancels; returns `undefined` if the browser does
 * not support File System Access API.
 */
export async function pickWebSaveHandle(
    filename: string,
    mime: string,
): Promise<WebFileSystemFileHandle | null | undefined> {
    const picker = (window as SavePickerWindow).showSaveFilePicker;
    if (!picker) return undefined;
    const ext = fileExtension(filename);
    try {
        return await picker({
            suggestedName: filename,
            ...(ext
                ? {
                      types: [
                          {
                              description: ext.toUpperCase(),
                              accept: { [cleanMimeType(mime)]: [`.${ext}`] },
                          },
                      ],
                  }
                : {}),
        });
    } catch (error) {
        if (error instanceof DOMException && error.name === 'AbortError') return null;
        throw error;
    }
}

export async function writeWebSaveHandle(
    handle: WebFileSystemFileHandle,
    content: string | Uint8Array,
): Promise<string> {
    const writable = await handle.createWritable();
    try {
        await writable.write(
            typeof content === 'string'
                ? content
                : (content.buffer.slice(
                      content.byteOffset,
                      content.byteOffset + content.byteLength,
                  ) as ArrayBuffer),
        );
    } finally {
        await writable.close();
    }
    return handle.name;
}

export interface SaveFileOptions {
    filename: string;
    content: string | Uint8Array;
    mime: string;
    /** Optional pre-acquired File System Access handle from `pickWebSaveHandle`. */
    webHandle?: WebFileSystemFileHandle;
}

/**
 * Prompts the user for a destination path/filename and writes the file on both
 * Desktop (Tauri native dialog + fs) and PWA (File System Access API, with
 * filename prompt fallback on unsupported browsers).
 * Returns the saved path/filename, or `null` when the user cancels.
 */
export async function saveFileWithPicker(options: SaveFileOptions): Promise<string | null> {
    const { filename, content, mime, webHandle } = options;
    const ext = fileExtension(filename);

    if (isTauri()) {
        const chosen = await saveDialog({
            defaultPath: filename,
            ...(ext ? { filters: [{ name: ext.toUpperCase(), extensions: [ext] }] } : {}),
        });
        if (!chosen) return null;
        const path = ext && !chosen.toLowerCase().endsWith(`.${ext}`) ? `${chosen}.${ext}` : chosen;
        if (typeof content === 'string') {
            await writeTextFile(path, content);
        } else {
            await writeFile(path, content);
        }
        return path;
    }

    if (webHandle) {
        return writeWebSaveHandle(webHandle, content);
    }

    const handle = await pickWebSaveHandle(filename, mime);
    if (handle === null) return null;
    if (handle) {
        return writeWebSaveHandle(handle, content);
    }

    // Fallback for browsers without File System Access API (e.g. Firefox/Safari).
    const entered = window.prompt('Save file as:', filename)?.trim();
    if (!entered) return null;
    const finalName =
        ext && !entered.toLowerCase().endsWith(`.${ext}`) ? `${entered}.${ext}` : entered;
    downloadBlob(
        finalName,
        typeof content === 'string'
            ? content
            : (content.buffer.slice(
                  content.byteOffset,
                  content.byteOffset + content.byteLength,
              ) as ArrayBuffer),
        mime,
    );
    return finalName;
}
