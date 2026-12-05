# Building

## Repository layout

| Path               | Contents                                                 |
| ------------------ | -------------------------------------------------------- |
| `src/`             | Vue desktop interface.                                   |
| `src-tauri/`       | Rust optical engine, Tauri shell and MCP service.        |
| `scripts/`         | Agent bridge, screenshot and license tooling.            |
| `site/`            | This VitePress site, with `en/` and `zh/` documentation. |
| `site/.vitepress/` | Theme, landing page components and E2E-free site config. |
| `reference/`       | Optional pinned upstream prescriptions for validation.   |

## Prerequisites

- Bun.
- A current Rust toolchain.
- The Tauri native dependencies for your platform. On Debian-derived Linux:

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
    patchelf libssl-dev libgtk-3-dev
```

## Commands

```sh
bun install
bun run tauri dev      # desktop app with the frontend dev server
bun run build          # typecheck, frontend build and agent bridge
bun run tauri build    # native installers
```

## Web version

The PWA served at bench.hissabeth.org is the same Vue frontend with the Rust engine
compiled to WebAssembly (`src-tauri/src/wasm.rs`) and run in a Web Worker. Building it
needs the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI at the version in
`src-tauri/Cargo.lock`:

```sh
bun run build:pwa      # wasm backend into src/wasm-pkg/, PWA into dist/
bun run build:bench    # installs rustup, the target and wasm-bindgen when missing, then build:pwa
```

Without `src/wasm-pkg/`, the `hissabeth-wasm` import resolves to a stub, so the desktop
build and the checks do not need the wasm toolchain.

`VITE_HISSABETH_GATEWAY_URL` sets the hosted assistant's gateway at build time; left
unset, the assistant shows as unavailable. The client follows
[docs/assistant-protocol.md](https://github.com/yihtseu/Hissabeth/blob/main/docs/assistant-protocol.md).

## Documentation site

```sh
bun run site:dev       # VitePress at /en/ and /zh/
bun run site:build     # static output in site/dist
bun run site:preview   # preview the static build
```

The site is a VitePress project with a custom theme. The landing and download pages are
custom Vue components rendered inside the normal documentation layout; every other page is
Markdown under the same locale directory.

`SITE_BASE` sets the VitePress base path. It defaults to `/` for the custom domain.
Set it to `/Hissabeth/` when deploying the project site under a github.io subpath.

## Checks

```sh
bun run typecheck
bun run lint
bun run format:check
```

`bun run typecheck` checks the Vue application, node scripts, screenshot scripts and the
VitePress theme.
