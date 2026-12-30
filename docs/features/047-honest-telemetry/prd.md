---
number: 047
slug: honest-telemetry
title: "Telemetry that counts what ran"
# type: feature | bugfix | enhancement | refactor
type: bugfix
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Agreed pending the final read; all four OPENs settled 2026-12-30. Worker tokens sum every Claude `result` segment and worker minutes are wall clock (FR-1); a gate run is red on agy's `Command exited with code N` or an echoed `exit=N`/`EXIT=N`/`rc=N`, and agy gate rows carry minutes (FR-2); the retro prints an `Inner loop:` line (FR-3); an agy `quota reached` pauses the run naming its cause until the reset (FR-4); every push rewrites the store's `retros` row (FR-5, row only).
  The gate-transcript cap the first idea asked for is already built (PRD-033).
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
- **A red hidden behind an echoed `$?`.** 207 of 373 Claude worker gate rows since 2026-12-01 run `…; echo "exit=$?"` without re-exiting, so the Bash call returns 0 whatever the gate did; scanning those workers' gate-like Bash results, 55 echo a nonzero exit (`exit=1`, `EXIT=2`, `rc=1`), all stored green.
- **An agy quota is a dead worker** (idea 2026-12-05). PRD-038's run `038-20261205-4db8` lost four builders to `Individual quota reached … Resets in 81h20m23s`, respawned each doomed worker once, and blocked twice on "two workers died" with no cause; `117-20261205-2522` (prokeycloud-go) hit the same quota the same day. The phrase matches none of `detect_rate_limit`'s words (`src/stream.rs:514-538`).
- **PRD-023's retro could not cost its inner loop** (idea 2026-11-23). The run has 0 worker `gates` rows: its builder ran `(cargo fmt && cargo clippy --all-targets -q -- -D warnings && cargo test -q) > log; echo "exit=$?"`, which the substring match in `bash_kind` (`src/metrics.rs:121-127`) misses (the `-q` the worker added), and whose `echo` hides any red. The rows the classifier does catch are never printed: the retro's `## Numbers` shows `worker_gate_red` and nothing of the inner loop's runs or minutes.

**Improvements:**

- The store's `retros` row is written once at ship (idea 2026-11-05); 5 of 201 rows carry a `ci_cycles` lower than the run's `ci_fix_committed` events, the latest from 2026-11-18.

**Deliberately left alone:** the gate-transcript cap (built, §3), the `timeout`/`nice` wrappers (never seen, §12), a backgrounded gate run's verdict (§12), and how the builder contract tells a worker to run the inner loop (048's ground).

## 2. Blast radius

- **Every run's numbers move once FR-1 lands.** Tokens move up for any Claude worker whose stream has several `result` events (94 streams on disk). Minutes move for every worker, because they become wall clock: Claude workers that waited on background subagents move most; agy and cursor rows already store a `duration_ms` and move by their spawn overhead; codex and opencode set no `duration_ms` at all (`src/stream.rs:837-847`, `:1132-1144`), so their minutes move up from 0 (the store holds no codex or opencode worker yet). `factory report <run>` reads the new figures at once. A retro's `## Numbers` moves the next time a push or `factory retro <run>` rewrites it. The store's `retros` row of a feature shipped before FR-1 keeps its ship-time figures, and `factory docs retro` prints those (§12). `factory report <run> --recount` re-reads the streams and rewrites own tokens (`src/cli/report.rs:872`, `update_worker_usage`), so old runs' tokens can be corrected by hand. In `Compared with`, the earlier retros' rows are copied from their files, not recounted (`src/retro.rs:224-225`): for a while a new run compares against under-counted old ones. Accepted; the Numbers section says what it reads. *Corrected 2026-12-30 (adversarial pass): an earlier draft said only Claude workers with subagents move, and that the `(this run)` row copies earlier retros' figures. In fact codex and opencode minutes move from 0 too, and the `(this run)` row is computed fresh (`compare_row`, `src/retro.rs:126-150`); the earlier rows are the copies.*
- **The run budget bites sooner.** `budget_weighted_tokens` is compared against the summed `workers` columns (`src/quota.rs:121-134`); a run that fit under its budget only because polish's first segments were dropped now parks at `Hold::Budget`. No budget was raised to fit the wrong figures, so this is the budget working.
- **The pause line's text changes for a quota only.** A limit named by `quota reached` or `quota exceeded` prints `quota reached` where it would print `rejected`; every other limit keeps `rejected`, so `tests/quota.rs`'s `paused["literal"] == "rejected"` assertions and `stream.rs`'s per-provider `Some("rejected")` assertion stay as written (FR-4).
- **`factory report --json` keys are unchanged.** FR-3 adds a line to the retro's `## Numbers`, not a report key; the key order `tests/metrics.rs::report_prints_the_retro_keys_then_the_run_keys` pins stays.
- **Collisions with the drafts written alongside this one (043-048).** FR-5's `refresh_numbers` edit and FR-1/FR-2's `src/metrics.rs`, `src/stream.rs`, `src/cli/report.rs`, `src/retro.rs` and `src/quota.rs` edits collide with no live FR of another draft. 046's only FR touches `src/docs/preflight.rs` (046 §2); its OPEN-3 (ship blocks on a leaks hit, recommended "leave out") would edit ship's leaks scan in `src/closeout.rs`, and 046 already sequences it after this PRD. 045 would edit `src/metrics.rs` (`final` in `GateCmds`) only through its OPEN-4, which its §Non-goals leaves out. 044 hands this PRD the backgrounded-gate miscount (044 §2); it is a `Not handled:` line here (§12). 043 and 045 list this PRD as editing `src/pack.rs` (and 043 `assets/pr-body.md`); it edits neither (§3). OPEN-1's option (b) would have edited `skills/_shared/` (048's ground); (a) was chosen. *Corrected 2026-12-30 (adversarial pass): an earlier draft said 046 also edits `refresh_numbers` and that `src/metrics.rs` belonged to no other draft; neither held as written.*

