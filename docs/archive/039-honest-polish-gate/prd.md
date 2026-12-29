---
number: 039
slug: honest-polish-gate
title: "Polish can't report green without being green"
type: bugfix
created: 2026-12-22
author: Emiliano Tisato
summary: |
  `factory docs gate --run` runs the gate and exits with its status; the bare verb keeps printing. A polish worker that ends its turn without its return block or `retro.md` counts as died (respawn once, then a block) instead of landing behind template stand-ins. The driver runs the gate, plus `final`, on the feature tip after polish lands and before ship, and blocks on red. Closes #49, #55, #56. Four FRs: `--run` (FR-1), unfinished polish = dead (FR-2), closeout gate (FR-3), skill and contract text (FR-4). Agreed 2026-12-22.
from_idea: "2026-11-23-factory-docs-gate-run-so-polish-s-gate-lands-in-th"
closes: [49, 55, 56]
authorized_tests: ["tests/closeout.rs::a_retro_the_polish_worker_left_out_is_a_flagged_stand_in", "tests/closeout.rs::a_polish_worker_that_wrote_neither_gets_both_flagged", "tests/closeout.rs::a_finished_board_polishes_ships_pushes_and_opens_the_draft_pr", "tests/closeout.rs::a_red_check_gets_one_fix_round_then_green", "tests/closeout.rs::a_slice_not_done_at_ship_blocks_the_closeout_in_phase_polish", "tests/checkpoints.rs::a_run_killed_during_the_checkpoint_worker_resumes_at_the_checkpoint", "tests/checkpoints.rs::red_red_green_runs_two_fix_workers_and_three_gates_before_the_cp", "tests/checkpoints.rs::the_driver_runs_the_gate_at_each_checkpoint_and_commits_the_cp_entries", "tests/checkpoints.rs::three_reds_block_the_run_and_the_answer_reruns_the_gate", "tests/checkpoints.rs::two_dead_checkpoint_workers_block_the_run_and_the_answer_spawns_a_third", "tests/commits.rs::each_done_slice_lands_as_one_commit_from_its_lane", "tests/loop.rs::a_dead_worker_is_noted_and_respawned_once", "tests/loop.rs::run_drives_three_slices_through_the_detached_driver", "tests/run.rs::run_on_the_clean_fixture_starts_notes_the_judge_lines_then_resumes", "tests/metrics.rs::a_worker_inner_run_is_a_gates_row_with_source_worker", "tests/metrics.rs::report_prints_the_retro_keys_then_the_run_keys", "tests/skills_bundle.rs::polish_skill_runs_docs_gate_full", "tests/checkpoints.rs::a_checkpoint_due_while_a_blocked_slice_holds_lane_1_runs_in_lane_2", "tests/checkpoints.rs::a_dirty_main_tree_does_not_pin_the_cache", "tests/checkpoints.rs::a_file_only_the_main_tree_holds_does_not_turn_the_gate_green", "tests/checkpoints.rs::an_unchanged_code_tree_reuses_the_cached_gate_result", "tests/checkpoints.rs::a_red_gate_block_names_the_failure"]
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-039 — Polish can't report green without being green

Graduates `2026-11-23-factory-docs-gate-run-so-polish-s-gate-lands-in-th`. Absorbs GitHub issues #49, #55 and #56.

## 1. Why now

Three ways a polish pass reports done while the tree is not proven green. All three come from retros, not from guesses.

**Bugs hit:**

- **#55: the gate command never runs the gate.** `/polish` §5 says "Run the gate: `factory docs gate --full`" (`skills/polish/SKILL.md:139-143`). That verb only prints. `run()` writes the command and returns `Ok(0)` on every path that has a gate (`src/docs/gate.rs:561-578`). A worker that trusts the exit code reports a gate that never ran. Five of eight retros in one batch hit it. PRD-018's polish worker hit it before that (the graduated idea).
- **#56: the driver lands an unfinished polish.** A headless polish worker started its reviewers as background agents. Then it ended its turn on "waiting on the UX pass…", and ending the turn ended the session. The driver lands whatever the lane holds once the worker exits with a result. It does not check for a `STATUS:` line (`src/closeout.rs:325-378`). It writes a template `retro.md` and PR body where the worker left none (`stand_ins`, `:682-708`), and then commits. A known medium defect stayed untriaged.
- **#56: no gate between the polish commit and the push.** Neither the polish landing (`land_worker`, `:736-850`) nor `ship` (`:1286-1410`) runs the gate, so a formatting failure landed at the tip. In `ci = local` mode, the run then reports "local gates passed on this branch" (`:153`), and nothing checked that after polish.

