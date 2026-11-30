# Desktop assistant

The **Assistant** panel runs Codex or Claude Code inside Hissabeth. The agent uses the
same tool catalog as an external MCP client, so it can read the system, run analyses,
optimize, tolerance and edit the saved project.

## Before sending

1. Install Node.js 22 or later, or Bun.
2. Install and authenticate the Codex or Claude Code CLI.
3. Apply or revert any outstanding prescription draft.
4. Open **Assistant**, choose the agent and model.

The assistant refuses to send while a draft is outstanding. This keeps the saved revision
and the text the agent reads consistent.

## Revision discipline

Every write names the revision it was based on. If the project moved, the write is
refused with a revision conflict instead of overwriting newer work. The agent can reread
`system_get` and retry with the current revision.

The desktop refreshes its saved views after MCP writes, so the layout and analyses show
the agent's committed changes.

## ChatGPT conversations

ChatGPT sign-in is available for text conversations. It uses OpenAI's Sign in with
ChatGPT DevKit, which Hissabeth does not redistribute; the app fetches it from OpenAI and
npm after you accept its license. ChatGPT conversations do not receive workspace tools;
switch to Codex or Claude for optical work.

## Agent connections

**Tools → Agent connections** registers the installed Codex and Claude Code clients with
the revision-aware broker. External clients then see the same tools as the in-app
assistant.

See [MCP clients](/en/agents/mcp) for the protocol and connection details.