## 3. Correction: the gate-transcript cap is already built

The idea this PRD was scaffolded from (2026-11-29) asked for a character budget and per-line truncation on `gate_transcript` and `gate_failure`. **Correction (2026-12-30): PRD-033 built both the day the idea was filed** (`706f9cf`, 2026-11-29, PR #35). `src/pack.rs:120-122` sets `TAIL_LINES` 200, `GATE_TAIL_MAX_CHARS` 16,000 and `GATE_TAIL_MAX_LINE_CHARS` 400, and `tail_capped` (`src/pack.rs:958-1000`) is what all three gate sections call (`:435-440`, `:673-678`, `:899-904`); plain `tail` is no longer on a gate path. The store agrees: before 2026-11-30, 459 checkpoint and fix gate sections averaged 51,345 chars, max 166,255, 175 of them over 50k; since then, 222 sections average 9,813, max 16,577, none over 50k. Nothing to build; this PRD does not touch `src/pack.rs`. The largest pack section today is `log` (polish max 69,449 chars, checkpoint 63,619), a different section with no reported pain: §12.

## 4. FR-1 — A worker's tokens and minutes count its whole session

**Today.** The Claude normalizer overwrites on every `result` event: `s.usage = r.usage.clone()` (`src/stream.rs:396`) and `s.duration_ms = r.duration_ms` (`:399`). A worker that waits on background subagents gets one `result` per resume, each with that segment's own `usage` and `duration_ms` (checked on `138-20261212-ed30`'s polish: 21,061 + 109 + 1,674 output tokens; only 1,674 stored). `finish_worker` writes `summary.usage` and `summary.duration_ms` as they stand (`src/db.rs:741-772`). The report sums `duration_ms` per role (`src/cli/report.rs:551-558`), the retro's role table does the same (`src/retro.rs:110`), and `quota::weighted_sum` sums the token columns (`src/quota.rs:89-103`). `total_cost_usd` and `modelUsage` carry the same session-wide figure in all three of that polish's results (13.155 USD, 140,565 output tokens counting subagents), so reading the last one loses nothing against any other; FR-1 leaves cost alone. *Corrected 2026-12-30: an earlier draft called those two "cumulative in each result"; the three results carry identical values although segments 2 and 3 used tokens, so whether they include the later segments is unknown.* Cursor and agy take their usage and duration from the final `result` event (cursor `src/stream.rs:953-958`, agy `:1061-1079`). *Corrected 2026-12-30 (adversarial pass): an earlier draft said every other normalizer reads one final event; codex and opencode sum usage per turn through `step()` (`:837-847`, `:1132-1144`) and set no `duration_ms`.*

**Change (decided 2026-12-30).**
1. The Claude normalizer adds each `result`'s `usage` to the summary (`add_usage`, `src/stream.rs:582-596`) instead of replacing it; `num_turns`, `cost_usd`, `model_usage`, `terminal_reason` and the status text keep reading the last one.
2. Worker minutes are wall clock (OPEN-4): one helper, called by the report's `minutes(roles)` (`build_minutes`, `polish_minutes`) and the retro's `role_rows` (`minutes` column), reads `ended_at - started_at` (both RFC 3339, stored for every finished worker), falling back to `duration_ms` when `ended_at` is null or either timestamp does not parse. `duration_ms` stays the provider's figure.

