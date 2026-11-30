# MCP clients

Hissabeth exposes its tools over MCP through the same executable as the desktop engine.

## Start the broker and MCP server

Build the headless engine:

```sh
cargo build --manifest-path src-tauri/Cargo.toml --no-default-features
```

Keep the broker running:

```sh
src-tauri/target/debug/hissabeth --engine
```

Configure the MCP client to launch the same executable with stdio:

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

Set the same `HISSABETH_DATA_DIR` in both processes to choose the workspace. The broker
and the MCP server must share it.

## First calls

Call `workspace_status` first, then `system_get`. A recovery state has no active optical
system; use the recovery tools before requesting optical data.

Keep the revision from `system_get` and pass it to every mutation. A refused call returns
`structuredContent.error` with a stable code and named facts:

| Code                 | Meaning                                                        |
| -------------------- | -------------------------------------------------------------- |
| `unknown_tool`       | No tool of that name; `details.tool`.                          |
| `not_in_batch`       | The tool cannot run inside a batch.                            |
| `invalid_arguments`  | The arguments break the tool schema.                           |
| `revision_conflict`  | The workspace moved; `details.expected` and `details.current`. |
| `file_access_denied` | A path lies outside the agent file scope.                      |
| `lab_check_failed`   | `require_pass` was set and the check failed.                   |
| `rejected`           | The command refused its input or could not compute it.         |

Branch on the code, not on the message text.

## Batching

`batch` runs ordered commands under one workspace lock. Supply an optional starting
revision; mutations inherit the current step revision. It stops at the first error and
rolls back by default. History, workspace control, capabilities, artifact and nested
batch commands are excluded.

Use `op_id` on a batch for idempotent retries. A replay returns the recorded result
instead of running the batch twice.

## Artifacts

Large drawings are generated as artifacts:

1. `artifact_start` starts a job and returns its id.
2. `artifact_status` polls queued, running, done, failed or cancelled.
3. `artifact_fetch` returns bytes over MCP: images as image content, other files as
   embedded resources.
4. `artifact_export` writes a finished artifact to a path in scope.

Artifacts live for the session; the oldest finished artifacts are evicted after the
cache exceeds its size limit.

## Scope

The broker enforces a file scope. Reads and writes outside it fail with
`file_access_denied`. Relative project paths resolve inside the workspace projects
directory. The MCP server never guesses a path from the client's current directory.

## Tool catalog

See [Tool catalog](/en/reference/tools) for every tool, grouped by purpose.
