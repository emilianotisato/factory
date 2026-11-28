# Slice 01 — Schema v4, gate failure classifier and polish findings capture

**Source**: [`prd.md`](prd.md) → §2, §4, §5, §7, §10, §12, §13. **Depends on**: — *(spine slice: establishes schema v4 and DB methods once so slices 03–05 never collide on `src/db.rs`)*
**Created**: 2026-11-28

**Progress**: _(written as it lands — what was built, the gate numbers, what a review caught)_
- cp-1/FR-2/fr-2-tests.txt
- cp-1/FR-2/mutation.txt

**Slice**: Upgrades `factory.db` from schema v3 to v4 with the 4 new tables (`findings`, `log_entries`, `retro_steps`, `proposals`), `gates.failure_class`/`failure_sig`, and all DB CRUD helpers needed by downstream slices; adds the deterministic gate failure classifier (`src/learn/classify.rs`) wired into live/cached checkpoint gates and worker gates; and wires polish's optional `<run_dir>/findings.jsonl` output through `Pack::for_polish`, `assets/contract-polish.md`, and `src/closeout.rs`. Leaves Cursor parsing/sync to Slice 03, scar detection to Slice 04, proposal CLI evaluation to Slice 05, and `/reflect` to Slice 02.

**Highest-risk note**: Schema v4 adds 4 tables and bumps `SCHEMA_VERSION`, touching two authorized tests (`tests/metrics.rs:1153` and `tests/run.rs:269-280`) and `src/db.rs:1131`, and `Pack::for_polish` must keep its exact section list unchanged (`src/pack.rs:2152-2165`).

## Current code / environment

- **`src/db.rs:11-149`**: `SCHEMA_VERSION = 3`; `SCHEMA` defines 7 tables (`schema_version`, `runs`, `workers`, `gates`, `events`, `tool_calls`, `retros`); `COLUMNS` (`:115`) is a `[(&str, &str, &str); 33]` array applied via guarded `ALTER TABLE ADD COLUMN` inside `Db::migrate` (`:364-381`). `insert_gate` (`:769-788`) and `gates` (`:790-812`) read/write 11 columns (`GateInsert` `:292`, `GateRow` `:310`). Unit test at `:1131` hardcodes `assert_eq!(db.schema_version().unwrap(), 3);` (note `:1140` `assert_eq!(versions, 3)` stays `3` because the v2 fixture inserts versions 1 and 2 and v4 adds one row: 4).
- **`tests/metrics.rs:1092-1159` & `tests/run.rs:257-281`**: `a_version_2_store_gains_retros_and_reports_the_same` hardcodes `3` at `:1153`; `opening_the_store_twice_applies_the_schema_once` hardcodes the sorted 7-table list at `:269-280`. Both are authorized in `prd.md` frontmatter `authorized_tests`.
- **`src/excerpt.rs:23-145`**: `excerpt::excerpt(bytes, project_patterns)` returns `Vec<Line>` where `Line { text: String, hit: bool }` already handles `project.gate_failure`, structured JSON failures, ANSI red, `^=== \d+\.` tier headings, and `live::redact::tokens`.
- **`src/checkpoint.rs:612-780`**: `gate_once` inserts cached gates at `:634` (with `hit.log` naming the saved log path inside `run.dir()`) and live gates at `:753` (with `log` written at `:684-702` and `oom_cap` detected at `:740-752`). Project patterns load via `crate::docs::project::load(&run.state().repo).ok().flatten().map(|p| p.failure_patterns()).unwrap_or_default()`.
- **`src/metrics.rs:539-577`**: `record_exit` inserts worker-sourced gates at `:562` using `t.result_head`.
- **`src/pack.rs:698-776` & `:2152-2165`**: `Pack::for_polish` writes `CONTRACT_POLISH` inside `# Contract`; `:2152-2165` asserts the exact 9-element polish section list `["branch", "collected", "log", "retro", "pr_body", "contract", "autonomy", "lane_env", "inner_loop"]`. Do NOT add a new top-level `# Findings` section to `Pack::for_polish`; substitute `{findings_path}` inside `CONTRACT_POLISH`.
- **`assets/contract-polish.md:1-33`**: Line 1 currently reads *"you write one file there, the PR body."* Must update to *"you write two files there, the PR body and the findings log"* alongside the `{findings_path}` bullet so the contract does not contradict itself.
- **`src/closeout.rs:345-375`**: Parses `FINDINGS` from `exit.summary.result_text` and calls `run.db().set_run_findings(...)` before `land_here` and `settle`.
- **Deliberate non-changes (`prd.md` §12)**: Do NOT touch `Pack::for_slice*` (`src/pack.rs`), `gate-cache.json` (`src/gatecache.rs`), `gate_transcript` sizing, or `testguard`.
- **Leaks rule (`prd.md` §2)**: `src/learn/*.rs` is NOT in `main`'s `[leaks] allow`; never put literal plan-id strings (`PRD-`, `FR-`, `AD-1`, `BLOCK-1`, `slice-01`) in source or comments in `src/learn/*.rs`.

