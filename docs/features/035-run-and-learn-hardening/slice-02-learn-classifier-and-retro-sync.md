# Slice 02 — Gate failure classifier, other backfill, and retro step dedup

**Source**: [`prd.md`](prd.md) → §4 FR-2, §5 FR-3. **Depends on**: — (independent of slices 01 and 03; touches only `src/learn/` and `tests/learn.rs`)
**Created**: 2026-12-01

**Progress**: Expanded `classify_gate_failure` (`src/learn/classify.rs`) to match across excerpted/EXIT lines with a 40-line fallback when `excerpt` is empty and priority `oom > timeout > env > deps > complexity > build > lint > types > browser > test > other` (keeping tool-name `LINT`/`TYPES`/`BROWSER` gated on `hit || TIER || EXIT` so passing Prettier/typecheck lines do not shadow `test`/`build`); widened `unclassified_red_gates` (`src/learn/sync.rs`) to revisit `other` rows and skip unchanged `(class, sig)` updates; populated deduped deterministic `evidence_refs` on cross-repo `gate_red_rate` class scars (`src/learn/detect.rs`); deduplicated colliding normalized `retro_steps` by worst verdict `cut > tune > keep > other` preserving first-seen order (`src/learn/sync.rs`); added unit and integration tests (`src/learn/classify.rs`, `src/learn/sync.rs`, `tests/learn.rs`).
- Inner loop: 2 runs, 1 red, 3 min — caught: run 1 hit `tests/checkpoints` failure (24/35) because the worker `git` shim refused `git push -u origin feat/fixture` against the fixture's local bare remote (BLOCK-1, resolved to run targeted suites inside worker lanes); run 2 (`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q --lib && cargo test -q --test learn`) passed green (544 `--lib` + 10 `--test learn`, 5s). Full `cargo test` left to the checkpoint gate outside the worker shim per BLOCK-1.
- Deliberate red checks (all restored and green after):
  - `classify_real_gate_failure_logs_out_of_other`: failed on `cargo fmt diff` (`"other"` != `"lint"`) with new classifier branches removed.
  - `parse_retro_steps_deduplicates_normalized_steps_keeping_worst_verdict`: failed with `rows.len() == 3` instead of `2` with dedup disabled.
  - `learn_sync_reclassifies_other_gates_idempotently`: failed with `gates_classified == 0` instead of `1` when SQL filtered `IS NULL` only.
  - `cross_repo_gate_class_scar_carries_evidence_refs`: failed with `expected non-empty evidence_refs` when `Vec::new()` was passed.
  - `learn_sync_deduplicates_colliding_retro_steps`: failed with `errors: [UNIQUE constraint failed: retro_steps.repo, retro_steps.feature, retro_steps.step]` with dedup disabled.
- Deliberate deviations: none.
- Checkpoint cp-1: cp-1/FR-2.1/transcript.txt, cp-1/FR-3/transcript.txt.

**Slice**: After this slice, `classify_gate_failure` classifies `cargo fmt`, ESLint, Vitest, Pest, Pest mutation, PHP CRAP complexity, `composer`/`npm`/`cargo` audit advisories, and `build:check` asset lag into `deps`, `complexity`, `build`, `lint`, and `test` instead of `other`; `factory learn sync` idempotently reclassifies existing `other` rows whose gate logs are still on disk; cross-repo `gate_red_rate` class scars carry `evidence_refs`; and `parse_retro_steps` deduplicates colliding normalized step names by worst verdict (`cut > tune > keep > other`). Leaves `testguard`, `ci = local`, and the worker `git` shim to Slices 01 and 03.

## Current code / environment

- **Classifier misses context lines & known tools**: `src/learn/classify.rs:43-87` calls `excerpt::excerpt(bytes, project_patterns)` and runs `pick_class(&lines, oom)`. `src/excerpt.rs:93-135` (`CONTEXT = 2`) keeps `Script … returned with error code N` as a `hit = false` context line right after `before_exit`, but `pick_class` (`:73,79-82`) only matches `lint`, `types`, `browser`, and `test` on `l.hit || TIER.is_match(&l.text)` lines.
- **Backfill ignores existing `"other"` rows**: `unclassified_red_gates` (`src/learn/sync.rs:322-334`) filters `AND g.failure_class IS NULL`, so `backfill_red_gates` (`:280-308`) never revisits rows already stamped `"other"`.
- **Empty `evidence_refs` on cross-repo class scars**: `detect_gate_red_rate` (`src/learn/detect.rs:601-642`) passes `Vec::new()` at `:633`. Note `by_repo` (`:519`) already carries `(red, cached, fc, run_id)` (`GateSnap` at `:504`).
- **Duplicate normalized retro steps hit `PRIMARY KEY`**: `retro_steps` (`src/db.rs:143-151`) has `PRIMARY KEY (repo, feature, step)`. `parse_retro_steps` (`src/learn/sync.rs:183-214`) emits one row per markdown table row without deduping after `normalize_step` (`:235-263`), causing `UNIQUE constraint failed` when two rows normalize to the same key (e.g., `"Polish — second opinion"` `tune` + `"Polish — second opinion fallback"` `keep`).
- **Deliberate non-change (prd §11)**: *Not handled: schema migration to drop `PRIMARY KEY (repo, feature, step)` on `retro_steps`.* Keep `src/db.rs` schema unchanged.