**Improvement:** #49 asks for the print-only behaviour to be stated and for `factory docs gate <NNN>` to get a clearer error. The rejection already exists (`src/docs/gate.rs:499-503`, "unknown gate argument"). What is left is a hint and the skill wording.

**Left alone:** the CI watch and its fix rounds, the checkpoint gate loop, and `ship`'s own retro stand-in. That stand-in covers a polish done by hand (the `proceed` answer).

## 2. Blast radius

- **Anything that executes `factory docs gate`'s output** (`sh -c "$(factory docs gate)"`, the skills' Verify tasks, `/slice` scaffolds). These are untouched, because the bare verb, `--inner`, `--full` and `--candidates` print exactly what they print today. Only the new `--run` executes anything.
- **Run wall-clock.** Every closeout now runs `gate`, plus `final` when declared, on the tip after polish. It costs nothing when polish changed nothing, because the final checkpoint's tree-cache entry answers it (`gate_once`, `src/checkpoint.rs:725-790`). It costs one full gate run, plus `final`, when polish changed code.
- **Unattended runs that used to finish now block.** A red closeout gate, or two polish workers that end early, park the run for the owner where it used to open a PR.
- **Released skills.** `skills/polish/SKILL.md` and `assets/contract-polish.md` change. Other repos get them on the next version bump and `factory skills update`, not at merge.

## 3. FR-1 — `factory docs gate --run` executes the gate

**Today.** Every path that has a gate to print prints it and exits 0. Exit 1 happens only when nothing is declared (`src/docs/gate.rs:559`), and silently for `--inner` with no gate (`:521`). A declared gate whose entry point is unverified or missing prints a `!` line to stderr and still exits 0 (`:567-578`). The usage error for a stray positional names the flags but not the mistake (`:499-503`). The stream classifier counts a worker's Bash call as a gate run only when the command text contains the gate or inner string (`metrics::bash_kind`, `src/metrics.rs:119-124`). So `factory docs gate --run` would count as a plain `Run`.

**Decision (2026-12-22).** Add `--run`. The bare verb keeps printing.

- `factory docs gate --run` runs `gate`. `--run --full` runs `gate`, then `final` when it is declared (the same pair `--full` prints).
- It runs in the repo root, through the same shell the checkpoint uses (`src/memcap.rs:218-223`), with no memory cap. It streams output and exits with the command's status. `--full` stops at the first red, so a red `gate` never runs `final`.
- An unverified or missing entry point still prints its `!` line to stderr, and the command still runs. The shell's own failure is the verdict.
- No gate declared → "no gate declared" on stderr, exit 1. `--run` with `set`, `--inner` or `--candidates` → a usage error.
- A numeric positional (`factory docs gate 039`) → the usage error gains "`factory docs gate` takes no feature number".
- `bash_kind` classifies a `factory docs gate … --run` command as `Kind::RunGate`. `metrics::record_exit` already turns every `RunGate` Bash call into a `gates` row with `source = "worker"` (`src/metrics.rs:557-578`), so a worker's `--run` lands in the store with no new recording path. That is the graduated idea's ask, met.

**Accepted cost.** `--run` and the printed string can drift if the print path changes and the run path does not. One function must build the command for both, so the two paths cannot be written separately. **The issue's preferred option, "`--full` runs", lost** because it makes one flag execute and its siblings print.

