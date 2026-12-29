# Retro — PRD-035

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | {runs × minutes} | {what a red run found, or "nothing"} | keep · tune · cut |
| Checkpoints (full gate) | {runs × minutes} | {the real defects a red run found, or "nothing"} | keep · tune · cut |
| Prove, at checkpoints | | | |
| Polish — local review | | | |
| Polish — security pass | | | |
| Polish — UX pass | | | |
| Polish — second opinion ({model}) | | | |
| prune | | | |
| {any other step, tier or lint rule that cost real time} | | | |

**A "cut" or "tune" names what the step failed to catch.** A step that caught a real defect is never "cut" on cost alone — say "tune", and how.

## Where I guessed

- **Autonomy vs OPEN-2 on scoped `allow` answers** — PRD FR-1 says prefix `allow` with a trailing reason; second opinion flagged `"allow a, revert b"` authorizing every path. Guessed that multi-path blocks need bare `allow` while single-path blocks keep reasoned replies (`src/testguard.rs`, OPEN-2).
- **Checkpoint inner-loop workaround (BLOCK-1 resolution)** — Ran targeted `cargo test` suites inside the worker `git` shim lane instead of full `cargo test -q`; assumed the driver’s checkpoint gate remains the full-suite truth.

## What I wished existed

- A **push-shim fuzz corpus** checked in beside `GIT_SHIM`, so receive-pack / abbreviated-long-option escapes fail in CI without a cross-vendor second pass.
- **`factory review collect`** shipping high claims as a pre-triage checklist so polish doesn’t re-derive the same `file:line` table from prose.

## Project friction → `/gate audit`

- **`claude plugin validate/test` in the gate** — Two-line cockpit version bumps are harmless CLI surface; full plugin harness cost buys little on this branch. No tune verdict here because the project gate already declares it; skipped inline UX drive for the same reason.

## Framework friction → factory

- **`/polish` + worker lanes** — Full `tests/checkpoints` inside a shimmed lane still red-herrings polish; the BLOCK-1 resolution (targeted inner loop) is workable but easy for an agent to misread as “ship without full suite.” Skill: polish §0 / deliver Autonomy, worker git policy.
- **Leaks check vs `GIT_SHIM` edits** — Nothing in the plan table flags `--receive-pack` as a push escape when slice text says to “skip” those flags. A leaks rule naming shell-injected transport overrides would have caught `src/worker.rs` before second opinion. Comment: plan table row for “skip known push value options” should say they must not become network transports.

## Score

4/5 — Second opinion on a 2k-line diff paid for itself on `GIT_SHIM`; lane shim + targeted-test workaround is still a footgun for unattended polish.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 6 | 2893204 | — | 2893204 | 35 | 132 |
| checkpoint | 1 | 189792 | — | 189792 | 3 | 179 |
| polish | 1 | 851610 | — | 851610 | 8 | 180 |
| total | 8 | 3934606 | — | 3934606 | 46 | 491 |

Knobs: build agy:gemini-4-neon-high/high user · fix cursor:composer-2.5 user/default · checkpoint cursor:composer-2.5 user/default · polish cursor:composer-2.5 user/default · budget 30000000 default · lanes 4 · factory 0.21.2-edge.6 · agy 1.5.21 · cursor 2026.12.01-2cce722

Hypothesis: none

quality: gate_red 0 · worker_gate_red 1 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=2 medium=3 low=3 fixed=8 parked=3 · decisions 2 decide 0 blocks 2

Pack (build): slice 11130 · prd_sections 9492 · log 1303 · outline 6927 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · block_and_answer 386 · total 44835 · start_context 12202

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 035-20261201-7dde (this run) | 035 | 3934606 | 3 | 1311535 | 2719 | 1447 | 1.4% | 0 |
| 034-20261130-42fd | 034 | 2161306 | 2 | 1080653 | 1831 | 1180 | 0.0% | 0 |
| 033-20261129-571c | 033 | 1008137 | 2 | 504069 | 901 | 1119 | 0.0% | 0 |
| 032-20261128-063d | 032 | 6243513 | 5 | 1248703 | 5476 | 1140 | 0.1% | 0 |
<!-- /factory:numbers -->


**Owner review (2026-12-01):** 0 kept, 1 changed (AD-2)
