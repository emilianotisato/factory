---
number: 046
slug: driver-resume-edges
title: "Driver edges on resume and crash"
# type: feature | bugfix | enhancement | refactor
type: bugfix
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Agreed pending the final read. A stopped run with a block now resumes through preflight's own advice: the refusal names `factory answer --feature NNN BLOCK-n "<answer>"` per open block and says to commit, a blocked slice with no open block refuses with its `factory docs set` fix (OPEN-1, settled yes), and a tree dirty only in the feature's state.toml and log.jsonl refuses "commit" instead of judging a dead builder.
  One FR, preflight only. OPEN-2 (fault injection) and OPEN-3 (ship blocks on new leaks) left out; with the five review what-ifs they are Not handled in §7.
from_idea: "2026-12-05-preflight-s-answer-hint-leaves-a-blocked-slice-stu"
---

# PRD-046 — Driver edges on resume and crash

## From idea 2026-12-05-preflight-s-answer-hint-leaves-a-blocked-slice-stu

With a run stopped and a slice `blocked`, `factory run NNN` preflight refuses with "open blocker(s): BLOCK-n — answer each in the log (`factory docs log add NNN --kind answer --ref BLOCK-n`)" (`src/docs/preflight.rs:313`). Following that advice records the answer but leaves the slice `blocked` in `state.toml`. The next `factory run NNN` starts, prints "nothing ready", and parks at waiting-owner with `open: none`: there is nothing left to answer. Doctor then warns W-BLOCKED-NO-ENTRY.

Seen on PRD-038 (2026-12-05): unstuck only by stopping the run, then `factory docs set 038 slices.1.status=building`, a commit, and a third `factory run`.

Fix direction: either the preflight hint points at a command that also flips the slice (as `factory answer` does on a live run), or the run start treats a blocked slice whose every block is answered as resumable.

## From idea 2026-12-22-closeout-gate-pin-the-gated-commit-to-what-ships

The closeout gate (`closeout_gate` in `src/closeout.rs`) resets a lane to the repo HEAD (`scheduler::prepare_lane(.., true, ..)`, `open_lane` in `src/scheduler.rs`) and runs `gate`, then `final` after a second `prepare_lane`. It records no SHA. `ship()` and `open_pr` then commit and publish whatever HEAD is. A commit landing in the main checkout while the gate runs (owner, another tool) ships ungated, and `gate` and `final` can test different commits.

Fix sketch: capture `rev-parse HEAD` (or the code tree key from `gatecache::tree_key`) at the first reset, reuse it for `final`, and before `docs ship` compare the current code tree key against it; on mismatch loop back through the closeout gate (a cache miss re-runs it). The checkpoint has the same pattern; decide whether to share the fix. Found by the security pass, confidence 6/10, low.

## From idea 2026-12-22-settle-orphan-check-for-a-new-block-before-settlin

The live polish loop checks `open_blocks` for a block the worker opened before anything else (`src/closeout.rs` polish loop, the `open_before` diff). `settle_orphan` has no equivalent: it never knew `open_before`. Before PRD-039 an orphaned polish worker that wrote `BLOCK-n` and returned without `STATUS:` landed its lane; now `unfinished()` settles it `Dead` with a "without a STATUS: return block" note beside the real block, and the worker row's outcome is wrong (`Dead`, not `Blocked`). The run still parks on the open block.

Fix sketch: in `settle_orphan`, look for an open block in phase `polish` logged after the worker's `polish_spawned` event, or record the block ids open at spawn on that event, and settle `Blocked` when one exists. Found by the second opinion, low.

## From idea 2026-12-05-prevent-accepted-only-from-misattributing-same-tur

`src/checkpoint.rs:1871-1892` (`accepted_only`) assumes any `CP-n` record positioned after a checkpoint's last `BLOCK` and before that block's `Answer` (`!(r < b || answer.is_some_and(|a| r > a))`) was written by the owner, and keeps it.

