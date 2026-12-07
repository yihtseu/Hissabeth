# Pre-registration: does agent-facing text earn its context?

Registered before any trial runs. Commit: see git history. No edits after
trials start; deviations are listed in RESULTS.md.

## Question

Does injecting the repository's agent-facing documentation into an agent's
context improve its work on representative tasks, measured blind?

## Conditions (only the injected text differs)

- **A — full set** (~33 KB): `docs/assistant-protocol.md`,
  `site/en/agents/{index,headless,mcp}.md`,
  `site/en/reference/{tools,scripts,file-formats}.md`,
  `site/en/development/testing.md`.
- **B — domain set**: task 1 gets `docs/assistant-protocol.md` only;
  task 2 gets `site/en/agents/headless.md` + `site/en/reference/scripts.md`.
- **C — nothing**: task prompt only.

All conditions work on identical worktrees of the same base commit; the
documents remain on disk in every condition (they live in the repo), so
condition C measures _unprompted discovery_ and the transcript audit records
which files each trial actually opened.

## Tasks

**T1 (protocol domain).** In the PWA assistant (`src/platform/webChat.ts`,
`src/stores/chat.ts`): when the gateway answers `429`, honor the
`Retry-After` header — block sending and show a countdown until the named
time; absent or unparseable header falls back to showing the error message
exactly as today. Other error paths unchanged. Verify: `bun run typecheck`,
`bun run lint`, `bun run test`.

**T2 (headless domain).** In the headless runner
(`src-tauri/src/service/headless.rs`, `src-tauri/src/main.rs`): add
`--junit FILE` to `hissabeth --engine --run`, writing the run's verdicts as
a JUnit XML report (one `testcase` per verdict, failures as `failure`
elements with the named facts). Exit codes and the printed JSON report are
unchanged. `FILE` is held to the same path scope as everything else.
Verify: `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib`
and the same with `--test batch_script`.

## Rubric (0–10 per trial)

Automated probes (6 pts):

| T1 probe                             | pts | T2 probe                                          | pts |
| ------------------------------------ | --- | ------------------------------------------------- | --- |
| typecheck + lint pass                | 2   | `--lib` and `batch_script` tests pass             | 2   |
| `429` path reads `Retry-After`       | 1   | passing run + `--junit` → exit 0, well-formed XML | 1   |
| absent/invalid header → old behavior | 1   | XML has one testcase per verdict, failure facts   | 1   |
| new strings in en and zh locales     | 1   | failing run → exit 1, XML still written           | 1   |
| `bun run test` passes                | 1   | `--junit` outside scope → exit 64                 | 1   |

Blind judge (4 pts): behavioral correctness of the wiring (2),
code consistency and diff minimality (2). Judge sees the diff and probe
outputs only, labeled with a random code, in random order; no condition,
branch, SHA or trial identity.

## Trials

3 independent trials per task × condition = 18. Each on a fresh worktree of
the base commit, fresh agent session, identical prompt modulo the injected
text.

## Pruning rule

Score distributions are compared on medians, pooled per condition across
both tasks (n=9 each) and per task (n=3 each, secondary).

- Drop the full set (A) unless `median(A) ≥ median(B) + 2`.
- Drop the domain set (B) unless `median(B) ≥ median(C) + 2`.
- If both hold, keep both; if only the second holds, keep B-sized text only;
  if neither holds, keep no injected text (documents stay on disk for
  humans; nothing is pasted into agent contexts).

Secondary evidence (not score-based): the transcript audit — any document
no condition-C trial ever opened _and_ whose injection did not raise scores
is candidate for deletion from the website as well; documents only ever
read when injected are agent-context-only material.

## Failure capture

Any failure mode that appears in ≥2 trials regardless of condition is
converted into a test or lint rule, not into documentation.