## Tasks

### 1. Expand `classify_gate_failure` taxonomy and match all excerpt lines — high — blocked by: —
**Source**: §4 FR-2: "Expand `src/learn/classify.rs` to match failure classes across all excerpted lines (both hit and context lines, so `Script … handling the <event> event returned with error code <N>` context lines kept by `excerpt` participate directly) — falling back to scanning the last 40 non-empty lines of `bytes` only when `excerpt` returns empty — with priority order: `oom`, `timeout`, `env`, `deps`, `complexity`, `build`, `lint`, `types`, `browser`, `test`, `other`."

`src/learn/classify.rs`.
- Add regexes and priority branches in `pick_class` matching across all excerpted lines (and, only when `lines.is_empty()`, the last 40 non-empty lines of `bytes`):
  - `oom`: existing `oom || OOM_TEXT`
  - `timeout`: existing `TIMEOUT` plus `returned with error code 124`
  - `env`: existing `ENV`
  - `deps`: `(?i)composer audit|deps:audit|npm audit|cargo audit|CVE-\d{4}-|github\.com/advisories/|affected by [1-9]\d* vulnerabilit`
  - `complexity`: `(?i)above CRAP|test:crap|handling the crap event`
  - `build`: `(?i)build:check|public/build lags|handling the build(?::check)? event`
  - `lint`: existing `LINT` plus `(?m)^Diff in ` and `(?i)✖\s*\d+\s+problem|potentially fixable with the .*--fix`
  - `types`: existing `TYPES`
  - `browser`: existing `BROWSER`
  - `test`: existing `TEST` plus `(?i)__pest_evaluable_|vendor/bin/pest|handling the test event|mutating \d+ changed class|\|\s*[1-9]\d*\s+failed\b|handling the mutat(?:e|ion) event`
  - `other`: fallback.

**The trap**: Keep `oom`, `timeout`, `env`, `deps`, `complexity`, `build` checked ahead of `lint`/`types`/`browser`/`test` so e.g. a log that ran passing `prettier` / `vue-tsc` lines before failing on `build:check` or `composer audit` is not misclassified as `lint` or `types`! Specifically, check that passing `"All matched files use Prettier code style!"` or `"npm notice run eslint ."` in context lines does NOT trigger `lint` ahead of `build:check`/`test:crap`/`deps:audit` (matching `LINT`/`TYPES`/`BROWSER` on `hit || TIER || exit-line` or ordering `deps`/`complexity`/`build` above `lint` — verify against the real `build:check` log shape where `prettier --check` and `vue-tsc` appear right above `build:check: public/build lags`!).

**Acceptance:** Unit tests in `src/learn/classify.rs` (`classify_real_gate_failure_logs_out_of_other`) feed realistic logs covering:
1. `cargo fmt --check` (`Diff in /path/src/db.rs:1172:`) → `lint`
2. ESLint (`✖ 1 problem (1 error, 0 warnings)` and `--fix`) → `lint`
3. Vitest (`❯ tests/preview-page-url.test.tsx (4 tests | 1 failed)`) → `test`
4. Pest (`P\Tests\Feature\Foo::__pest_evaluable_bar`, and `vendor/bin/pest ... handling the test event returned with error code 143` after passing `prettier`/`vue-tsc`) → `test`
5. Pest mutation (`mutating 45 changed class(es)`) → `test`
6. PHP CRAP (`1 method(s) above CRAP 30` / `artisan test:crap handling the crap event returned with error code 1`) → `complexity`
7. `composer audit` CVE table + `Script @composer audit handling the deps:audit event returned with error code 1` → `deps`
8. `npm audit` advisory (`https://github.com/advisories/GHSA-...`) → `deps`
9. `build:check` (`build:check: public/build lags ...` preceded by `prettier --check` and `vue-tsc --noEmit` lines) → `build`
Each test fails (returns `"other"` or wrong class) if the new classification rules are removed.

### 2. Idempotent `other` reclassification on sync and cross-repo `evidence_refs` — high — blocked by: 1
**Source**: §4 FR-2: "widen `unclassified_red_gates` (`src/learn/sync.rs:322-334`) from `AND g.failure_class IS NULL` to `AND (g.failure_class IS NULL OR g.failure_class = 'other')` and only count/update a row in `backfill_red_gates` when the newly classified `(class, sig)` differs from the stored `(failure_class, failure_sig)` (or stored was `NULL`). In `src/learn/detect.rs:601-642`, collect the qualifying `run_id`s per class across qualifying repos and pass them into `make_scar` instead of `Vec::new()`."

