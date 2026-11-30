---
number: 032
slug: learn-loop
title: "Learn loop: structured telemetry, empirical scars and /reflect"
type: feature
created: 2026-11-28
author: Emiliano Tisato
authorized_tests: ["tests/metrics.rs::a_version_2_store_gains_retros_and_reports_the_same", "tests/run.rs::opening_the_store_twice_applies_the_schema_once", "mods/cockpit/tests/cockpit.test.tsx"]
summary: |
  Fixes Cursor tool-call/turn telemetry corruption (`CompletedAtMs`), upgrades `factory.db` to schema v4 with structured polish findings, gate failure classes, synced `log.jsonl` decisions/overturns, `retro.md` verdicts and a tracked `proposals` table, adds a deterministic zero-token `factory learn` scar detector and binary-invariant evaluator, and ships the attended `/reflect` skill enforcing the 4-tier fix hierarchy and 3-scope separation. Agreed and ready for slicing.
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-032 — Learn loop: structured telemetry, empirical scars and /reflect

> **Interviewed 2026-11-28** grounded in `~/.local/share/factory/factory.db` (159 runs, 1,487 workers, 2,547 gates, 7,953 events, 89,310 tool calls, 186 retros) and 15 live repos on disk (235 archived features, 100 live / 50 shipped unharvested, 872 ideas, 190 retros, 1,658 reviewed decisions). Every `file:line` claim was verified against `main` at `46ea73a`. **Revised 2026-11-28** after cross-vendor adversarial pass (`claude:opus`, log `~/.local/share/factory/reviews/20261128-192929`), which caught 13 findings (all resolved inline below).

## 1. Why now

`factory` already records rich run telemetry in `~/.local/share/factory/factory.db` and attended batch routing in `/harvest`, yet lessons are failing to compound across runs and repos:

**Bugs hit in live runs:**
- **Cursor tool-call and turn telemetry is corrupted.** Across the first 13 live Cursor (`composer-2.5`) runs, `Norm::cursor` (`src/stream.rs:854-891`) logged **11,678 fake `tool = "CompletedAtMs"`** rows (`kind = "other"`) and left `workers.num_turns` `NULL` for every Cursor worker. Root cause: `serde_json::Map` iterates alphabetically (`BTreeMap`), so `m.iter().next()` picks `"completedAtMs"` ahead of `"shellToolCall"`, `"readToolCall"`, `"editToolCall"`, and `"globToolCall"` (reproduced by `tests/stubs/cursor-review.jsonl:10-11`), and `Norm::cursor` never increments `self.turns`.

**Empirical gaps preventing a real Learn Loop:**
- **Polish catches massive defects after green gates without leaving queryable cause data.** Across 159 runs, polish logged 242 High and 1,326 Medium findings (2,337 fixed, 784 parked) while consuming 37.2% of all weighted tokens, yet `runs` stores only 5 scalar counts (`src/db.rs:135-139`), discarding category, source, file, and disposition with polish's scratchpad.
- **Gate red rates and repeated blocks have no failure classification.** Checkpoint gates went red 124/503 times (46.6% in one active repo with 10/10 `fix_empty` events; 29.2% in another) and `checkpoint_blocked` fired 19 `gate_red_3x` blocks and 15 `unauthorized test change` blocks (14/15 immediately answered `"allow"` across 4 repos in 48 hours), yet `gates` (`src/db.rs:52-65`) stores only `red = 0/1` without classifying the failure log that `src/checkpoint.rs:677-780` already saves on disk.
- **Decisions, overturns, and retro verdicts stay trapped in per-repo files.** Across 15 repos, 1,658 decisions were reviewed (124 `changed`, 7.5% overturn rate), 50 shipped features sit unharvested, 8/14 active repos have 0 entries in `docs/decisions.md`, and `polish_second_opinion` was marked `tune` in 72/214 retros — none of which `factory.db` indexes because `runs` keeps only ship-time scalar totals (`src/closeout.rs:1143-1148`) and never receives post-run `factory docs log add --kind review` verdicts (`src/cli/docs.rs:409-449`).
- **Hypotheses are never tracked or pruned.** `runs.hypothesis` (`src/db.rs:133`) has been populated in **0 of 159 runs**, and nothing verifies whether an accepted rule/gate/knob change drove its target failure class to zero or flags stale prose rules for deletion.

**What this deliberately leaves alone:** Builder context packs (`Pack::for_slice*`), `factory ctx`, lane scheduling, `testguard` rules, `gate_transcript` pack trimming, and `Diagnose → Fix` recovery stay untouched in this PRD so the Learn Loop ships as one coherent, measurable foundation.

## 2. Blast radius

- **`factory.db` schema v3 → v4 (`src/db.rs:11-149`).** Strictly additive (`ALTER TABLE gates ADD COLUMN …` + 4 new `CREATE TABLE IF NOT EXISTS` tables: `findings`, `log_entries`, `retro_steps`, `proposals`). Every existing `factory report`, `factory retro`, `factory live`, and `factory status` query stays untouched and returns identical figures on pre-existing rows.
- **Authorized test updates (`authorized_tests` in frontmatter, expanded 2026-11-28 after adversarial pass):**
  - `tests/metrics.rs::a_version_2_store_gains_retros_and_reports_the_same` (`:1153` hardcodes `3` → `factory::db::SCHEMA_VERSION`).
  - `tests/run.rs::opening_the_store_twice_applies_the_schema_once` (`:269-280` asserts the exact 7-table list → sorted 11-table list including `findings`, `log_entries`, `proposals`, `retro_steps`). *(An earlier draft missed this hardcoded table assertion and `src/db.rs:1131`, which also hardcodes `3` in a unit test and updates to `SCHEMA_VERSION`.)*
  - `mods/cockpit/tests/cockpit.test.tsx` (`:5` declares `const VERSION = '0.20.0'`). *(An earlier draft missed that `tests/cockpit_mod.rs:19-39` requires `mods/cockpit/.claude-plugin/plugin.json:3`, `mods/cockpit/hooks/register.tsx:5`, and `mods/cockpit/tests/cockpit.test.tsx:5` to match `Cargo.toml:3` when bumping `0.20.0 -> 0.21.0`.)*
- **Polish pack and closeout (`src/pack.rs:698-776`, `assets/contract-polish.md`, `src/closeout.rs:345-357`).** Passing `{findings_path}` inside `CONTRACT_POLISH` (`# Contract`) preserves the exact section list asserted in `src/pack.rs:2152-2165` (`["branch", "collected", "log", "retro", "pr_body", "contract", "autonomy", "lane_env", "inner_loop"]`). `assets/contract-polish.md:1` updates from *"you write one file there, the PR body"* to *"you write two files there, the PR body and the findings log"* so line 1 and the findings bullet stay consistent. Ingest of `findings.jsonl` is optional and tolerant of missing/malformed lines so existing stubs and partial polish runs never fail.
- **`factory docs log add` live sync (`src/cli/docs.rs:409-449`).** Best-effort only: if `factory.db` is locked, missing, or under an unwritable `FACTORY_DATA_DIR`, sync warns to stderr and `docs log add` still returns `0`.
- **Bundled skills, `Cargo.toml`, `mods/cockpit`, and `skills/bundle.lock` (`src/skills.rs:21-103`, `tests/skills_bundle.rs:34-75, :260-282`, `tests/cockpit_mod.rs:19-39`).** Adding `skills/reflect/SKILL.md` updates `NAMES` (`10 -> 11`), `LINK_DIRS` (`11 -> 12`), `FILES`, `skills/README.md`, `assets/docs/convention.md`, `AGENTS.md`, and repo symlinks `.claude/skills/reflect` and `.agents/skills/reflect` (`../../skills/reflect`). Because `v0.20.0` is already tagged, `Cargo.toml:3` and all three `mods/cockpit` version declarations bump to `0.21.0`, and `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` regenerates `skills/bundle.lock`.
- **`[leaks] allow` test placement (`docs/project.toml:13-72`).** Because `factory leaks` reads `[leaks] allow` from `main`, new files (`src/learn/*.rs`, `tests/learn.rs`) are NOT allowlisted on `main` and must never contain literal plan-id strings (`AD-1`, `BLOCK-1`, `PRD-001`, `FR-1`, `slice-01`) in source or comments. Tests exercising `log.jsonl` IDs either generate IDs via `factory::docs::log::add` (reading the returned ID dynamically) or place ID-literal fixtures inside already-allowlisted `tests/metrics.rs` / `tests/docs_log.rs`.

