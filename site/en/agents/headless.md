# Headless and CI

## Build the engine

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
```

The result is `src-tauri/target/debug/hissabeth` (or `release` with `--release`).

## Run a batch script

```sh
src-tauri/target/debug/hissabeth --engine --run script.json
```

The script is a `batch` request:

```json
{
    "steps": [
        { "command": "system_get", "args": {} },
        {
            "command": "optimize",
            "args": {
                "variables": [{ "kind": "radius", "surface": 1 }],
                "operands": [{ "kind": "rms_spot" }],
                "apply": false
            }
        }
    ],
    "rollback": true
}
```

The engine prints the report as JSON and exits by its `outcome`. The report lists every
assertion, relay check and lab issue of each `bench_lab_check` step under `verdicts`,
with value, unit, target, tolerance, allowed range, branch and break point.

## Exit codes

| Exit | `outcome`        | Meaning                                                                                                 |
| ---- | ---------------- | ------------------------------------------------------------------------------------------------------- |
| 0    | `pass`           | Every step ran and every lab check passed.                                                              |
| 1    | `fail`           | An assertion, relay check or lab issue failed.                                                          |
| 2    | `indeterminate`  | Nothing failed, but an assertion's basis cannot decide its target.                                      |
| 3    | `incomplete`     | Nothing failed, but a value was not computed.                                                           |
| 64   | `usage_error`    | Missing, unreadable or invalid script; bad path scope; unknown tool; stale revision; invalid arguments. |
| 65   | `unsimulatable`  | A step refused its input or could not compute it.                                                       |
| 70   | `internal_error` | The workspace could not be opened.                                                                      |

## CI pattern

Use a pinned workspace directory and a fixed seed for tolerancing:

```sh
export HISSABETH_DATA_DIR="$PWD/.hissabeth-ci"
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features --release
src-tauri/target/release/hissabeth --engine --run ci/design.json
```

Commit `ci/design.json`, not the workspace directory. A batch that mutates the project
needs the current revision; let `batch` read it or pass the revision of the prior
`system_get` step.

## File access

`--allow-path` scopes which paths the run may touch. A path outside the scope is a
`usage_error`; a tool path outside the agent scope is `file_access_denied`.
