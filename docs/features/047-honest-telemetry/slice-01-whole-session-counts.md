# Slice 01 — Whole-session counts

**Source**: [`prd.md`](prd.md) → §4 FR-1, §2 Blast radius, §9 OPEN-4, §10 QA plan, §12 Non-goals. **Depends on**: — (the spine: 02 and 03 both edit files this slice edits, `src/stream.rs` and `src/retro.rs`, and build after it)
**Created**: 2026-12-30

**Progress**: Claude `StreamEvent::Result` now sums each result's `usage` via `add_usage` instead of overwriting, leaving `usage` untouched when a result omits it and keeping `num_turns`, `cost_usd`, `duration_ms`, and other result fields as before (`src/stream.rs`); added `report::worker_ms` (`ended_at - started_at` in ms with fallback to `duration_ms`, returning `Option<u64>`) and wired both `report::compute`'s `minutes` closure (`src/cli/report.rs`) and `retro::role_rows` (`src/retro.rs`) to it. Tests added: `a_claude_stream_with_several_results_sums_their_usage` and `polish_minutes_are_the_workers_wall_clock`. Red checks: `red if: a_claude_stream_with_several_results_sums_their_usage — red, reverted`; `red if: polish_minutes_are_the_workers_wall_clock — red, reverted`. Inner loop: 1 run, 0 red, 3.2 min — caught: nothing. Deliberate deviations: none. Prove rows left for checkpoint (FR-1 run row; FR-1 Human row left to `qa-guide.md`).
- Checkpoint 1 · FR-1.1: `cp-1/FR-1.1/a_claude_stream_with_several_results_sums_their_usage.txt` (ok), `cp-1/FR-1.1/polish_minutes_are_the_workers_wall_clock.txt` (ok; asserts `polish_minutes: 17.50`, `0.28` with `ended_at` null, retro minutes `18`)
- Checkpoint 1 · FR-1.2 (Human? = yes, left to `qa-guide.md` for the owner's judgment): `cp-1/FR-1.2/report-138.txt` (`cargo run -- report 138-20261212-ed30` on the owner's store prints `polish_minutes: 17.50`), `cp-1/FR-1.2/store-polish-row.txt` (the stored row: 18:53:39Z to 19:11:09Z = 17.50)

