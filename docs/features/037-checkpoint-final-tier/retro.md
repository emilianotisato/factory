# Retro — PRD-037

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 1 run × 4 min | `tests/worker.rs` push-off tests tripped the parent worker's git push-blocking shim (environmental, not a code defect); real suite green | tune |
| Checkpoints (full gate) | 1 run × 3 min (plus 1 cached green on resume) | nothing (all tests and plugin checks green; `BLOCK-1` flagged unlisted version bump in `mods/cockpit/tests/cockpit.test.tsx`) | keep |
| Prove, at checkpoints | 1 checkpoint worker | verified FR-1 and FR-2 transcripts; mutation check on `reds_in_a_row` proved `cp-final-red-cap` catches streak-reset regressions | keep |
| Polish — local review | 1 read-only subagent | stale `stop_requested` before `final` on cached `gate`; missing CLI flag-conflict and `GateCached` test coverage; verified `specs/` sync | keep |
| Polish — security pass | 1 read-only subagent | multiline TOML injection/corruption in `project::set` / `gate set`, shell precedence and `#` comment hazards in `--full`, fail-open on non-string `final`, stale `stop_requested` | keep |
| Polish — UX pass | skipped | n/a — CLI/driver feature with no UI surface; `mods/cockpit` version bump checked by `claude plugin validate`/`test` in gate | keep |
| Polish — second opinion (`claude:opus`) | 2 passes, 256 s | fix-worker blind-retry contract tension on red `final` (parked), `--full` shell grouping/comment hazard, missing AD-1 pack test, missing answer/resume-at-last-checkpoint test, weak blank-`final` assertion | keep |
| prune (`pr` mode) | 1 review pass, 0 extra test runs (reused polish gate) | 0 pruned, 0 consolidated — all added tests were already non-redundant | keep |
| Polish — full gate verification | 1 run × 3.4 min (plus 47 s targeted run) | confirmed all 557 unit tests, updated integration suites, `formal_traces`, `skills_bundle`, and `claude plugin validate`/`test` green; same two `tests/worker.rs` shim failures inside worker | tune |

**A "cut" or "tune" names what the step failed to catch.** A step that caught a real defect is never "cut" on cost alone — say "tune", and how.

## Where I guessed

- `skills/polish/SKILL.md` §5: this PR itself introduces `factory docs gate --full`, so the installed `0.21.2` `factory` binary on PATH rejected `--full` during polish. Fell back to `factory docs gate` (identical because this repo's `docs/project.toml` has no `final` key).
- `tests/worker.rs` inside builder and polish workers: `cargo test` exited 101 solely on `a_worker_pushes_nowhere_through_the_git_push_off_env` and `worker_env_strips_pat_disables_autocorrect_and_blocks_explicit_pushurl` because the worker environment's own git push-blocking shim intercepts the test's child `git` invocation (as noted in `log.jsonl`). Treated the remaining passing suites plus `claude plugin validate`/`test` as green for worker verification, relying on the driver/CI environment with real `git` for those two tests.
- `skills/polish/SKILL.md` §1 vs `# Collected` in the polish pack: `# Collected` links directly to `collect.md` right above `# Contract`, so batching preflight file reads pulled `collect.md` early. Mitigated by spawning a fresh local-review subagent without `collect.md` so the local review remained unanchored.

## What I wished existed

- A way for `tests/worker.rs`'s two push-off tests to resolve real `git` (bypassing an outer worker's `PATH` shim) so `cargo test` exits 0 inside builder and polish workers when dogfooding `factory` on itself.
- Automatic `authorized_tests` recognition (or a pre-slice reminder in `/slice`) when a required patch version bump forces a one-line `VERSION` update in `mods/cockpit/tests/cockpit.test.tsx`, avoiding a mid-run `BLOCK-1` pause.

## Project friction → `/gate audit`

- **Tune inner loop / worker-side `cargo test` for `tests/worker.rs`**: two push-off tests in `tests/worker.rs` always fail when run inside a `factory` worker because the worker's `git` push-blocking wrapper precedes `/usr/bin/git` on `PATH`. This made both the slice inner loop (4 min) and polish's full gate run (3.4 min) exit 101 with false-red noise instead of a clean exit 0, even though they caught zero defects in the diff. Tune by locating the unwrapped `git` binary inside `tests/worker.rs` when testing `worker::env` push-off behavior.

## Framework friction → factory

- `skills/polish/SKILL.md` §1 ("Read only the plan, the leaks verdict and each pass's status line now"): when the polish pack links `collect.md` in `# Collected`, an agent following Autonomy § Tokens ("batch independent lookups") naturally reads `collect.md` alongside `prd.md` and `SKILL.md` in turn 1, exposing the second opinion before local review. Keeping `collect.md`'s path out of the initial read list — or splitting `collect-plan.md` from `collect-findings.md` — prevents accidental anchoring without giving up batched reads.
- `skills/slice/SKILL.md`: when a slice edits a skill file and therefore requires bumping `Cargo.toml` and `mods/cockpit/tests/cockpit.test.tsx`, `slice-01` noted "Nothing goes in `authorized_tests`", which directly triggered `BLOCK-1` at checkpoint 1. Slicing should flag version-parity test files for `authorized_tests` whenever a skill edit forces a version bump.

## Score

4/5 — Clean single-slice build where the security pass and cross-vendor second opinion caught real shell/TOML hazards and test gaps, docked 1 point for the `BLOCK-1` version-bump pause and `tests/worker.rs` worker-shim false reds.