**Accepted cost.** Wall clock counts spawn and exit overhead: on single-result workers it reads 0.01-0.06 minutes above `duration_ms` (store, 2026-12-30). It also counts the minutes a polish waits on its own background subagents, which is the point: the phase occupied the run that long. The correction is immediate only where minutes are recomputed from the store: `factory report`, and a retro's `## Numbers` when next rewritten. *Corrected 2026-12-30 (adversarial pass): an earlier draft said "history is corrected the moment this ships, with no rewrite". That holds for `factory report`; the store's `retros` row freezes `build_minutes` and `polish_minutes` at ship (`src/closeout.rs:1538-1539`), `factory docs retro` prints them (`src/docs/retro.rs:60-90`), and FR-5 rewrites a row only when its run pushes again, so rows of features shipped before FR-1 keep their `duration_ms` minutes (§12).* Tokens for old runs stay wrong until someone runs `--recount`; the PRD does not rewrite history in bulk.

**Acceptance.** A Claude stream with three `result` events stores the sum of their `usage` fields (input, cache write, cache read, output, thinking), and keeps the last one's `num_turns` and `cost_usd`. A finished run whose polish worker row has `started_at` `…T18:53:39Z`, `ended_at` `…T19:11:09Z` and `duration_ms` 16,815 makes `factory report <run>` print `polish_minutes: 17.50`; the same row with `ended_at` null prints `polish_minutes: 0.28`. The retro's role table's polish row then reads `18` in its `minutes` cell (whole minutes, `src/retro.rs:77`) where it read `0`.

## 5. FR-2 — A gate run's red is read from every provider's exit text, and agy gate rows carry minutes

**Today.** `is_red` (`src/metrics.rs:195-210`) is red on `result_error`, a line starting `FAIL`, or `Exit code N` with N ≠ 0, read from `result_head`, the first 4,096 chars of the result (`RESULT_HEAD`, `src/stream.rs:203`). The agy normalizer sets `result_error` only for an `ERROR` step or an `error` object (`src/stream.rs:1036-1044`), and agy writes a nonzero shell exit as the output text `Command exited with code 1.` on a `DONE` step, so `record_exit` (`src/metrics.rs:564-611`) stores it green. A Claude worker that runs the gate as `…; echo "exit=$?"` gets a Bash result of 0 and an `exit=1` line, also stored green (§1). Every non-Claude normalizer leaves `ts` and `result_ts` unset (`src/stream.rs:709-753`), so `metrics::minutes` (`:213-227`), which reads only those timestamps, returns 0: all 314 agy and 69 cursor worker gate rows since 2026-12-01 store 0 minutes. Agy's `DONE` tool step carries `duration_seconds`. A real step, from run 138 (output cut):

```
{"event":"step_update","step_update":{"conversation_id":"…","step_index":…,"state":"DONE","step_type":"tool","tool_name":"run_command","duration_seconds":84.168825175,"tool_info":{"name":"run_command","parameters":{"CommandLine":"…"},"output":"Duration: 1m24s\nCommand exited with code 0.\n\nCommand output:\n…"}}}
```

**Where the exit text sits (checked 2026-12-30, adversarial pass).** Across all 5,369 agy `run_command` results on disk, `Command exited with code N` starts within the first 364 chars (after an optional `Duration: …` line, or a truncation notice that agy writes before the preview). Across 761 Claude Bash results that echo a nonzero `exit=`/`EXIT=`/`rc=` token, 759 have it within the first 4,096 chars. So the head `is_red` already reads is enough; FR-2 does not read the tail.

**Change (decided 2026-12-30).**
1. `is_red` also reads as red a line holding `Command exited with code N` with N ≠ 0.
2. `is_red` also reads as red an `exit=N`, `EXIT=N` or `rc=N` token with N ≠ 0 (OPEN-1 (a)): the key starts the line or follows a character that is not a letter, digit or `_`, and is followed directly by `=` and an integer. `exit=0`, `rc=0`, `myexit=1` and `rc=x` stay green.
3. `ToolUse` (`src/stream.rs:190-201`) gains `duration_ms: Option<u64>` (an integer: `ToolUse` derives `Eq`). The agy normalizer sets it from a `DONE` or `ERROR` tool step's `duration_seconds`. `metrics::minutes` returns `duration_ms / 60,000` when it is set, and reads the timestamps as today otherwise.

