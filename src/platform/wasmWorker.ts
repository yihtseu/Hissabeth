import initWasm, { WasmBackend } from 'hissabeth-wasm';

export type WorkerRequestPayload =
    | {
          type: 'init';
          initialJson?: string | null;
          glassCatalogs?: { catalog: string; text: string }[];
      }
    | { type: 'optical_call'; name: string; args: unknown }
    | { type: 'load_system'; json: string | null }
    | { type: 'export_system' }
    | { type: 'tools_schema' }
    | { type: 'set_glass_catalogs'; entries: { catalog: string; text: string }[] }
    | { type: 'decode_glass_catalog_bytes'; catalog: string; bytes: Uint8Array }
    | { type: 'identify_glass_catalogs'; filename: string; bytes: Uint8Array }
    | { type: 'glass_vendors' };

export type WorkerRequest = WorkerRequestPayload & { id: number };

export type WorkerResponse =
    | { id: number; ok: true; data: unknown }
    | { id: number; ok: false; error: string };

let backend: WasmBackend | null = null;

function requireBackend(): WasmBackend {
    if (!backend) throw new Error('WASM backend has not been initialized');
    return backend;
}

self.addEventListener('message', async (event: MessageEvent<WorkerRequest>) => {
    const msg = event.data;
    try {
        let data: unknown;
        switch (msg.type) {
            case 'init': {
                await initWasm();
                backend = new WasmBackend(msg.initialJson ?? undefined);
                if (msg.glassCatalogs && msg.glassCatalogs.length > 0) {
                    backend.set_glass_catalogs(JSON.stringify(msg.glassCatalogs));
                }
                data = { ready: true };
                break;
            }
            case 'optical_call': {
                const engine = requireBackend();
                const raw = engine.optical_call(msg.name, JSON.stringify(msg.args ?? {}));
                const parsed = JSON.parse(raw) as {
                    result: unknown;
                    changed: boolean;
                    revision: number;
                };
                let systemJson: string | undefined;
                if (parsed.changed) {
                    try {
                        systemJson = engine.export_system_json();
                    } catch {
                        // Workspace may be in recovery mode.
                    }
                }
                data = { ...parsed, systemJson };
                break;
            }
            case 'load_system': {
                const engine = requireBackend();
                const revision = Number(engine.load_system_json(msg.json ?? undefined));
                let systemJson: string | undefined;
                try {
                    systemJson = engine.export_system_json();
                } catch {
                    // Recovery mode
                }
                data = { revision, systemJson };
                break;
            }
            case 'export_system': {
                data = requireBackend().export_system_json();
                break;
            }
            case 'tools_schema': {
                data = JSON.parse(requireBackend().tools_schema());
                break;
            }
            case 'set_glass_catalogs': {
                data = JSON.parse(requireBackend().set_glass_catalogs(JSON.stringify(msg.entries)));
                break;
            }
            case 'decode_glass_catalog_bytes': {
                data = JSON.parse(
                    requireBackend().decode_glass_catalog_bytes(msg.catalog, msg.bytes),
                );
                break;
            }
            case 'identify_glass_catalogs': {
                data = JSON.parse(
                    requireBackend().identify_glass_catalogs(msg.filename, msg.bytes),
                );
                break;
            }
            case 'glass_vendors': {
                data = JSON.parse(requireBackend().glass_vendors());
                break;
            }
        }
        const response: WorkerResponse = { id: msg.id, ok: true, data };
        // oxlint-disable-next-line unicorn/require-post-message-target-origin -- a worker posts to its owner, which has no target origin
        self.postMessage(response);
    } catch (error) {
        const response: WorkerResponse = {
            id: msg.id,
            ok: false,
            error: error instanceof Error ? error.message : String(error),
        };
        // oxlint-disable-next-line unicorn/require-post-message-target-origin -- a worker posts to its owner, which has no target origin
        self.postMessage(response);
    }
});
