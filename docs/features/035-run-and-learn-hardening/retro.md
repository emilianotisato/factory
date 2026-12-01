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