## 3. FR-1 — Fix Cursor stream tool-call & turn telemetry and repair historical runs

**Today.**
- `Norm::cursor` (`src/stream.rs:854-876`) extracts the tool call with `v.get("tool_call").and_then(Value::as_object).and_then(|m| m.iter().next())`. `serde_json::Map` uses `BTreeMap` by default, so real Cursor `tool_call` objects (`tests/stubs/cursor-review.jsonl:10-11`, containing keys `"completedAtMs"`, `"globToolCall"`/`"readToolCall"`, `"hookAdditionalContexts"`, `"startedAtMs"`, `"toolCallId"`) always yield `"completedAtMs"`, recording `tool = "CompletedAtMs"`, `kind = "other"`, `args = null`. The existing unit fixture (`src/stream.rs:1199-1200`) omitted those sibling keys.
- `Norm::cursor` (`src/stream.rs:852`) handles `"assistant" => self.content_blocks(v)` without incrementing `self.turns`, so `Norm::finish` (`:1041`) leaves `num_turns = None` for every Cursor worker.
- `report::recount` (`src/cli/report.rs:814-919`) re-parses every ended worker of a run, **and** rewrites Claude workers' `sub_*` columns (`:882-897`), setting them to `NULL` if Claude transcripts expired on disk.

**Decided 2026-11-28.**
- **Key selection in `Norm::cursor` (`src/stream.rs:854-876`):** Find the tool-call entry in `v["tool_call"]` by picking the key `"function"` or any key ending in `"ToolCall"`, falling back only to a key whose value is a JSON object containing `"args"` or `"result"`. Never match scalar/array metadata keys (`completedAtMs`, `startedAtMs`, `toolCallId`, `hookAdditionalContexts`). Retain existing `shell -> Bash`, `ls -> LS`, `capitalized(short)` naming and `claude_input` (`:623-632`, mapping `path`/`filePath` → `file_path` for `Read`/`Edit`/`Write`).
- **Turn counting in `Norm::cursor` (`src/stream.rs:852`):** Track `last_cursor_call_id: Option<String>` on `Norm`. On each `"assistant"` event, read `str_at(v, &["/model_call_id"])`: increment `self.turns` when the event has no `model_call_id` or its `model_call_id` differs from `last_cursor_call_id` (updating `last_cursor_call_id` when present), so streamed assistant chunks sharing one `model_call_id` count as 1 turn and distinct turns increment accurately.
- **Cursor-only historical repair inside `factory learn sync` (corrected 2026-11-28):** *An earlier draft proposed calling `report::recount` verbatim, which would wipe Claude workers' `sub_*` columns to `NULL` on mixed-provider runs whose Claude transcripts expired (`src/cli/report.rs:882-897`), and left the repo scope vs FR-3 ambiguous.* Instead:
  - Add `db.delete_worker_tool_calls(worker_id: i64)` and a Cursor-only repair pass called by `factory learn sync` (scoped to the same target repo set resolved by FR-3, where `--repo <path>` narrows to that repo and the current repo is always included even under temp dirs).
  - Find ended runs (`phase IN ('finished', 'stopped', 'failed')`) in the target repo set having any `tool_calls.tool = 'CompletedAtMs'` row.
  - For each such run, check that every ended `provider = 'cursor'` worker has its `runs/<id>/workers/<sid>.jsonl` stream file on disk. If any Cursor stream file is missing, leave that run untouched and increment `cursor_skipped`. Otherwise re-parse **only** the Cursor workers via `stream::parse_for(Provider::Cursor, &text)`, seed `seen_run` from the run's non-Cursor `tool_calls.target_hash` set, rewrite `tool_calls` and `update_worker_usage` **only** for those Cursor workers (in exit order), and increment `cursor_repaired`. Non-Cursor workers and their `sub_*` columns are never modified.
  - Existing `factory report <run> --recount` also automatically benefits from the fixed `Norm::cursor` when invoked explicitly by hand.

**Accepted cost.** Cursor emits aggregate token usage on `"result"` only (no per-turn usage on `"assistant"` frames, verified in `tests/stubs/cursor-review.jsonl:7,14-16`), so `start_context` and `peak_context` remain `NULL` for Cursor workers; `tool_calls` and `num_turns` become accurate.

**Acceptance.**
1. Unit test `cursor_normalizer_skips_metadata_keys_and_counts_turns` parses: (a) `tests/stubs/cursor-review.jsonl`, asserting zero `CompletedAtMs` tool names, extracted names `["Glob", "Read"]`, populated `file_path`, and `num_turns == Some(3)`; and (b) a synthetic multi-tool Cursor fixture containing `completedAtMs`, `startedAtMs`, `toolCallId`, and `hookAdditionalContexts` alongside `shellToolCall`, `readToolCall`, `editToolCall`, and `globToolCall`, plus two `"assistant"` events sharing `"model_call_id": "mc-1"` and one `"assistant"` event with `"model_call_id": "mc-2"`, asserting extracted names `["Bash", "Read", "Edit", "Glob"]`, populated `command`/`file_path`, and `num_turns == Some(2)` (proving same-`model_call_id` chunk deduplication).
2. Integration test `learn_sync_repairs_historical_cursor_completed_at_ms_rows` seeds a fixture repo with: (a) an ended mixed-provider run containing one Claude worker (with populated `sub_output = 999` and no transcript on disk) and one Cursor worker with `tool = "CompletedAtMs"` rows plus its saved `workers/<sid>.jsonl` stream; and (b) a second ended Cursor run with `tool = "CompletedAtMs"` whose stream file is missing. Running `factory learn sync --repo <fixture_repo> --json` exits `0`, prints `cursor_repaired == 1` and `cursor_skipped == 1`, rewrites run 1's Cursor `tool_calls` to `Bash`/`Read`/`Edit` with `num_turns > 0`, leaves run 1's Claude worker `sub_output == 999` intact, and leaves run 2 untouched.

## 4. FR-2 — Schema v4: structured polish findings and gate failure classification

**Today.**
- `src/db.rs:11-149` defines `SCHEMA_VERSION = 3` and 7 tables (`events`, `gates`, `retros`, `runs`, `schema_version`, `tool_calls`, `workers`). `runs` stores only scalar `findings_high/medium/low/fixed/parked` parsed from polish's `FINDINGS` return line (`src/stream.rs:139-187`, `src/closeout.rs:345-357`).
- `gates` (`src/db.rs:52-65`, inserted at `src/checkpoint.rs:634,753` and `src/metrics.rs:562`) stores `red = 0/1` with no failure class or signature, even though `checkpoint::gate_once` writes every log to `runs/<id>/gates/<n>-<attempt>.log` (`src/checkpoint.rs:677-780`) and `src/excerpt.rs:51-145` already extracts failing lines and tier headers (`^=== \d+\.`).
- `assets/contract-polish.md:1` states *"you write one file there, the PR body."*

