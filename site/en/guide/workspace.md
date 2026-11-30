# Workspace and revisions

## Saved project, draft and revision

Hissabeth separates what you are typing from what analyses evaluate:

- The **draft** is the editable prescription in **Edit**.
- The **saved revision** is the project file the engine evaluates.
- A **revision number** changes after every saved mutation.

Press **Ctrl+S** to apply the draft. Analyses run against the saved revision. If you edit
while a result is displayed, the result is marked stale rather than being silently
recomputed from different inputs.

## Agent writes

Every mutation tool requires the revision it was based on. If the workspace moved, the
call fails with a revision conflict instead of overwriting newer work. An agent should:

1. Call `workspace_status`.
2. Call `system_get` and keep its revision.
3. Pass that revision to every mutation, or use `batch` with a starting revision.

The desktop refreshes its saved views after MCP writes.

## History

The workspace keeps an in-memory revision history:

- Undo and redo restore the previous or next prescription and project link.
- Restore returns to a chosen snapshot.
- Compare reports optical metric deltas and per-surface prescription changes.

History is a workspace feature; the agent tools expose it as `history_*` commands.

## Recovery

If the saved project file is missing or invalid, the workspace enters recovery instead
of losing the connection. Recovery tools can reread a repaired file or validate a
replacement project. Optical writes are refused while recovery is active.

## Files and workspace directory

The workspace owns a projects directory. `project_save_as` resolves relative paths there.
Set `HISSABETH_DATA_DIR` to choose the workspace root for both the desktop and a headless
engine process that shares it.

Agents have a file scope. A path outside that scope fails with `file_access_denied`
rather than being written.
