# Results: does agent-facing text earn its context?

Pre-registration: `PREGISTRATION.md`, written and hashed before the first
trial (sha256 `749a74a5…`; a repository-wide `oxfmt` pass later rewrote only
emphasis markers and table padding, sha256 now `76ed6e59…`; no semantic
change, and the decision below was fixed before scoring). Trial base commit:
`e9cd2355…`, identical worktrees in every condition.

## Trial roster and leakage audit

18 trials = 2 tasks × 3 conditions × 3 reps. Identical prompts except the
injected text; one fresh agent session per trial.

| Condition | Injected | Files opened outside the worktree (audited from transcripts) |
| --- | --- | --- |
| A (full, ~35 KB) | 8 docs | exactly the one bundle file, nothing else (9/9) |
| B (domain) | 1 doc (T1) / 2 docs (T2) | exactly the one bundle file, nothing else (9/9) |
| C (none) | — | nothing; no trial opened `docs/` or `site/` (9/9) |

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
| --- | --- | ---: | ---: | ---: |
| X106 | A | 6 | 4 | 10 |
| X208 | A | 6 | 4 | 10 |
| X708 | A | 6 | 4 | 10 |
| X829 | B | 6 | 4 | 10 |
| X833 | B | 6 | 4 | 10 |
| X831 | B | 6 | 4 | 10 |
| X855 | C | 6 | 4 | 10 |
| X668 | C | 6 | 4 | 10 |
| X877 | C | 6 | 4 | 10 |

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
