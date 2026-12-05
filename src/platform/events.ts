import { isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

const webBus = new EventTarget();

export function emitWebEvent<T = unknown>(name: string, payload?: T): void {
    webBus.dispatchEvent(new CustomEvent(name, { detail: payload }));
}

/**
 * Listens to a backend or UI event across both Tauri desktop and PWA Web runtimes.
 */
export async function listenEvent<T = unknown>(
    name: string,
    handler: (payload: T) => void,
): Promise<UnlistenFn> {
    if (isTauri()) {
        return listen<T>(name, ({ payload }) => handler(payload));
    }
    const listener = (event: Event) => {
        handler((event as CustomEvent<T>).detail);
    };
    webBus.addEventListener(name, listener);
    return () => {
        webBus.removeEventListener(name, listener);
    };
}
