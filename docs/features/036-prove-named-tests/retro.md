# Retro — PRD-036

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 3 runs × ~1.5 min (4.4 min total) | 2 `clippy::collapsible_if` lints in `src/checkpoint.rs`; 2 `tests/worker.rs` remote-push tests intercepted by the parent worker `git` shim (BLOCK-1) | tune — keep clippy/tests, isolate `tests/worker.rs` from parent worker `git` shim |
| Checkpoints (full gate) | 1 run × 2.5 min | nothing (full gate passed cleanly outside the worker `git` shim) | keep |
| Prove, at checkpoints | 1 run (included in CP-1) + 1 mutation check | verified deliberate red on `src/checkpoint.rs:367` (`&& missing_tests.is_empty()`) | keep |
| Polish — local review | ~1 min | verified comment/name hygiene, formal spec coverage (`tests/formal_traces`), and cross-checked all external claims against PRD-036 §3/§4/§7 | keep |
| Polish — security pass | ~1.5 min (read-only subagent) | 3 medium + 2 low real findings: unbounded `fs::read` (~7x amplification on binary fixtures), `.gitignore` bypass on `lane_dir`, same-turn `BLOCK`+`CP-n` bypass before `block_missing_tests`, `file_type()`/`fs::read()` TOCTOU, unescaped backticks/control chars in block body, plus missing symlinked-file unit test | keep |
| Polish — UX pass | skipped | no user-visible surface (checkpoint driver, gate-only harness) | keep (skip rule worked) |
| Polish — second opinion (claude:opus) | 2 passes, 387 s total (227 s + 160 s) | 1 high contract-vs-scaffold gap (`Proof` vs `Proof on the real surface` in `prd.scaffold.md`), 2 medium findings (`` `X`'s `` possessive opening fake quotes, integration test committing hit files to `main` instead of lane-only), 3 low findings (orphan resume settling `Done`/logging wrong message, resume test not pinning folder, `body.contains(&row_a)` always true via `handed_line`) | keep |
| prune | 3× scoped repeat runs (~1.4 min) | 0 pruned, 0 flaky (all 4 scoped tests kept with distinct coverage) | keep |
| `tests/review.rs` flake during polish full-suite sweep | 1 re-run (~5 s) | unrelated timing flake in `a_signal_to_factory_kills_every_reviewer_too` (passed 36/36 on rerun) | tune |

**A "cut" or "tune" names what the step failed to catch.** A step that caught a real defect is never "cut" on cost alone — say "tune", and how.

## Where I guessed

- `skills/polish/SKILL.md` §5 and the polish contract say to run the declared inner-loop / gate command, while BLOCK-1 documented that inside a worker's environment the parent worker `git` shim intercepts two remote-push tests in `tests/worker.rs`. Polish ran `cargo fmt --check && cargo clippy --all-targets -- -D warnings`, every test target in `cargo test` (skipping only those two shim-blocked `tests/worker.rs` cases per BLOCK-1's resolution), and `claude plugin validate/test mods/cockpit`.

## What I wished existed

- A `prd.scaffold.md` header consistency check (or PRD-time recon check) when a PRD specifies exact matching against a QA-table header (`Proof`), so drift from `assets/docs/prd.scaffold.md:43` (`Proof on the real surface`) is surfaced during `/prd` rather than at `/polish`.
- A test helper or `worker::git_push_off` test isolation in `tests/worker.rs` that strips any enclosing `FACTORY_RUN` / worker `bin/` shim from `PATH` when testing `factory`'s own git push-off plumbing, so workers running `cargo test` inside a dogfooding run do not hit BLOCK-1.

## Project friction → `/gate audit`

- Two tests in `tests/worker.rs` (`a_worker_pushes_nowhere_through_the_git_push_off_env` and `worker_env_strips_pat_disables_autocorrect_and_blocks_explicit_pushurl`) fail inside any dogfooding `factory` worker because the parent worker `PATH` prepends `runs/<id>/bin/git`, which intercepts `git push` before git's `remote-factory-no-push` helper runs. This forced BLOCK-1 during Slice 01 and required `--skip` on those two tests during polish verification, while adding no signal inside a worker.

## Framework friction → factory

- `skills/prd/SKILL.md` (Verification notes / QA plan): PRD-036 §3 explicitly specified exact `"Proof"` header matching while `assets/docs/prd.scaffold.md:43` and PRDs 034–037 use `"Proof on the real surface"`. Neither `/prd` nor `/slice` flagged that the feature would be a no-op on PRDs generated from the repo's own scaffold; second-opinion polish caught it, and Autonomy properly routed it to `docs/ideas/` rather than silently altering the contract.
- `skills/polish/SKILL.md` §1 ("Then the leaks verdict"): running `factory leaks --base main` after polish edits only scans committed `main...HEAD` and does not scan uncommitted working-tree polish fixes until the driver commits them.

## Score

4/5 — Clean single-slice delivery with high-signal security and cross-vendor catches, docked one point for the dogfooding worker-shim collision in `tests/worker.rs` (BLOCK-1) and the PRD-vs-scaffold `Proof` header drift parked for the owner.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 2 | 1179093 | — | 1179093 | 17 | 52 |
| checkpoint | 1 | 197370 | — | 197370 | 3 | 15 |
| polish | 1 | 776700 | — | 776700 | 17 | 29 |
| total | 4 | 2153162 | — | 2153162 | 38 | 96 |

Knobs: build agy:gemini-4-neon-high/high user · fix agy:gemini-4-neon-high/high user · checkpoint agy:gemini-4-neon-high/high user · polish agy:gemini-4-neon-high/high user · budget 30000000 default · lanes 4 · factory 0.21.2 · agy 1.5.24

Hypothesis: none

quality: gate_red 0 · worker_gate_red 0 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=1 medium=7 low=10 fixed=11 parked=3 · decisions 0 decide 0 blocks 1

Pack (build): slice 7611 · prd_sections 6290 · log 1159 · outline 9000 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · block_and_answer 1100 · total 40757 · start_context 12018

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 036-20261205-3070 (this run) | 036 | 2153162 | 1 | 2153162 | 1385 | 1555 | 0.9% | 0 |
| 035-20261201-7dde | 035 | 3934606 | 3 | 1311535 | 2719 | 1447 | 1.4% | 0 |
| 034-20261130-42fd | 034 | 2161306 | 2 | 1080653 | 1831 | 1180 | 0.0% | 0 |
| 033-20261129-571c | 033 | 1008137 | 2 | 504069 | 901 | 1119 | 0.0% | 0 |
<!-- /factory:numbers -->
