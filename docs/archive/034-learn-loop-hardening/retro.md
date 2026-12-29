# Retro — PRD-034

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 2 slices × targeted loop; full `cargo test` red under worker git-push shim | nothing on slice code (shim false red) | tune |
| Checkpoints (full gate) | 1 × full gate (driver, no shim) | nothing | keep |
| Prove, at checkpoints | 1 checkpoint pass | nothing | keep |
| Polish — local review | 1 pass over branch diff | savepoint drop edge, stderr newline gap, weak cursor/window assertions | keep |
| Polish — security pass | 1 subagent on `main...HEAD` | nothing | keep |
| Polish — UX pass | skipped — CLI-only surface | n/a | cut |
| Polish — second opinion (claude:opus) | 3 passes, pre-collected | same low-severity items local review fixed; one medium claim rebutted against FR-4 | keep |
| prune | not run — no redundant tests introduced after fixes | nothing | tune |

**A "cut" or "tune" names what the step failed to catch.** A step that caught a real defect is never "cut" on cost alone — say "tune", and how.

## Where I guessed

Nothing material. `BLOCK-1` resolution (Option 3 targeted tests) was explicit in the feature log; polish followed it for inner loop runs instead of fighting the worker shim.

## What I wished existed

A worker-safe `cargo test` path (idea `2026-11-30-worker-git-shim-allow-pushes-to-a-local-path-remot`) so polish and later slices do not need a parallel verify command. A collected second opinion without re-running saves polish time when the driver already counted passes.

## Project friction → `/gate audit`

No gate tier misfired on this branch. The declared gate is appropriate; checkpoint green is the evidence.

## Framework friction → factory

**`/deliver` worker contract vs inner loop:** the pack names full `cargo test -q` while `BLOCK-1` forces a targeted variant under the git-push shim — easy to get wrong on a fresh worker unless the log answer is in the pack header (it was, this time).

**Leaks:** clean verdict; no comment on PRD/FR identifiers in tests — not applicable to this diff.

## Score

4/5 — slices and checkpoint were straightforward; worker shim and targeted-test workaround are the main recurring tax, not the feature work.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 3 | 1528051 | — | 1528051 | 21 | 66 |
| fix | 1 | 93214 | — | 93214 | 3 | 146 |
| checkpoint | 1 | 245949 | — | 245949 | 6 | 336 |
| polish | 1 | 294091 | — | 294091 | 2 | 101 |
| total | 6 | 2161306 | — | 2161306 | 33 | 649 |

Knobs: build agy:gemini-4-neon-high/high user · fix cursor:composer-2.5 user/default · checkpoint cursor:composer-2.5 user/default · polish cursor:composer-2.5 user/default · budget 30000000 default · lanes 4 · factory 0.21.1 · agy 1.5.20 · cursor 2026.11.22-e9042b2

Hypothesis: none

quality: gate_red 1 · worker_gate_red 0 · fix_commits 1 · ci_red_rounds 0 · ci_reruns 0 · findings high=0 medium=1 low=6 fixed=6 parked=0 · decisions 1 decide 0 blocks 2

Pack (build): slice 7395 · prd_sections 4408 · log 2054 · outline 9338 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · block_and_answer 997 · total 39790 · start_context 12110

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 034-20261130-42fd (this run) | 034 | 2161306 | 2 | 1080653 | 1831 | 1180 | 0.0% | 0 |
| 033-20261129-571c | 033 | 1008137 | 2 | 504069 | 901 | 1119 | 0.0% | 0 |
| 032-20261128-063d | 032 | 6243513 | 5 | 1248703 | 5476 | 1140 | 0.1% | 0 |
| 031-20261127-a312 | 031 | 5228400 | 4 | 1307100 | 2748 | 1903 | 0.0% | 0 |
<!-- /factory:numbers -->