Cursor's stream has no per-tool duration this recon found; its rows keep 0 minutes (§12).

**Accepted cost.** Two more literals to keep in step with providers' wording; the existing `Exit code` literal has the same exposure. The `exit=N` token is a heuristic: a gate that prints `rc=1` as data reads red. Worker gate rows already in the store stay as they are: `--recount` rewrites tool calls but not `gates` rows (`src/cli/report.rs:866-879`), §12.

**Acceptance.** An agy stream whose inner-loop `run_command` step, shaped as above, has `duration_seconds` 84.0 and output `Duration: 1m24s\nCommand exited with code 1.\n…` stores one worker `gates` row with `red = 1` and `minutes` 1.4 (±0.01); the same step with `code 0` stores `red = 0`. A Bash result head `…\nexit=1\n`, `EXIT=2` or `gate rc=1` is red; `exit=0`, `myexit=1` and `rc=x` are not. The existing cases in `red_comes_from_is_error_fail_or_a_nonzero_exit` keep their results.

## 6. FR-3 — The retro's Numbers print the inner loop

**Today.** Each worker Bash call classified `RunGate` already becomes a `gates` row with `source = 'worker'`, its red and its minutes (`src/metrics.rs:581-610`, built in PRD-001). **Correction (2026-12-30) to idea 2026-11-23:** the store has had per-run inner-loop records all along, so no new `inner_run` event is needed. What is missing is the reading: `report::compute` counts `worker_gate_runs` and `worker_gate_red` (`src/cli/report.rs:628-629`), the quality line prints only `worker_gate_red` (`:719`), and `retro::numbers` (`src/retro.rs:153-221`) prints no runs or minutes. PRD-023's empty row came from the classifier missing a hand-edited inner command, not from a missing event (§1).

**Change (decided 2026-12-30).** `retro::numbers` writes one line after the quality line, separated from it and from `Pack (build):` by a blank line, from the run's worker `gates` rows, each counted under its worker's role (`gates.worker_id` → `workers.role`):

- with rows: `Inner loop: N runs, R red, M min (role n, …)`. `M` is the rows' summed minutes to one decimal, or `—` when every row's minutes is 0. The breakdown lists roles in `ROLE_ORDER` (`build, merge, fix, checkpoint, polish`, `src/cli/report.rs:459`), then any other role by name, as `Workers::text` does (`:462-477`), and leaves out a role with no rows, so the counts always sum to `N`.
- with no rows: `Inner loop: 0 runs`.

**Accepted cost.** The line counts what the classifier recognises, so a run whose workers hand-edit the inner command reads low, as PRD-023's would, and a backgrounded gate counts as one green run (§12). It reads after FR-2, or agy runs print `0 red, — min`.

**Acceptance.** In a finished run's retro `## Numbers`: four worker gate rows from build workers (one red, 3.0 minutes in all) write `Inner loop: 4 runs, 1 red, 3.0 min (build 4)`; three build rows and one fix row write `(build 3, fix 1)`; two build rows with 0 minutes each write `Inner loop: 2 runs, 0 red, — min (build 2)`; a run with none writes `Inner loop: 0 runs`.

## 7. FR-4 — An agy quota is a limit, not a dead worker

**Today.** The agy normalizer turns a result with `status: ERROR` into `fail(msg)` (`src/stream.rs:1080-1089`), and `fail` asks `detect_rate_limit(msg, resets_at(event))` (`:767-785`). The PRD-038 result line, verbatim from `038-20261205-4db8` (worker `5e1a80fa`, the last of its 4 lines):

```
{"event":"result","result":{"conversation_id":"7cae845d-cb3d-4bf8-932a-2ac25cfb2364","status":"ERROR","response":"","error":"Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 81h11m42s.","duration_seconds":0,"num_turns":1,"usage":{"input_tokens":0,"output_tokens":0,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0},"finished_reason":"error"}}
```

None of `rate limit`, `usage limit`, `too many requests` or a bare `429` is in the message (`:514-538`), and the event carries no `resets_at` field (`:555-563`). The `429` and `RESOURCE_EXHAUSTED` sit only in the `AGY_ERROR` line on stderr, which the driver does not parse. So `Limit::from` is `None` (`src/quota.rs:38-67`) and the scheduler takes `settle_dead` (`src/scheduler.rs:913-918`), which respawns. When a limit is detected, its text is fixed: `detect_rate_limit` sets the status `"rejected"` (`src/stream.rs:533-534`), `Limit::from` uses that status as the literal (`src/quota.rs:39-48`), `pause` prints `paused: {literal} — spawning resumes at {time}` (`:165-171`), and `settle_limited` prints `hit a usage limit ({literal})` (`src/scheduler.rs:1946`). **Correction (2026-12-30) to idea 2026-12-05:** limit detection is not Claude-only; `detect_rate_limit` and `status_429` (`src/stream.rs:541-553`) read every provider's error event, and agy's own usage-limit wording already pauses (`an_agy_usage_limit_keeps_the_reset_its_rate_limit_event_named`). The miss is this one message's wording.