`src/learn/sync.rs`, `src/learn/detect.rs`, `tests/learn.rs`.
- Update SQL in `unclassified_red_gates` (`src/learn/sync.rs:331`) to `AND (g.failure_class IS NULL OR g.failure_class = 'other')`.
- In `backfill_red_gates` (`:291-306`), skip calling `db.update_gate_failure` and incrementing `n` when `g.failure_class.as_deref() == Some(class.as_str()) && g.failure_sig.as_deref() == Some(sig.as_str())`.
- In `detect_gate_red_rate` (`src/learn/detect.rs:601-642`), track `class_runs: HashMap<String, BTreeMap<String, Vec<String>>>` (or per-repo `Vec<String>`), collect `run_id`s from qualifying repos (deduped in deterministic order), and pass them to `make_scar` at `:633`.

**Acceptance:**
- Integration test `learn_sync_reclassifies_other_gates_idempotently` in `tests/learn.rs` seeds a red checkpoint gate already stamped `failure_class = 'other'` with a `composer audit` gate log on disk, runs `factory learn sync --json` twice, and asserts first run reclassifies the row to `deps` with `gates_classified == 1` and second run reports `gates_classified == 0`. Fails if `unclassified_red_gates` only checks `IS NULL` or counts unchanged updates.
- Integration test `cross_repo_gate_class_scar_carries_evidence_refs` in `tests/learn.rs` seeds ≥3 red gates of the same class across 2 repos, runs `factory learn --all-repos --no-sync --json`, and asserts the `gate_red_rate:factory:class:*` scar has non-empty `evidence_refs` containing the seeded `run_id`s. Fails if `:633` passes `Vec::new()`.

### 3. Deduplicate colliding normalized `retro_steps` by worst verdict — high — blocked by: —
**Source**: §5 FR-3: "In `parse_retro_steps` (`src/learn/sync.rs:183-214`), deduplicate rows by normalized `step` within the feature before returning them, preserving first-seen order. When two rows share the same normalized `step`, keep the row with the higher-severity verdict under `cut > tune > keep > other` (on a tie, keep the earlier row)."

`src/learn/sync.rs`, `tests/learn.rs`.
- Add `verdict_rank(v: &str) -> u8` (`"cut" => 3, "tune" => 2, "keep" => 1, _ => 0`) and deduplicate `out` by `row.step` inside `parse_retro_steps` (`src/learn/sync.rs:183-214`), keeping the first slot's index and replacing its row only when `verdict_rank(&row.verdict) > verdict_rank(&existing.verdict)`.

**Acceptance:**
- Unit test `parse_retro_steps_deduplicates_normalized_steps_keeping_worst_verdict` in `src/learn/sync.rs` parses a retro table with duplicate `polish_second_opinion` rows (`tune` then `keep` → keeps `tune`; `keep` then `cut` → keeps `cut`; `keep` then `keep` → keeps first row's cost/caught) and asserts single unique row per step. Fails if dedup is removed or uses last-row-wins.
- Integration test `learn_sync_deduplicates_colliding_retro_steps` in `tests/learn.rs` writes a `retro.md` with `"Polish — second opinion"` (`tune`) and `"Polish — second opinion fallback"` (`keep`), runs `factory learn sync --json`, asserts exit 0, `errors: []`, `retro_steps == 1`, and reads back `verdict = 'tune'` from `retro_steps` in `factory.db`. Fails with `UNIQUE constraint failed` if dedup is removed.

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
Rows **FR-2** and **FR-3** of [`prd.md`](prd.md) §9 QA plan:
- **FR-2:** run `cargo test --lib learn::classify` and `cargo test --test learn` — verify real-log fixtures classify to `deps`/`complexity`/`build`/`lint`/`test`, `sync` reclassifies an existing `other` row once (`gates_classified: 1` then `0`), and cross-repo `class:*` scar carries non-empty `evidence_refs`.
- **FR-3:** run `cargo test --lib learn::sync` and `cargo test --test learn` — verify duplicate normalized retro step rows sync with exit 0, `errors: []`, and store the worst verdict (`cut > tune > keep > other`).

**Acceptance:** after the checkpoint, transcripts for FR-2 and FR-3 are recorded in **Progress**.

**Code-review fixes (2026-12-01).**
- `deps` classification ignores install-hint tail lines; advisory/CVE patterns still win on context (`src/learn/classify.rs`).
- Fallback tail scan no longer marks every line `hit`, so tier headers from passing steps do not masquerade as lint failures (`src/learn/classify.rs`).
- Cross-repo `evidence_refs` cap keeps newest run ids, not lexicographic prefix order (`src/learn/detect.rs`).
- Retro dedup integration test orders `keep` before `tune` so first-wins regressions fail (`tests/learn.rs`).
