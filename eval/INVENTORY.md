# Inventory: agent-facing unstructured text

Scope: this repository. Excluded: `LICENSE.md` (legal), `reference/upstream/**`
(vendored, pinned at a Geopter commit, not this repo's text), `site/{en,zh}/guide/**`
(end-user GUI manuals; not agent instructions). No `AGENTS.md`, no `.cursor/rules`,
no `skills/` directory exists — the root instruction set is empty.

Sizes in bytes (en / zh where both exist). Classification of each statement as
**DUP** (duplicates code or types → candidate for deletion or generation),
**ENF** (enforceable by lint/compiler/test → enforce, then delete the prose
that only restates it), **JDG** (judgment not reducible to mechanism → may
stay, kept terse).

| File                                      |           Bytes | Class                                                                                                                                                       | Disposition                                                                                                                                                                                                         |
| ----------------------------------------- | --------------: | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `docs/assistant-protocol.md`              |          10,849 | JDG (contract of a hosted service whose code is not in this repo) + DUP (the `Part`/`Message`/`ToolCall` TS block restates `src/platform/webChat.ts` types) | Keep as the wire contract; it is the only authoritative statement of it.                                                                                                                                            |
| `site/en/agents/index.md`                 |   1,580 / 1,446 | JDG (revision discipline rationale, ChatGPT licensing note)                                                                                                 | Keep; small.                                                                                                                                                                                                        |
| `site/en/agents/headless.md`              |   2,809 / 2,621 | DUP/ENF: exit-code table duplicates `Outcome::exit_code` + the `headless.rs` rustdoc table                                                                  | Now enforced by `headless.rs::exit_table_matches_outcome_and_published_page`; CI fails on drift.                                                                                                                    |
| `site/en/agents/mcp.md`                   |   3,118 / 3,029 | DUP/ENF: error-code table duplicates the `ErrorCode` enum                                                                                                   | Now enforced by `error.rs::mcp_error_table_matches_error_code_enum`.                                                                                                                                                |
| `site/en/reference/tools.md`              |  10,117 / 9,160 | DUP: the whole catalog restates `registry()`; the page itself declares `capabilities` authoritative                                                         | Now enforced by `registry.rs::tool_catalog_matches_registry`. First run caught real drift: `bench_solve_lens`, `bench_wavelength_sweep`, `gaussian_sweep` were registered but undocumented (fixed in both locales). |
| `site/en/reference/scripts.md`            |   2,128 / 2,012 | DUP (batch fields restate the `params.rs` schema) but JDG in usage guidance                                                                                 | Keep; schema-covered statements are low-risk.                                                                                                                                                                       |
| `site/en/reference/file-formats.md`       |   1,978 / 1,668 | DUP (ZMX profile list restates the parser)                                                                                                                  | Keep; low churn, small.                                                                                                                                                                                             |
| `site/en/development/testing.md`          |   2,189 / 2,102 | DUP: "54/58 checks across 12 cases" restated test output and was already rotting                                                                            | Counts deleted; replaced with a count-free statement + `xfail` note.                                                                                                                                                |
| `site/en/development/building.md`         |   2,799 / 2,645 | JDG (build topology across desktop/PWA/headless)                                                                                                            | Keep.                                                                                                                                                                                                               |
| `site/en/development/releases.md`         |   3,898 / 3,701 | JDG (release process)                                                                                                                                       | Keep.                                                                                                                                                                                                               |
| `README.md` / `README.zh-CN.md`           | 14,147 / 13,656 | Marketing/overview for humans                                                                                                                               | Out of agent-context scope; untouched.                                                                                                                                                                              |
| `site/{en,zh}/reference/tools.md` zh rows |               — | ENF (translation drift)                                                                                                                                     | `error.rs` and `registry.rs` tests assert every code token survives translation.                                                                                                                                    |

## Code-embedded agent text (the only text actually injected at runtime)

| Surface                                                         | Bytes | Class                                             | Disposition                                                                                                                                                                                 |
| --------------------------------------------------------------- | ----: | ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `scripts/agent-bridge.ts` `instructions` const                  | 5,092 | JDG (procedural policy for the desktop assistant) | Kept; tool names it references are now checked against `registry()` by `registry.rs::bridge_instructions_name_registered_tools + broker.rs::initialize_instructions_name_registered_tools`. |
| `src-tauri/src/service/broker.rs` MCP `initialize.instructions` |   393 | JDG                                               | Kept; same tool-name check.                                                                                                                                                                 |

## What enforcement replaced

- Five tests now live with the code they guard (all run under `cargo test
  --lib`, which CI already runs), making the code authoritative over the
  tool catalog and the bridge instructions (`registry.rs`), the MCP error
  table and its wire names (`error.rs`), the headless exit-code table
  (doc ⇄ rustdoc ⇄ match arms, `headless.rs`), the broker's `initialize`
  instructions (`broker.rs`), and the zh mirrors.
- Stale numeric claims deleted from `development/testing.md`.
- Root instructions: none existed; none added. The ablation
  (PREGISTRATION.md) decides whether any text earns injection into agent
  contexts at all.
