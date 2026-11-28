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