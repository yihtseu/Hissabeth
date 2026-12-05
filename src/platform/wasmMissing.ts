// Stands in for src/wasm-pkg in builds made without `bun run build:wasm`
// (the desktop app, which never starts the WebAssembly backend).
const missing = 'This build has no WebAssembly backend; build it with `bun run build:pwa`.';

// oxlint-disable-next-line typescript/no-extraneous-class -- mirrors the wasm-bindgen class it stands in for
export class WasmBackend {
    constructor() {
        throw new Error(missing);
    }
}

export default function init(): Promise<never> {
    return Promise.reject(new Error(missing));
}
