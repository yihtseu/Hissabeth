interface SwExtendableEvent extends Event {
    waitUntil(promise: Promise<unknown>): void;
}

interface SwFetchEvent extends SwExtendableEvent {
    readonly request: Request;
    respondWith(response: Promise<Response> | Response): void;
}

interface SwGlobalScope {
    readonly location: Location;
    readonly clients: { claim(): Promise<void> };
    skipWaiting(): Promise<void>;
    addEventListener(
        type: 'install' | 'activate',
        listener: (event: SwExtendableEvent) => void,
    ): void;
    addEventListener(type: 'fetch', listener: (event: SwFetchEvent) => void): void;
}

const sw = self as unknown as SwGlobalScope;

const CACHE_NAME = 'hissabeth-pwa-v1';
const APP_SHELL = ['/', '/manifest.webmanifest', '/app-icon.png', '/favicon.ico'];

sw.addEventListener('install', (event) => {
    event.waitUntil(
        caches
            .open(CACHE_NAME)
            .then((cache) => cache.addAll(APP_SHELL))
            .then(() => sw.skipWaiting()),
    );
});

sw.addEventListener('activate', (event) => {
    event.waitUntil(
        caches
            .keys()
            .then((keys) =>
                Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k))),
            )
            .then(() => sw.clients.claim()),
    );
});

async function networkFirstNavigation(request: Request): Promise<Response> {
    try {
        const response = await fetch(request);
        if (response.ok) {
            const cache = await caches.open(CACHE_NAME);
            void cache.put('/', response.clone());
        }
        return response;
    } catch {
        const cached = await caches.match('/');
        return cached ?? new Response('Offline', { status: 503 });
    }
}

async function cacheFirstAsset(request: Request): Promise<Response> {
    const cached = await caches.match(request);
    if (cached) return cached;
    const response = await fetch(request);
    if (response.ok) {
        const cache = await caches.open(CACHE_NAME);
        void cache.put(request, response.clone());
    }
    return response;
}

async function staleWhileRevalidate(request: Request): Promise<Response> {
    const cached = await caches.match(request);
    const network = fetch(request)
        .then(async (response) => {
            if (response.ok) {
                const cache = await caches.open(CACHE_NAME);
                void cache.put(request, response.clone());
            }
            return response;
        })
        .catch(() => cached ?? new Response('Offline', { status: 503 }));
    return cached ?? network;
}

sw.addEventListener('fetch', (event) => {
    const { request } = event;
    if (request.method !== 'GET') return;

    const url = new URL(request.url);
    if (url.origin !== sw.location.origin) return;

    if (request.mode === 'navigate') {
        event.respondWith(networkFirstNavigation(request));
        return;
    }

    if (url.pathname.startsWith('/assets/') || url.pathname.endsWith('.wasm')) {
        event.respondWith(cacheFirstAsset(request));
        return;
    }

    event.respondWith(staleWhileRevalidate(request));
});

// oxlint-disable-next-line unicorn/require-module-specifiers -- makes this file a module, keeping its types local
export {};