**Acceptance.**
- With `gate = "exit 3"`, `factory docs gate --run` exits 3. With `gate = "true"`, it exits 0.
- With `gate = "true"` and `final = "exit 4"`, `--run --full` exits 4. With `gate = "exit 2"`, it exits 2 and `final` never runs, proven by a marker file `final` would write.
- `factory docs gate` with no flag prints byte-for-byte what it printed before, and every existing `tests/docs_lifecycle.rs` print assertion passes unchanged.
- `factory docs gate 039` exits non-zero, and its message contains "takes no feature number".
- `bash_kind("factory docs gate --run --full", Some(&g))` is `Kind::RunGate`. A stub worker whose stream holds that Bash call leaves one `gates` row with `source = "worker"` and that command.

## 4. FR-2 — A polish worker that ends its turn unfinished counts as died

**Today.** The polish loop sends a dead worker (no result at all, `Summary::is_dead`, `src/stream.rs:280-282`) to `settle_dead` (`src/closeout.rs:341-343`). That gives one respawn, then the "Two polish workers died" block at `DEATH_CAP` (`:189-227`). A worker that returns a result with no `STATUS:` line skips this. Its findings stay blank (`:345-358`) and it lands behind template stand-ins (`stand_ins`, `:682-708`). The respawn reuses the lane without a reset (`prepare_lane(.., attempt == 1, ..)`, `:230`; `open_lane`, `src/scheduler.rs:811-821`), so a dead worker's edits ride into the next worker's commit. A driver that restarts mid-polish lands an orphaned polish worker that has a result, with no check at all (`settle_orphan`, `src/closeout.rs:2559-2631`). The worker contract requires `STATUS: done | blocked` (`assets/contract-polish.md:23-30`), but it allows `RETRO: not written: why` with `done` (`:27`).

**Decision (2026-12-22).** After the new-block, rate-limit and dead checks, the polish loop treats either of these as an unfinished worker:

- **(a)** the result has no `STATUS:` line (`status_hint` is `None`), or
- **(b)** the status is `done` and `{feature dir}/retro.md` is missing in the lane.

An unfinished worker is settled as `WorkerOutcome::Dead`, through `settle_dead` with a note that names the cause. Its edits never land:

- The worker that follows an unfinished or dead polish worker gets a lane reset to the feature tip, the same as attempt 1. That discards the dead worker's edits and any `retro.md` it left.
- `settle_orphan` applies the same two checks to an orphaned polish worker before it lands one. An unfinished orphan is settled dead.

The existing respawn-once and block-after-two path handles it unchanged. The `POLISH_DIED` block body says "ended its turn without its return block or `retro.md`", alongside "exited without a result". The polish landing stops writing a template `retro.md`. The contract's return block allows `RETRO: not written: why` only with `STATUS: blocked` (FR-4). A missing PR body alone still gets today's flagged stand-in, because the worker's review work is in the tree and only its prose is missing.

**Accepted cost.** The respawn redoes the whole collect and review, a full polish cost, whenever a worker forgets its return block. The lane reset throws away fixes the first worker did make. **Losing option: "block the owner at once".** It wakes the owner for something a second worker usually finishes. **Losing option: "keep stand-ins, flag them".** It lets the untriaged defect from #56 ship.

*Corrected 2026-12-22, adversarial pass.* An earlier draft said signal (b) was weak "on a second polish round, where a committed `retro.md` from round one already exists". No second round exists: once `PolishDone` is logged, `polished` is true and polish never runs again (`src/closeout.rs:79-85`). The real leak was the un-reset lane, fixed above.

**Acceptance.**
- With a stub polish worker that returns a result with no `STATUS:` line and writes a marker file, `events.jsonl` holds two `polish_spawned` events and one `worker_dead` event. When the second worker returns `STATUS: done` with a retro, the run ships, and the one `fix(001): polish review fixes` commit holds the second worker's files and not the first worker's marker.
- With a driver killed after an unfinished polish worker exits and before it lands, the resumed driver settles that worker dead and spawns a fresh one. Its commit does not hold the marker.
- With two such workers, the run parks on the "Two polish workers died" block, and the block body names the missing return block.
- With a stub polish worker that returns `STATUS: done` and skips `retro`, the result is the same as the first case. No `template_stand_in` event with `what = retro` is emitted by the polish landing.
- With a stub polish worker that skips only `body`, the run ships with today's flagged PR-body stand-in.

## 5. FR-3 — The driver runs the gate on the tip before ship, and blocks on red