**Slice**: Today a Claude worker that waits on background subagents writes one `result` event per resume, and the parser keeps only the last one's `usage`, so its tokens read about 4.5x low; worker minutes are the provider's `duration_ms`, which leaves out every minute a polish waits on its subagents (#59: `polish_minutes 0.28` for a 17.5-minute polish). After this slice the Claude normalizer sums every `result`'s `usage`, and one helper turns a worker row into wall-clock milliseconds (`ended_at - started_at`, falling back to `duration_ms`) for both `factory report`'s `build_minutes`/`polish_minutes` and the retro's role table `minutes` column. The exit-text reds, agy gate minutes and the agy quota are slice 02. The inner-loop line and the `retros` row refresh are slice 03.

## Current code / environment

- **The overwrite**: `src/stream.rs:393-407`, the Claude `StreamEvent::Result(r)` arm. `s.usage = r.usage.clone();` (`:396`) replaces the summary's usage on every `result`. `s.duration_ms = r.duration_ms;` (`:399`) does the same. `num_turns` (`:398`) is already whole: it is `self.own_turns.len() + self.anonymous_turns`, counted from the worker's own message ids, not read from the result. `model_usage`, `terminal_reason`, `is_error`, `api_error_status`, `permission_denials`, `cost_usd` (`:404`), `session_id`, `result_text` and `status_hint` are read from the last result, and they should stay that way.
- **The adder exists**: `add_usage(into: &mut Usage, u: &Usage)` at `src/stream.rs:582-596` sums input, cache write, cache read, output and thinking (`output_tokens_details.thinking_tokens`), treating `None` as "not named" (`add`, `:575-580`). The codex and opencode normalizers already use it per turn (`step`, `:755-764`). `Summary.usage` is `Option<Usage>` (`:220`).
- **The result is Claude's only token source**: `src/stream.rs:326-336`. Own assistant messages feed only context and turn counts, not usage, so summing results does not double-count anything.
- **Real segment figures** from run `138-20261212-ed30`'s polish (3 results, `duration_ms` 195991, 1631, 16815, `total_cost_usd` 13.15535340000001 in all three, `terminal_reason` `completed`):
  - result 1 `usage`: `{"input_tokens":56,"cache_creation_input_tokens":136923,"cache_read_input_tokens":3375247,"output_tokens":21061,"output_tokens_details":{"thinking_tokens":7534}}`
  - result 2 `usage`: `{"input_tokens":4,"cache_creation_input_tokens":2726,"cache_read_input_tokens":148627,"output_tokens":109,"output_tokens_details":{"thinking_tokens":24}}`
  - result 3 `usage`: `{"input_tokens":6,"cache_creation_input_tokens":4576,"cache_read_input_tokens":305654,"output_tokens":1674,"output_tokens_details":{"thinking_tokens":1184}}`
  - Sums: input 66, cache write 144,225, cache read 3,829,528, output 22,844, thinking 8,742. The real lines also carry `server_tool_use`, `cache_creation`, `iterations` and more. `Usage` ignores unknown keys (`#[serde(default)]`, `src/stream.rs:48-56`), so inline test lines can carry the five fields above.
- **Where minutes are read**: `src/cli/report.rs:552-559`, the `minutes(roles)` closure in `compute`, sums `n(w.duration_ms)` and rounds `ms / 60_000` to 2 places. It feeds `build_minutes: minutes(&["build", "fix"])` (`:586`) and `polish_minutes: minutes(&["polish"])` (`:587`), printed as `polish_minutes: {:.2}` (`:667`). The retro's `role_rows` (`src/retro.rs:100-116`) sets `ms: n(w.duration_ms)` (`:110`), where `n` maps to `Option<u64>`, and `RoleRow::cells` prints `(ms / 60_000).round()` whole minutes, or `—` when `ms` is `None` (`:76-87`). Nothing else in `src/` reads `workers.duration_ms` (checked by grep).
- **The timestamps**: `WorkerRow.started_at: String` and `ended_at: Option<String>` (`src/db.rs:295-296`). The driver writes both with `clock::now_rfc3339()` (`src/clock.rs:39-41`), whole seconds with a `Z`. `clock::from_rfc3339` (`src/clock.rs:75-84`) parses exactly that shape and returns `None` for anything else (`clock.rs:130-131`). That `None` is the PRD's "does not parse" fallback, so it needs no extra parsing.
- **`--recount` picks the sum up for free**: `src/cli/report.rs:866-879` re-parses each ended worker's stream and calls `db.update_worker_usage(w.id, summary)` (`src/db.rs:777`). Once the Result arm sums, a recount rewrites old runs' own tokens with no change there.
- **Tests that keep passing as written** (prd §13): `tests/metrics.rs:307-309` asserts the stub polish's `polish_minutes` is in `0.0..0.5`. The stub returns within a second, the wall clock counts whole seconds, and `finished_run` (`tests/metrics.rs:116-134`) runs on the real clock (no `FACTORY_CLOCK_SCALE`), so it stays under 0.5. `tests/loop.rs:470` asserts a single-result `duration_ms` of 3710. This slice leaves `Summary.duration_ms` alone, so that holds. `tests/closeout.rs:554-575` checks that the `retros` row's minutes match `report --json` within 0.005, and both sides read the same helper. Inline `#[cfg(test)]` modules under `src/` are not test paths to testguard (`src/testguard.rs:101-123`), so no `authorized_tests` entry is needed.
- **Deliberate non-change: cost.** prd §4: "`total_cost_usd` and `modelUsage` carry the same session-wide figure in all three of that polish's results … so reading the last one loses nothing against any other; FR-1 leaves cost alone." Do not sum `cost_usd` or `model_usage`.
- **Deliberate non-change: `duration_ms`.** prd §4 Change 2: "`duration_ms` stays the provider's figure." Keep `s.duration_ms = r.duration_ms` as it is, and keep `finish_worker`'s write of it.
- **Not handled (prd §12), quoted:** "**Not handled: rewriting history in bulk.** Accepted 2026-12-30: `--recount` rewrites tokens and tool calls but not `gates` rows, so agy and echoed reds before FR-2 stay green; the `retros` rows of features shipped before FR-1 keep their ship-time minutes and tokens, and `factory docs retro` prints those. Revisit if a cross-run red or cost trend is needed." Do not add a backfill, a migration or a recount of `retros` rows.
- **No ids in code.** `factory leaks` flags `PRD-NNN`, `FR-n` and `slice N` in comments and strings. Name the behaviour, not the run or the requirement.

## Tasks

### 1. Sum every Claude `result`'s usage — high — blocked by: —
**Where**: `src/stream.rs` (the Claude `Result` arm at `:393-407`, plus a test in the file's `mod tests`).

**Source**: §4 FR-1 Change 1: "The Claude normalizer adds each `result`'s `usage` to the summary (`add_usage`, `src/stream.rs:582-596`) instead of replacing it; `num_turns`, `cost_usd`, `model_usage`, `terminal_reason` and the status text keep reading the last one."

**What and how**: Replace `s.usage = r.usage.clone();` with: when `r.usage` is `Some(u)`, `add_usage(s.usage.get_or_insert_with(Default::default), u)`. Leave every other assignment in the arm as it is.

**The trap**: a `result` with no `usage` must leave the running sum alone, and a stream whose results carry no `usage` at all must keep `Summary.usage == None`, as today. Calling `get_or_insert_with` unconditionally would turn that `None` into an all-`None` `Usage`. And `num_turns` must not be summed from the results' own `num_turns` (32, 1, 2 in the real stream). The arm already computes it from own message ids (`:398`).

**Acceptance:** `a_claude_stream_with_several_results_sums_their_usage`: `stream::parse` on three inline Claude `result` lines carrying the three usages above (plus `total_cost_usd` 13.15535340000001 and `terminal_reason` `completed` on each, and a different `duration_ms` on each) gives `usage` input 66, cache write 144,225, cache read 3,829,528, output 22,844, `thinking()` 8,742. `cost_usd` is 13.15535340000001, `duration_ms` is the last result's (16815), and `num_turns` is the own-turn count (no assistant lines in the input: 0), not 35. A single-result stream still stores exactly that result's usage.

red if: the arm keeps `s.usage = r.usage.clone();`.

### 2. Worker minutes are wall clock — high — blocked by: —
**Where**: `src/cli/report.rs` (a `pub` helper next to `compute`, used by the `minutes` closure at `:552-559`), `src/retro.rs` (`role_rows`, `:110`), and a test in `src/cli/report.rs`'s `mod tests`.

**Source**: §4 FR-1 Change 2: "Worker minutes are wall clock (OPEN-4): one helper, called by the report's `minutes(roles)` (`build_minutes`, `polish_minutes`) and the retro's `role_rows` (`minutes` column), reads `ended_at - started_at` (both RFC 3339, stored for every finished worker), falling back to `duration_ms` when `ended_at` is null or either timestamp does not parse. `duration_ms` stays the provider's figure."

**What and how**: Add one function, e.g. `pub fn worker_ms(w: &WorkerRow) -> Option<u64>`. When `w.ended_at` is `Some` and both it and `w.started_at` parse with `clock::from_rfc3339`, return `Some((end.saturating_sub(start)) * 1000)`. Otherwise return `w.duration_ms` mapped to `u64` (negative to 0, as `n` does). In `compute`, the `minutes` closure sums `worker_ms(w).unwrap_or(0)`. In `role_rows`, `ms: report::worker_ms(w)`. One helper, two callers. Do not copy the logic into `retro.rs`.

**The trap**: `role_rows` keeps `ms` an `Option`, and the role table prints `—` for a role whose workers have neither timestamps nor `duration_ms` (`src/retro.rs:76-87`). So the helper returns `None` there, not `Some(0)`. The report side keeps its `unwrap_or(0)`. And the `retros` row is filled from the same `report::compute` at ship (`retro_row`, `src/closeout.rs:1523-1545`), so it picks up wall clock with no edit there. Do not touch `closeout.rs`: slice 03 edits it.

**Acceptance:** `polish_minutes_are_the_workers_wall_clock`: on a `Run::create` temp run (as `src/quota.rs:231-236` builds one), insert one `polish` worker row with `started_at` `2026-12-12T18:53:39Z`, `ended_at` `2026-12-12T19:11:09Z`, `duration_ms` 16815 (raw SQL, as `src/quota.rs:237-243` inserts workers). `compute(...)?.lines()` holds `polish_minutes: 17.50`, and `crate::retro::numbers(...)`'s role table `| polish |` row reads `18` in its `minutes` cell (6th cell). The same row with `ended_at` NULL prints `polish_minutes: 0.28` and a `minutes` cell of `0`. A row with `started_at` `x` (unparseable) and `ended_at` set also falls back to 0.28.

red if: the `minutes` closure keeps summing `n(w.duration_ms)`.

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
§10 QA plan, FR-1 rows:

- **FR-1, run row**: `run cargo test a_claude_stream_with_several_results_sums_their_usage` and `cargo test polish_minutes_are_the_workers_wall_clock`. Keep both transcripts. The expected line `polish_minutes: 17.50` comes from prd §4's Acceptance (18:53:39Z to 19:11:09Z is 17 min 30 s), not from what the test prints.
- **FR-1, Human row**: the owner runs `cargo run -- report 138-20261212-ed30` on his own store at review. That run belongs to another repo and its store is unreachable from an unattended build. It sits in [`qa-guide.md`](qa-guide.md), and the checkpoint does not drive it.

**Acceptance:** after the checkpoint, the run row's two transcripts are in this slice's Progress, and the Progress names the Human row as left to `qa-guide.md`.

**Code-review fixes (2026-12-30).**
- `report::worker_ms` returned 0 when `ended_at` was earlier than `started_at`: `saturating_sub` gave `Some(0)` before the `duration_ms` fallback. A clock step between spawn and settle would have zeroed a worker's minutes. It now falls back to `duration_ms` when the end is before the start, and `polish_minutes_are_the_workers_wall_clock` covers that case (`0.28`).
