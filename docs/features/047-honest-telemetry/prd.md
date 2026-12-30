---
number: 047
slug: honest-telemetry
title: "Telemetry that counts what ran"
# type: feature | bugfix | enhancement | refactor
type: bugfix
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Draft. Makes the store count a worker's whole session (every result segment's tokens, its wall-clock minutes), see an agy worker's red gate runs, name an agy quota as a limit, and print the inner loop's runs, reds and minutes in the retro.
  OPEN-1 (hidden reds behind an echoed `$?`) and OPEN-2 (pause or block on a days-away quota) hold FR-2 and FR-4's final shape; OPEN-3 and OPEN-4 are smaller. The gate-transcript cap the first idea asked for is already built (PRD-033).
from_idea: "2026-11-29-cap-gate-transcript-and-gate-failure-pack-sections"
---

# PRD-047 — Telemetry that counts what ran

## From idea 2026-11-29-cap-gate-transcript-and-gate-failure-pack-sections

Empirical scar (`pack_or_telemetry_anomaly`, score 420 across `prokeycloud` and `cody-agent`): 140 checkpoint workers exceeded 50,000 chars in `gate_transcript` alone (median 128k in `prokeycloud`, max 166k — ~41k input tokens per checkpoint).

Real inspection (`089-20261127-b934/gates/8-3.log`) shows `tail(&log_text, TAIL_LINES)` in `src/pack.rs` caps line count only, not character count or single-line length, so passing Prettier `(unchanged)` lines and a single 78 KB passing Pest mutation JSON line flood already-green checkpoint packs.

Add a hard character budget (and per-line truncation) to `gate_transcript` (and `gate_failure`) in `src/pack.rs`; the full log path is already cited in the section header when a worker needs to inspect details.

## From idea 2026-12-22-gate-run-classifier-misses-timeout-nice-wrappers-a

`is_gate_run` in `src/metrics.rs` skips only `env`, `time` and `VAR=value` before looking for `factory docs gate … --run`. `timeout 1800 factory docs gate --run --full`, `nice factory docs gate --run` and `env -u X factory docs gate --run` fall through to `Kind::Run`, so no worker `gates` row is written. Low value until a retro shows workers wrapping the call; the fix is to skip `timeout [opts] DURATION`, `nice [-n N]` and `env` options before the program word, with a unit case each. Found by the second opinion, low.

## From idea 2026-11-23-an-inner-run-event-so-a-retro-can-cost-the-inner-l

**What happened.** PRD-023's retro could not fill the Cost column for the inner loop: "not in the run's events; each slice reported it green before its commit". The retro's whole point is cost next to catch, and the step every slice runs most often is the one step the run cannot measure.

Other retros in the same batch give inner-loop figures ("7 runs, about 12 min over 5 slices"), but those come from the slices' own Progress lines, written by the agent. They are a worker's recollection, not a record, and PRD-018 showed the same lines double-count deliberate reds unless the contract says not to.

**What it should do.** The builder emits an `inner_run` event per inner-loop run: the slice, whether it was red, and the minutes. Then `factory live`, the retro's Numbers and the PR body all read one source, and a deliberate red can carry a flag so it is countable but excluded.

**Minimal shape.** A 5-slice feature's retro reads `Inner loop: 7 runs, 1 red, 11.4 min` from events, not from prose.

## From idea 2026-11-05-refresh-the-ship-time-figures-after-ci-rounds

PRD-014 made every push after ship rewrite the retro's `## Numbers` from the store, so CI fix workers are counted. Two other ship-time figures still stop at ship:

- **The store's `retros` row.** `retro_row` (`src/closeout.rs`, called once in the ship step) upserts `ci_cycles`, `out_tokens`, `cache_read_tokens`, `peak_context` and the minutes from `report::compute` at ship. CI rounds happen after ship, so `ci_cycles` is stored before any round and the token figures miss the CI fix workers. Anything that reads the `retros` table across features (trends, `factory docs retro`) under-reports exactly as the Numbers section did before PRD-014.
- **Lines changed and leaks figures.** `set_run_lines` and `set_run_leaks` are computed once at ship (`retro::changed_lines`, `leaks::scan` against the base). A CI fix adds lines, so the `(this run)` row of `Compared with` (lines changed, per line, comment share, id hits) describes the tree before the fix while the role table above it counts the fix worker.

