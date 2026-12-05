<div align="center">

<img src="site/public/app-icon.png" alt="Hissabeth" width="96" />

# Hissabeth

**Desktop optical design workbench for sequential lens systems and free-space laser benches.**<br />
Built with Rust, Tauri, and Vue — with DLS optimization, Monte Carlo tolerancing, optional `wgpu` GPU compute, and revision-safe MCP agents.

[![CI](https://github.com/yihtseu/Hissabeth/actions/workflows/ci.yml/badge.svg)](https://github.com/yihtseu/Hissabeth/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yihtseu/Hissabeth?include_prereleases)](https://github.com/yihtseu/Hissabeth/releases)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE.md)

[Documentation](https://www.hissabeth.org/en/guide/) ·
[Download](https://www.hissabeth.org/en/download) ·
[Try in browser](https://bench.hissabeth.org/) ·
[Releases](https://github.com/yihtseu/Hissabeth/releases) ·
**English** | [简体中文](README.zh-CN.md)

</div>

<p align="center">
  <img src="site/public/screenshots/layout-en-US.png" alt="Hissabeth optical layout and sequential prescription editor" width="100%" />
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="site/public/screenshots/bench-3d-en-US.png" alt="3D free-space laser bench view" width="100%" /><br />
      <sub><b>Free-space laser bench</b> — 2D table &amp; shaded 3D hardware</sub>
    </td>
    <td width="50%" align="center">
      <img src="site/public/screenshots/spot-en-US.png" alt="Spot diagram and optical analysis" width="100%" /><br />
      <sub><b>Optical analysis</b> — spot diagrams, diffraction, MTF &amp; PSF</sub>
    </td>
  </tr>
</table>

---

## Overview

The desktop app and AI agents operate on the same saved project. Edit the
prescription directly in the desktop workspace or ask an agent to analyze,
optimize, and update it — revision checks guard every write so neither side
silently overwrites the other.

### Key capabilities

- **Sequential optics & materials** — Finite and infinite conjugates, spherical
  and even/odd aspheric surfaces, toroidal and Zernike Fringe sag, sequential
  mirrors, 3D tilt/decenter coordinate breaks, gap solves, and multiple
  configurations. Supports installable vendor AGF glass catalogs, project-local
  AGF imports, and `nd:vd` model glasses with temperature/pressure corrections.
- **Analysis & GPU-accelerated diffraction** — First-order metrics, ray
  inspection, spot diagrams, geometric MTF, ray and OPD fans, field curvature,
  distortion, wavefront, FFT and Huygens PSF/MTF, Zernike fits, Gaussian beams,
  and fiber coupling. Runs on an f64 CPU engine with optional `wgpu` GPU compute
  acceleration (Vulkan, Metal, DX12) selectable via `Auto`, `GPU`, or `CPU`.
- **Optimization & tolerancing** — Native Damped Least Squares (DLS)
  optimization with selectable variables and merit operands, sensitivity
  ranking, and seeded Monte Carlo trials with optional autofocus compensation.
- **Free-space laser bench** — Unified 2D table and shaded 3D solid hardware
  views, hidden-line 3D engineering drawings, lens groups instantiated from the
  prescription, mirrors, splitters, detectors, branch power accounting,
  obstruction and clearance checks, complex field propagation, modal readouts,
  linear optical network export, alignment recoverability, lab checks, and
  blueprint/SOP/DXF/STL/BOM exports.
- **Desktop workspace & exchange** — Draft-based editing (`Ctrl+S` to apply),
  current-revision analysis, multiple project files, workspace undo/redo and
  optical diffs, bilingual UI (English / Chinese), and **File → Import / Export**
  for native Hissabeth JSON, ZMX, and Geopter JSON.
- **AI agents & MCP** — In-app Codex and Claude Code conversations, external MCP
  clients through a revision-aware broker (`op_id` replayable writes and result
  freshness checks), and optional on-demand ChatGPT sign-in for text
  conversations.

## Getting started

### Download

Prebuilt installers are published on
[GitHub Releases](https://github.com/yihtseu/Hissabeth/releases) and the
[download page](https://www.hissabeth.org/en/download):

| Platform | Architecture          | Assets                      |
| -------- | --------------------- | --------------------------- |
| Linux    | x64                   | AppImage and Debian package |
| Windows  | x64                   | MSI installer               |
| macOS    | Apple Silicon (arm64) | DMG disk image              |

Vendor AGF glass catalogs are not bundled; install them from the desktop
**Glass catalogs** window or import project-local AGF files.

### Web version

[bench.hissabeth.org](https://bench.hissabeth.org/) runs Hissabeth in the
browser as an installable, offline-capable PWA. The optical engine is the same
Rust code compiled to WebAssembly and runs locally in a Web Worker; projects,
preferences and imported glass catalogs are kept in the browser's IndexedDB.
Glass catalogs are imported from AGF or ZIP files downloaded from each vendor's
site (drop them on the window or pick them together). The web version has no
GPU compute, MCP server, headless engine or in-app Codex and Claude Code
agents; its hosted assistant is not available yet.

### Build from source

Install [Bun](https://bun.com/), a current Rust toolchain, and the Tauri native
dependencies for your platform. On Debian-derived Linux:

```sh
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
    patchelf libssl-dev libgtk-3-dev
```

From the repository root:

```sh
bun install
bun run tauri dev      # run the desktop app in development
bun run tauri build    # build native installers into src-tauri/target
```

Open **Edit** to modify the optical specification or surface table, apply the
draft with **Ctrl+S**, and switch to **Optical layout** for the sequential lens
view or free-space bench. Analysis views always evaluate the saved revision.

Build the web version (needs the `wasm32-unknown-unknown` Rust target and the
`wasm-bindgen` CLI matching `Cargo.lock`):

```sh
bun run build:pwa      # WebAssembly backend and PWA into dist/
bun run build:bench    # also installs the Rust target and wasm-bindgen if missing
```

The bilingual VitePress documentation site lives in `site/` (English at `/en/`
and Chinese at `/zh/`):

```sh
bun run site:dev
bun run site:build
```

## AI agents, MCP, and headless CLI

### In-app assistant

1. Install Node.js 22 or later, or Bun, and an authenticated Codex or Claude Code CLI.
2. Open **Assistant** and choose the agent and model.
3. Apply or revert any outstanding desktop draft before sending your request.

The desktop refreshes its saved views after MCP writes. Optional ChatGPT sign-in
installs OpenAI's DevKit component on demand from inside the app for text
conversations without workspace tools.

To connect an external Codex or Claude Code client, open
**Tools → Agent connections** and select the installed clients to register.

### Run headless with MCP

Build the headless binary (without the Tauri shell) and keep the broker running:

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
src-tauri/target/debug/hissabeth --engine
```

Configure your MCP client to launch the same executable with `--mcp` over stdio:

```json
{
    "mcpServers": {
        "hissabeth": {
            "command": "/absolute/path/to/src-tauri/target/debug/hissabeth",
            "args": ["--mcp"]
        }
    }
}
```

Set the same `HISSABETH_DATA_DIR` in both processes to select a workspace. From
MCP, call `workspace_status` first and `system_get` before editing, passing the
latest revision on every write. Refused calls return `structuredContent.error`
with a stable `code` (`invalid_arguments`, `revision_conflict`,
`file_access_denied`, `lab_check_failed`, …) and structured fields.

<details>
<summary><b>Batch scripts &amp; CI exit codes</b> (<code>hissabeth --engine --run script.json</code>)</summary>

`hissabeth --engine --run script.json` runs a `batch` script (`{"steps": [...]}`,
as in [src-tauri/tests/scripts/bench_smoke.json](src-tauri/tests/scripts/bench_smoke.json)),
prints the JSON report, and exits by its `outcome`. Each `bench_lab_check` step
records every assertion, relay check, and lab issue under `verdicts` with value,
unit, target, tolerance, `allowed_range`, branch, and break point.

| Exit | `outcome`        | Meaning                                                                                                                                            |
| ---- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | `pass`           | Every step ran and every lab check passed.                                                                                                         |
| 1    | `fail`           | An assertion, relay check or lab issue failed.                                                                                                     |
| 2    | `indeterminate`  | Nothing failed, but an assertion's basis cannot decide its target.                                                                                 |
| 3    | `incomplete`     | Nothing failed, but a value was not computed (unreachable, truncated or a pending input).                                                          |
| 64   | `usage_error`    | Missing, unreadable or invalid script; bad `--allow-path`; unknown tool; invalid or conflicting arguments; stale revision; path outside the scope. |
| 65   | `unsimulatable`  | A step refused its input or could not compute it.                                                                                                  |
| 70   | `internal_error` | The workspace could not be opened.                                                                                                                 |

</details>

## Development & verification

The [CI workflow](.github/workflows/ci.yml) runs on pushes to `main` and pull
requests across **Linux, Windows, and macOS** (`rust`, `mcp`, `oracle`, and
`frontend` jobs):

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test batch_script
bun run typecheck
bun run test
bun run lint
bun run format:check
bun run build
```

### Optical reference validation

The [oracle corpus](src-tauri/tests/oracle/cases) currently passes **66/70
checks across 14 cases** in Rust and through `hissabeth --engine --run` (4
Geopter pupil comparisons are expected failures). It covers analytic thin and
thick lenses, a cemented doublet, mirrors, Mach-Zehnder fringe and
Hong-Ou-Mandel interferometer benches, frozen Geopter C++ snapshots, and
published prescriptions from
[Kingslake and Johnson, §2.5](https://www.sciencedirect.com/science/article/pii/B9780123743015000061)
and
[Sasián's Cooke triplet lecture](https://wp.optics.arizona.edu/jsasian/wp-content/uploads/sites/33/2016/03/L20_OPTI517_Cooke_triplet.pdf).

<details>
<summary><b>Run the oracle corpus locally &amp; case format</b></summary>

If `reference/upstream` is absent, fetch the pinned prescriptions and AGF data:

```sh
git clone --filter=blob:none --no-checkout https://github.com/heterophyllus/Geopter reference/upstream
git -C reference/upstream sparse-checkout set example data/AGF
git -C reference/upstream checkout --detach 0edfbf52fcf0e3fc660e5ae33c354fd7a6be80d7
```

Run in-process, or add the headless CLI run with the second command:

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --test oracle oracle_ -- --include-ignored --nocapture
```

Each case accepts an inline native `prescription.system` or a Geopter
`prescription.file` relative to `reference/upstream`. Checks use the tool's
arguments (`geometric_mtf` adds `frequency` in cycles/mm). `exact` compares
counts and strings directly; `tight` defaults to `abs = 1e-12, rel = 1e-9`;
`loose` defaults to `abs = 1e-6, rel = 1e-3`, with limit
`max(abs, rel * |expected|)` and per-check overrides. Unexpected failures and
unexpected passes of `xfail` checks fail the run.

</details>

<details>
<summary><b>Release &amp; documentation deployment workflows</b></summary>

The [Release workflow](.github/workflows/release.yml) builds tagged installers
for Linux x64, Windows x64, and macOS Apple Silicon. The tag must match the
version in `package.json`, `src-tauri/Cargo.toml`, and
`src-tauri/tauri.conf.json`:

```sh
git tag v0.1.0
git push origin v0.1.0
```

Installers are uploaded to a draft release and published once all matrix builds
succeed. Tags such as `v0.1.0-rc.1` publish prereleases. Windows signing and
macOS signing/notarization are currently unconfigured.

The [Pages workflow](.github/workflows/pages.yml) builds and publishes the
documentation site from `site/` whenever `site/**` or the workflow changes on
`main`.

</details>

## Attribution

The optical implementation draws on
[heterophyllus/Geopter](https://github.com/heterophyllus/Geopter), commit
`0edfbf52fcf0e3fc660e5ae33c354fd7a6be80d7`. Geopter is Copyright (C) 2021
Hiiragi. Its GPL license is retained in [LICENSE.md](LICENSE.md).

## Name and icon

The project name and the application icon are unofficial fan work based on a
character from _Reverse: 1999_. All rights in the character, its name, and the
related artwork belong to Bluepoch (© BLUEPOCH CO., LTD.). Hissabeth is a
non-commercial project and is not affiliated with, endorsed by, or sponsored by
Bluepoch.

The icon files in `public/`, `site/public/`, and `src-tauri/icons/` are not
covered by the project's license. They will be removed or replaced at the rights
holder's request.

## License

Hissabeth is distributed under the GNU General Public License, version 3 or
later, except for the icon files described in [Name and icon](#name-and-icon).
See [LICENSE.md](LICENSE.md) for the full text.