**Decided 2026-11-28.**
- **Schema v4 migration (`src/db.rs:11-149`):** Bump `SCHEMA_VERSION` to `4` (updating `src/db.rs:1131`, authorized `tests/metrics.rs:1153`, and authorized `tests/run.rs:269-280`). Add nullable columns `gates.failure_class TEXT` and `gates.failure_sig TEXT` via `COLUMNS` (`:115`), and add `findings` table in `SCHEMA`:
  ```sql
  CREATE TABLE IF NOT EXISTS findings (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id      TEXT NOT NULL REFERENCES runs(id),
    repo        TEXT NOT NULL,
    feature     TEXT NOT NULL,
    severity    TEXT NOT NULL,
    source      TEXT NOT NULL,
    category    TEXT NOT NULL,
    file        TEXT,
    disposition TEXT NOT NULL,
    summary     TEXT NOT NULL,
    created_at  TEXT NOT NULL
  );
  CREATE INDEX IF NOT EXISTS idx_findings_repo_cat ON findings (repo, category, disposition);
  CREATE INDEX IF NOT EXISTS idx_findings_run ON findings (run_id);
  ```
  `severity` ∈ `high | medium | low`; `source` ∈ `local | security | ux | second_opinion | leaks | other`; `disposition` ∈ `fixed | parked | ask | rebutted`; `category` = lowercased kebab-case defect class (`missing-guard`, `race`, `null-deref`, `query-n-plus-1`, `auth-bypass`, `test-gap`, `ux-state`, `leaks`, `contract-drift`, `error-handling`, `other` — any unknown non-empty kebab-case slug preserved after lowercasing/trimming, blank → `"other"`).
- **Deterministic gate failure classifier (`src/learn/classify.rs`):**
  - Function `classify_gate_failure(bytes: &[u8], project_patterns: &[Regex], oom: bool) -> (String, String)` returns `(failure_class, failure_sig)`.
  - Calls `excerpt::excerpt(bytes, project_patterns)` (`src/excerpt.rs:51`) and assigns `failure_class` from a closed priority list:
    1. `"oom"` if `oom` or excerpt mentions `memory cap` / `Killed` / `Out of memory`
    2. `"timeout"` if excerpt matches `timed out|timeout`
    3. `"env"` if excerpt matches `No such file or directory|command not found|could not connect|Connection refused|ECONNREFUSED|permission denied|vendor/.*missing|Cannot find module`
    4. `"lint"` if tier header or hits match `clippy|rustfmt|fmt|eslint|pint|rubocop|ruff|biome|prettier|leaks`
    5. `"types"` if tier header or hits match `error\[E\d+\]|error TS\d+|phpstan|psalm|mypy|pyright|typecheck|cannot compile|could not compile`
    6. `"browser"` if tier header or hits match `Browser|Playwright|Dusk|playwright|browser`
    7. `"test"` if hits match `FAIL|test result: FAILED|AssertionError|Expected .* to`
    8. `"other"` otherwise
  - `failure_sig`: takes the first `hit == true` line from `excerpt` (falling back to the last non-empty redacted line of `bytes`), redacts secrets via `live::redact::tokens`, strips volatile tokens (hex SHAs `>= 7` hex chars, `:line:col` numbers, millisecond/second durations, temp dirs `/tmp/[^/\s]+`), collapses whitespace, lowercases, and truncates to `<= 120` chars.
  - Wired at: (a) `src/checkpoint.rs:753` on every red non-cached gate (passing `oom_cap.is_some()` and project `gate_failure` patterns); (b) `src/checkpoint.rs:634` on a cached red gate hit (classifying from `run.dir().join(&hit.log)` without changing `gate-cache.json`); (c) `src/metrics.rs:562` on worker-sourced red gates (from `t.result_head.as_deref().unwrap_or("")`). Green gates store `None` for both columns.
- **Polish structured findings file (`src/pack.rs:725-765`, `assets/contract-polish.md`, `src/closeout.rs:345-357`):**
  - `Pack::for_polish` substitutes `{findings_path}` with `run_dir.join("findings.jsonl").display()` inside `CONTRACT_POLISH` (`# Contract` section, keeping `sections_of(&polish)` unchanged).
  - `assets/contract-polish.md:1` updates to *"you write two files there, the PR body and the findings log"*, and adds a concise bullet beside the PR-body write instructing polish to write one JSON object per triaged finding to `{findings_path}` (fields: `severity`, `source`, `category`, `file` optional, `disposition`, `summary`), outside the repo.
  - In `src/closeout.rs` when polish finishes (`:345-375`): if `run.dir().join("findings.jsonl")` exists as a regular file (capped at 2 MiB), parse line by line (skipping blank and malformed lines without failing the run, per `decisions.md#how-are-driver-state-files-written`), replace existing `findings` rows for `run_id`, and insert the parsed rows. Missing `findings.jsonl` is silent and non-fatal.

**Accepted cost.** Structured `findings` rows populate from runs after this PRD ships; older runs keep their scalar `runs.findings_*` totals. Heuristic `failure_class` classification is stack-agnostic and degrades to `"other"` rather than failing.

**Acceptance.** Integration test `schema_v4_captures_polish_findings_and_gate_failure_signatures` (plus authorized `tests/metrics.rs::a_version_2_store_gains_retros_and_reports_the_same` and `tests/run.rs::opening_the_store_twice_applies_the_schema_once`) proves *(clarified 2026-11-28 after adversarial pass)*:
1. Opening a raw SQLite v3 fixture DB populated with a `runs` row, `workers` row, `gates` row, and `retros` row migrates `schema_version` to `4`, creates the 4 new tables and `gates.failure_class`/`failure_sig` (`NULL` on the existing gate row), preserves all pre-existing row values verbatim, and `factory report <id> --json` reports the exact expected `weighted_tokens`, `gate_red`, `findings`, `decisions`, and `blocks` values.
2. A red checkpoint gate whose script fails with a Rust compiler `error[E0308]` populates `gates.failure_class = "types"` and a non-empty normalized `failure_sig`; a green gate leaves both `NULL`.
3. A polish run whose stub writes `run_dir/findings.jsonl` containing 2 valid JSON lines and 1 torn line ingests exactly 2 rows into `findings` (with matching `run_id`, `severity`, `category`, `disposition`) without failing the run; a polish run that writes no `findings.jsonl` still completes cleanly.

## 5. FR-3 — Idempotent lineage sync of `log.jsonl`, `retro.md` verdicts, and historical gate logs

**Today.**
- `log::Entry` (`src/docs/log.rs:68-91`) stores decisions (`flag: decide|fyi`), blocks, answers, checkpoints, asks, and owner review verdicts (`kind: review`, `ref: AD-n`, `verdict: kept|changed`) inside each repo's `docs/{features,archive}/*/log.jsonl`.
- `src/closeout.rs:1143-1148` writes only 3 scalar counts (`decisions`, `decide`, `blocks`) onto `runs` at ship; post-run `factory docs log add --kind review` (`src/cli/docs.rs:409-449`) never touches `factory.db`.
- `retro.md` `## Cost vs catch` tables (`assets/retro.md:7-19`) live only as markdown across repos and are never indexed into SQLite.

