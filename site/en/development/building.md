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
