# Slice 02 — Sync errors and transactional Cursor repair

**Source**: [`prd.md`](prd.md) → §6 FR-4, §7 FR-5. **Depends on**: 01 (both edit the output paths in `src/cli/learn.rs` and the tests in `tests/learn.rs`)
**Created**: 2026-11-30

**Progress**: Added `SyncError` and `SyncSummary.errors` in `src/learn/sync.rs`, caught per-unit errors in `sync_repo` (`log`, `retro`, `gates`) and `repair_cursor_runs` (`cursor`, still incrementing `cursor_skipped`), sorted feature directory entries for deterministic sync order, and emitted one `learn sync: <repo> <feature|-> <step>: <message>` stderr line per error in both `run_sync` and `run_default` (`src/cli/learn.rs`) while keeping exit code 0. Replaced `unchecked_transaction` in `Db::insert_tool_calls` (`src/db.rs`) with an RAII `Savepoint` (`SAVEPOINT` / `RELEASE SAVEPOINT` / `ROLLBACK TO SAVEPOINT` + `RELEASE SAVEPOINT` on drop) so it nests cleanly inside an open transaction while staying atomic standalone. Refactored `repair_one_cursor_run` (`src/learn/sync.rs`) to read and parse all Cursor worker streams before opening a single `unchecked_transaction()` covering all worker deletes, usage updates, and tool-call inserts. Added `learn_sync_reports_a_failing_feature_and_syncs_the_rest` (`tests/learn.rs`), `insert_tool_calls_nests_inside_an_open_transaction` (`src/db.rs`), `write_sync_errors_formats_feature_and_repo_level_lines` (`src/cli/learn.rs`), and `cursor_repair_failure_keeps_the_original_rows` (`tests/docs_log.rs`). Deliberate reds verified:
- `learn_sync_reports_a_failing_feature_and_syncs_the_rest`: returning early on `sync_feature_log` error failed at `v["log_entries"]` (`left: Some(0)`, `right: Some(1)` — `002` unsynced).
- `db::tests::insert_tool_calls_nests_inside_an_open_transaction`: reverting `insert_tool_calls` to `unchecked_transaction()` failed on nested `BEGIN` (`cannot start a transaction within a transaction`).
- `cursor_repair_failure_keeps_the_original_rows`: removing the transaction in `repair_one_cursor_run` failed `snapshot(&db) == before` with worker 1's rows rewritten to `["Bash", "Read", "Edit"]` and worker 2's row deleted.
Inner loop: 2 runs, 0 red, 1 min (26s + 14s) — caught: nothing (BLOCK-1 Option 3 targeted command: `docs_log` 11/11, `learn` 6/6, `--lib` 538/538 with 4 git-push tests skipped). Deviations: none (targeted inner loop per BLOCK-1 resolution; full gate and Prove rows FR-4, FR-5 run at checkpoint). cp-1 FR-4: cp-1/FR-4/transcript.txt · FR-5: cp-1/FR-5/transcript.txt, cp-1/FR-5/db-readback.txt.

**Slice**: After this slice, `factory learn sync` and `factory learn` survive an error in one feature, one repo step or one Cursor run, report it on stderr and in `--json`, and keep syncing. A failed Cursor repair rolls back its whole run, so no telemetry is lost and the run is retried next sync.

**Highest risk: task 2.** It changes how `insert_tool_calls` opens its transaction. Every worker-end metrics write goes through it (`src/metrics.rs:535`, called from `:546`, `src/cli/report.rs:873` and `src/learn/sync.rs:401`).

## Current code / environment

- **Errors dropped**: `src/learn/sync.rs:51-53`, `if let Err(e) = sync_repo(…) { let _ = e; }`.
- **One error ends a repo**: `sync_repo` (`:58-99`) uses `?` on `sync_feature_log`, `sync_feature_retro` (`:88-91`), `backfill_red_gates` (`:94`) and `repair_cursor_runs` (`:95`).
- **Cursor errors counted, not kept**: `repair_cursor_runs` (`:333-345`) maps `Err(_)` to `skipped += 1`.
- **Malformed log rows are not errors**: `src/docs/log.rs:159`, `numbered()` returns them as `Skipped`. Only IO and database errors reach sync. *Not handled: reporting malformed log rows skipped by the parser* (prd §11). Do not add it.
- **`SyncSummary`**: `src/learn/sync.rs:24-31`, serialized whole by `run_sync` (`src/cli/learn.rs:129-150`) and inside `LearnJson.sync`. `run_default` calls `sync::sync(…)?` (`:241-246`).
- **The repair has no transaction**: `repair_one_cursor_run` (`src/learn/sync.rs:359-411`) reads each stream (`:395-396`), then `delete_worker_tool_calls` (`src/db.rs:989-993`, a bare `DELETE`), `update_worker_usage` (`src/db.rs:777`, a bare `UPDATE`) and `metrics::insert_calls` (`:401`), all per worker. The broken-run selector (`:347-357`) keys on `CompletedAtMs` rows. Once those are deleted and the insert fails, the run is never selected again.
- **Nested BEGIN fails**: `Db::insert_tool_calls` opens `self.conn.unchecked_transaction()` (`src/db.rs:1183-1184`). SQLite refuses `BEGIN` inside an open transaction, so wrapping the repair in another `unchecked_transaction` fails every repair (prd §7, corrected 2026-11-30). The same pattern sits at `src/db.rs:997`, `:1052` and `:1089`, but the repair path does not call those.
- **Existing fixture**: `tests/docs_log.rs:488` (`learn_sync_repairs_historical_cursor_completed_at_ms_rows`) seeds one Cursor worker per broken run, with a stream file on disk.

