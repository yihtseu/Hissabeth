# Results: does agent-facing text earn its context?

Pre-registration: `PREGISTRATION.md` (sha256 `749a74a5…`), fixed before any
trial. Base commit: the parent of the commit adding this file.

## Trial roster and leakage audit

18 trials = 2 tasks × 3 conditions × 3 reps, identical prompts except the
injected text, fresh detached worktrees.

| Condition | Injected | Files opened outside the worktree (audited from transcripts) |
| --- | --- | --- |
| A (full, ~35 KB) | 8 docs | exactly the one bundle file, nothing else (9/9) |
| B (domain) | 1 doc (T1) / 2 docs (T2) | exactly the one bundle file, nothing else (9/9) |
| C (none) | — | nothing; no trial opened `docs/` or `site/` (9/9) |

No trial discovered any repository documentation on its own. The experiment
design itself never leaked: `eval/` was not present in any trial worktree.

## Scorecard

Probes are worth 6 points, blind judge 4 (correctness 2, quality 2).
The probe suite scored 6/6 for every T1 trial (typecheck+lint, Retry-After
parsing and consumption, fallback for absent/unparseable headers, en+zh
strings, vitest). T1 differences therefore come from the blind judges only.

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

T1 medians: A = 10, B = 10, C = 10. (Judges were same-family deepseek
sessions blind to condition, random code order; three rounds were run and
the third, on uniform cleaned packages, is reported — rounds 1–2 were
contaminated by worktree symlinks in the diffs. Judge variance between
rounds was real: X831 scored 3/4 vs 4/4, X708 3/4 vs 4/4.)

## Pruning decision (per the registered rule)

- T1: A fails (10 ≥ 10+2 false), B fails (10 ≥ 10+2 false) → no injected
  text earns its place for the protocol task.