**Change (decided 2026-12-30).**
1. `detect_rate_limit` also names `quota reached`, `quota exceeded` and `resource_exhausted`.
2. Its status is `"quota reached"` when the message names `quota reached` or `quota exceeded`, and `"rejected"` for every other match, as today. That status is the literal, so the run prints `paused: quota reached — spawning resumes at <time>` and `slice NN: worker <id> hit a usage limit (quota reached) — …`, and the `run_paused` event's `literal` is `quota reached`.
3. A `Resets in` duration in the message (`XhYmZs`, any part optional, e.g. `81h11m42s`, `20m`, `45s`) becomes `resets_at` = now + that many seconds, read by a pure parser of the message; a `resets_at` field on the event still wins (`fail`, `:775`).
4. The worker then takes the existing `settle_limited` path (`src/scheduler.rs:1918`): no respawn, and the run pauses until the reset however far away it is (OPEN-2 (a)). The owner can stop the run and switch providers with `factory setup workers`.

**Accepted cost.** A phrase list grows by three. A worker's own text reaches `fail` when the provider marks the result an error: agy falls back to `/response` when `/error` is empty (`src/stream.rs:1084`), and cursor passes its `result` text (`:960-965`). So a failing worker whose result text says "quota exceeded" would pause the run instead of dying; `usage limit` and `rate limit` carry the same exposure today. A run paused 81 h sits idle until the owner acts; a block naming the cause was the alternative (OPEN-2 (b)) and lost.

*Corrected 2026-12-30 (adversarial pass): an earlier draft promised the `paused: quota reached …` line with no step that produced it (the existing path prints `paused: rejected …`), and said `fail` sees only the provider's error, not the worker's text. Step 2 and the paragraph above replace both.*

