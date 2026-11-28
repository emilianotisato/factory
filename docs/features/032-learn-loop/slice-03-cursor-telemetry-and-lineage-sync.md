# Slice 03 — Cursor stream telemetry fix and idempotent lineage sync

**Source**: [`prd.md`](prd.md) → §2, §3, §5, §10, §12, §13. **Depends on**: Slice 01 *(uses schema v4 tables `log_entries`, `retro_steps`, `gates.failure_class/failure_sig`, `delete_worker_tool_calls`, `src/learn/classify.rs`, and `src/closeout.rs`)*
**Created**: 2026-11-28

**Progress**: cp-2/FR-3/gate-transcript.txt

**Slice**: Fixes `Norm::cursor` (`src/stream.rs`) so Cursor tool calls pick `*ToolCall`/`function` keys instead of alphabetical metadata `"completedAtMs"` and count distinct assistant turns; implements `factory learn sync` (`src/learn/sync.rs`, `src/cli/learn.rs`, `src/main.rs`) to idempotently backfill `log.jsonl`, `retro.md` `Cost vs catch` tables, historical red gate logs, and Cursor-only `CompletedAtMs` runs (never touching Claude workers' `sub_*` columns); and wires best-effort live sync hooks into `factory docs log add` and closeout ship. Leaves scar detectors to Slice 04 and `proposals` CLI to Slice 05.

## Current code / environment

- **`src/stream.rs:849-913`**: `Norm::cursor` picks the first key from `serde_json::Map` (`m.iter().next()`), which is alphabetical (`BTreeMap`) and hits `"completedAtMs"` before `*ToolCall` in live Cursor streams (`tests/stubs/cursor-review.jsonl:10-11`). `"assistant"` at `:852` never increments `self.turns`, so `Norm::finish` (`:1041`) leaves `num_turns = None`. `claude_input` (`:623-632`) already maps `path`/`filePath` → `file_path` for `Read`/`Edit`/`Write`.
- **`src/cli/report.rs:814-919`**: `recount` rewrites Claude workers' `sub_*` columns (`:882-897`) to `NULL` if Claude transcripts expired. Do **NOT** call `report::recount` verbatim from `factory learn sync` — repair only `provider == "cursor"` workers using `db.delete_worker_tool_calls(w.id)`, `metrics::insert_calls`, and `db.update_worker_usage(w.id, &summary)`.
- **`src/docs/log.rs:68-91, :159-166`**: `log::numbered(dir)` returns `(Vec<(usize, Entry)>, Vec<Skipped>)` with 1-based line numbers — ideal for building deterministic synthetic `entry_id` (`"{kind}:{ref}:{line_no}"` / `"{kind}:{line_no}"`) when `Entry.id` is `None`.
- **`src/cli/docs.rs:409-449` & `src/closeout.rs:1138-1148`**: `LogVerb::Add` calls `log::add(&dir, entry)?` (`:437`); `closeout::ship` writes `set_run_log_counts` (`:1143`). Live sync here must be strictly best-effort (warn to stderr on DB error, never fail `docs log add` or ship).
- **`src/main.rs:19-118` & `src/cli/mod.rs:1-19`**: Wire `Command::Learn` and `pub mod learn;`.
- **Leaks rule (`prd.md` §2)**: `tests/docs_log.rs` is already in `main`'s `[leaks] allow`; put the sync integration tests that assert on `log.jsonl` IDs (or generate IDs via `factory docs log add`) in `tests/docs_log.rs` (appending new test functions at the bottom, never editing existing tests!). Do not put literal plan-id strings in `src/learn/sync.rs` or `src/cli/learn.rs`.

## Tasks

### 1. Fix `Norm::cursor` tool-call key selection and turn counting — high — blocked by: —
**Source**: §3 FR-1: "select the tool-call entry in `v[\"tool_call\"]` by picking `"function"` or any key ending in `"ToolCall"`, falling back only to a key whose value is a JSON object containing `"args"` or `"result"`… Track `last_cursor_call_id: Option<String>` on `Norm`… increment `self.turns` when the event has no `model_call_id` or its `model_call_id` differs".

`src/stream.rs`.
- Add `last_cursor_call_id: Option<String>` to `Norm` (`:642`).
- In `Norm::cursor` (`:852`): on `"assistant"`, read `let call_id = str_at(v, &["/model_call_id"]);`. Increment `self.turns` if `call_id.is_none()` or `call_id != self.last_cursor_call_id.as_deref()`; if `let Some(cid) = call_id`, set `self.last_cursor_call_id = Some(cid.to_string())`. Then call `self.content_blocks(v)`.
- In `Norm::cursor` (`:856-862`): select `(key, call)` from `v.get("tool_call").and_then(Value::as_object)` by: first finding a key where `key == "function" || key.ends_with("ToolCall")`, else falling back to the first entry where `val.as_object().is_some_and(|o| o.contains_key("args") || o.contains_key("result"))`.
- Add unit test `cursor_normalizer_skips_metadata_keys_and_counts_turns` in `src/stream.rs` testing both `tests/stubs/cursor-review.jsonl` (`["Glob", "Read"]`, `file_path` populated, `num_turns == Some(3)`) and a synthetic multi-tool stream with `completedAtMs`/`startedAtMs`/`toolCallId`/`hookAdditionalContexts` siblings alongside `shellToolCall`, `readToolCall`, `editToolCall`, `globToolCall`, plus two `"assistant"` frames sharing `"model_call_id": "mc-1"` and one with `"model_call_id": "mc-2"` (`["Bash", "Read", "Edit", "Glob"]`, `command`/`file_path` populated, `num_turns == Some(2)`).

**The trap:** Keep `fixture(Provider::Cursor, ...)` (`:1195-1203`) passing as well (it has 2 id-less `"assistant"` lines → `num_turns == Some(2)`).

**Acceptance:** `cursor_normalizer_skips_metadata_keys_and_counts_turns` passes (fails if `.iter().next()` is restored or `self.turns` is not incremented/deduplicated on `model_call_id`).

### 2. Implement `src/learn/sync.rs` (idempotent `log.jsonl`, `retro.md`, red gates, Cursor-only repair) — high — blocked by: 1
**Source**: §3 FR-1 & §5 FR-3: "Target repos… scan regular directories under `docs/features/` and `docs/archive/`… Backfill `gates.failure_class` and `gates.failure_sig`… Cursor-only repair pass… never modifying non-Cursor workers or their `sub_*` columns".

`src/learn/mod.rs`, `src/learn/sync.rs`.
- Create `src/learn/sync.rs` and export `pub mod sync;` from `src/learn/mod.rs`.
- Implement `SyncSummary { repos, log_entries, retro_steps, gates_classified, cursor_repaired, cursor_skipped }` (`Serialize`) and `pub fn sync(db: &Db, data_dir: &Path, repo_filter: Option<&Path>, cwd: &Path) -> Result<SyncSummary>`:
  - Resolve target repos: if `Some(r)` → canonicalize `r` only; else union distinct `repo` paths from `runs` and `retros` that exist as directories on disk (skipping paths under `/tmp/` or `std::env::temp_dir()`), plus `paths::repo_root(cwd)` if it succeeds and has `docs/` (always included even if under temp dir). Deduplicate canonically.
  - Per repo: walk non-symlink directories under `docs/features/` and `docs/archive/`. Parse feature number prefix `{NNN}` (digits before first `-`, zero-padded to 3 if numeric). Read `log.jsonl` and `retro.md` via regular-file-only capped reads (2 MiB, skipping symlinks/FIFOs):
    - `sync_feature_log(db, repo, feature, dir)` (exported `pub` for live hooks!): parses via `docs::log::numbered(dir)`, constructs `LogEntryRow` with deterministic `entry_id` (`id` if `Some`, else `"{kind}:{ref}:{line}"` or `"{kind}:{line}"`), calls `db.replace_feature_log_entries`.
    - Parse `retro.md` `## Cost vs catch` markdown table (stripping `<!-- factory:numbers -->...<!-- /factory:numbers -->` first): normalize step names to `inner_loop`, `checkpoint_gate`, `prove`, `polish_local`, `polish_security`, `polish_ux`, `polish_second_opinion`, `prune`, or lowercased trimmed label; normalize 4th column leading word to `keep`, `tune`, `cut`, or `other`; call `db.replace_feature_retro_steps`.
  - Red gate backfill: query `gates` joined to `runs` where `runs.repo` is in target repos, `source = 'driver'`, `red = 1`, `failure_class IS NULL`, `checkpoint IS NOT NULL`, `attempt IS NOT NULL`. If `<data_dir>/runs/<run_id>/gates/<cp>-<att>.log` exists as a regular file, read (capped 2 MiB), run `classify::classify_gate_failure` with that repo's `gate_failure` regexes, and call `db.update_gate_failure`.
  - Cursor-only repair: query ended runs (`phase IN ('finished', 'stopped', 'failed')`) in target repos that have at least one `tool_calls` row with `tool = 'CompletedAtMs'`. Load `db.workers(run_id)`, filter ended `provider.as_deref() == Some("cursor")` workers. Verify EVERY such Cursor worker has `<data_dir>/runs/<run_id>/workers/<sid>.jsonl` on disk; if any is missing, increment `cursor_skipped` and continue without touching the run. Otherwise seed `seen_run` from all non-Cursor workers' `target_hash` in that run, sort Cursor workers by `(&w.ended_at, w.id)`, re-parse each via `stream::parse_for(Provider::Cursor, &text).1`, call `db.delete_worker_tool_calls(w.id)`, `db.update_worker_usage(w.id, &summary)`, and `metrics::insert_calls(...)` ONLY for those Cursor workers, then increment `cursor_repaired`.

**The trap:** Never touch non-Cursor workers' `tool_calls` or `sub_*` columns during Cursor repair! And handle missing/deleted repo directories silently without aborting `sync`.

**Acceptance:** Covered by Task 3 CLI + integration tests in `tests/docs_log.rs`.

### 3. Wire `factory learn sync` CLI and best-effort live sync hooks in `docs log add` and `closeout` — high — blocked by: 2
**Source**: §5 FR-3 & §6 FR-4: "`factory learn sync [--repo <path>] [--json]`… live sync hooks in `src/cli/docs.rs:437` and `src/closeout.rs:1148`… never fail `docs log add` or closeout".

`src/cli/mod.rs`, `src/cli/learn.rs`, `src/main.rs`, `src/cli/docs.rs`, `src/closeout.rs`, `tests/docs_log.rs`.
- Add `pub mod learn;` in `src/cli/mod.rs`, create `src/cli/learn.rs` with `LearnArgs` / `LearnVerb::Sync { repo, json }` (ready for Slices 04 & 05 to add default detect and proposal subcommands), and wire `Command::Learn(cli::learn::LearnArgs)` in `src/main.rs`.
- Format `factory learn sync` text line exactly: `synced <repos> repos: <logs> log entries, <steps> retro steps, <gates> red gates classified, <cursor_repaired> cursor runs repaired` (appending ` (<cursor_skipped> skipped)` when `cursor_skipped > 0`), and JSON `{ repos, log_entries, retro_steps, gates_classified, cursor_repaired, cursor_skipped }` with `--json`.
- Wire best-effort `sync_feature_log` right after `log::add(&dir, entry)?` in `src/cli/docs.rs:437` and right after `set_run_log_counts` in `src/closeout.rs:1148` (catching any DB open/write error, printing one warning line to stderr, and returning `Ok`).
- Append `learn_sync_is_idempotent_backfills_log_retro_gates_and_live_hooks_never_fail` and `learn_sync_repairs_historical_cursor_completed_at_ms_rows` to the bottom of already-allowlisted `tests/docs_log.rs` verifying every criterion in FR-1 Acceptance 2 and FR-3 Acceptance 1–3 (including Claude `sub_output == 999` preservation on mixed-provider repair and unwritable `FACTORY_DATA_DIR` non-failure on `docs log add`).

**The trap:** In `src/cli/docs.rs:437`, `dir` may be in the main checkout while invoked from a lane worktree (`live_dir(root, &feature)`), so derive `repo` canonically from `dir`'s repo root (`paths::repo_root(&dir)`) and `feature` from `dir.file_name()` prefix!

**Acceptance:** Both new tests in `tests/docs_log.rs` pass (fail if sync duplicates rows on rerun, fails to backfill `gates.failure_class`, touches Claude `sub_output`, or fails `docs log add` when `FACTORY_DATA_DIR` is a regular file).

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
**Source**: §10 QA plan FR-1 and FR-3.
- `FR-1`: run `cursor_normalizer_skips_metadata_keys_and_counts_turns` and `learn_sync_repairs_historical_cursor_completed_at_ms_rows`.
- `FR-3`: run `learn_sync_is_idempotent_backfills_log_retro_gates_and_live_hooks_never_fail`.

**Acceptance:** checkpoint transcript shows all three tests green.

**Code-review fixes (2026-11-28).**
- `factory learn sync --repo` resolves through `canonical_repo_root` so lineage rows align with `runs.repo` keys.
