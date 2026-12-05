# Installation

## Web version

Open [bench.hissabeth.org](https://bench.hissabeth.org/) to use Hissabeth in the browser
without installing anything. The optical engine runs locally in WebAssembly, and
projects, preferences and glass catalogs are stored in the browser. Use the browser's
install option to add it as an app that also works offline.

Compared with the desktop application, the web version:

- Imports glass catalogs from AGF or ZIP files you download from each vendor's site:
  drop them on the window, pick them together in **Glass catalogs**, or open them with the
  installed app. Files are matched to their catalog by name.
- Computes on the CPU only; there is no compute device setting.
- Has no MCP server, headless engine, or in-app Codex and Claude Code agents. Its hosted
  assistant is not available yet.

## Package managers

On Windows, macOS and Ubuntu you can install and update Hissabeth with the system
package manager:

```sh
# Windows
winget install yihtseu.Hissabeth

# macOS
brew install --cask yihtseu/tap/hissabeth

# Ubuntu
sudo add-apt-repository ppa:yihtseu/hissabeth
sudo apt install hissabeth
```

## Installers

Download the build for your platform from the [download page](/en/download). The release
assets are:

- Windows x64: `.msi` installer.
- macOS Apple silicon (arm64): `.dmg`.
- Linux x64: AppImage or Debian package (`.deb`).

Installers are not code signed yet. The download page explains how to open an unsigned
build on each platform.

## Build from source

Building the desktop application needs:

- [Bun](https://bun.com/) for the frontend, scripts and dependencies.
- A current Rust toolchain.
- The native build dependencies for Tauri on your platform.

On Debian-derived Linux distributions:

```sh
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
    patchelf libssl-dev libgtk-3-dev
```

From the repository root:

```sh
bun install
bun run tauri dev
```

Run the checks and build the release application:

```sh
bun run typecheck
bun run lint
bun run format:check
bun run build
bun run tauri build
```

Tauri builds the Vue frontend and the agent bridge into `dist` and places native
artifacts under `src-tauri/target`.

## Agent runtimes

The optical workbench does not need Node.js. The in-app assistant needs, for the agent
you select:

- Node.js 22 or later, or Bun.
- An authenticated Codex or Claude Code CLI.

Open **Assistant**, choose the agent and model, then send a request. The assistant
status panel reports missing runtimes and authentication problems.

## Headless engine

The same Rust binary exposes the headless engine and the MCP server:

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
src-tauri/target/debug/hissabeth --engine
```

See [Headless and CI](/en/agents/headless) for batch scripts and
[MCP clients](/en/agents/mcp) for connecting an editor or agent.
