---
number: 046
slug: driver-resume-edges
title: "Driver edges on resume and crash"
# type: feature | bugfix | enhancement | refactor
type: bugfix
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Draft. Makes the `factory run` preflight blocker hint name `factory answer BLOCK-n`, which also flips the blocked slice, so a stopped run with a block resumes the way PRD-038's did not.
  OPEN-1 (also refuse an already-stuck blocked slice) holds the FR's final shape; OPEN-2 and OPEN-3 hold two recommended-out extras. Five review what-ifs are Not handled.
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
- The fault-injection idea is backed by a test gap that came up twice (PRD-014 retro lines 26 and 30, PRD-021 retro line 31). Both times it was a gap in the tests, and no defect shipped.
- The test-hardening idea has one flake behind it: `a_signal_to_factory_kills_every_reviewer_too` failed once during PRD-036 polish and passed when re-run (PRD-036 retro line 19).

The other five have nothing on record. One candidate matched the `accepted_only` scan: in PRD-029, `CP-3` sits between `BLOCK-1` and its answer. Both were written at `00:58:32Z`, so the owner wrote that record. That is the case `accepted_only` is meant to keep. It is not the misattribution.

What this PRD leaves alone: every crash and resume edge in `src/closeout.rs` and `src/checkpoint.rs` that nobody has hit. They are listed in §7 with what would bring each one back.

## 2. Blast radius

