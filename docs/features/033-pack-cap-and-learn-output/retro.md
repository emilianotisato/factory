# Retro — PRD-033

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | moderate per slice | slice-02: unrelated git-push fixture reds in full `cargo test`; targeted lib/integration tests green | tune |
| Checkpoints (full gate) | one full gate pass | mutation red on omission notice before CP-1; restored green | keep |
| Prove, at checkpoints | low | nothing beyond gate | keep |
| Polish — local review | low | `(+N more)` undercount vs capped refs; weak integration assertions | keep |
| Polish — security pass | skipped | — | cut (no sensitive surface this diff) |
| Polish — UX pass | skipped | — | cut (terminal CLI only, no visual harness) |
| Polish — second opinion (claude:opus) | moderate; two passes | aligned with local triage on test gaps; two PRD-settled items rejected on verify | keep |
| prune | minimal | nothing to prune in scoped tests | keep |
| Worker git shim vs full `cargo test` | recurring tax in lane | three unrelated reds unless suite is scoped | tune |

**A "cut" or "tune" names what the step failed to catch.** A step that caught a real defect is never "cut" on cost alone — say "tune", and how.

## Where I guessed

Nothing material. PRD §3 and §4 settled tail notice scope and basename-only repo labels; polish verified second-opinion claims against those sections before fix vs rebut vs park.

## What I wished existed

A lane-local gate profile that runs the same checks as `docs/project.toml` gate minus tests known to call `git push` through the worker shim, so polish could run one command instead of hand-picking `cargo test --lib pack::` and `--test learn`.

## Project friction → `/gate audit`

Full `cargo test` in worker lanes: high cost, catches nothing on this branch when the reds are pre-existing shim interaction. Evidence: log notes on slices 01–02 and identical failure class at polish time. Tune with an optional scoped gate tier for builder/polish workers, not by dropping the real gate at checkpoints.

## Framework friction → factory

`/polish` second opinion correctly surfaced a misleading omitted-line total, but PRD §3 step 2 defines K only inside the last `max_lines` window — triage needed the PRD in context to avoid "fixing" spec-compliant behavior.

No leaks miss: plan-id discipline held; verdict `clean`.

## Score

4/5 — slices and checkpoint were solid; polish cost was mostly cross-checking settled spec against well-founded low findings and tightening tests, not rework.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 2 | 652179 | — | 652179 | 12 | 44 |
| checkpoint | 1 | 111715 | — | 111715 | 1 | 87 |
| polish | 1 | 244243 | — | 244243 | 2 | 162 |
| total | 4 | 1008137 | — | 1008137 | 15 | 293 |

Knobs: build agy:gemini-4-neon-high/high user · fix cursor:composer-2.5 user/default · checkpoint cursor:composer-2.5 user/default · polish cursor:composer-2.5 user/default · budget 30000000 default · lanes 4 · factory 0.21.0-edge.4 · agy 1.5.20 · cursor 2026.11.22-e9042b2

Hypothesis: none

quality: gate_red 0 · worker_gate_red 0 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=0 medium=0 low=5 fixed=3 parked=1 · decisions 0 decide 0 blocks 0

Pack (build): slice 4116 · prd_sections 2134 · log 53 · outline 6708 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · total 28609 · start_context 12115

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 033-20261129-571c (this run) | 033 | 1008137 | 2 | 504069 | 901 | 1119 | 0.0% | 0 |
| 032-20261128-063d | 032 | 6243513 | 5 | 1248703 | 5476 | 1140 | 0.1% | 0 |
| 031-20261127-a312 | 031 | 5228400 | 4 | 1307100 | 2748 | 1903 | 0.0% | 0 |
| 030-20261127-4dbf | 030 | 9266309 | 5 | 1853262 | 3582 | 2587 | 0.5% | 0 |
<!-- /factory:numbers -->