**Decided 2026-11-28.**
- **Two lineage tables in schema v4 (`src/db.rs`):**
  ```sql
  CREATE TABLE IF NOT EXISTS log_entries (
    repo     TEXT NOT NULL,
    feature  TEXT NOT NULL,
    entry_id TEXT NOT NULL,
    kind     TEXT NOT NULL,
    ts       TEXT NOT NULL,
    slice    INTEGER,
    phase    TEXT,
    flag     TEXT,
    ref_id   TEXT,
    verdict  TEXT,
    title    TEXT NOT NULL,
    body     TEXT NOT NULL,
    PRIMARY KEY (repo, feature, entry_id)
  );
  CREATE INDEX IF NOT EXISTS idx_log_entries_repo_kind ON log_entries (repo, kind, verdict);

  CREATE TABLE IF NOT EXISTS retro_steps (
    repo    TEXT NOT NULL,
    feature TEXT NOT NULL,
    step    TEXT NOT NULL,
    verdict TEXT NOT NULL,
    cost    TEXT NOT NULL,
    caught  TEXT NOT NULL,
    PRIMARY KEY (repo, feature, step)
  );
  CREATE INDEX IF NOT EXISTS idx_retro_steps_step_verdict ON retro_steps (step, verdict);
  ```
  - `feature` is the canonical zero-padded feature number (e.g. `"032"`) parsed from the folder name prefix (`{NNN}-*`), matching `runs.feature`.
  - `entry_id`: uses `Entry.id` when present, or a deterministic synthetic key `"{kind}:{ref}:{line_no}"` / `"{kind}:{line_no}"` (1-based line in `log.jsonl`) when `Entry.id` is `None`. Sync deletes and reinserts rows per `(repo, feature)` inside a transaction so edited/compacted logs never leave stale rows.
  - `retro_steps.step`: parsed from markdown table rows under `## Cost vs catch` (excluding the `<!-- factory:numbers -->` block) and normalized to canonical slugs: `inner_loop`, `checkpoint_gate`, `prove`, `polish_local`, `polish_security`, `polish_ux`, `polish_second_opinion`, `prune`, or lowercased trimmed step text. `verdict` normalized from the leading word of the 4th column: `keep`, `tune`, `cut`, or `other`.
