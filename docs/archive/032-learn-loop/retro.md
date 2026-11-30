# Retro — PRD-032

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 5 slices × ~1–2 inner runs each | CP-1 driver gate red (classifier wiring) | keep |
| Checkpoints (full gate) | 3 checkpoints × ~2 min; 1 red at CP-1 | Gate drift at checkpoint 1; CP-2/CP-3 clean | keep |
| Prove, at checkpoints | bundled with checkpoints | nothing beyond gate | keep |
| Polish — local review | triage over 36-file diff | rubber-stamp SQL pointed at wrong `log_entries` kind | tune |
| Polish — security pass | skipped — CLI/SQLite paths, no auth surface | symlink/FIFO on `log.jsonl` read noted; parked | tune — run a skim on `learn/sync` even for “CLI-only” features |
| Polish — UX pass | skipped — no UI diff | n/a | cut (for this PR) |
| Polish — second opinion (claude:opus) | 9 passes, ~28 min wall | 1 high (`review_signal` never fired), several medium scope/path bugs | keep |
| prune | skipped — no test-only churn this pass | nothing | keep |

**Tune:** local review should have cross-checked SQL against `log::Entry` shapes the slices already proved; second opinion did that work.

## Where I guessed

- **Cross-repo finding scar threshold** (`detect.rs` ≥3 rows across repos): second opinion says PRD §6 wants per-repo triggers; FR text is ambiguous — shipped behavior unchanged, listed for owner in PR body.
- **`retro_tune_step` join spanning all finished runs**: second opinion calls it a defect; FR-5 SQL is explicit — treated as spec-not-bug unless owner revises the PRD.

## What I wished existed

- A shared `canonical_repo_root` existed before slice-04 so detect, sync, and proposals could not diverge on `--repo` handling.
- Integration fixture seeding `review`+`kept` rows so `review_signal` rubber-stamping scars are proved in CI, not only in adversarial review.

## Project friction → `/gate audit`

Nothing in this run argued for loosening a gate tier. The classifier and scar SQL bugs were logic errors, not threshold noise.

## Framework friction → factory

- **Skill:** `polish` §1 — security pass skip rule says “API-only harness” covers CLI; `factory learn sync` reading arbitrary `log.jsonl` paths still deserves the path/symlink lens.
- **Leaks:** clean this run; no comment to add.

## Score

4/5 — second opinion paid for itself on the high-severity scar detector bug; local review should have caught the SQL shape without nine passes.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 5 | 4944590 | — | 4944590 | 47 | — |
| fix | 1 | 28182 | — | 28182 | 3 | — |
| checkpoint | 3 | 686373 | — | 686373 | 7 | — |
| polish | 1 | 584367 | — | 584367 | 6 | — |
| total | 10 | 6243513 | — | 6243513 | 62 | — |

Knobs: build cursor:composer-2.5 user/default · fix cursor:composer-2.5 user/default · checkpoint cursor:composer-2.5 user/default · polish cursor:composer-2.5 user/default · budget 30000000 default · lanes 4 · factory 0.20.0 · cursor 2026.11.22-e9042b2

Hypothesis: none

quality: gate_red 1 · worker_gate_red 0 · fix_commits 1 · ci_red_rounds 0 · ci_reruns 0 · findings high=1 medium=14 low=18 fixed=11 parked=9 · decisions 0 decide 0 blocks 1

Pack (build): slice 9555 · prd_sections 21114 · log 913 · outline 9351 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · total 56531 · start_context —

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 032-20261128-063d (this run) | 032 | 6243513 | 5 | 1248703 | 5476 | 1140 | 0.1% | 0 |
| 031-20261127-a312 | 031 | 5228400 | 4 | 1307100 | 2748 | 1903 | 0.0% | 0 |
| 030-20261127-4dbf | 030 | 9266309 | 5 | 1853262 | 3582 | 2587 | 0.5% | 0 |
| 029-20261127-4c0a | 029 | 4454535 | 4 | 1113634 | 2815 | 1582 | 1.0% | 2 |
<!-- /factory:numbers -->