## Tasks

### 1. Per-unit sync errors, reported and survived — high — blocked by: —
**Source**: §6 FR-4: "An error is caught at the smallest unit that failed: one feature's log, one feature's retro, a repo's gate backfill, or one Cursor run's repair. That unit is skipped, and sync continues with the next one. Each error becomes one entry `{repo, feature (or null), step, message}` in a new `SyncSummary.errors` list. … Each error also prints one stderr line, `learn sync: <repo> <feature|-> <step>: <message>`, from both `factory learn sync` and `factory learn`. Both still exit 0."

`src/learn/sync.rs`, `src/cli/learn.rs`. Add `pub errors: Vec<SyncError>` (with `repo`, `feature: Option<String>`, `step`, `message`) to `SyncSummary`. Inside `sync_repo`, catch each unit's error instead of returning it. Have `repair_cursor_runs` record each `Err` as an error, still counting it in `cursor_skipped`. Keep the outer `sync_repo` error (a `read_dir` failure is already skipped silently) as a repo-level `step` only if it can still fail. The CLI writes one stderr line per error, in both `run_sync` and `run_default`. The exit code stays 0.

**Acceptance:** a new test `learn_sync_reports_a_failing_feature_and_syncs_the_rest` builds a repo with features `001` and `002`, where `001/log.jsonl` is a directory. `factory learn sync --json` exits 0. `002`'s log entries are in the store. stderr has exactly one line starting `learn sync: ` that names the repo, `001` and `log`. The JSON `errors` holds one entry with `step: "log"`. A clean fixture has `errors: []`. It fails, with `002` missing, if `sync_repo` keeps its `?`.

### 2. `insert_tool_calls` nests inside an open transaction — high — blocked by: —
**Source**: §7 FR-5: "SQLite refuses a `BEGIN` inside an open transaction, so the inner write paths this repair calls (`insert_tool_calls` at least) must nest. They switch to a `SAVEPOINT`, which opens a transaction when none is open and nests inside one that is. Every other caller keeps its behaviour."

`src/db.rs:1183`. Replace the `unchecked_transaction` in `insert_tool_calls` with a savepoint. That can be `SAVEPOINT name` / `RELEASE name`, with `ROLLBACK TO name; RELEASE name` on error, through `execute_batch`, or rusqlite's savepoint API if it fits `&self`. Behaviour outside a transaction is unchanged: all rows or none.

**Acceptance:** a unit test in `src/db.rs` `insert_tool_calls_nests_inside_an_open_transaction` opens a transaction, calls `insert_tool_calls`, rolls the outer one back, and asserts zero rows. A second case without an outer transaction commits its rows. Reverting to `unchecked_transaction` makes the first case error on the nested `BEGIN`.

### 3. One transaction per Cursor run repair — high — blocked by: 1, 2
**Source**: §7 FR-5: "All of a run's worker repairs (delete, usage update, reinsert) run in one transaction, committed only when every worker succeeded. Any error rolls back the whole run, which leaves it selectable for the next sync, and reports it through FR-4. Reading the stream files stays outside the transaction, before it starts."

`src/learn/sync.rs:359-411`. Read and parse every Cursor worker's stream first, into a list. Then open the run's transaction and do the delete, usage update and insert per worker. Commit at the end. On any error, roll back and return it, and task 1 reports it with `step: "cursor"`.

**Acceptance:** a new test beside `tests/docs_log.rs:488`, `cursor_repair_failure_keeps_the_original_rows`, seeds a broken run with two ended Cursor workers and their stream files. A trigger (`CREATE TRIGGER … BEFORE INSERT ON tool_calls WHEN NEW.worker_id = <second> BEGIN SELECT RAISE(ABORT, 'injected'); END`) makes the second worker's insert fail. After `factory learn sync --json`, both workers' original `tool_calls` rows, including `CompletedAtMs`, are unchanged. The run still has a `CompletedAtMs` row, so it is selectable again. `errors` has one `cursor` entry. Dropping the trigger and syncing again repairs both workers. It fails, with the first worker's rows rewritten, if the transaction is removed.

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q`. This is the inner loop. The full gate runs at this slice's checkpoint.

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
Rows FR-4 and FR-5 of `prd.md` §9. Run the tests from tasks 1 and 3 and keep their transcripts. For FR-5, also read back the DB rows the test asserts.

**Acceptance:** after the checkpoint, each row has its transcript in Progress.

**Code-review fixes (2026-12-01).**
- `Savepoint::drop` on the outermost savepoint now runs plain `ROLLBACK` when `RELEASE` never committed, so a `SQLITE_BUSY` on commit cannot strand the connection in an open transaction (`src/db.rs`).
- `write_sync_errors` flattens newlines in `repo`, `feature`, `step`, and `message`, keeping one stderr line per error (`src/cli/learn.rs`).
- `cursor_repair_failure_keeps_the_original_rows` asserts AD-1’s `run <run_id>:` prefix and a non-vacuous ` 001 cursor: ` stderr token (`tests/docs_log.rs`).
- `learn_scar_window_is_per_repo_not_global_across_repos` proves the recent-feature window is keyed per repo, not globally (`tests/learn.rs`).