Likely shape: one helper both ship and `refresh_numbers` call, recomputing lines, leaks and the retro row before `retro::numbers`. Keep the refresh's rule that a compute failure is said, never fails the push. Found by the local code review of PRD-014.

## From idea 2026-12-05-name-an-agy-quota-429-in-the-dead-worker-block

A Gemini (agy) worker that hits its quota exits with `AGY_ERROR {... "error_code":429, "status":"RESOURCE_EXHAUSTED" ...}` on stderr and `status: ERROR` in its result. `src/quota.rs` only recognizes Claude's `api_error_status 429`, so the driver records a plain dead worker, respawns once (which also dies in ~2 s), and opens "Two workers died on slice NN" with no cause.

A pause would not help when the reset is days away (81 h on PRD-038, 2026-12-05). The win is the block body naming the cause and reset ("agy quota exhausted, resets in 81h — switch providers with `factory setup workers`"), and skipping the doomed respawn.

## 1. Why now

`factory report`, the retro's `## Numbers`, the `retros` row and the run budget all read the `workers` and `gates` tables. Recon against the real store (`~/.local/share/factory/factory.db`, 2026-12-30) finds those tables under-count in ways that hit every week, not in corner cases.

**Bugs hit:**

- **#59 (bullet: "`factory report` under-counts polish"), first half: `polish_minutes 0.28` for a 17.5-minute polish.** The run is `138-20261212-ed30` (prokeycloud-go): its polish row stores `duration_ms` 16,815 against a 17.5-minute wall clock. Root cause, found 2026-12-30: a Claude worker that launches background subagents writes **several `result` events** in one stream (that worker wrote three: 196.0 s, 1.6 s, 16.8 s, one per resume after a background task returned), and the parser keeps only the last one's `duration_ms` and `usage` (`src/stream.rs:396`, `:399`). How often: 94 Claude worker streams on disk (68 polish, 20 checkpoint, 6 build; 80 runs, the latest today) have more than one `result`; 69 of 214 polish rows store under 80% of their wall time; polish rows sum to 3,892 stored minutes against 5,995 wall minutes. **The same overwrite drops tokens**, which #59 did not notice: on those 94 streams the store holds 37.1M own weighted tokens where the summed `result` events say 168.6M, so the run budget (`quota::hold`, `src/quota.rs:121-134`) and every token figure under-read those workers about 4.5x.
- **#59 (bullet: "`factory report` under-counts polish"), second half: `worker_gate_red 0` where the slices recorded 4 red inner-loop runs.** Same run: its 10 builders ran on agy, which reports a shell exit as `Command exited with code 1.`; `is_red` only knows Claude's `Exit code N` and a leading `FAIL` (`src/metrics.rs:195-210`). The stream holds exactly 4 `Command exited with code 1` results among its 14 gate rows, all stored green. Across the store: agy worker gate rows are 3 red of 345, Claude 16 of 377, cursor 22 of 98. Agy built every factory PRD from 039 to 042.
- **An agy quota is a dead worker** (idea 2026-12-05). PRD-038's run `038-20261205-4db8` lost four builders to `Individual quota reached … Resets in 81h20m23s`, respawned each doomed worker once, and blocked twice on "two workers died" with no cause; `117-20261205-2522` (prokeycloud-go) hit the same quota the same day. The phrase matches none of `detect_rate_limit`'s words (`src/stream.rs:514-538`).
- **PRD-023's retro could not cost its inner loop** (idea 2026-11-23). The run has 0 worker `gates` rows: its builder ran `(cargo fmt && cargo clippy --all-targets -q -- -D warnings && cargo test -q) > log; echo "exit=$?"`, which the substring match in `bash_kind` (`src/metrics.rs:121-127`) misses (the `-q` the worker added), and whose `echo` hides any red. The rows the classifier does catch are never printed: the retro's `## Numbers` shows `worker_gate_red` and nothing of the inner loop's runs or minutes.

