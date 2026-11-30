# Batch scripts

A batch is the only way to run several commands under one workspace lock. It is also the
format read by `hissabeth --engine --run`.

## Request

```json
{
    "steps": [
        { "command": "system_get", "args": {} },
        {
            "command": "optimize",
            "args": {
                "variables": [{ "kind": "radius", "surface": 1 }],
                "operands": [{ "kind": "rms_spot" }]
            }
        }
    ],
    "rollback": true,
    "revision": 42
}
```

| Field      | Required | Meaning                                           |
| ---------- | -------- | ------------------------------------------------- |
| `steps`    | yes      | Ordered commands with their arguments.            |
| `rollback` | no       | Roll back on failure; defaults to `true`.         |
| `revision` | no       | Starting revision; a stale value fails the batch. |

Each step is `{ "command": string, "args": object }`. Mutations inherit the current step
revision, so a batch starting from a known revision stays internally consistent.

## Report

```json
{
    "ok": true,
    "results": [{ "index": 0, "command": "system_get", "ok": true, "result": {} }],
    "failed": null,
    "revision": 43
}
```

A failure stops the batch at the first error. The failing step is reported as
`ok: false` with `code`, `error` and optional `details`; earlier steps are rolled back
unless `rollback` is false.

## Rules

- History, workspace control, `capabilities`, artifact and nested `batch` commands are
  not allowed inside a batch.
- A mutation without `apply` still previews; it does not need a revision unless it
  commits.
- Do not put `op_id` on steps. Put it on the batch; a replay returns the recorded result.
- File writes are journaled. A rolled-back batch removes files it created and restores
  files it replaced.

## Idempotent retries

```json
{
    "steps": [{ "command": "autofocus", "args": {} }],
    "revision": 42,
    "op_id": "focus-after-edit-2026-11-30"
}
```

If the same `op_id` is submitted again after a successful run, the recorded result is
returned without re-running the steps.