- **Who sees it:** the owner, or a `/deliver` session, reading a `factory run NNN` or `factory docs preflight NNN` refusal. FR-1 changes one line of advice. The prefix `open blocker(s): BLOCK-n` stays, so anything that matches on it keeps working (`tests/docs_lifecycle.rs:462` asserts only the prefix).
- **No external contract moves.** No event, state field, or JSON key changes. `factory docs preflight --json` carries the new text in `refuse[]`, and only people read it.
- **Collisions with the parallel drafts:** FR-1 touches only `src/docs/preflight.rs` (plus `src/docs/check.rs` if OPEN-1 is taken). PRD-044 (docs repo-root resolution) may touch `src/docs/*`. Check at slice entry. Every item left out here sits in files other drafts own: `src/checkpoint.rs` (PRD-045), `src/closeout.rs` ship leaks figures (PRD-047 telemetry, and PRD-043 for `review collect`'s leaks run). If OPEN-3 is taken, sequence it after PRD-043 and PRD-047.

## 3. FR-1 — The preflight blocker hint names `factory answer`

**True today.** `src/docs/preflight.rs:308-316` refuses with `open blocker(s): {ids} — answer each in the log (\`factory docs log add {nnn} --kind answer --ref BLOCK-n\`) before resuming`. That command only writes the `answer` entry. It never touches `state.toml`, so a slice parked `blocked` stays `blocked`. This preflight runs only when no resumable run exists (`src/cli/run.rs:84-105` resumes before reaching `docs.preflight` at `:125`). `factory stop` on a dead driver marks the run finished (`src/cli/stop.rs:38-45`), so after a stop the next `factory run` always reaches this refusal. The run that follows then finds the slice still `blocked` and parks on it (`src/scheduler.rs:455-459`). Nothing is left to answer, and `factory docs check` then warns `W-BLOCKED-NO-ENTRY` (`src/docs/check.rs:897-907`).

`factory answer BLOCK-n "<text>"` already handles the no-run case correctly. `answer_block` (`src/cli/answer.rs:54-163`) resolves the log entry, then `deliver` (`:204-242`) flips a `blocked` slice to `building` and prints `no open run for PRD-NNN — \`factory run NNN\` starts one`. `tests/lanes.rs::answer_takes_the_open_block_and_prefers_the_parked_feature` (`:771`) already covers this path, including the flip (`assert_eq!(status_two(), "building")`).

**Change (proposed 2026-12-30).** The refusal names `factory answer BLOCK-n "<answer>"` in place of `factory docs log add … --kind answer`. Nothing else changes: the command it points to already does both writes. *Accepted cost:* the hint loses the "edit the log by hand" route. That route stays available, and `W-BLOCK-STALE` (`src/docs/check.rs:930`) still names it for the other case: an open block on a slice that is not `blocked`, where it is the right advice. *Why the alternative lost:* teaching the run start to treat "blocked, every block answered" as resumable fixes the same symptom with new scheduler logic, while the existing command already does the job. Whether to also catch a state someone already got stuck in is OPEN-1.

**Acceptance:** with a slice `blocked` and `BLOCK-1` open on it, `factory docs preflight NNN` prints a refusal that contains `factory answer BLOCK-1` and does not contain `--kind answer`. Following it, `factory answer BLOCK-1 "retry"` with no run open leaves the slice `building`, and a second preflight (after a commit) has no `open blocker(s)` line.

## 4. Decisions log

- **OPEN-1** — Should preflight also refuse a slice that is `blocked` with no open block? That is the exact state PRD-038 reached, and FR-1 alone does not get anyone out of it if they already followed the old hint or logged the answer by hand. **Recommended: yes, folded into FR-1.** Preflight adds the existing `W-BLOCKED-NO-ENTRY` advice as a refusal (`factory docs set NNN slices.N.status=building`). Cost: about 10 lines in `src/docs/preflight.rs` reusing the check in `src/docs/check.rs:897-907`, plus one test. Evidence: one incident (PRD-038). The other option is to leave it to `factory docs check`, which costs nothing but warns only after the run has already started and parked with `open: none`.
- **OPEN-2** — Should the driver get a test-only fault-injection point (`FACTORY_DIE_AT=<step>`)? Evidence: a test gap in two retros (PRD-014, PRD-021), no production defect, and no FR here needs it. **Recommended: leave out.** It adds named exit points in `src/closeout.rs` and `src/scheduler.rs` plus a test convention, which is a feature-sized change. Revisit it in its own PRD when a third "killed between two driver steps" fix ships with no red test.
- **OPEN-3** — Should ship block when its leaks scan (`src/closeout.rs:1475`) finds hits that collect's scan did not? Evidence: none. PRD-036 noted the gap. The retros for 038, 039, 040, 041 and 042 each say the leaks check missed nothing. **Recommended: leave out.** If it is taken, it collides with PRD-047 (`set_run_leaks` figures) and PRD-043 (collect), so it goes after both.

## 5. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI — the `factory run NNN` / `factory docs preflight NNN` refusal text, and `factory answer`.
**Harness**: gate-only: no UI. The proof is a CLI integration test on the `tests/common` fixture.
**Seed state**: none needed. The test seeds a `blocked` slice and an open block with `factory docs set` and `factory docs log add --kind block --slice 1`, as `tests/docs_lifecycle.rs:448` and `tests/lanes.rs:771` already do.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test preflight_hint_for_an_open_block_names_factory_answer`: blocked slice plus open block → preflight refusal names `factory answer BLOCK-1`; `factory answer BLOCK-1 "retry"` → slice `building`; commit → preflight has no blocker line | test transcript | no |

## 6. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 7. Non-goals

- **Run-start auto-resume of an answered blocked slice.** FR-1 points the owner at the command that already flips the slice. OPEN-1 covers the stuck state.
- **Not handled: a commit landing in the main checkout while the closeout gate runs ships ungated** (idea 2026-12-22-closeout-gate-pin-…). Accepted 2026-12-30. Recon confirms the code: `closeout_gate` (`src/closeout.rs:1315-1396`) calls `prepare_lane(.., true, ..)` twice and records no SHA, and `ship` (`:1398`) commits whatever HEAD is. But it was a security pass's 6/10 low finding, and no run has shown it. An unattended run's main checkout belongs to the driver. Revisit if a retro or a CI red shows a shipped tip that differs from the gated one.
- **Not handled: an orphaned polish worker that wrote `BLOCK-n` is settled `Dead`, not `Blocked`** (idea 2026-12-22-settle-orphan-…). Accepted 2026-12-30. Confirmed: `settle_orphan` (`src/closeout.rs:2651`) calls `unfinished()` (`:2946-2955`) with no `open_before` diff. The live loop has one (`:282`, `:311`). The run still parks on the real block. The only cost is a wrong worker-row outcome and an extra note. Revisit if `factory report` or `/reflect` misreads polish deaths because of it.
- **Not handled: `accepted_only` keeping a checkpoint worker's own `CP-n` that follows its own `BLOCK`** (idea 2026-12-05-prevent-accepted-only-…). Accepted 2026-12-30. The logic is still as the idea says, at `src/checkpoint.rs:2101-2181` (the idea's `:1871` is stale). The archive scan found one record between a checkpoint block and its answer (PRD-029 `CP-3`), and the owner wrote it. Revisit if a checkpoint worker is seen writing both in one turn. PRD-045 owns `src/checkpoint.rs`.
- **Not handled: `orphan_record_holds` walking the main repo instead of the orphan's lane** (idea 2026-12-05-walk-the-orphan-…). Accepted 2026-12-30. Confirmed at `src/checkpoint.rs:2023-2058` (the idea's `:1776` is stale). The caller `settle_checkpoint_orphan` is at `src/scheduler.rs:1733`. It needs a driver crash after an option-2 missing-test answer and before landing. It has never happened. Revisit on the first such crash.
- **Not handled: hardening the signal and ship integration tests** (idea 2026-11-27-harden-…). Corrected 2026-12-30: the idea's "`let _ =` swallows set errors" is already fixed. Since PRD-031 (`e2e9c5e`, 2026-11-27), `ship` reports `ship: could not record reviewed_head — {e}` (`src/closeout.rs:1413-1422`). Still true: no test asserts that ship writes `reviewed_head` from collect's head, and `child.wait()` in `tests/review_skip_and_signals.rs:214` and `tests/review.rs:505` has no timeout. One flake on record (PRD-036, passed on re-run). Revisit if a signal test flakes twice, or if a hang takes out a gate run.
- **Not handled: ship blocking on new leaks hits.** See OPEN-3.
- **Not handled: a driver fault-injection point.** See OPEN-2.

## 8. Verification notes

Checked on branch `drafts/2026-12-30` (at `53e614f`), 2026-12-30. **Re-verify at slice entry.**

- `src/docs/preflight.rs:308-316`: the open-blocker refusal and its `--kind answer` hint. Unchanged since `fd220f1` (PRD-002).
- `src/cli/run.rs:84-105`: a resumable run is resumed before preflight runs (`:125`), so the hint is read only when no run is open.
- `src/cli/stop.rs:38-45`: stopping a run with no live driver marks it finished, so the next `factory run` makes a new run and runs preflight.
- `src/cli/answer.rs:204-242` (`deliver`): flips `blocked` → `building` with or without a run. Pinned by `tests/lanes.rs::answer_takes_the_open_block_and_prefers_the_parked_feature`.
- `src/cli/answer.rs:165-202` (`answer_resolved`): with no resumable run holding the answer, an already-resolved block prints `already resolved` and exits 1 without flipping. This is why the stuck state needs OPEN-1, not just `factory answer`.
- `src/docs/preflight.rs:163-178`: after `factory answer` with no run, the tree is dirty and the slice is `building`, so preflight judges (it does not refuse). Re-verify whether the driver's first commit picks up the answered log and state, or whether the hint should also say "commit".
- `src/docs/check.rs:897-907` (`W-BLOCKED-NO-ENTRY`) and `:921-933` (`W-BLOCK-STALE`, which keeps its `--kind answer` advice).
- `tests/docs_lifecycle.rs:462`: asserts only the `✗ open blocker(s): BLOCK-1` prefix, so FR-1 changes no existing test, and `authorized_tests` is not needed.
- `docs/archive/038-issues-handling/log.jsonl:10`: `BLOCK-2` answered without a `slice` field, the trace of the hint being followed.
- `src/closeout.rs:1315-1396` (`closeout_gate`, no SHA), `:1475` (ship leaks scan, figures only), `:2651` (`settle_orphan`), `:2946` (`unfinished`).
- `src/checkpoint.rs:2023` (`orphan_record_holds`, walks `repo`), `:2101` (`accepted_only`).
- No `FACTORY_DIE_AT` or any other fault hook exists in `src/` or `tests/`.
- No file under `skills/` is touched, so no version bump and no cockpit pin.