## Tasks

### 1. Upgrade `src/db.rs` to schema v4 with all Learn Loop tables and DB helpers — high — blocked by: —
**Source**: §4 FR-2, §5 FR-3, §7 FR-5: "Bump `SCHEMA_VERSION` to `4`… Add nullable columns `gates.failure_class TEXT` and `gates.failure_sig TEXT`… add `findings`, `log_entries`, `retro_steps`, `proposals` tables… Add `db.delete_worker_tool_calls(worker_id: i64)`".

`src/db.rs`, `tests/metrics.rs`, `tests/run.rs`.
- Bump `SCHEMA_VERSION` from `3` to `4`.
- Append `("gates", "failure_class", "TEXT")` and `("gates", "failure_sig", "TEXT")` to `COLUMNS` (`:115`, length `35`).
- Append `CREATE TABLE IF NOT EXISTS` statements and indexes for `findings`, `log_entries`, `retro_steps`, and `proposals` exactly matching the schemas in `prd.md` §4, §5, and §7.
- Extend `GateInsert` and `GateRow` with `pub failure_class: Option<&'a str>` / `Option<String>` and `pub failure_sig: Option<&'a str>` / `Option<String>`; update `insert_gate` (`:769`), `gates` (`:790`), and all existing `GateInsert` struct literals (defaulting to `None` where green/unclassified).
- Add clean typed structs and DB methods needed across slices 01–05:
  - `delete_worker_tool_calls(&self, worker_id: i64) -> Result<()>` (for Slice 03 Cursor-only repair)
  - `update_gate_failure(&self, gate_id: i64, failure_class: &str, failure_sig: &str) -> Result<()>` (for Slice 03 backfill)
  - `FindingInsert` / `FindingRow` + `replace_run_findings(&self, run_id: &str, rows: &[FindingInsert]) -> Result<()>` + `findings_for_run(&self, run_id: &str) -> Result<Vec<FindingRow>>`
  - `LogEntryRow` + `replace_feature_log_entries(&self, repo: &str, feature: &str, rows: &[LogEntryRow]) -> Result<()>`
  - `RetroStepRow` + `replace_feature_retro_steps(&self, repo: &str, feature: &str, rows: &[RetroStepRow]) -> Result<()>`
  - `ProposalInsert` / `ProposalRow` + `insert_proposal`, `proposals`, `proposal`, `close_proposal`
- Update `src/db.rs:1131` to `SCHEMA_VERSION`, authorized `tests/metrics.rs:1153` to `factory::db::SCHEMA_VERSION`, and authorized `tests/run.rs:269-280` to the sorted 11-table list (`events`, `findings`, `gates`, `log_entries`, `proposals`, `retro_steps`, `retros`, `runs`, `schema_version`, `tool_calls`, `workers`).

**The trap:** `tests/run.rs:269-280` sorts table names alphabetically from `sqlite_master` (`ORDER BY name`). Keep the expected slice strictly alphabetical, and leave `src/db.rs:1140` (`assert_eq!(versions, 3)`) unchanged since the v2 fixture seeds `(1, 2)` and opening at v4 inserts `(4)` → 3 rows total.

**Acceptance:** `a_version_2_store_gains_retros_and_reports_the_same` and `opening_the_store_twice_applies_the_schema_once` pass; a unit test in `src/db.rs` proves a seeded v3 SQLite store migrates cleanly to `SCHEMA_VERSION == 4`, creates all 4 tables + 2 `gates` columns (`NULL` on existing rows), and preserves existing `runs`/`workers`/`gates`/`retros` rows intact (fails if `SCHEMA_VERSION` is reverted to 3 or any table/column DDL is removed).

### 2. Implement deterministic gate failure classifier and wire into checkpoint and worker gates — high — blocked by: 1
**Source**: §4 FR-2: "Function `classify_gate_failure(bytes: &[u8], project_patterns: &[Regex], oom: bool) -> (String, String)`… Wired at `src/checkpoint.rs:753`, `src/checkpoint.rs:634`, and `src/metrics.rs:562`. Green gates store `None` for both columns."