**Improvements:**

- The store's `retros` row is written once at ship (idea 2026-11-05); 5 of 201 rows carry a `ci_cycles` lower than the run's `ci_fix_committed` events, the latest from 2026-11-18.

**Deliberately left alone:** the gate-transcript cap (built, §3), the `timeout`/`nice` wrappers (never seen, §12), and how the builder contract tells a worker to run the inner loop (048's ground).

## 2. Blast radius

- **Every run's numbers move up once FR-1 lands**: polish minutes and tokens for any Claude worker that used background subagents. Retros written before it stay as they are; `factory report <run> --recount` re-reads the streams and rewrites own tokens (`src/cli/report.rs:870-871`, `update_worker_usage`), so old runs can be corrected by hand. The `(this run)` row of `Compared with` copies earlier retros' figures (`src/retro.rs:224-258`): for a few features a new run compares against an under-counted old one. Accepted; the Numbers section says what it reads.
- **The run budget bites sooner.** `budget_weighted_tokens` is compared against the summed `workers` columns (`src/quota.rs:121-134`); a run that fit under its budget only because polish's first segments were dropped now parks at `Hold::Budget`. No budget was raised to fit the wrong figures, so this is the budget working.
- **`factory report --json` keys are unchanged.** FR-3 adds a line to the retro's `## Numbers`, not a report key; the key order `tests/metrics.rs::report_prints_the_retro_keys_then_the_run_keys` pins stays.
- **Collisions with the drafts written alongside this one (043-048).** FR-5 edits `refresh_numbers` in `src/closeout.rs`, which 046 (driver resume and crash edges) also edits: whichever lands second rebases. OPEN-1 option (b) would edit the builder contract under `skills/_shared/`, which 048 (skill-text bars) edits; recommended option (a) does not. `src/stream.rs`, `src/metrics.rs`, `src/cli/report.rs`, `src/retro.rs` and `src/quota.rs` belong to no other draft as far as their scopes say.

## 3. Correction: the gate-transcript cap is already built

The idea this PRD was scaffolded from (2026-11-29) asked for a character budget and per-line truncation on `gate_transcript` and `gate_failure`. **Correction (2026-12-30): PRD-033 built both the day the idea was filed** (`706f9cf`, merged 2026-11-29, PR #35). `src/pack.rs:120-122` sets `TAIL_LINES` 200, `GATE_TAIL_MAX_CHARS` 16,000 and `GATE_TAIL_MAX_LINE_CHARS` 400, and `tail_capped` (`src/pack.rs:958-1000`) is what all three gate sections call (`:435-440`, `:673-678`, `:899-904`); plain `tail` is no longer on a gate path. The store agrees: before 2026-11-30, 459 checkpoint and fix gate sections averaged 51,345 chars, max 166,255, 175 of them over 50k; since then, 222 sections average 9,813, max 16,577, none over 50k. Nothing to build. The largest pack section today is `log` (polish max 69,449 chars, checkpoint 63,619), a different section with no reported pain: §12.

## 4. FR-1 — A worker's tokens and minutes count its whole session

**Today.** The Claude normalizer overwrites on every `result` event: `s.usage = r.usage.clone()` (`src/stream.rs:396`) and `s.duration_ms = r.duration_ms` (`:399`). A worker that waits on background subagents gets one `result` per resume, each with that segment's own `usage` and `duration_ms` (checked on `138-20261212-ed30`'s polish: 21,061 + 109 + 1,674 output tokens; only 1,674 stored). `finish_worker` writes `summary.usage` and `summary.duration_ms` as they stand (`src/db.rs:741-772`). The report sums `duration_ms` per role (`src/cli/report.rs:551-558`), the retro's role table does the same (`src/retro.rs:110`), and `quota::weighted_sum` sums the token columns (`src/quota.rs:89-103`). `total_cost_usd` and `modelUsage` are already cumulative in each `result`, so `cost_usd` is right today. The other normalizers take their figures from one final event per process (cursor `src/stream.rs:953-958`, agy `:1070-1079`).

**Change (proposed 2026-12-30).**
1. The Claude normalizer adds each `result`'s `usage` to the summary instead of replacing it; `num_turns`, `cost_usd`, `terminal_reason` and the status text keep reading the last one.
2. Worker minutes are wall clock: the report's `build_minutes` and `polish_minutes` and the retro's `minutes` column read `ended_at - started_at`, falling back to `duration_ms` when `ended_at` is null. History is corrected the moment this ships, with no rewrite: both timestamps are already stored for every finished worker. `duration_ms` stays the provider's figure.

**Accepted cost.** Wall clock counts spawn and exit overhead: on single-result workers it reads 0.01-0.06 minutes above `duration_ms` (store, 2026-12-30). It also counts the minutes a polish waits on its own background subagents, which is the point: the phase occupied the run that long. Summing the `result` durations instead (OPEN-4) would read 3.6 minutes for the 17.5-minute polish, because no `result` covers the wait. Tokens for old runs stay wrong until someone runs `--recount`; the PRD does not rewrite history in bulk.

**Acceptance.** A Claude stream with three `result` events stores the sum of their `usage` fields; a polish worker row with `started_at` 18:53:39 and `ended_at` 19:11:09 reports `polish_minutes 17.50` whatever its `duration_ms`; `factory report 138-20261212-ed30` on the real store prints `polish_minutes 17.50`.

## 5. FR-2 — An agy worker's red gate run is stored red, with its minutes

**Today.** `is_red` (`src/metrics.rs:195-210`) is red on `result_error`, a line starting `FAIL`, or `Exit code N` with N ≠ 0. The agy normalizer sets `result_error` only for an `ERROR` step or an `error` object (`src/stream.rs:1036-1044`), and agy writes a nonzero shell exit as the output text `Command exited with code 1.` on a `DONE` step, so `record_exit` (`src/metrics.rs:564-611`) stores it green. Every non-Claude normalizer also leaves `ts` and `result_ts` unset (`src/stream.rs:709-753`), so `metrics::minutes` (`:213-227`) returns 0: all 314 agy and 69 cursor worker gate rows since 2026-12-01 store 0 minutes. Agy's `DONE` tool step carries `duration_seconds` (seen on every `run_command` step of run 138).

**Change (proposed 2026-12-30).** `is_red` also reads `Command exited with code N` with N ≠ 0 as red, and the agy normalizer records the tool step's `duration_seconds` so the worker gate row stores real minutes. Cursor's stream has no per-tool duration this recon found; its rows keep 0 minutes (§12). The echoed-`$?` case is OPEN-1.

**Accepted cost.** One more literal to keep in step with a provider's wording; the existing `Exit code` literal has the same exposure. Worker gate rows already in the store stay as they are: `--recount` rewrites tool calls but not `gates` rows (`src/cli/report.rs:866-879`), §12.

**Acceptance.** An agy stream whose inner-loop `run_command` step says `Command exited with code 1.` after 84 s stores one worker `gates` row with `red = 1` and `minutes` 1.4; the existing cases in `red_comes_from_is_error_fail_or_a_nonzero_exit` keep their results.

## 6. FR-3 — The retro's Numbers print the inner loop

**Today.** Each worker Bash call classified `RunGate` already becomes a `gates` row with `source = 'worker'`, its red and its minutes (`src/metrics.rs:581-610`, built in PRD-001). **Correction (2026-12-30) to idea 2026-11-23:** the store has had per-run inner-loop records all along, so no new `inner_run` event is needed. What is missing is the reading: `report::compute` counts `worker_gate_runs` and `worker_gate_red` (`src/cli/report.rs:628-629`), the quality line prints only `worker_gate_red` (`:719`), and `retro::numbers` (`src/retro.rs:153-221`) prints no runs or minutes. PRD-023's empty row came from the classifier missing a hand-edited inner command, not from a missing event (§1).

**Change (proposed 2026-12-30).** `retro::numbers` prints one line after the quality line: `Inner loop: N runs, R red, M min (build n, fix n, polish n, checkpoint n)` from the run's worker `gates` rows, `—` for minutes when every row's minutes is 0.

**Accepted cost.** The line counts what the classifier recognises, so a run whose workers hand-edit the inner command reads low, as PRD-023's would; §12. It reads after FR-2, or agy runs print `0 red, — min`.

**Acceptance.** A finished run with four worker gate rows (one red, 3.0 minutes total, all from build workers) writes `Inner loop: 4 runs, 1 red, 3.0 min (build 4)` into the retro's `## Numbers`; a run with none writes `Inner loop: 0 runs`.

## 7. FR-4 — An agy quota is a limit, not a dead worker

**Today.** The agy normalizer turns a result with `status: ERROR` into `fail(msg)` (`src/stream.rs:1080-1089`), and `fail` asks `detect_rate_limit(msg, resets_at(event))` (`:767-785`). The PRD-038 message is `Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 81h20m23s.`: none of `rate limit`, `usage limit`, `too many requests` or a bare `429` is in it (`:514-538`), and the event carries no `resets_at` field (`:555-563`). The `429` and `RESOURCE_EXHAUSTED` sit only in the `AGY_ERROR` line on stderr, which the driver does not parse. So `Limit::from` is `None` (`src/quota.rs:38-67`) and the scheduler takes `settle_dead` (`src/scheduler.rs:913-918`), which respawns. **Correction (2026-12-30) to idea 2026-12-05:** limit detection is not Claude-only; `detect_rate_limit` and `status_429` (`src/stream.rs:541-553`) read every provider's error event, and agy's own usage-limit wording already pauses (`an_agy_usage_limit_keeps_the_reset_its_rate_limit_event_named`). The miss is this one message's wording.

**Change (proposed 2026-12-30).** `detect_rate_limit` also names `quota reached`, `quota exceeded` and `resource_exhausted`, and reads a `Resets in XhYmZs` duration in the message as `resets_at`. The worker then takes the existing `settle_limited` path: no respawn, `paused: quota reached — spawning resumes at <time>` (`src/quota.rs:140-174`). Whether a reset days away should block instead of pausing is OPEN-2.

**Accepted cost.** A phrase list grows by three; a test or log line that prints "quota exceeded" inside a worker's *result text* would now pause the run. `fail` sees only the provider's error message, not tool output, so that exposure is the same one `usage limit` already carries.

**Acceptance.** `detect_rate_limit("Individual quota reached. … Resets in 81h20m23s.", None)` returns a rejection whose `resets_at` is now + 292,823 s; parsing the PRD-038 agy result line gives a `Limit` with that `until`; `compile error` and `src/lib.rs:429:10` stay not-limits.

## 8. FR-5 — The store's retro row is rewritten on every push

**Today.** `ship` upserts the `retros` row once (`src/closeout.rs:1495`, `retro_row` at `:1523-1545`); every later push runs `refresh_numbers` (`:1697`, `:1725-1752`), which rewrites `## Numbers` but not the row. CI fix workers start after ship, so their `ci_cycles` and tokens never reach the row: 5 of 201 rows in the store are short of their run's `ci_fix_committed` count. Readers are `factory retro` (`src/cli/retro.rs:61`) and the learn sync.

**Change (proposed 2026-12-30, pending OPEN-3).** `refresh_numbers` calls `retro_row` with a fresh `report::compute` before it writes the Numbers. A compute failure is said and the push goes on, as the refresh already does.

**Accepted cost.** One more upsert per push. `upsert_retro` overwrites every column but `score` on conflict (`src/db.rs:1259-1280`) and `retro_row` stamps `shipped_at` with today, so the refresh must carry the stored row's `shipped_at` forward, or a CI round a day later moves the ship date.

**Acceptance.** A run shipped with `ci_cycles 0`, then given one `ci_fix_committed` event and pushed, reads `ci_cycles 1` from `db.retro(repo, feature)`.

## 9. Decisions log

- **OPEN-1** — Should a red hidden behind an echoed `$?` count? 207 of 373 Claude worker gate rows since 2026-12-01 run `…; echo "exit=$?"` without re-exiting, so the Bash call returns 0 whatever the gate did; scanning those workers' gate-like Bash results, 55 echo a nonzero exit (`exit=1`, `EXIT=2`, `rc=1`). Options: **(a, recommended)** `is_red` also reads an `exit=N`, `EXIT=N` or `rc=N` token with N ≠ 0 in the result head. Cheap, no skill edit, but heuristic: a test that prints `exit=1` as data reads red. **(b)** The builder contract asks the worker to keep the status (`; exit $rc`). Edits `skills/_shared/`, so a version bump, a relock, `mods/cockpit/tests/cockpit.test.tsx` in `authorized_tests`, a collision with 048, and workers still drift. **(c)** Leave it: `worker_gate_red` stays a floor.
- **OPEN-2** — When an agy quota resets days away, pause or block? Options: **(a, recommended)** pause, as FR-4 does through the existing `settle_limited`: the run says `paused: quota reached — spawning resumes at <date>`, never respawns, and the owner can stop it and switch providers with `factory setup workers`. No new mechanism. **(b)** Past some horizon (say 6 h), open a block naming the cause, the reset and `factory setup workers`. The idea asked for this; it costs a new branch in the limit path and a threshold nobody has measured. Evidence: one day, two runs, 2026-12-05.
- **OPEN-3** — Should FR-5 also recompute lines changed and the leaks figures on push? The idea asked for both. **Recommended: no**, the row only. Each push would rerun `retro::changed_lines` and `leaks::scan` against the base (`src/closeout.rs:1467-1482`) for the `(this run)` row of `Compared with`, and no run has been shown to mislead with it. Evidence for the row: 5 stale rows of 201. Evidence for lines and leaks: none.
- **OPEN-4** — FR-1 minutes: wall clock or summed `result` durations? **Recommended: wall clock**: it is what the phase cost the run, and it corrects history without a rewrite. Summed durations read 3.6 minutes for #59's 17.5-minute polish, because the time spent waiting on background subagents sits in no `result`.

## 10. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml; `factory docs gate` prints it)*
**Surface**: CLI: `factory report`, the retro's `## Numbers`, the run's pause line.
**Harness**: none; this repo has no UI harness, and every FR is proven below the CLI by a named test.
**Seed state**: none needed; stream fixtures under `tests/fixture/recordings/` and inline JSON lines.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test a_claude_stream_with_several_results_sums_their_usage` and `cargo test polish_minutes_are_the_workers_wall_clock`; then `factory report 138-20261212-ed30` on the owner's store | test transcripts; the report line reading `polish_minutes 17.50` | no |
| FR-2 | run `cargo test an_agy_nonzero_exit_is_a_red_gate_row_with_its_minutes` | test transcript | no |
| FR-3 | run `cargo test the_retro_numbers_print_the_inner_loop` | test transcript with the written `Inner loop:` line | no |
| FR-4 | run `cargo test an_agy_quota_reached_pauses_until_its_reset` | test transcript | no |
| FR-5 | run `cargo test a_push_after_a_ci_round_rewrites_the_retro_row` | test transcript | no |

## 11. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 12. Non-goals

- **The gate-transcript cap.** Built by PRD-033 (§3).
- **How the builder contract tells a worker to run the inner loop.** Skill text, 048's ground; touched here only if OPEN-1 picks (b).
- **Not handled: `timeout`, `nice` or `env -u` around `factory docs gate --run`** (idea 2026-12-22). Accepted 2026-12-30: across all 1,724 worker streams on disk no worker ran a wrapped `factory docs gate --run`; the only hits are the idea's own text quoted back. Revisit if a retro shows a wrapped call missing from the worker gate rows.
- **Not handled: a hand-edited inner command** (PRD-023's `-q` and subshell). Accepted 2026-12-30: matching variants of the declared command needs a parser, not a literal, and no run since PRD-023 has been shown to lose rows this way. Revisit if FR-3's line reads 0 runs on a run whose slices report inner-loop runs.
- **Not handled: a deliberate red counted as red** (idea 2026-11-23's flag). Accepted 2026-12-30: a TDD red step runs a targeted test, which the classifier does not call a gate run; no run has been shown to count one. Revisit if a retro's red count includes a planned red.
- **Not handled: rewriting old worker gate rows.** Accepted 2026-12-30: `--recount` rewrites tokens and tool calls but not `gates` rows; agy reds before FR-2 stay green in history. Revisit if a cross-run red trend is needed.
- **Not handled: cursor gate-run minutes.** Accepted 2026-12-30: this recon found no per-tool duration in cursor's stream, and no cursor worker of any role has run since 2026-12-05. Revisit if cursor builds again.
- **Not handled: the size of the `log` pack section** (up to 69,449 chars on polish, 63,619 on checkpoint). Accepted 2026-12-30: a measurement, no reported pain. Revisit if a reflect scar names it.

## 13. Verification notes

Checked on branch `drafts/2026-12-30`, 2026-12-30, against the code and the owner's `factory.db` (read-only). **Re-verify at slice entry.**

- `src/stream.rs:393-407` — the Claude `Result` arm overwrites `usage` (`:396`) and `duration_ms` (`:399`); `num_turns` counts own message ids, so it is already whole.
- `src/stream.rs:326-336` — own assistant messages feed only context and turn counts, not usage: the `result` is the only token source for Claude.
- `src/db.rs:741-772` — `finish_worker` stores `summary.usage` and `summary.duration_ms`; `ended_at` is the driver's clock at exit, `started_at` the spawn.
- `src/cli/report.rs:551-558` — `minutes(roles)` sums `duration_ms`; `:587` `polish_minutes`; `:628-629` worker gate counts; `:719` the quality line.
- `src/retro.rs:110` — role table minutes read `duration_ms`; `:153-221` `numbers` has no inner-loop line.
- `src/quota.rs:89-103` — the budget sums the same token columns.
- `src/cli/report.rs:814-910` — `--recount` re-parses streams and calls `update_worker_usage`, so FR-1's token fix flows into it; it does not touch `duration_ms` or `gates` rows.
- `src/metrics.rs:195-210` — `is_red` literals: `FAIL` at line start, `Exit code N`; `:581-610` worker gate rows; `:213-227` minutes need `ts`.
- `src/metrics.rs:109-151` — `bash_kind` substring-matches the declared gate and inner commands; `is_gate_run` skips `env`, `time` and assignments only.
- `src/stream.rs:709-753` — normalizer `tool()` and `tool_result()` never set `ts` or `result_ts`; `:1029-1044` the agy tool step ignores `duration_seconds`.
- `src/stream.rs:514-538`, `:767-785`, `:1080-1089` — agy error message to `detect_rate_limit`; no quota phrase, no `Resets in` parsing.
- `src/scheduler.rs:913-918` — `Limit::from` picks `settle_limited` over `settle_dead`; `src/quota.rs:140-174` pause with the literal.
- `src/pack.rs:120-122`, `:958-1000` — PRD-033's caps are live on all three gate sections.
- `src/closeout.rs:1467-1495`, `:1523-1545`, `:1725-1752` — ship computes lines, leaks and the retro row once; the push refresh rewrites only `## Numbers`.
- Store: run `138-20261212-ed30` polish `duration_ms` 16,815, wall 17.5 min, 3 `result` events; 4 `Command exited with code 1` among its 14 stored-green worker gate rows.
- Store: no existing test asserts a behaviour an FR changes, so no `authorized_tests`. `red_comes_from_is_error_fail_or_a_nonzero_exit`, `only_an_error_naming_a_limit_is_a_rate_limit` and `tests/loop.rs` (single-result `duration_ms` 3710) keep passing as written.