**Acceptance.** The parser reads `Resets in 81h20m23s.` as 292,823 s and `Resets in 81h11m42s.` as 292,302 s. `detect_rate_limit("Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 81h20m23s. (response may be truncated)", None)` returns status `quota reached` with `resets_at` within [t0 + 292,823, t1 + 292,823], t0 and t1 being the clock read before and after the call. Parsing the fixture `tests/fixture/recordings/agy-quota-reached-038.jsonl` (worker `5e1a80fa`'s 4-line stream, copied verbatim) gives `Limit { literal: "quota reached", until }` with `until` within the same tolerance of now + 292,302; `quota::pause` on a temp run with that limit prints a line starting `paused: quota reached — spawning resumes at `. `compile error` and `src/lib.rs:429:10` stay not-limits, and the agy fixture `RESOURCE_EXHAUSTED (429)` keeps status `rejected`.

## 8. FR-5 — The store's retro row is rewritten on every push

**Today.** `ship` upserts the `retros` row once (`src/closeout.rs:1495`, `retro_row` at `:1523-1545`); every later push runs `refresh_numbers` (`:1697`, `:1725-1752`), which rewrites `## Numbers` but not the row. CI fix workers start after ship, so their `ci_cycles` and tokens never reach the row: 5 of 201 rows in the store are short of their run's `ci_fix_committed` count. The reader that shows those columns is `factory docs retro <NNN>` (`src/docs/retro.rs:34-37`, `:60-90`), which prints every column. *Corrected 2026-12-30 (adversarial pass): an earlier draft named `factory retro` and the learn sync as the readers; `factory retro` reads only `score` from the row (`src/cli/retro.rs:59-67`) and the learn sync only `SELECT DISTINCT repo FROM retros` (`src/learn/sync.rs:491`).*

**Change (decided 2026-12-30; OPEN-3: the row only).** `refresh_numbers` calls `retro_row` with a fresh `report::compute` before it writes the Numbers, carrying the stored row's `shipped_at` forward. A compute or upsert failure is said (`push: no retro row written — {e}`) and the push goes on, as the refresh already does. Lines changed and the leaks figures stay ship-time (§12).

**Accepted cost.** One more upsert per push. `upsert_retro` overwrites every column but `score` on conflict (`src/db.rs:1259-1280`) and `retro_row` stamps `shipped_at` with today, which is why the refresh carries the stored date: otherwise a CI round a day later moves the ship date.

**Acceptance.** A run shipped with `ci_cycles 0` and `shipped_at` D, then given one `ci_fix_committed` event and pushed, reads `ci_cycles 1` and `shipped_at` D from `db.retro(repo, feature)`, with its `score` unchanged.

## 9. Decisions log

- ~~**OPEN-1** — Should a red hidden behind an echoed `$?` count?~~ Settled 2026-12-30: (a), `is_red` also reads an `exit=N`, `EXIT=N` or `rc=N` token with N ≠ 0 in the result head; folded into FR-2. Lost: (b) a builder-contract line (a skill edit, a version bump, 048's ground, and workers still drift) and (c) leaving `worker_gate_red` a floor.
- ~~**OPEN-2** — When an agy quota resets days away, pause or block?~~ Settled 2026-12-30: (a) pause, through the existing `settle_limited`, with the pause line naming `quota reached` (FR-4). Lost: (b) a block past an unmeasured horizon, a new branch in the limit path on one day's evidence.
- ~~**OPEN-3** — Should FR-5 also recompute lines changed and the leaks figures on push?~~ Settled 2026-12-30: the row only; lines and leaks are a `Not handled:` line (§12).
- ~~**OPEN-4** — FR-1 minutes: wall clock or summed `result` durations?~~ Settled 2026-12-30: wall clock (FR-1). Lost: summed durations read 3.6 minutes for #59's 17.5-minute polish, because the wait on background subagents sits in no `result`.

## 10. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml; `factory docs gate` prints it)*
**Surface**: CLI: `factory report`, the retro's `## Numbers`, the store's `retros` row, the run's pause line.
**Harness**: none; this repo has no UI harness, and every FR is proven below the CLI by a named test.
**Seed state**: stream fixtures under `tests/fixture/recordings/` (FR-4 adds `agy-quota-reached-038.jsonl`) and inline JSON lines; the tests build their own store.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test a_claude_stream_with_several_results_sums_their_usage` and `cargo test polish_minutes_are_the_workers_wall_clock` | test transcripts; the report line `polish_minutes: 17.50` from the fixture run | no |
| FR-1 | at review, run `cargo run -- report 138-20261212-ed30` on the owner's store (`~/.local/share/factory/factory.db`; another repo's run, so not reachable from an unattended build) | the line `polish_minutes: 17.50` | yes |
| FR-2 | run `cargo test an_agy_nonzero_exit_is_a_red_gate_row_with_its_minutes` and `cargo test an_echoed_nonzero_exit_token_is_red` | test transcripts | no |
| FR-3 | run `cargo test the_retro_numbers_print_the_inner_loop` | test transcript with the four written `Inner loop:` lines | no |
| FR-4 | run `cargo test an_agy_quota_reached_pauses_naming_its_cause_until_the_reset` | test transcript with the printed `paused: quota reached — …` line | no |
| FR-5 | run `cargo test a_push_after_a_ci_round_rewrites_the_retro_row` | test transcript | no |

## 11. Slices

Three slices, sliced 2026-12-30 from `/deliver`. `factory docs status 047` is the board.

- **01 — Whole-session counts** (FR-1). The Claude `result` arm sums every segment's `usage` (`src/stream.rs`), and one wall-clock helper (`ended_at - started_at`, falling back to `duration_ms`) feeds the report's `build_minutes`/`polish_minutes` (`src/cli/report.rs`) and the retro's role-table `minutes` (`src/retro.rs`).
- **02 — Exit reds and the agy quota** (FR-2, FR-4). `is_red` reads `Command exited with code N` and an `exit=`/`EXIT=`/`rc=` token. Agy tool steps carry `duration_seconds` into the gate row's minutes. `detect_rate_limit` names the quota, reads `Resets in`, and gives the status `quota reached`, so the run pauses through `settle_limited`. Files: `src/stream.rs`, `src/metrics.rs`, a test in `src/quota.rs`, and the new fixture `tests/fixture/recordings/agy-quota-reached-038.jsonl`. The fixture's 4 lines are written into the slice so the builder needs no access to the owner's run dirs. They are verbatim except `init.cwd`, which is rewritten from the owner's lane path to `/work/lane-1`.
- **03 — Retro numbers and the row refresh** (FR-3, FR-5). `retro::numbers` writes the `Inner loop:` line (`src/retro.rs`), and `refresh_numbers` rewrites the `retros` row on every push, keeping the stored `shipped_at` (`src/closeout.rs`).

**Order.** 01 is the spine, built first and alone. It edits `src/stream.rs`, which 02 also edits, and `src/retro.rs`, which 03 also edits. So both depend on it, and each diff stays about its own FRs. 02 and 03 share no file, so they branch off 01 and can build in parallel lanes. FR-3's line reads agy runs correctly only once 02 is in, but its tests build their own `gates` rows, so 03 does not wait on 02. No FR here touches `src/pack.rs` (§3).

**Checkpoints.** `checkpoint_every = 2`: one checkpoint lands after the second slice done (01 plus whichever of 02 and 03 finishes first), and one at the end. Each drives the covered slices' §10 rows, all of them `run` rows proven by named tests, with the full gate.

**Workflow.** One branch (`feat/honest-telemetry`), one PR, one commit per slice, Prove at the checkpoints. No skill is edited, so there is no version bump and no cockpit pin.

**Tests.** Recon found no pre-existing test under a test path that an FR changes. The new tests go in `src/` `#[cfg(test)]` modules, and the one existing helper that must change (`use_` in `src/metrics.rs`, for the new `ToolUse` field) is outside testguard's test paths. So `authorized_tests` stays empty.

**Human QA.** [`qa-guide.md`](qa-guide.md) holds the one Human row (FR-1: `cargo run -- report 138-20261212-ed30` on the owner's store reads `polish_minutes: 17.50`), about 3 minutes at review.

## 12. Non-goals

- **The gate-transcript cap.** Built by PRD-033 (§3).
- **How the builder contract tells a worker to run the inner loop.** Skill text, 048's ground; OPEN-1 chose the `is_red` reading over a contract line.
- **Not handled: `timeout`, `nice` or `env -u` around `factory docs gate --run`** (idea 2026-12-22). Accepted 2026-12-30: across all 1,724 worker streams on disk no worker ran a wrapped `factory docs gate --run`; the only hits are the idea's own text quoted back. Revisit if a retro shows a wrapped call missing from the worker gate rows.
- **Not handled: a hand-edited inner command** (PRD-023's `-q` and subshell). Accepted 2026-12-30: matching variants of the declared command needs a parser, not a literal, and no run since PRD-023 has been shown to lose rows this way. Revisit if FR-3's line reads 0 runs on a run whose slices report inner-loop runs.
- **Not handled: a backgrounded gate run's verdict and minutes** (handed over by PRD-044 §2). Accepted 2026-12-30: the worker gate row comes from the call that starts the run (`src/metrics.rs:581-610`), so a backgrounded run stores green with the start call's seconds; its verdict sits in a later read of its log, which shares no id with the start, and pairing the two is a new mechanism, not a literal. FR-2's `exit=N` token does not reach it, because the start call prints nothing. Seen today, small: 35 backgrounded gate-like Bash calls (matched loosely: `cargo test`, `npm run`, `docs gate`, …) in 18 Claude runs since 2026-12-01. Revisit if PRD-044's FR-3 ships, which makes backgrounding the documented way to run a slow gate.
- **Not handled: a deliberate red counted as red** (idea 2026-11-23's flag). Accepted 2026-12-30: a TDD red step runs a targeted test, which the classifier does not call a gate run; no run has been shown to count one. Revisit if a retro's red count includes a planned red.
- **Not handled: rewriting history in bulk.** Accepted 2026-12-30: `--recount` rewrites tokens and tool calls but not `gates` rows, so agy and echoed reds before FR-2 stay green; the `retros` rows of features shipped before FR-1 keep their ship-time minutes and tokens, and `factory docs retro` prints those. Revisit if a cross-run red or cost trend is needed.
- **Not handled: lines changed and the leaks figures after a CI round** (OPEN-3). Accepted 2026-12-30: each push would rerun `retro::changed_lines` and `leaks::scan` against the base (`src/closeout.rs:1467-1482`) for the `(this run)` row of `Compared with`, and no run has been shown to mislead with it. Revisit if a CI fix visibly changes a run's line count in a comparison someone acted on.
- **Not handled: cursor gate-run minutes.** Accepted 2026-12-30: this recon found no per-tool duration in cursor's stream, and no cursor worker of any role has run since 2026-12-05. Revisit if cursor builds again.
- **Not handled: the size of the `log` pack section** (up to 69,449 chars on polish, 63,619 on checkpoint). Accepted 2026-12-30: a measurement, no reported pain. Revisit if a reflect scar names it.

## 13. Verification notes

Checked on branch `drafts/2026-12-30`, 2026-12-30, against the code, the run dirs under `~/.local/share/factory/runs/` and the owner's `factory.db` (read-only); revised the same day after the adversarial pass. **Re-verify at slice entry.**

- `src/stream.rs:393-407` — the Claude `Result` arm overwrites `usage` (`:396`) and `duration_ms` (`:399`); `num_turns` counts own message ids, so it is already whole. `add_usage` at `:582-596`.
- `src/stream.rs:326-336` — own assistant messages feed only context and turn counts, not usage: the `result` is the only token source for Claude.
- `src/stream.rs:837-847`, `:1132-1144` — codex and opencode sum usage per turn and set no `duration_ms`; cursor `:953-958` and agy `:1061-1079` read the final `result`.
- `src/db.rs:741-772` — `finish_worker` stores `summary.usage` and `summary.duration_ms`; `ended_at` is the driver's clock at exit, `started_at` the spawn; `WorkerRow` carries both (`src/db.rs:276-296`).
- `src/cli/report.rs:551-558` — `minutes(roles)` sums `duration_ms`; `:587` `polish_minutes`; `:628-629` worker gate counts; `:667` prints `polish_minutes: {:.2}`; `:719` the quality line; `:459` `ROLE_ORDER` includes `merge`; `:872` `update_worker_usage` in `--recount`.
- `src/retro.rs:110` — role table minutes read `duration_ms`; `:126-150` `compare_row` computes `(this run)` fresh; `:153-221` `numbers` has no inner-loop line; `:224-225` earlier rows are copied.
- `src/quota.rs:89-103` — the budget sums the same token columns; `:39-48` the limit's literal is the rate-limit status; `:165-171` the pause line.
- `src/metrics.rs:195-210` — `is_red` literals: `FAIL` at line start, `Exit code N`; `:581-610` worker gate rows; `:213-227` minutes need `ts`. `src/stream.rs:190-203` — `ToolUse` derives `Eq`, `RESULT_HEAD` 4,096.
- `src/metrics.rs:109-151` — `bash_kind` substring-matches the declared gate and inner commands; `is_gate_run` skips `env`, `time` and assignments only.
- `src/stream.rs:709-753` — normalizer `tool()` and `tool_result()` never set `ts` or `result_ts`; `:1029-1044` the agy tool step ignores `duration_seconds`.
- `src/stream.rs:514-538`, `:767-785`, `:1080-1089` — agy error message to `detect_rate_limit`; no quota phrase, no `Resets in` parsing; status always `"rejected"` (`:533-534`).
- `src/scheduler.rs:913-918` — `Limit::from` picks `settle_limited` (`:1918`) over `settle_dead`; `:1946` prints the literal.
- `src/closeout.rs:1467-1495`, `:1523-1545`, `:1725-1752` — ship computes lines, leaks and the retro row once; the push refresh rewrites only `## Numbers`.
- `src/docs/retro.rs:34-37`, `:60-90` — `factory docs retro` prints every `retros` column; `src/cli/retro.rs:59-67` reads only `score`; `src/learn/sync.rs:491` reads only `repo`.
- `src/pack.rs:120-122`, `:958-1000` — PRD-033's caps are live on all three gate sections; `706f9cf` is PRD-033 (#35), 2026-11-29.
- Store: run `138-20261212-ed30` polish `started_at` 18:53:39Z, `ended_at` 19:11:09Z, `duration_ms` 16,815; its stream's 3 `result` events carry per-segment `usage` (output 21,061, 109, 1,674) and identical `total_cost_usd`/`modelUsage`; 4 `Command exited with code 1` among its 14 stored-green worker gate rows.
- Streams: agy `Command exited with code N` within the first 364 chars of all 5,369 `run_command` results; Claude nonzero `exit=`/`EXIT=`/`rc=` tokens within the first 4,096 chars in 759 of 761 results. PRD-038's quota streams: 4 workers, `Resets in` 81h11m42s to 81h20m23s.
- Store: `workers.provider` holds agy 273, claude 361, cursor 222 and 1,363 unset rows; no codex or opencode.
- Tests: no existing test asserts a behaviour an FR changes, so no `authorized_tests`. `red_comes_from_is_error_fail_or_a_nonzero_exit`, `only_an_error_naming_a_limit_is_a_rate_limit`, the per-provider `Some("rejected")` assertion in `src/stream.rs`, `tests/quota.rs`'s `literal == "rejected"` assertions, `tests/metrics.rs`'s polish under 0.5 minutes and `tests/loop.rs` (single-result `duration_ms` 3710) keep passing as written.