**Today.** After polish lands, `closeout::run` goes straight to `ship` (`src/closeout.rs:120-125`). The last gate run on this branch was the final checkpoint's, on the tree before polish.

**Decision (2026-12-22).** A new closeout step runs between polish and `ship` whenever the feature is not yet shipped. It also runs on a resume that enters at ship.

- It resets a lane to the feature tip (`scheduler::prepare_lane(.., true, ..)`, as the checkpoint does at `src/checkpoint.rs:125`). It runs `gate`, then `final` when declared, through the checkpoint's gate runner.
- That runner is checkpoint-shaped today (`gate_once`, `src/checkpoint.rs:725-858`): it writes `kind: "checkpoint"`, `checkpoint: Some(n)`, counts attempts per `n`, writes `gates/{n}-{attempt}.log` and emits events keyed by `n`. It takes a site instead, `Checkpoint(n)` or `Closeout`. A closeout run writes a `gates` row with `kind = "closeout"` and `checkpoint` NULL, counts its own attempts, and logs to `gates/closeout-{attempt}.log`. Its events carry the site, so the cockpit and `reap_active_gate` can tell it from a checkpoint's. Checkpoint behaviour is unchanged; only the signature moves.
- It does not trust a cached red (`trust_red = false`), so an answer always re-runs the gate. A cached green is trusted.
- Green → `ship` as today.
- Red → no ship, no push. The run parks on a block, `Closeout gate red on the polish tip`, with `**Happened:**` (which command, the gate log path), `**Options:**` and `**Recommended:**`. The options are: (1) fix on the feature branch, commit, and answer, after which the driver re-runs the gate and ships on green; (2) answer without a fix, after which the gate re-runs as is.
- The `ci = local` line "local gates passed on this branch" (`:153`, `:1089`) stays. It is now true. It reports the head after `ship`'s docs commit, one commit past the gated tip, and the gate cache key excludes `docs/`, so the code tree is the one that ran green.

**Accepted cost.** The red polish commit stays in the branch history under the owner's fix commit. The repo squash-merges, so it does not reach `main`. **Losing option: "fresh polish worker on red".** It re-runs a full review for what was a `cargo fmt` slip in the one observed case. **Losing option: "route to the checkpoint fix loop".** It is the most automatic, but wires `fix_once` and the red cap into closeout for one observed failure. Nothing gates against a polish that skips its own gate run. That is FR-4's job, and this step catches it anyway.

**Acceptance.**
- With the fixture's `scenario/gate` scripting green for the last checkpoint and red for the next run, and a stub polish worker that changes a file so the tree cache misses, the run parks on the closeout-gate block. No `shipped` event, no `git push` and no `pr create` happen.
- With the next `scenario/gate` line green and the block answered, the gate re-runs, and the run ships and opens the PR.
- When polish changed nothing, the closeout gate is a cache hit: one `gates` row with `kind = 'closeout'` and `cached = 1`, and the fixture's `scenario/gate.log` gains no line. The report's `gate_runs` counts that cached row, as it counts a checkpoint's cached rows (`src/cli/report.rs:561,580`).
- With `final` declared and red on the tip, the run parks the same way, and the block names `final`.

## 6. FR-4 — The polish skill and contract say what the code now enforces

**Today.** `/polish` §5 says "Run the gate: `factory docs gate --full` prints it" (`skills/polish/SKILL.md:139-145`). §1 starts the reviewers side by side (`:52-60`). It already holds tests and fixes until `/ux` returns (`:48`, `:135`), but never says to wait for every reviewer before triage, or what ending the turn does headless. The polish contract says "never background" only for the inner loop (`assets/contract-polish.md:9`).

**Decision (2026-12-22).**
- §5: "Run the gate: `factory docs gate --run --full`. Its exit code is the verdict." The fallback for no tool keeps its current wording.
- §1, one paragraph: wait for every reviewer you started, including `/ux`, the security subagent and any fixer, before triage. In a headless run, ending your turn ends the session, so never end a turn on "waiting on …".
- `assets/contract-polish.md`, one line under **Do**: the same wait rule, and "a return without the `STATUS:` block, or `STATUS: done` without `retro.md`, counts as a dead worker". The return block's `RETRO:` line reads `written` with `done`, and `not written: why` only with `blocked`.
- `skills/slice/SKILL.md` and `skills/lanes/SKILL.md` keep printing `--inner` for the Verify scaffold. Their readers execute the printed string.