`src/lib.rs`, `src/learn/mod.rs`, `src/learn/classify.rs`, `src/checkpoint.rs`, `src/metrics.rs`.
- Expose `pub mod learn;` in `src/lib.rs` and create `src/learn/mod.rs` exporting `pub mod classify;`.
- Implement `classify_gate_failure(bytes: &[u8], project_patterns: &[Regex], oom: bool) -> (String, String)` in `src/learn/classify.rs` following the exact 8-class priority order in `prd.md` §4 (`oom`, `timeout`, `env`, `lint`, `types`, `browser`, `test`, `other`) using `crate::excerpt::excerpt` and `crate::live::redact::tokens`. Normalize `failure_sig` by stripping `>= 7`-char hex SHAs, `:line:col` suffixes, millisecond/second durations, and `/tmp/[^/\s]+` paths, collapsing whitespace, lowercasing, and truncating safely on char boundaries to `<= 120` chars.
- Wire in `src/checkpoint.rs:634` (on `hit.red`, read `run.dir().join(&hit.log)` and classify; green → `None, None`), `src/checkpoint.rs:753` (on `red`, read `&log` and classify with `oom_cap.is_some()` and repo's `Project::failure_patterns()`; green → `None, None`), and `src/metrics.rs:562` (on `is_red(t)`, classify `t.result_head.as_deref().unwrap_or("").as_bytes()` with empty patterns and `oom = false`; green → `None, None`).

**The trap:** Never panic on multi-byte UTF-8 when truncating `failure_sig` to 120 chars — slice by `chars().take(120)`!

**Acceptance:** Unit tests in `src/learn/classify.rs` verify every class (`oom`, `timeout`, `env`, `lint`, `types`, `browser`, `test`, `other`), secret redaction, and SHA/line-number normalization (fails if priority order or normalization is broken).

### 3. Wire polish `<run_dir>/findings.jsonl` contract, pack substitution, and closeout ingest — high — blocked by: 1, 2
**Source**: §4 FR-2: "`Pack::for_polish` substitutes `{findings_path}`… `assets/contract-polish.md:1` updates to 'you write two files there, the PR body and the findings log'… In `src/closeout.rs` when polish finishes… ingest valid rows into `findings` without failing the run".

`src/pack.rs`, `assets/contract-polish.md`, `src/closeout.rs`, `tests/metrics.rs`.
- In `assets/contract-polish.md:1`, update *"you write one file there, the PR body"* to *"you write two files there, the PR body and the findings log"*. Add a bullet instructing polish to write one JSON object per triaged finding to `{findings_path}` (`severity`: `high|medium|low`, `source`: `local|security|ux|second_opinion|leaks|other`, `category`: short kebab-case slug, optional `file`, `disposition`: `fixed|parked|ask|rebutted`, `summary`).
- In `src/pack.rs:725-730`, compute `let findings_path = run_dir.join("findings.jsonl");` and chain `.replace("{findings_path}", &findings_path.display().to_string())` onto `contract` inside `Pack::for_polish`. Do NOT add a new top-level markdown `# ` section (preserves `src/pack.rs:2152-2165`).
- In `src/closeout.rs` (`pub const FINDINGS_FILE: &str = "findings.jsonl";`), add a helper called when polish finishes (`:345-375`): if `run.dir().join(FINDINGS_FILE)` exists as a regular file (`symlink_metadata` check, capped at `2 * 1024 * 1024` bytes), parse line by line with serde, normalize `severity`/`source`/`category`/`disposition` to the allowed sets (blank/unknown category → `"other"`), skip blank and malformed JSON lines cleanly, and call `run.db().replace_run_findings(run.id().as_str(), &rows)?`. Missing file is silent no-op.
- Add integration test `schema_v4_captures_polish_findings_and_gate_failure_signatures` in already-allowlisted `tests/metrics.rs` covering all 3 criteria of FR-2 Acceptance: (1) migrating a raw v3 SQLite DB preserves rows and `factory report <id> --json` produces exact expected values; (2) red checkpoint gate failing with Rust `error[E0308]` records `failure_class = "types"` + non-empty `failure_sig` while green leaves both `NULL`; (3) polish stub writing `run_dir/findings.jsonl` with 2 valid lines + 1 torn line ingests exactly 2 `findings` rows, and omitting `findings.jsonl` still finishes cleanly.

**The trap:** Check `tests/harness/mod.rs:19-37` (`assert_v3_contract`) — no unsubstituted `{findings_path}` placeholder may remain in the rendered polish pack!

**Acceptance:** `schema_v4_captures_polish_findings_and_gate_failure_signatures` passes (fails if `{findings_path}` isn't substituted, if torn JSON fails closeout, if `findings` rows aren't inserted, or if red gate classification is omitted).

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
**Source**: §10 QA plan FR-2.
- `FR-2`: run `schema_v4_captures_polish_findings_and_gate_failure_signatures`, `a_version_2_store_gains_retros_and_reports_the_same`, and `opening_the_store_twice_applies_the_schema_once` (confirm `schema_version == 4`, 11 tables, `failure_class == "types"`, 2 ingested findings from mixed valid+torn JSONL).

**Acceptance:** checkpoint transcript shows all three tests passing under the full gate (`cargo test` + `claude plugin validate/test`).

**Code-review fixes (2026-11-28).**
- Live gate classification uses the same tail-capped log read as other gate paths; closeout removes stale `findings.jsonl` before a polish retry and ingests structured findings even when the return block omits `FINDINGS`.
