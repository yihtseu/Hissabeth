/**
 * The WebAssembly backend that `bun run build:wasm` generates into
 * src/wasm-pkg (gitignored). Declared here so the app typechecks and the
 * desktop build works without it; vite.config.ts resolves the import.
 */
declare module 'hissabeth-wasm' {
    export class WasmBackend {
        constructor(initial_json?: string | null);
        free(): void;
        decode_glass_catalog_bytes(catalog: string, bytes: Uint8Array): string;
        export_system_json(): string;
        glass_vendors(): string;
        identify_glass_catalogs(filename: string, bytes: Uint8Array): string;
        load_system_json(json?: string | null): bigint;
        optical_call(name: string, args_json: string): string;
        set_glass_catalogs(entries_json: string): string;
        tools_schema(): string;
    }
    export default function init(): Promise<unknown>;
}