- **`factory learn sync [--repo <path>] [--json]` (`src/learn/sync.rs`):**
  - Target repos: if `--repo <path>` is passed, canonicalize and sync only that repo; otherwise sync the deduplicated union of: (a) distinct `repo` paths from `runs` and `retros` that exist as directories on disk (excluding `/tmp/` and `std::env::temp_dir()` ephemeral paths unless explicitly named with `--repo`), plus (b) the current repo root if `paths::repo_root(".")` succeeds and `docs/` exists.
  - For each target repo: scan regular directories under `docs/features/` and `docs/archive/` (refusing symlinks/FIFOs with capped regular-file reads at 2 MiB), syncing `log.jsonl` → `log_entries` and `retro.md` → `retro_steps`.
  - Backfill `gates.failure_class` and `gates.failure_sig` for every red driver gate (`source = 'driver' AND red = 1 AND failure_class IS NULL`) in the target repo set whose `runs/<id>/gates/<n>-<attempt>.log` exists on disk (reading the repo's `gate_failure` regexes when present).
  - Run the Cursor-only repair pass (FR-1) over the target repo set, recording `cursor_repaired` and `cursor_skipped`.
  - Output: one-line summary `synced <repos> repos: <logs> log entries, <steps> retro steps, <gates> red gates classified, <cursor_repaired> cursor runs repaired` (appending ` (<cursor_skipped> skipped)` when `cursor_skipped > 0`), or JSON `{ repos, log_entries, retro_steps, gates_classified, cursor_repaired, cursor_skipped }` with `--json`.
- **Live sync hooks:**
  - In `src/cli/docs.rs:437` (right after `log::add(&dir, entry)?` succeeds) and `src/closeout.rs:1148` (at ship), perform best-effort sync of that feature's `log.jsonl` into `factory.db` via `Db::open(&Run::db_path(&paths::data_dir()))`. Any DB open/write error prints one warning line to stderr and **never** fails `docs log add` or closeout.

**Accepted cost.** Scanning all known repos on disk skips moved/deleted directories silently; temp-directory repos in automated tests are synced by passing `--repo <path>` or running inside the fixture repo.

**Acceptance.** Integration test `learn_sync_is_idempotent_backfills_log_retro_gates_and_live_hooks_never_fail` proves:
1. A fixture repo containing one archived feature and one live feature (each with `log.jsonl` decisions, `kept` and `changed` reviews, blocks, and a `retro.md` `## Cost vs catch` table) plus a seeded red driver gate with a saved `gates/1-1.log` populates `log_entries`, `retro_steps`, and `gates.failure_class`/`failure_sig` on `factory learn sync --repo <fixture_repo>`.
2. Running `factory learn sync --repo <fixture_repo>` twice leaves exact row counts unchanged (strictly idempotent).
3. Calling `factory docs log add <feature> --kind review --verdict changed --ref <id> --title "override"` updates `log_entries` in `factory.db` immediately, and still exits `0` (printing a warning to stderr) when `FACTORY_DATA_DIR` points to an unwritable regular file.

## 6. FR-4 — Deterministic empirical scar detectors and `factory learn` CLI

**Today.** `src/main.rs:19-85` has no `learn` subcommand; `factory report` inspects one run at a time, and `factory docs harvest` prints raw retro prose for one repo's shipped batch.

**Decided 2026-11-28.**
- **CLI surface (`src/main.rs`, `src/cli/learn.rs`):**
  - `factory learn [--repo <path>] [--all-repos] [--all] [--no-sync] [--json]`
    - Runs `sync` first unless `--no-sync` is passed.
    - Evaluates due proposals (FR-5) and all 7 deterministic scar detectors below.
    - Scope filter: by default, Scope A (`project`) and Scope B (`conventions`) evaluate the current repo (`--repo <path>`, else `paths::repo_root(".")`), while Scope C (`factory`) always evaluates cross-repo patterns across all repos in `factory.db`. Outside a git repo (or with `--all-repos`), Scopes A and B evaluate every repo in `factory.db`.
    - **Deterministic ranking & anti-fatigue cap (specified 2026-11-28 after adversarial pass):**
      - Every scar gets `score = evidence_count * weight`:
        - `weight = 3`: `rubber_stamp_guard`, `finding_blind_spot`, `pack_or_telemetry_anomaly`
        - `weight = 2`: `gate_red_rate`, `block_repeat`
        - `weight = 1`: `review_signal`, `retro_tune_cluster`
      - `scope_rank`: `factory = 3`, `project = 2`, `conventions = 1`.
      - Sort all triggered scars deterministically by `(score DESC, scope_rank DESC, id ASC)`.
      - Default output takes **at most 1 top scar per `detector`** and caps the list at **3 scars** (plus any due proposals from FR-5). When zero scars and zero due proposals trigger, prints `no signals above threshold` and exits `0`. `--all` lifts both the per-detector dedup and the 3-scar cap, printing every triggered scar in sorted order.
      - `--json` prints one JSON object `{ "sync": ..., "due_proposals": [...], "scars": [...], "unharvested_shipped": [...] }` (`unharvested_shipped` lists `{ repo, count }` for scanned repos with `status = "shipped"` features under `docs/features/`, never counted as a scar).
  - Subcommands: `sync` (FR-3), `propose`, `proposals`, `check`, `close` (FR-5).
- **Seven deterministic scar detector IDs (`src/learn/detect.rs`) — zero LLM calls, fixed v1 thresholds:**
  1. **`gate_red_rate`** (`project`, or `factory` if the same non-null `failure_class` has ≥ 3 red gates in each of ≥ 2 repos):
     - Non-cached driver checkpoint gate red rate ≥ 20% with ≥ 5 gates in a repo, OR ≥ 3 red gates sharing `(repo, failure_class)` (ignoring `NULL`), OR ≥ 2 `fix_empty` events in a repo.
     - Recommended tier: `guardrail` (or `config` when `failure_class` is `"env"`/`"oom"`).
  2. **`rubber_stamp_guard`** & 3. **`block_repeat`** (`project` per repo, and `factory` cross-repo aggregate — *clarified 2026-11-28 after adversarial pass*):
     - Normalize every `checkpoint_blocked`, `closeout_blocked`, and `slice_blocked` question/reason: take prefix before `:`, strip ` at checkpoint \d+` (`src/checkpoint.rs:190` writes `gate red three times at checkpoint {n}: …`), trim, lowercase, and cap at 48 chars so `gate red three times at checkpoint 1: …` and `gate red three times at checkpoint 4: …` both normalize to `gate red three times`.
     - Run two passes: (a) **per repo** (`scope = "project"`), and (b) **cross-repo aggregate** (`scope = "factory"`) over all repos for any normalized key occurring in **≥ 2 distinct repos**, summing counts across those repos.
     - **`rubber_stamp_guard`** triggers when a key has ≥ 5 blocks with paired `block_answered` rows (matched on `(run_id, block_id)`) and ≥ 80% of those answers are short rubber-stamps (`"allow"`, `"proceed"`, `"yes"`, `"ok"`, case-insensitive trimmed).
     - **`block_repeat`** triggers when a key has ≥ 3 blocks (suppressed for the same `(scope, key)` when `rubber_stamp_guard` already triggered on it).
     - Recommended tier: `guardrail`.
  4. **`finding_blind_spot`** (`project`, or `factory` if same `category` triggers in ≥ 2 repos):
     - In `findings`: ≥ 3 rows with `severity IN ('high', 'medium')` and `disposition != 'rebutted'` sharing `(repo, category)`.
     - Fallback for historical runs before `findings.jsonl` (when a repo has 0 rows in `findings`): ≥ 5 runs with `findings_high IS NOT NULL` averaging ≥ 2.0 `findings_high` per run.
     - Recommended tier: `guardrail` (or `refactor_idea` when ≥ 3 findings share the same top-level file directory prefix).
  5. **`review_signal`** (`conventions` — Scope B, per repo):
     - *Overturn cluster:* ≥ 3 `changed` verdicts in `log_entries` for a repo → surfaces recent overturned decision titles and current `docs/decisions.md` entry count. Recommended tier: `guardrail` or `prose` (`docs/decisions.md` entry).
     - *Silent rubber-stamping:* ≥ 10 reviewed `decide` decisions in a repo with `kept` rate ≥ 90% (or ≥ 5 with 100% `kept`) → surfaces that the `decide` bar may be interrupting on choices that should be `fyi`. Recommended tier: `config`.
  6. **`retro_tune_cluster`** (`project`, or `factory` if same `step` has ≥ 3 `tune`/`cut` total across ≥ 2 repos):
     - Any `retro_steps.step` marked `tune` or `cut` ≥ 3 times in one repo (`project`), or ≥ 3 times total across ≥ 2 distinct repos (`factory`).
     - Recommended tier: `config` (`project`) or `guardrail` (`factory`).
  7. **`pack_or_telemetry_anomaly`** (`factory` — Scope C):
     - Pack bloat: any `(role, section)` in `workers.pack_parts` exceeding `50_000` chars on ≥ 3 workers.
     - Corrupted/unclassified tool telemetry: any `provider` having `tool = 'CompletedAtMs'` rows, OR ≥ 100 non-subagent `tool_calls` where `kind = 'other'` exceeds 50%.
     - Recommended tier: `guardrail`.
- **Scar record shape:** `{ id, scope, detector, repos, title, detail, evidence_count, evidence_refs (capped at 10 exact run IDs / feature refs), recommended_tier, suggested_invariant }`.

**Accepted cost.** Fixed thresholds stay quiet on brand-new repos (< 5 runs / < 3 repeats) and never surface N=1 anecdotes; tuning thresholds waits for real usage evidence.

**Acceptance.** Integration test `learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean` proves:
1. On a seeded DB with 2 clean runs, `factory learn --no-sync` prints `no signals above threshold` and exits `0`.
2. Seeding 6 `unauthorized test change` `checkpoint_blocked` events (3 in repo A, 3 in repo B) with 5 `"allow"` `block_answered` events across the two repos causes `factory learn --no-sync --json` to emit a `scope: "factory"`, `detector: "rubber_stamp_guard"` scar listing both repos and exact run IDs; seeding `gate red three times at checkpoint 1: err` and `gate red three times at checkpoint 2: err` (3 total) groups them into one `gate red three times` `block_repeat` scar.
3. Seeding 5 non-cached red driver gates (`failure_class = "test"`) in repo A causes `factory learn --repo <A> --no-sync --json` to emit a `scope: "project"`, `detector: "gate_red_rate"` scar.
4. Seeding 6 distinct detectors (1 scar each: `gate_red_rate`, `rubber_stamp_guard`, `finding_blind_spot`, `review_signal`, `retro_tune_cluster`, `pack_or_telemetry_anomaly`) causes default `factory learn --repo <A> --no-sync --json` to return `scars.len() == 3` in exact `(score DESC, scope_rank DESC, id ASC)` order, while `--all` returns all `6`.

## 7. FR-5 — Tracked `proposals` table, binary pass/fail invariants, and prose-rule kill switch

**Today.** `runs.hypothesis` (`src/db.rs:133,198`) is free-form text set only by a manual CLI flag, has 0 populated rows in 159 real runs, and nothing evaluates whether an accepted change stopped its target failure class or flags stale prose rules for deletion.

**Decided 2026-11-28.**
- **Schema v4 `proposals` table (`src/db.rs`):**
  ```sql
  CREATE TABLE IF NOT EXISTS proposals (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    repo             TEXT,
    scope            TEXT NOT NULL,
    tier             TEXT NOT NULL,
    title            TEXT NOT NULL,
    scar_id          TEXT,
    invariant_kind   TEXT NOT NULL,
    invariant_target TEXT NOT NULL,
    window_runs      INTEGER NOT NULL,
    baseline_runs    INTEGER NOT NULL,
    baseline_hits    INTEGER NOT NULL,
    status           TEXT NOT NULL,
    artifact_ref     TEXT,
    created_at       TEXT NOT NULL,
    resolved_at      TEXT,
    resolution_note  TEXT
  );
  CREATE INDEX IF NOT EXISTS idx_proposals_status ON proposals (status, repo);
  ```
  - Valid `scope`: `project | conventions | factory` (`repo` MUST be `Some(canonical_root)` for `project`/`conventions`, `None` for `factory`).
  - Valid `tier`: `guardrail | config | refactor_idea | prose`.
  - Valid `status`: `active | verified | failed | pruned | dismissed`.
  - **Exact SQL evaluation for every `invariant_kind`** *(explicit joins specified 2026-11-28 after adversarial pass)*:
    - Scope predicate `S(runs)`: `runs.phase = 'finished'` AND (`proposal.repo IS NULL OR runs.repo = proposal.repo`).
    - Baseline snapshot at `propose`: `baseline_runs` = count of runs matching `S(runs)` with `runs.started_at <= created_at`; `baseline_hits` = count of matching invariant hits in the `<= created_at` window.
    - Post-proposal window: `elapsed_runs` = count of runs matching `S(runs)` with `runs.started_at > created_at`; `hits_since` = count of matching invariant hits in the `> created_at` window:
      - `gate_red_class:<class>` — non-cached red driver `gates` (`source = 'driver' AND red = 1 AND cached = 0 AND failure_class = <class>`) joined to `runs` matching `S(runs)` and `started_at > created_at` (`<=` for baseline).
      - `block_class:<substring>` — `events` (`kind IN ('checkpoint_blocked','closeout_blocked','slice_blocked')` and lowercased `payload` containing lowercased `<substring>`) joined to `runs` matching `S(runs)` and `started_at > created_at`.
      - `finding_class:<category>` — `findings` (`severity IN ('high','medium') AND disposition != 'rebutted' AND category = <category>`) joined to `runs` matching `S(runs)` and `started_at > created_at`.
      - `overturn_class:<substring-or-*>` — `log_entries r` (`r.kind = 'review' AND r.verdict = 'changed' AND r.ts > created_at`, scoped to `proposal.repo` when set) left-joined to `log_entries d ON (d.repo = r.repo AND d.feature = r.feature AND d.entry_id = r.ref_id)` where `<substring> == "*"` OR lowercased `coalesce(d.title, '') || ' ' || coalesce(d.phase, '')` contains lowercased `<substring>` (`<=` for baseline).
      - `retro_tune_step:<step>` — `retro_steps rs` (`rs.step = <step> AND rs.verdict IN ('tune','cut')`) joined to `runs ON (runs.repo = rs.repo AND runs.feature = rs.feature)` matching `S(runs)` and `runs.started_at > created_at` (`<=` for baseline).
      - `pack_section_over:<role>:<section>:<chars>` — `workers w` (`w.role = <role>`) joined to `runs` matching `S(runs)` and `runs.started_at > created_at` where parsed `w.pack_parts` JSON contains `{ "section": <section>, "chars": c }` with `c > <chars>`.
      - `custom:<label>` — `baseline_hits = 0`, `hits_since = 0`; marks due once `elapsed_runs >= window_runs`.
- **Evaluation states (`factory learn check [--json]` & `factory learn proposals [--all] [--json]`):**
  - `fail_now` — when `invariant_kind != "custom"` and `hits_since > 0` (immediate falsification, no waiting for all `N` runs)
  - `prose_review_due` — when `tier == "prose"`, `hits_since == 0`, and `elapsed_runs >= window_runs` (triggers the prose-rule deletion/keep check)
  - `pass_due` — when `tier != "prose"`, `hits_since == 0`, and `elapsed_runs >= window_runs`
  - `tracking` — otherwise (`elapsed_runs < window_runs` and `hits_since == 0`).
  - Default `factory learn` (FR-4) prints all `active` proposals whose verdict is `fail_now`, `pass_due`, or `prose_review_due` under `due_proposals`.
- **CLI verbs (`src/cli/learn.rs`):**
  - `factory learn propose --scope <...> --tier <...> --title <...> --invariant <kind:target> [--window <N>] [--repo <path>] [--scar <id>] [--artifact <ref>]` — default `--window 5` (must be `>= 1`), snapshots `baseline_runs` and `baseline_hits`, inserts `status = 'active'`, prints `proposal #<id>`.
  - `factory learn proposals [--all] [--json]` — prints active proposals (or all with `--all`) with `id`, `scope`, `tier`, `title`, `elapsed/window`, `hits_since`, and `verdict`.
  - `factory learn check [--json]` — prints only due/failed active proposals (or `no proposals due`).
  - `factory learn close <id> --status <verified|failed|pruned|dismissed> [--note <text>]` — transitions an `active` proposal (refusing unknown ID or invalid status) and stamps `resolved_at`.

**Accepted cost.** Proposals never auto-close or auto-revert code — the binary evaluates and surfaces verdicts, and the owner confirms via `/reflect` or `factory learn close`.

**Acceptance.** Integration test `learn_proposals_evaluate_binary_invariants_and_prose_kill_switch` proves:
1. With 2 seeded finished runs containing 3 red `"test"` gates before `propose`, `factory learn propose --scope project --tier guardrail --title "fix test" --invariant gate_red_class:test --repo <repo>` snapshots `baseline_runs == 2` and `baseline_hits == 3`, prints `proposal #1`, and rejects invalid `scope`/`tier`/`invariant` with exit `1`.
2. Adding 5 clean finished runs after `created_at` causes `factory learn check --json` to report verdict `pass_due` for a `guardrail` proposal and `prose_review_due` for a `prose` proposal; also verifies `overturn_class` (`log_entries.ts > created_at`) and `retro_tune_step` (joined via `runs`) increment `hits_since` accurately.
3. Adding 1 finished run with a matching red driver gate causes a `gate_red_class:test` proposal to report `fail_now` with `hits_since == 1` even when `elapsed_runs == 1 < 5`.
4. `factory learn close <id> --status pruned --note "removed rule"` sets `status = 'pruned'` and removes it from `factory learn check` and default `factory learn`.

## 8. FR-6 — Bundled `/reflect` skill enforcing scopes, fix hierarchy, and zero-fatigue cadence

**Today.** `src/skills.rs:21-29` bundles 10 skills (`prd`, `slice`, `deliver`, `polish`, `gate`, `harness`, `harvest`, `lanes`, `prune`, `ux`). `/harvest` (`skills/harvest/SKILL.md`) routes one shipped batch's retro prose and archives it, but no skill runs empirical cross-run/cross-repo reflection, challenges brittle subsystems from data, enforces the 4-tier fix hierarchy, or reviews due proposals.

**Decided 2026-11-28.**
- **Bundle registration, version bump, & repo links:**
  - Add `skills/reflect/SKILL.md` (YAML frontmatter `name: reflect`, description, `argument-hint: [--all-repos]`).
  - Update `src/skills.rs:21-103`: add `"reflect"` to `NAMES` (`11`), `LINK_DIRS` (`12`), and `("reflect/SKILL.md", include_str!("../skills/reflect/SKILL.md"))` to `FILES`.
  - Create repo symlinks `.claude/skills/reflect -> ../../skills/reflect` and `.agents/skills/reflect -> ../../skills/reflect`.
  - Update `skills/README.md`, `assets/docs/convention.md` line 9, and `AGENTS.md` to list `/reflect` beside `/harvest`.
  - Bump `Cargo.toml:3` from `0.20.0` to `0.21.0`, update all three `mods/cockpit` version declarations (`mods/cockpit/.claude-plugin/plugin.json:3`, `mods/cockpit/hooks/register.tsx:5`, and authorized `mods/cockpit/tests/cockpit.test.tsx:5`) to `0.21.0` so `tests/cockpit_mod.rs:19-39` stays green, and run `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` so `skills/bundle.lock` matches.
- **Content contract of `skills/reflect/SKILL.md`** *(tightened 2026-11-28 after adversarial pass: removed uncommanded "extend window", removed forbidden numbered-decision literal, pinned exact unique passages)*:
  - **Attended only:** states explicitly that no `factory` run or worker ever calls `/reflect`.
  - **Preflight:** judgment-role model bar linking `../_shared/models.md`; run `factory docs doctor` and apply `../_shared/stale-tooling.md`.
  - **Step 1 — Read empirical truth:** run `factory learn --json` (or `factory learn --all-repos --json` when passed `--all-repos`). If `due_proposals` and `scars` are both empty → report zero proposals and stop. Mention `unharvested_shipped` in one line pointing to `/harvest` without archiving anything itself.
  - **Step 2 — Settle due proposals first (subtraction before addition):** walk every `fail_now`, `pass_due`, and `prose_review_due` proposal with structured choices (`Verify & close`, `Delete/revert stale prose rule`, `Mark failed & close`, or `Leave active for next /reflect`) and record closed decisions via `factory learn close <id> --status verified|pruned|failed|dismissed` (`Leave active` writes nothing).
  - **Step 3 — Challenge from empirical scars only:** present up to 3 scars grouped by the three scopes using these exact headings/labels:
    - `**Scope A (\`project\`)**` — target repo code, architecture, gate, harness, CI
    - `**Scope B (\`conventions\`)**` — target repo `docs/decisions.md` standing principles and review bar
    - `**Scope C (\`factory\`)**` — cross-repo `factory` upstream patterns (skills, binary, packs)
    Every challenge MUST cite exact `evidence_refs` from `factory learn --json`; explicitly forbid ungrounded generic architectural advice.
  - **Step 4 — Enforce the strict 4-tier fix hierarchy (structured choices, recommendation first)** using these exact numbered lines:
    - `1. **Deterministic guardrail**` (`/gate`, `factory leaks`, `/harness`, or driver code)
    - `2. **Config / structural knob**` (`docs/project.toml`, lane/CI config)
    - `3. **Architectural refactor challenge**` (`factory docs idea add` targeting a scar-backed hotspot)
    - `4. **Prose rule (dead last)**` — only when tiers 1–3 cannot enforce it, always paired with `factory learn propose --tier prose --window 5` as a mandatory kill switch.
    - Scope B (`conventions`) promotes recurring standing principles into `docs/decisions.md` using the heading-anchor format with no numbered headings (never including the forbidden `DEC-` prefix anywhere in `skills/reflect/SKILL.md`, so `tests/skills_bundle.rs:77-107` stays green).
    - Scope C (`factory`) files via `factory docs idea add --title "…" --origin "reflect {date}" --body-file -` inside the factory source checkout (using `the UTC date, \`date -u +%F\``) or via `factory upstream check <draft>` + `factory upstream post <draft> --hash <hash>` in client repos.
  - **Step 5 — Apply & record:** apply only owner-approved diffs (never edit rules/gates/skills unattended, never push), and record each accepted fix with `factory learn propose ...`.

**Accepted cost.** Adding an 11th skill bumps the crate and cockpit mod version to `0.21.0` so `skills/bundle.lock` and `tests/cockpit_mod.rs` stay valid against tagged `v0.20.0`. Downstream repos receive `/reflect` automatically on their next `factory skills update`.

**Acceptance.** `cargo test --test skills_bundle --test init --test cockpit_mod` (including new test `reflect_skill_carries_guardrails_scopes_hierarchy_and_utc_date` in `tests/skills_bundle.rs`) proves:
1. `every_file_under_skills_is_in_the_bundle_byte_for_byte`, `this_repos_claude_skills_link_into_the_source`, `no_skill_or_asset_asks_for_a_numbered_decision`, `bundle_lock_matches`, `the_mod_carries_the_crates_version`, and `tests/init.rs` all pass with `"reflect"` in `NAMES` and `LINK_DIRS` and version `0.21.0`.
2. `skills/reflect/SKILL.md` passes `assert_unique_passage` for each of these exact strings: `../_shared/models.md`, `../_shared/stale-tooling.md`, `the UTC date, \`date -u +%F\``, `factory learn --json`, `factory learn propose`, `factory learn close`, `factory upstream post <draft> --hash <hash>`, `1. **Deterministic guardrail**`, `4. **Prose rule (dead last)**`, `**Scope A (\`project\`)**`, `**Scope B (\`conventions\`)**`, and `**Scope C (\`factory\`)**`.

## 9. Decisions log

No `OPEN-n`. All design forks were settled with the owner on 2026-11-28:

- **Scope:** Learn Loop v1 + Cursor `CompletedAtMs` telemetry fix together in one PRD; other friction items (`gate_transcript` pack cap, `testguard` false positives, `Diagnose → Fix`) stay separate (§1, §12).
- **Workflow boundary:** Dedicated `factory learn` (deterministic binary detector) + `/reflect` (attended skill, named to avoid Antigravity `/learn` collision), keeping `/harvest` thin as per-repo batch closeout/archiver (§6, §8).
- **Polish findings capture:** Polish writes `<run_dir>/findings.jsonl` (outside git, alongside `pr-body.md`); driver ingests at closeout (§4).
- **Historical & live ingest:** `factory learn sync` idempotently backfills `log.jsonl`, `retro.md` verdicts, saved red gate logs, and Cursor-only `CompletedAtMs` streams across repos known to `factory.db` (never touching Claude workers' `sub_*` columns), plus best-effort live sync on `docs log add` and closeout (§3, §5).
- **Pack precedents:** Leave `Pack::for_slice*` untouched in v1; promote recurring standing principles into `docs/decisions.md` or `/gate` via `/reflect` (§12).
- **Thresholds & proposals:** Fixed scarce thresholds (default max 3 scars, 0 when clean, no `[learn]` config knobs) + structured `proposals` table with closed binary invariants and prose kill switch (§6, §7).

## 10. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in `docs/project.toml`)*
**Surface**: `factory learn` CLI (`sync`, default detect, `propose`, `proposals`, `check`, `close`), `factory report --recount`, `factory docs log add`, polish closeout ingest, and bundled skill `skills/reflect/SKILL.md`. No GUI surface.
**Harness**: Existing Rust CLI & fixture-repo integration harness (`tests/harness/mod.rs`, `tests/metrics.rs`, `tests/run.rs`, `tests/skills_bundle.rs`, `tests/init.rs`, `tests/cockpit_mod.rs`, plus new `tests/learn.rs`).
**Seed state**: Recorded Cursor JSONL stream (`tests/stubs/cursor-review.jsonl`) + synthetic Cursor build stream; throwaway v3 fixture repos with archived/live `log.jsonl`, `retro.md`, scripted failing/passing gates, polish stub writing `findings.jsonl`, and seeded `factory.db` rows across 2 repos for Scope C tests.

| FR | Proof | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cursor_normalizer_skips_metadata_keys_and_counts_turns` and `learn_sync_repairs_historical_cursor_completed_at_ms_rows` | test transcript | no |
| FR-2 | run `schema_v4_captures_polish_findings_and_gate_failure_signatures`, `a_version_2_store_gains_retros_and_reports_the_same`, and `opening_the_store_twice_applies_the_schema_once` | test transcript | no |
| FR-3 | run `learn_sync_is_idempotent_backfills_log_retro_gates_and_live_hooks_never_fail` | test transcript | no |
| FR-4 | run `learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean` | test transcript | no |
| FR-5 | run `learn_proposals_evaluate_binary_invariants_and_prose_kill_switch` | test transcript | no |
| FR-6 | run `cargo test --test skills_bundle --test init --test cockpit_mod` (including `reflect_skill_carries_guardrails_scopes_hierarchy_and_utc_date`) | test transcript | no |
| FR-4, FR-6 | run `factory learn --all-repos` and one attended `/reflect` pass against your real `~/.local/share/factory/factory.db` across the 15 repos; verify surfaced scars are concrete and non-fatiguing | owner review | yes |

## 11. Slices

Five vertical slices with zero overlapping write files across concurrent lanes (checkpoints every 2 done slices, `checkpoint_every = 2`, plus final):

- **Slice 01 — Schema v4, gate failure classifier and polish findings capture (`FR-2`, deps: —, spine):** bumps `SCHEMA_VERSION` to 4 with all four new tables (`findings`, `log_entries`, `retro_steps`, `proposals`), `gates.failure_class/failure_sig`, and all DB CRUD helpers; adds `src/learn/classify.rs` wired into live/cached checkpoint and worker gates; and wires polish `<run_dir>/findings.jsonl` through `Pack::for_polish`, `assets/contract-polish.md`, and `src/closeout.rs`. Built first as the schema spine so slices 03–05 never collide on `src/db.rs`.
- **Slice 02 — Bundled `/reflect` skill and `0.21.0` version bump (`FR-6`, deps: —, parallel with 01):** creates `skills/reflect/SKILL.md` with all 12 pinned passages, registers `reflect` in `src/skills.rs`, repo symlinks, and docs, bumps `Cargo.toml` and `mods/cockpit` to `0.21.0`, and regenerates `skills/bundle.lock`. Zero file overlap with Slice 01.
- **▲ Checkpoint 1** (after 01, 02): proves `FR-2` and `FR-6` under the full gate (`cargo test` + cockpit mod validation/tests).
- **Slice 03 — Cursor stream telemetry fix and idempotent lineage sync (`FR-1`, `FR-3`, deps: 01):** fixes `Norm::cursor` key selection and `model_call_id` turn counting in `src/stream.rs`; implements `factory learn sync` (idempotent `log.jsonl` + `retro.md` + historical red gate backfill + Cursor-only `CompletedAtMs` repair preserving Claude `sub_*` columns); wires best-effort live sync hooks in `docs log add` and `closeout::ship`.
- **Slice 04 — Deterministic empirical scar detectors and `factory learn` CLI (`FR-4`, deps: 03):** implements all 7 scar detectors, exact ranking formula, 3-scar anti-fatigue cap, `unharvested_shipped`, and default `factory learn` CLI flags/JSON.
- **▲ Checkpoint 2** (after 03, 04): proves `FR-1`, `FR-3`, and `FR-4` under the full gate.
- **Slice 05 — Tracked `proposals` table, binary invariants and prose kill switch (`FR-5`, deps: 04):** implements `src/learn/proposals.rs` and `factory learn propose|proposals|check|close` with exact SQL joins for all 7 invariant kinds, baseline snapshotting, immediate `fail_now`, `prose_review_due` kill switch, and surfacing `due_proposals` in default `factory learn`.
- **▲ Checkpoint 3 (final)** (after 05): proves `FR-5` and all automated QA rows under the full gate.

Workflow: one branch (`feat/learn-loop`), one PR, one commit per slice, Prove rows driven at checkpoints. `qa-guide.md` holds the single Human QA row (running `factory learn --all-repos` and `/reflect` on your live `~/.local/share/factory/factory.db`).

## 12. Non-goals

- **Auto-injecting SQLite precedents or `docs/decisions.md` into worker packs (`src/pack.rs`).** Not handled (2026-11-28): real DB data showed 0/13 `slice_blocked` events were missing conventions, ~60% of 124 overturns were one-off feature taste calls, and 8/14 repos have 0 `docs/decisions.md` entries. `/reflect` promotes the ~10–15% standing principles into `docs/decisions.md` or `/gate` first. Revisit if `docs/decisions.md` grows across repos and builders repeatedly violate entries that already sit in `docs/decisions.md`.
- **Configurable `[learn]` thresholds in `~/.config/factory/config.toml`.** Not handled (2026-11-28): no evidence yet that the fixed v1 thresholds need per-user tuning. Revisit if `/reflect` repeatedly misses real scars or fires false alarms across repos.
- **Closing-review / cockpit post-run learning nudge.** Not handled (2026-11-28): keeps closing review focused on PR merge decisions and prevents retro fatigue. Revisit if hot cross-repo regressions (like a noisy new guard) go unnoticed between `/reflect` sessions.
- **Cross-repo `docs/ideas/` scanner.** Lives in existing idea `docs/ideas/2026-10-12-cross-repo-ideas-scanner-factory-ideas-json-plus-a.md`; `factory learn` only reports unharvested `shipped` feature counts, never scanning open ideas.
- **Unattended self-modification of skills, rules, gates, or `project.toml`.** Permanently out of scope: `factory learn` detects and evaluates; `/reflect` proposes and asks the owner.
- **Separate telemetry/friction fixes surfaced during grounding.** Not handled here (2026-11-28): `gate_transcript` checkpoint pack capping (up to 166k chars), `testguard` false-positive tuning, `Diagnose → Fix` fallback on repeat reds, `ctx-symbol-graph`, `graph-aware-lanes`, and dynamic DAG `Split`/`InsertPrerequisite`. Each earns its own focused idea or PRD when prioritized.

## 13. Verification notes

Checked against `main` at `46ea73a`, 2026-11-28; revised 2026-11-28 after cross-vendor adversarial pass (`claude:opus`, log `~/.local/share/factory/reviews/20261128-192929`). **Re-verify at slice entry.**

- `src/stream.rs:623-632` (`claude_input` maps `filePath`/`path` → `file_path`), `:849-913` (`Norm::cursor` `.iter().next()` picks `"completedAtMs"` first alphabetically; never increments `self.turns`), `:1041` (`s.num_turns = (self.turns > 0).then_some(self.turns)`), `:1195-1203` (Cursor unit fixture omits sibling metadata keys).
- `tests/stubs/cursor-review.jsonl:7,10-11,14-16` (live Cursor stream shape: `tool_call` carries `completedAtMs`, `startedAtMs`, `toolCallId`, `hookAdditionalContexts` alongside `*ToolCall`; `assistant` carries `model_call_id`; `result.usage` has aggregate `inputTokens`/`outputTokens`/`cacheReadTokens`).
- `src/cli/report.rs:814-919` (`recount` rewrites Claude workers' `sub_*` columns at `:882-897`, setting them to `NULL` if transcripts expired — hence FR-1 uses Cursor-only repair in `sync`).
- `src/db.rs:11` (`SCHEMA_VERSION = 3`), `:52-65` (`gates` table), `:115-149` (`COLUMNS` guarded `ALTER TABLE`), `:133` (`runs.hypothesis`), `:135-139` (`runs.findings_*`), `:769-812` (`insert_gate`, `gates`), `:1131` (unit test hardcodes `3`).
- `src/excerpt.rs:23-145` (`excerpt(&bytes, &project)` extracts failing lines and `^=== \d+\.` tier headings).
- `src/checkpoint.rs:190` (`gate red three times at checkpoint {n}: {line}` block title), `:612-780` (`gate_once` writes `runs/<id>/gates/<n>-<attempt>.log`, inserts cached gate at `:634` and live gate at `:753`, detects `oom_cap` at `:740-752`); `src/gatecache.rs:15-20` (`Entry` keeps `log: String`).
- `src/metrics.rs:539-577` (`record_exit` inserts worker-sourced gates at `:562` using `t.result_head`).
- `src/pack.rs:698-776` (`Pack::for_polish` writes `pr-body.md` path in `# PR body`, `CONTRACT_POLISH` in `# Contract`; `:2152-2165` unit test asserts exact polish section list).
- `assets/contract-polish.md:1-33` (line 1 currently says *"you write one file there, the PR body"*; `FINDINGS` return block at `:24-33`).
- `src/closeout.rs:345-357` (parses `FINDINGS` and calls `set_run_findings`), `:1138-1148` (writes scalar `set_run_log_counts` at ship).
- `src/docs/log.rs:68-91` (`Entry` struct fields: `id`, `kind`, `ts`, `slice`, `phase`, `flag`, `reference`, `verdict`, `covers`, `title`, `body`), `:208-242` (`add`).
- `src/cli/docs.rs:409-449` (`LogVerb::Add` calls `log::add(&dir, entry)` without touching `factory.db`).
- `src/main.rs:19-118` (`Command` enum and dispatch), `src/cli/mod.rs:1-19`, `src/lib.rs:1-46`.
- `src/skills.rs:21-103` (`NAMES`, `LINK_DIRS`, `FILES`), `:208-237` (`relock` requires version bump past tagged `v0.20.0`).
- `Cargo.toml:3` (`version = "0.20.0"`, `v0.20.0` already tagged); `tests/cockpit_mod.rs:19-39` requires `mods/cockpit/.claude-plugin/plugin.json:3`, `mods/cockpit/hooks/register.tsx:5`, and `mods/cockpit/tests/cockpit.test.tsx:5` to match `CARGO_PKG_VERSION`.
- `tests/metrics.rs:1092-1159` (`a_version_2_store_gains_retros_and_reports_the_same` hardcodes `3` at `:1153`, authorized); `tests/run.rs:257-281` (`opening_the_store_twice_applies_the_schema_once` hardcodes 7 tables at `:269-280`, authorized).
- `tests/skills_bundle.rs:34-75` (bundle/symlink parity), `:77-107` (`no_skill_or_asset_asks_for_a_numbered_decision` forbids `DEC-`), `:260-282` (`bundle_lock_matches`), `:590-596` (`every_skill_that_fills_a_date_names_utc`), `tests/init.rs:119,227` (loops over `NAMES`).
- `src/leaks.rs:42-72` (`ids!()` flags plan-id strings in un-allowlisted files); `docs/project.toml:13-72` (`[leaks] allow` read from `main`).