PRD-036 polish closed this bypass for `missing_named_tests` by checking `fresh && !missing_tests.is_empty()` before the worker-block branch in `checkpoint::run` (`src/checkpoint.rs:392`), so the driver appends a new block after `CP-n`. However, for `unproven_rows` or missing `covers`, a checkpoint worker that appends a `BLOCK` and then `CP-n` in the same turn still hits `open_checkpoint_blocks` first, emits `CheckpointBlocked` for the worker's block, and once the owner answers that block `accepted_only` treats the worker's `CP-n` as an owner record and skips re-verification.

Recon:
- `src/checkpoint.rs:392-450` (live worker-block vs fresh-record ordering) and `src/checkpoint.rs:1836-1897` (`accepted_only`).
- Fixing generally requires tracking refused worker `CP-n` IDs (or emitting the checkpoint's last log index/record count on `CheckpointBlocked`) rather than inferring owner authorship solely from `r > b`.

## From idea 2026-12-05-walk-the-orphan-checkpoint-worker-lane-in-orphan-r

`src/checkpoint.rs:1776-1780` (`orphan_record_holds`) walks `run.state().repo` (the main repo) as specified by PRD-036 §2 and §3.

If the owner answers option 2 on a missing-test block ("the test should exist, next checkpoint worker may add it"), the checkpoint worker adds the test file in its lane and records `CP-n`, and the driver crashes before landing that lane, resuming walks `main` (which does not yet hold the worker's unlanded test file). `orphan_record_holds` returns `false`, opens another missing-test block, and `settle_checkpoint_orphan` discards the worker's lane.

Recon:
- Caller `settle_checkpoint_orphan` (`src/scheduler.rs:1733-1743`) already has `w.lane`, so the lane directory is available if `orphan_record_holds` accepts the lane path (falling back to `run.state().repo` if the lane directory no longer exists).
- Matches the live path's rationale in PRD-036 §2 ("so a test file it added and has not landed yet counts").

## From idea 2026-12-29-the-leaks-scan-never-sees-polish-s-own-fixes

**Seen in PRD-036.** `factory review collect` runs the leaks check on the committed `main...HEAD` before polish starts. Polish's fixes stay uncommitted until the driver commits them after polish returns. Ship does scan again after that commit (`src/closeout.rs:1475`), but it only stores the figures (`set_run_leaks`) and never blocks. So a plan-numbered name or narrating comment that a polish fix adds ships with nothing stopping it.

*(Corrected at harvest 2026-12-29: the retro said polish fixes go unscanned. The ship scan does see them; it just never acts on a hit.)*

**Want.** When ship's scan reports fix hits that collect's scan did not, the driver blocks before the PR, the way the closeout gate blocks on red (PRD-039).

## From idea 2026-11-23-a-fault-injection-point-for-the-driver-s-own-tests

**What happened.** PRD-014 fixed a real defect: a `## Numbers` refresh written but not committed, when the driver is killed between the write and its commit, is never committed on resume (`retro::write` returns `Ok(false)`). The fix shipped **with no test that would go red without it**. The kill-and-resume tests can only kill while a worker runs, and the closeout fixture cannot stop between two driver steps. The slice extended a resume test to pin the road instead, and recorded the gap.

This is not a one-off. `src/closeout.rs` already guards against "killed between two driver steps" in three places, and every one of them is in the same position.

**What it should do.** A test-only fault-injection point: an env var naming a step at which the driver exits, for example `FACTORY_DIE_AT=numbers-written`. The driver checks it at named points in the closeout and the scheduler. Tests set it, resume, and assert the recovery.

**Minimal shape.** `FACTORY_DIE_AT=after-numbers-write` → the driver writes the refresh, exits before committing it; the test resumes and asserts the commit lands. Red without PRD-014's fix.

## From idea 2026-11-27-harden-review-collect-integration-tests-signals-sh

Integration tests for signals and closeout ship lack timeouts, zombie-safe pid checks, SIGINT/SIGHUP coverage, and an assertion that `closeout::ship` writes `reviewed_head` from collect head (today `let _ =` swallows set errors).

## 1. Why now

**The bug that was hit (once, PRD-038, 2026-12-05).** A stopped run with slice 01 `blocked`. The `factory run 038` preflight refused with the "answer each in the log" hint. The owner followed it, and the run stalled. The archived log shows it: `docs/archive/038-issues-handling/log.jsonl` line 10 is the `BLOCK-2` answer with no `slice` field, which is the shape `factory docs log add --kind answer --ref BLOCK-2` writes. The answers written through `factory answer` carry one (line 6). It cost a third `factory run`, a hand `factory docs set`, and a commit. Recon on 2026-12-30: the hint is unchanged since PRD-002 (`fd220f1`, 2026-10-13), so the next stopped run with a block hits it again.

**Improvements with no incident behind them.** The other seven ideas came from review what-ifs (PRD-036, PRD-039 polish, a security pass) or from test-authoring friction. I scanned every `docs/archive/*/retro.md` and `log.jsonl` for each one and found no run where it happened. Only two have any record at all:
- The fault-injection idea is backed by one test gap: PRD-014's retro (lines 26 and 30) describes a kill between two driver steps that no test can reach. No defect shipped. *Corrected 2026-12-30 (adversarial pass): an earlier draft said this gap came up twice and cited PRD-021 retro line 31. That line wishes for a worker stub that writes a record and dies, which is a different gap: killing while a worker runs is what today's kill-and-resume tests already do.*
- The test-hardening idea has one flake behind it: `a_signal_to_factory_kills_every_reviewer_too` failed once during PRD-036 polish and passed when re-run (PRD-036 retro line 19).

The other five have nothing on record. One candidate matched the `accepted_only` scan: in PRD-029, `CP-3` sits between `BLOCK-1` and its answer. Both were written at `00:58:32Z`, so the owner wrote that record. That is the case `accepted_only` is meant to keep. It is not the misattribution.

What this PRD leaves alone: every crash and resume edge in `src/closeout.rs` and `src/checkpoint.rs` that nobody has hit. They are listed in §7 with what would bring each one back.

## 2. Blast radius

- **Who sees it:** the owner, or a `/deliver` session, reading a `factory run NNN` or `factory docs preflight NNN` refusal. Three refusal changes, all in `src/docs/preflight.rs`:
  - The open-blocker refusal becomes one entry per open block, each naming its `factory answer --feature NNN BLOCK-n` command. Each entry keeps the prefix `open blocker(s): BLOCK-n`, so anything that matches on it keeps working (`tests/docs_lifecycle.rs:462` asserts only the prefix, and `:450` asserts one entry with one block open). With two blocks open, `refused: N blocker(s)` now counts two.
  - A new refusal for a slice that is `blocked` with no open block.
  - A tree dirty only in the feature's own `state.toml` and `log.jsonl` while a slice is `building` now refuses ("commit or stash first") instead of judging ("likely a builder that died mid-slice"). `/deliver` §1 step 3 already commits that case: every dirty path is under `docs/features/NNN-*`.
- **No external contract moves.** No event, state field, or JSON key changes. `factory docs preflight --json` carries the new text in `refuse[]`, and only people read it. No file under `skills/` changes.
- **Collisions with the parallel drafts.** FR-1 touches only `src/docs/preflight.rs`. It calls `check::run_feature_on` in `src/docs/check.rs` without editing it. It adds tests to `tests/docs_lifecycle.rs` and `tests/loop.rs`. No other draft (043-048) names `src/docs/preflight.rs` or `src/docs/check.rs`. PRD-047 relies on the existing `tests/loop.rs` tests passing as written, and a new test there leaves them alone. *Corrected 2026-12-30 (adversarial pass): an earlier draft called PRD-044 "docs repo-root resolution, may touch `src/docs/*`". It is "Worker papercuts", and its repo-root work cites `src/cli/docs.rs` and `src/paths.rs`.* Every item left out here sits in files other drafts own: `src/checkpoint.rs` (PRD-045), `src/closeout.rs` (PRD-043, PRD-045, PRD-047). PRD-043, PRD-045 and PRD-047 each note 046 as a neighbour in `src/closeout.rs` or `src/checkpoint.rs`. With every extra left out, 046 edits neither file, so they need not wait on it.

## 3. FR-1 — A stopped run with a block resumes through preflight's own advice

**True today.**
- **The hint.** `src/docs/preflight.rs:308-316` refuses with `open blocker(s): {ids} — answer each in the log (\`factory docs log add {nnn} --kind answer --ref BLOCK-n\`) before resuming`. The `BLOCK-n` in it is literal text, not the real id. That command only writes the `answer` entry. It never touches `state.toml`, so a slice parked `blocked` stays `blocked`.
- **When preflight runs.** Only when no resumable run exists: `src/cli/run.rs:84-105` resumes before reaching `docs.preflight` at `:125`. A run is finished after a stop either way: `factory stop` on a dead driver marks it finished (`src/cli/stop.rs:38-45`), and a live driver's stop ends in `Phase::Finished` (`src/scheduler.rs:2232-2242`). So after a stop, the next `factory run` always reaches this refusal.
- **The stall.** The run that follows finds the slice still `blocked` and parks on it (`src/scheduler.rs:456-460`). Nothing is left to answer.
- **What check sees.** `factory docs check` warns `W-BLOCKED-NO-ENTRY` for that state as soon as it exists, with or without a run (`src/docs/check.rs:897-907`). Preflight never shows it: it calls `check::run` and reads only `report.errors` (`src/docs/preflight.rs:101-116`).
- **The command that already works.** `factory answer BLOCK-n "<text>"` handles the no-run case correctly. `answer_block` (`src/cli/answer.rs:54-162`) resolves the log entry, then `deliver` (`:204-242`) flips a `blocked` slice to `building` and prints `no open run for PRD-NNN — \`factory run NNN\` starts one`. `tests/lanes.rs::answer_takes_the_open_block_and_prefers_the_parked_feature` (`:771`) covers this path, including the flip. Block ids restart per feature (`answer.rs:91`). Without `--feature`, an id open in two features with no parked run refuses and writes nothing (`:97-122`). With `--feature NNN`, only that feature is searched (`:73-75`).
- **What it leaves dirty.** With no run, `factory answer` writes exactly the feature's `log.jsonl` (the answer) and `state.toml` (the flip), and commits neither. With the slice now `building`, preflight sees a dirty tree and judges "working tree not clean … while slice NN is building — likely a builder that died mid-slice; hand its diff to a fresh builder, and stop if any path is not that slice's" (`src/docs/preflight.rs:163-178`). The run would still start: judge lines never refuse (`src/cli/run.rs:193-196`), and the driver later commits those two files by pathspec as its own (`commit::tool_files`, `src/commit.rs:84-89`). But a `/deliver` session reading that line literally stops, since neither path is the slice's.

**Change (decided 2026-12-30).** Three edits in `src/docs/preflight.rs`, nothing else:

1. **The open-blocker hint names the real command.** Preflight pushes one refusal per open block, in log order, each reading exactly:
   `open blocker(s): {id} — answer it with \`factory answer --feature {nnn} {id} "<answer>"\`, then commit docs/features/{nnn}-{slug}/ before resuming`
   `{id}` is the block's real id, `{nnn}` the three-digit feature number, `{slug}` the feature's slug. The `--feature` form is always printed, so the command never hits the "open in N places" refusal. A block with no slice (polish, pr, ci) gets the same line. `factory answer` resolves it and flips nothing.
2. **A blocked slice with no open block refuses.** `feature()` calls `check::run_feature_on(root, None, &nnn)`. It pushes each warning whose code is `W-BLOCKED-NO-ENTRY` onto `refuse`, verbatim. The text already prints the fix: `… record why with \`factory docs log add {nnn} --kind block --slice {n}\`, or \`factory docs set {nnn} slices.{n}.status=building\``. It fires only for the feature being run. The rule stays in one place, `check.rs`.
3. **The feature's own `state.toml` and `log.jsonl` are not a dead builder's diff.** In the dirty-tree branch, when a slice is `building` and every `git status --porcelain` path is one of the two `commit::tool_files` paths of this feature, preflight pushes the plain refusal `working tree not clean ({count} path(s)) — commit or stash first`, not the died-mid-slice judge. Any other dirty path keeps today's judge.

*Accepted cost.*
- **The by-hand route leaves the hint.** It stays available, and `W-BLOCK-STALE` (`src/docs/check.rs:921-933`) still names `--kind answer` for the other case: an open block on a slice that is not `blocked`, where it is the right advice.
- **More round trips.** Two open blocks print two refusal lines, and `refused: N blocker(s)` counts both. Answering then costs one more refusal (the dirty tree) before the commit.
- **The same refusal fires after a driver killed between its state write and its commit.** If that driver's run is then stopped, the next `factory run` refuses on the dirty tool files where it used to judge. The fix there is the same commit.

*Why the alternatives lost.*
- **Run-start auto-resume.** Teaching the run start to treat "blocked, every block answered" as resumable fixes the same symptom with new scheduler logic. The existing command already does the job.
- **Filtering `report.warnings` in `run`.** Matching `PRD-{nnn} ` in the message text would also work, but `run_feature_on` is scoped by construction.
- **Leaving the judge line and only telling people to commit.** The run would go on, but the line tells a session to stop on exactly these two paths.

**Acceptance.**
- **Hint text.** With slice 01 `blocked` and `BLOCK-1` and `BLOCK-2` open on it, `factory docs preflight 001 --json` has exactly two `refuse[]` entries starting `open blocker(s):`. One contains `factory answer --feature 001 BLOCK-1 "<answer>"`, the other `factory answer --feature 001 BLOCK-2 "<answer>"`, and each contains `then commit docs/features/001-fixture/`. No entry contains `--kind answer`. Test: `tests/docs_lifecycle.rs::preflight_names_factory_answer_for_each_open_block`.
- **Stuck slice.** With slice 01 `blocked` and every block on it answered, preflight exits 1 with a `refuse[]` entry containing `slice-01 is blocked` and `factory docs set 001 slices.1.status=building`. After that set and a commit, the entry is gone. Test: `tests/docs_lifecycle.rs::preflight_refuses_a_blocked_slice_with_no_open_block`.
- **Dirty tool files.** With slice 01 `building`, preflight refuses with `working tree not clean (1 path(s)) — commit or stash first` and no `died mid-slice` judge in two cases: only `state.toml` dirty, and only `log.jsonl` dirty. With `dirty.txt` also present it judges as today, and `preflight_judges_a_building_slices_dirty_tree` stays green unchanged. Test: `tests/docs_lifecycle.rs::preflight_refuses_a_tree_dirty_only_in_the_features_state_and_log`.
- **End to end, the PRD-038 reproduction.** On the `tests/loop.rs` fixture with a scripted worker, all six steps hold in one test, `tests/loop.rs::a_stopped_run_answered_through_the_preflight_hint_builds_the_slice_next`:
  1. Seed slice 01 `blocked` with `BLOCK-1` open on it, and commit.
  2. `factory run 001` exits 1 and prints `factory answer --feature 001 BLOCK-1`.
  3. `factory answer --feature 001 BLOCK-1 "retry"` exits 0 and leaves slice 01 `building`.
  4. `factory run 001` exits 1 with `working tree not clean` and `commit or stash first`, and no `died mid-slice`.
  5. After a commit, `factory run 001` exits 0.
  6. The new run's events hold a `slice_spawned` for slice 1, and no `run_waiting` before it. The run builds, it does not park with `open: none`.

## 4. Decisions log

- ~~**OPEN-1** — Should preflight also refuse a slice that is `blocked` with no open block?~~ Settled 2026-12-30: yes, folded into FR-1 as Change 2: preflight refuses on this feature's `W-BLOCKED-NO-ENTRY` warning, printing the fix. *Corrected 2026-12-30 (adversarial pass): an earlier draft said the alternative, leaving it to `factory docs check`, "warns only after the run has already started". In fact check warns `W-BLOCKED-NO-ENTRY` as soon as the state exists (`src/docs/check.rs:898-906`). The gap is that preflight reads only `report.errors` (`src/docs/preflight.rs:101-116`).* Lost: leaving it to `docs check`, which nobody runs between a stop and the next `factory run`.
- ~~**OPEN-2** — Should the driver get a test-only fault-injection point (`FACTORY_DIE_AT=<step>`)?~~ Settled 2026-12-30: left out. See §7.
- ~~**OPEN-3** — Should ship block when its leaks scan (`src/closeout.rs:1475`) finds hits that collect's scan did not?~~ Settled 2026-12-30: left out. See §7.
- **Commit after `factory answer` with no run (decided 2026-12-30 in the adversarial pass).** The hint says to commit the feature folder. Preflight refuses, not judges, on a tree dirty only in the feature's `state.toml` and `log.jsonl` (FR-1 Change 3). That way a `/deliver` session commits them through its existing step 3 rule and never meets "stop if any path is not that slice's". Lost: changing `factory answer` to commit itself. That would be a second committer in the main tree outside the driver, and it touches `src/cli/answer.rs`, which no FR needs.

## 5. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI — the `factory run NNN` / `factory docs preflight NNN` refusal text, `factory answer`, and the next run's events.
**Harness**: gate-only: no UI. The proof is CLI integration tests on the `tests/common` fixture (`tests/docs_lifecycle.rs`) and on the scripted-worker loop fixture (`tests/loop.rs`, `Fixture::with_index` plus `write_plan`, as `two_dead_workers_block_the_slice_and_park_the_run` uses).
**Seed state**: none needed. The tests seed a `blocked` slice with `factory docs set 001 slices.1.status=blocked` and an open block with `factory docs log add 001 --kind block --title … --slice 1`. The CLI accepts `--slice` (`src/cli/docs.rs:181-183`). An answered block is seeded with `factory answer` or `--kind answer --ref BLOCK-n`. *Corrected 2026-12-30 (adversarial pass): an earlier draft cited `tests/docs_lifecycle.rs:448` and `tests/lanes.rs:771` as doing this already. `:448` adds a block with no `--slice` and never sets a slice `blocked`. `tests/lanes.rs` seeds through its library helper `seed_block` (`:737-742`), not the CLI.*

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test preflight_names_factory_answer_for_each_open_block preflight_refuses_a_blocked_slice_with_no_open_block preflight_refuses_a_tree_dirty_only_in_the_features_state_and_log a_stopped_run_answered_through_the_preflight_hint_builds_the_slice_next`. Two open blocks → two refusals, each naming its own `factory answer --feature 001 BLOCK-n "<answer>"` and the commit. Blocked slice with no open block → refusal naming `factory docs set 001 slices.1.status=building`. Only `state.toml` or `log.jsonl` dirty while building → "commit or stash first", no died-mid-slice judge. End to end: stopped blocked run → hint → `factory answer` → dirty refusal → commit → the next run spawns slice 01 with no park first | test transcript | no |

## 6. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 7. Non-goals

- **Run-start auto-resume of an answered blocked slice.** FR-1 points the owner at the command that already flips the slice, and refuses the stuck state with its fix (Change 2).
- **`factory answer` committing its own writes.** See §4, the commit decision.
- **Not handled: a commit landing in the main checkout while the closeout gate runs ships ungated** (idea 2026-12-22-closeout-gate-pin-…). Accepted 2026-12-30. Recon confirms the code: `closeout_gate` (`src/closeout.rs:1315-1396`) resets the lane with `prepare_lane(.., true, ..)` and records no SHA, and `ship` (`:1398`) commits whatever HEAD is. *Corrected 2026-12-30 (adversarial pass): an earlier draft said it calls `prepare_lane` twice. The second call happens only when a `final` gate is declared (`:1344-1349`), and this repo declares none.* It was a security pass's 6/10 low finding, and no run has shown it. An unattended run's main checkout belongs to the driver. Revisit if a retro or a CI red shows a shipped tip that differs from the gated one.
- **Not handled: an orphaned polish worker that wrote `BLOCK-n` is settled `Dead`, not `Blocked`** (idea 2026-12-22-settle-orphan-…). Accepted 2026-12-30. Confirmed: `settle_orphan` (`src/closeout.rs:2651`) calls `unfinished()` (`:2946-2955`) with no `open_before` diff. The live loop has one (`:282`, `:311`). The run still parks on the real block. The only cost is a wrong worker-row outcome and an extra note. Revisit if `factory report` or `/reflect` misreads polish deaths because of it.
- **Not handled: `accepted_only` keeping a checkpoint worker's own `CP-n` that follows its own `BLOCK`** (idea 2026-12-05-prevent-accepted-only-…). Accepted 2026-12-30. The logic is still as the idea says, at `src/checkpoint.rs:2101-2181` (the idea's `:1871` is stale). The archive scan found one record between a checkpoint block and its answer (PRD-029 `CP-3`), and the owner wrote it. Revisit if a checkpoint worker is seen writing both in one turn. PRD-045 owns `src/checkpoint.rs`.
- **Not handled: `orphan_record_holds` walking the main repo instead of the orphan's lane** (idea 2026-12-05-walk-the-orphan-…). Accepted 2026-12-30. Confirmed at `src/checkpoint.rs:2023-2058` (the idea's `:1776` is stale). The caller `settle_checkpoint_orphan` is at `src/scheduler.rs:1733`. It needs a driver crash after an option-2 missing-test answer and before landing. It has never happened. Revisit on the first such crash.
- **Not handled: hardening the signal and ship integration tests** (idea 2026-11-27-harden-…). Corrected 2026-12-30: the idea's "`let _ =` swallows set errors" is already fixed. Since PRD-031 (`e2e9c5e`, 2026-11-27), `ship` reports `ship: could not record reviewed_head — {e}` (`src/closeout.rs:1413-1422`). Still true: no test asserts that ship writes `reviewed_head` from collect's head, and `child.wait()` in `tests/review_skip_and_signals.rs:214` and `tests/review.rs:505` has no timeout. One flake on record (PRD-036, passed on re-run). Revisit if a signal test flakes twice, or if a hang takes out a gate run.
- **Not handled: ship blocking when its leaks scan finds hits collect's did not** (idea 2026-12-29-the-leaks-scan-…). Left out 2026-12-30 (OPEN-3). Evidence: none. PRD-036 noted the gap, and the retros for 038, 039, 040, 041 and 042 each say the leaks check missed nothing. If taken, it collides with PRD-047 (`set_run_leaks` figures) and PRD-043 (collect), so it goes after both. Revisit when a retro or a PR review finds a plan-numbered name or narrating comment that a polish fix added and ship's scan reported.
- **Not handled: a driver fault-injection point (`FACTORY_DIE_AT=<step>`)** (idea 2026-11-23-a-fault-injection-…). Left out 2026-12-30 (OPEN-2). One test gap on record (PRD-014), no production defect, and no FR here needs it. It adds named exit points in `src/closeout.rs` and `src/scheduler.rs` plus a test convention, which is a feature-sized change. Revisit in its own PRD when another "killed between two driver steps" fix ships with no red test.

## 8. Verification notes

Checked on branch `drafts/2026-12-30` (at `53e614f`), 2026-12-30. Re-checked in the adversarial pass, 2026-12-30. **Re-verify at slice entry.**

- `src/docs/preflight.rs:308-316`: the open-blocker refusal and its `--kind answer` hint, `BLOCK-n` literal. Unchanged since `fd220f1` (PRD-002, verified with `git log -L`).
- `src/docs/preflight.rs:101-116`: `check::run` is called, and only `report.errors` becomes a refusal.
- `src/docs/preflight.rs:163-178`: the dirty-tree branch. A building slice turns any dirt into the died-mid-slice judge, and otherwise it refuses "commit or stash first".
- `src/docs/preflight.rs:249-259` (`feature()`): has `f`, `nnn` (`{:03}`) and `refuse`. Change 2 lives here.
- `src/docs/check.rs:195` (`run_feature_on(root, board, query)`): a report scoped to one feature, already used by `factory docs check NNN` (`src/cli/docs.rs:308`).
- `src/docs/check.rs:897-907` (`W-BLOCKED-NO-ENTRY`, message carries the `factory docs set` fix) and `:921-933` (`W-BLOCK-STALE`, which keeps its `--kind answer` advice).
- `src/cli/run.rs:84-105`: a resumable run is resumed before preflight runs (`:125`). `:193-196`: judge lines are printed and noted, never refused.
- `src/cli/stop.rs:38-45` and `src/scheduler.rs:2232-2242`: a stop, dead or live driver, ends the run finished.
- `src/scheduler.rs:456-460`: a non-empty `board.blocked` parks the run.
- `src/cli/answer.rs:54-162` (`answer_block`): `--feature` filter `:73-75`, ids restart per feature `:91`, the "open in N places" refusal `:97-122`. `:165-202` (`answer_resolved`): an already-resolved block with no run holding it prints `already resolved` and exits 1 without flipping, which is why the stuck state needs Change 2. `:204-242` (`deliver`): flips `blocked` → `building` with or without a run.
- `src/commit.rs:84-89` (`tool_files`): the feature's `state.toml` and `log.jsonl`, which the driver commits by pathspec.
- `skills/deliver/SKILL.md:15-16`: step 3 commits a dirty tree whose every path is under `docs/features/NNN-*`, on the `working tree not clean` refusal. No skill edit is needed.
- `tests/docs_lifecycle.rs:448-462`: asserts one refusal containing `BLOCK-1` and the `✗ open blocker(s): BLOCK-1` prefix, both still true. `:388-398` (`preflight_judges_a_building_slices_dirty_tree`) dirties `dirty.txt` too, so it keeps the judge. `tests/run.rs:289`, `tests/docs.rs:43` and `tests/docs_lifecycle.rs:90` dirty a non-tool file with no building slice. No existing test changes, so `authorized_tests` is not needed.
- `tests/loop.rs:805` (`two_dead_workers_block_the_slice_and_park_the_run`): the scripted-worker fixture the end-to-end test reuses. Helpers `kinds`, `slices_of`, `stop_and_wait` exist (`:103`, `:114`, `:1090`).
- `docs/archive/038-issues-handling/log.jsonl:10`: `BLOCK-2` answered without a `slice` field, the trace of the hint being followed.
- `src/closeout.rs:1315-1396` (`closeout_gate`, no SHA, second `prepare_lane` only for `final` at `:1344-1349`), `:1475` (ship leaks scan, figures only), `:2651` (`settle_orphan`), `:2946` (`unfinished`).
- `src/checkpoint.rs:2023` (`orphan_record_holds`, walks `repo`), `:2101` (`accepted_only`).
- No `FACTORY_DIE_AT` or any other fault hook exists in `src/` or `tests/`.
- `e2e9c5e` is PRD-031 (verified).
- No file under `skills/` is touched, so no version bump and no cockpit pin.