**Accepted cost.** One more paragraph in a long skill. It replaces a gap that cost a run, not a rule that was already there.

**Acceptance.** `tests/skills_bundle.rs` (where `polish_skill_runs_docs_gate_full` pins the old line today) pins the following. The polish skill contains `factory docs gate --run --full` and no longer contains `factory docs gate --full` followed by "prints it". §1 contains the headless "ending your turn ends the session" sentence. The contract contains the `STATUS:` dead-worker line.

## 7. Decisions log

- ~~**OPEN-1** — How does a worker run the gate in one command?~~ **Settled 2026-12-22:** `--run` (FR-1).
- ~~**OPEN-2** — What does the driver do with a polish worker that ends early?~~ **Settled 2026-12-22:** treat it as died (FR-2).
- ~~**OPEN-3** — What happens on a red closeout gate?~~ **Settled 2026-12-22:** block the owner (FR-3).
- ~~**OPEN-4** — Should `--run` get its own recording path?~~ **Settled 2026-12-22:** no. The existing worker row covers it. See §10.

## 8. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI (`factory docs gate`) and the detached driver's closeout (events, blocks, commits, `gh` calls).
**Harness**: the CLI test harness. `tests/harness`, the stub worker `tests/stubs/claude` (its `polish` outcome, with `skip`) and the fixture gate `tests/fixture/gate.sh`. No UI.
**Seed state**: `Fixture::new` + `fx.chain()` + a stub plan, as `tests/closeout.rs` uses today. The stub needs one new polish option: return a result with no `STATUS:` line.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test --test docs_lifecycle gate_run` — `--run` exits with the gate's status, `--full` stops at the first red, a numeric positional names the mistake, the bare print is unchanged | test transcript | no |
| FR-2 | run `cargo test --test closeout polish_worker_that_ends_its_turn` — no-STATUS and no-retro workers respawn on a reset lane, then block, and never land, including through a driver restart | test transcript | no |
| FR-3 | run `cargo test --test closeout closeout_gate` — red tip parks before ship with no push, answer re-runs and ships, unchanged tip is a cached `kind = closeout` row | test transcript | no |
| FR-4 | run `cargo test --test skills_bundle polish` — the skill and contract carry the `--run --full`, headless-turn and dead-worker lines | test transcript | no |

## 9. Slices

Four slices, one branch (`feat/honest-polish-gate`), one PR, one commit per slice, Prove rows driven at the checkpoints (`checkpoint_every = 2`).

- **01 — `factory docs gate --run`** (FR-1): the flag, the numeric-argument hint and the classifier. Independent.
- **02 — Unfinished polish counts as died** (FR-2): the unfinished check in the polish loop and in `settle_orphan`, the lane reset on respawn, no template retro, and the stub option its tests need. Independent.
- **03 — Closeout gate before ship** (FR-3): `gate_once` takes a site, the new closeout step, and the authorized test updates. **Highest risk.** Depends on 02: both rewrite the closeout flow in `src/closeout.rs` and add to `tests/closeout.rs`.
- **04 — Polish skill and contract text** (FR-4): text and its `tests/skills_bundle.rs` pins. Independent, because its tests read only the text.

01, 02 and 04 start in parallel. A checkpoint falls after the first two finish, and 03 starts once 02 is done. The last checkpoint covers the rest. No QA-plan row says Human, so there is no `qa-guide.md`.

## 10. Non-goals

- **The CI watch, its fix rounds and the checkpoint gate loop.** They are untouched. FR-3 reuses the checkpoint gate runner but not its fix loop.
- **`ship`'s retro stand-in** (`src/closeout.rs:1372-1380`). It stays, because it covers the `proceed`-by-hand path where no polish worker ran.
- **The UX-pass wording in `/polish` §1** (#58, #47, #39, #38). That is a separate prompt-cleanup batch. FR-4 adds only the wait rule.
- **Not handled: a separate recording path for `--run`.** Accepted 2026-12-22. FR-1's classifier routes it into the existing worker `gates` row (`src/metrics.rs:557-578`). That row says `kind = "slice"` for every worker, polish included, so "red in polish vs at a checkpoint" is answered by the worker's role, not the row's `kind`. Revisit if that join proves too awkward.

  *Corrected 2026-12-22, adversarial pass.* The first draft said `--run` would write no `gates` row while FR-1's classifier made it write one. Both cannot hold; the classifier wins.
- **Not handled: `--run --inner`.** Cut 2026-12-22. No evidence a worker needs it: packs hand every worker its inner-loop string. Revisit if retros show workers reaching for it.
- **Not handled: an automatic fix for a red closeout gate.** Accepted 2026-12-22. It was seen once (a formatting slip). Revisit if closeout-gate blocks recur across runs.
- **Not handled: shipping on a red closeout gate by owner override.** Accepted 2026-12-22. The answer re-runs the gate, and nothing skips it.

## 11. Verification notes

Checked against `main` at `22343ce` on 2026-12-22. **Re-verify at slice entry.**

- `src/docs/gate.rs:499-503` — a stray positional already errors with "unknown gate argument" and the usage line. *(Corrected 2026-12-22: the first draft cited `:489-493`, which is `set`'s status echo.)*
- `src/docs/gate.rs:561-578` — the `--full` and plain paths print and `return Ok(0)`. The `!` detail goes to stderr only.
- `src/docs/gate.rs:184` — "declared as-is" is `resolve_part`'s check that the entry point resolves, not a run.
- `src/docs/gate.rs:682` — `compose_full` joins `gate` and `final` for printing.
- `src/metrics.rs:109-127` — `bash_kind` matches the gate or inner substring only.
- `src/closeout.rs:120-125` — polish → ship → PR, with no gate step.
- `src/closeout.rs:153`, `:1089` — the `ci = local` "local gates passed" text.
- `src/closeout.rs:189-227` — `DEATH_CAP` block "Two polish workers died".
- `src/closeout.rs:322-378` — rate limit at `:322`, dead → `settle_dead` at `:341-343`, a missing `STATUS:` only drops findings (`:345-358`), then `land_here`.
- `src/closeout.rs:230`, `src/scheduler.rs:811-821` — a polish respawn keeps the lane unreset.
- `src/closeout.rs:2559-2631` — `settle_orphan` lands an orphaned polish worker with a result, with no `STATUS:` check.
- `src/metrics.rs:557-578` — every worker `RunGate` Bash call becomes a `gates` row, `source = "worker"`, `kind = "slice"`.
- `tests/fixture/gate.sh` — the fixture gate's verdict comes from `scenario/gate`, one line per run, not from files in the tree.
- `src/closeout.rs:682-708` — `stand_ins` writes a template retro and body, called from `PolishBefore::before_land` (`:718-720`).
- `src/closeout.rs:1286-1410` — `ship` runs no gate and has its own retro stand-in (`:1372-1380`).
- `src/checkpoint.rs:108-145`, `:725-790` — the checkpoint runs `gate` and `final` as two `gate_once` calls in a lane reset to the tip, tree-cached, with `trust_red` controlling cached reds.
- `src/stream.rs:119-134` — `StatusHint::from_result` reads the first `STATUS:` line, for every provider.
- `tests/stubs/claude:421-444` — the stub polish worker always returns `STATUS: done`, with `skip` dropping retro, body or findings.
- No resume support for workers (`src/worker.rs`, `src/provider.rs`), so "prompt the worker again" (#56's wording) means a fresh worker.
- 13 of the 22 `authorized_tests` entries are event-order tests that pin `polish_done` → `shipped`. The closeout gate's events land between those two. The other four: the two retro stand-in tests (FR-2), the two `tests/metrics.rs` gate-count tests (FR-3's closeout row) and `polish_skill_runs_docs_gate_full` (FR-4). *(Added 2026-12-22 at slicing:)* five `tests/checkpoints.rs` tests that count `scenario/gate.log` lines, which a closeout gate run can extend.
