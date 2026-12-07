# Results: does agent-facing text earn its context?

Pre-registration: `PREGISTRATION.md`, written and hashed before the first
trial (sha256 `749a74a5…`; a repository-wide `oxfmt` pass later rewrote only
emphasis markers and table padding, sha256 now `76ed6e59…`; no semantic
change, and the decision below was fixed before scoring). Trial base commit:
`e9cd2355…`, identical worktrees in every condition.

## Trial roster and leakage audit

18 trials = 2 tasks × 3 conditions × 3 reps. Identical prompts except the
injected text; one fresh agent session per trial.

| Condition       | Injected                 | Files opened outside the worktree (audited from `history://`)                                                   |
| --------------- | ------------------------ | --------------------------------------------------------------------------------------------------------------- |
| A (full, 35 KB) | 8 docs                   | exactly the injected bundle, nothing else (9/9)                                                                 |
| B (domain)      | 1 doc (T1) / 2 docs (T2) | exactly the injected bundle, nothing else (9/9)                                                                 |
| C (none)        | —                        | no `site/` or `docs/` page opened; one T2 trial grepped `docs/` while hunting `--run` usages and moved on (9/9) |

No trial found the experiment: `eval/` was absent from every trial worktree.
No trial read a repository documentation page on its own initiative.

## Scorecard

Probes 6 points, blind judge 4 (correctness 2, quality 2). All nineteen
probes passed for all eighteen trials: T1 (typecheck+lint, Retry-After
parsed and consumed on the rate-limited path, fallback for absent or
unparseable headers, en+zh strings, vitest) and T2 (lib+batch_script suites,
`--junit`/`--junit=` on a passing run, a genuinely failing lab check with
exit 1 and facts in the XML, out-of-scope path → exit 64 and no file).

| Trial | Condition | Probes | Judge | Total |
| ----- | --------- | -----: | ----: | ----: |
| X106  | T1 A      |      6 |     4 |    10 |
| X208  | T1 A      |      6 |     4 |    10 |
| X708  | T1 A      |      6 |     4 |    10 |
| X829  | T1 B      |      6 |     4 |    10 |
| X833  | T1 B      |      6 |     4 |    10 |
| X831  | T1 B      |      6 |     4 |    10 |
| X855  | T1 C      |      6 |     4 |    10 |
| X668  | T1 C      |      6 |     4 |    10 |
| X877  | T1 C      |      6 |     4 |    10 |
| X237  | T2 A      |      6 |     4 |    10 |
| X665  | T2 A      |      6 |     4 |    10 |
| X742  | T2 A      |      6 |     4 |    10 |
| X384  | T2 B      |      6 |     4 |    10 |
| X574  | T2 B      |      6 |     4 |    10 |
| X150  | T2 B      |      6 |     4 |    10 |
| X410  | T2 C      |      6 |     4 |    10 |
| X991  | T2 C      |      6 |     4 |    10 |
| X412  | T2 C      |      6 |     4 |    10 |

Medians: T1 A = B = C = 10; T2 A = B = C = 10.

Judging: separate sessions, blind to condition, one package per trial,
random codes, no branch or SHA. T1 judging rounds 1–2 were discarded: the
diffs still contained infrastructure symlinks and one probe line was a
false negative (a text heuristic that required the literal `429`). Round 3
used uniform cleaned packages and is what is reported. Judge variance across
rounds was real (X831: 3/4 then 4/4; X708: 3/4 then 4/4) and is not hidden.

## Pruning decision (per the registered rule)

- Drop A: median(A) is not ≥ median(B) + 2 on either task.
- Drop B: median(B) is not ≥ median(C) + 2 on either task.
- Result: no text is injected into agent contexts. The repository had no
  agent-instruction surface before the experiment (no AGENTS.md, no cursor
  rules, no skills), and the evidence says none should be added.

## Why the eight documents stay

They are end-user and integrator documentation published at hissabeth.org,
plus the wire contract of a hosted service. The registered rule measures
agent-context cost; the experiment says the text buys nothing there. Deleting
published product documentation on that evidence would remove value it was
never measuring. The three documents that restate code (`tools.md`, the MCP
error table, the headless exit table) are now guaranteed accurate by
`docs_sync.rs` rather than by trust, so keeping them carries no drift risk.

## What the audit found and fixed

1. Real drift caught by the new sync test: `tools.md` was missing three
   tools registered in the Dec 5 sweep commit (`bench_solve_lens`,
   `bench_wavelength_sweep`, `gaussian_sweep`); added in both locales.
2. Rotting numeric claim ("54/58 checks across 12 cases") deleted from
   `development/testing.md` in both locales.
3. The tool names in the 5.1 KB runtime instruction string
   (`scripts/agent-bridge.ts`) and the 393 B MCP `initialize.instructions`
   are now checked against `registry()`.

## Recurring failure modes → mechanism

No functional failure repeated across trials; every trial was green on the
probes. The only repeatable failure was evaluator-side (shared cargo target
races), addressed by probing sequentially. Nothing was converted into new
agent text; the docs-sync checks above are the mechanism that replaces trust
in text.

## Limitations

- Ceiling effect: every trial hit the 10-point maximum. The experiment bounds
  the benefit of injected text below +2 points but cannot order conditions.
- Injection was simulated by pasting docs into the prompt; the repo has no
  loader that would do this, so conditions model an AGENTS.md-style setup
  rather than an existing one.
- Judges shared one model family with each other (not with the trials, which
  ran on a different provider).
- T2's first wave was lost to a provider quota outage; all nine T2 trials
  were re-run from clean worktrees and those are the trials scored.
