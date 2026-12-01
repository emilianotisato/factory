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