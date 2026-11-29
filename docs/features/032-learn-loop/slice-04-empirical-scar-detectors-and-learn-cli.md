# Slice 04 — Deterministic empirical scar detectors and factory learn CLI

**Source**: [`prd.md`](prd.md) → §2, §6, §10, §12, §13. **Depends on**: Slice 03 *(extends `src/learn/mod.rs` and `src/cli/learn.rs` and invokes `learn::sync::sync` on default `factory learn`)*
**Created**: 2026-11-28

**Progress**: cp-2/FR-4.1/gate-transcript.txt

**Slice**: Implements all 7 deterministic empirical scar detectors (`src/learn/detect.rs`), the exact ranking formula and 3-scar anti-fatigue cap (printing `no signals above threshold` when clean), `unharvested_shipped` count reporting, and wires default `factory learn [--repo] [--all-repos] [--all] [--no-sync] [--json]` in `src/cli/learn.rs`. Leaves `proposals` evaluation and `due_proposals` population to Slice 05.

## Current code / environment

- **`src/learn/mod.rs` & `src/cli/learn.rs`**: Created in Slices 01 & 03; currently expose `classify`, `sync`, and `factory learn sync`.
- **`src/checkpoint.rs:190`**: Block title shape is `gate red three times at checkpoint {n}: {line}`. Normalizing block reasons must take the prefix before `:` AND strip ` at checkpoint \d+` (case-insensitive) so checkpoints 1..N group into `gate red three times`.
- **`src/docs/board.rs`**: `board::scan(repo)` (or lightweight read of `docs/features/*/state.toml`) tells how many live features in a repo have `status = "shipped"` for `unharvested_shipped`.
- **Leaks rule (`prd.md` §2)**: `src/learn/detect.rs` and new `tests/learn.rs` are NOT in `main`'s `[leaks] allow`! Never write literal plan-id strings (`AD-1`, `BLOCK-1`, `PRD-001`, `FR-1`, `slice-01`) anywhere in `src/learn/detect.rs` or `tests/learn.rs` — use neutral synthetic IDs in test fixtures (e.g. `"b1"`, `"d1"`, `"r1"`, `"001"`).
- **Deliberate non-changes (`prd.md` §12)**: Fixed v1 thresholds only (no `[learn]` config knobs in `config.toml`); do not scan `docs/ideas/`; do not add cockpit nudges.

## Tasks

### 1. Implement the 7 deterministic scar detectors and ranking/cap engine — high — blocked by: —
**Source**: §6 FR-4: "Seven deterministic scar detector IDs… exact ranking formula `(score DESC, scope_rank DESC, id ASC)`… default output takes at most 1 top scar per `detector` and caps the list at 3 scars… `--all` lifts both".

`src/learn/mod.rs`, `src/learn/detect.rs`.
- Export `pub mod detect;` in `src/learn/mod.rs`.
- Define `Scar { id, scope, detector, repos, title, detail, evidence_count, evidence_refs, recommended_tier, suggested_invariant, score }` (`Serialize`) and `UnharvestedRepo { repo, count }` (`Serialize`).
- Implement `pub fn detect(db: &Db, scope_repo: Option<&Path>, all_repos: bool) -> Result<Vec<Scar>>` with all 7 exact detector IDs and thresholds from `prd.md` §6:
  1. `gate_red_rate` (`weight = 2`): non-cached driver checkpoint red rate ≥ 20% with ≥ 5 gates in a repo, OR ≥ 3 red gates sharing `(repo, failure_class)` (non-null), OR ≥ 2 `fix_empty` events in a repo; Scope C (`factory`) when the same non-null `failure_class` has ≥ 3 red gates in each of ≥ 2 repos.
  2. `rubber_stamp_guard` (`weight = 3`) & 3. `block_repeat` (`weight = 2`): parse `checkpoint_blocked`, `closeout_blocked`, `slice_blocked` events, extract `question`/`reason`, normalize (prefix before `:`, strip ` at checkpoint \d+`, trim, lowercase, cap 48 chars). Run per-repo pass (`project`) AND cross-repo aggregate pass (`factory`) across keys appearing in ≥ 2 distinct repos. Pair with `block_answered` on `(run_id, block_id)`: `rubber_stamp_guard` fires at ≥ 5 paired answers with ≥ 80% short rubber-stamps (`allow`, `proceed`, `yes`, `ok`); `block_repeat` fires at ≥ 3 blocks (suppressed for same `(scope, key)` when `rubber_stamp_guard` fired).
  4. `finding_blind_spot` (`weight = 3`): in `findings`, ≥ 3 rows with `severity IN ('high','medium')` and `disposition != 'rebutted'` sharing `(repo, category)` (or same `category` across ≥ 2 repos → `factory`; `refactor_idea` tier if ≥ 3 share top-level file directory prefix); fallback when a repo has 0 rows in `findings`: ≥ 5 runs with `findings_high IS NOT NULL` averaging ≥ 2.0 `findings_high`.
  5. `review_signal` (`weight = 1`, Scope B `conventions`, per repo): ≥ 3 `changed` verdicts in `log_entries` (overturn cluster, noting `docs/decisions.md` heading count on disk if readable), OR ≥ 10 reviewed `decide` entries with ≥ 90% `kept` (or ≥ 5 with 100% `kept`) for silent rubber-stamping.
  6. `retro_tune_cluster` (`weight = 1`): `retro_steps.step` with `verdict IN ('tune','cut')` ≥ 3 times in one repo (`project`), or ≥ 3 times total across ≥ 2 distinct repos (`factory`).
  7. `pack_or_telemetry_anomaly` (`weight = 3`, Scope C `factory`): any `(role, section)` in `workers.pack_parts` > `50_000` chars on ≥ 3 workers, OR any provider with `tool = 'CompletedAtMs'` rows, OR ≥ 100 non-subagent `tool_calls` where `kind = 'other'` > 50%.
- Implement deterministic ranking `rank_and_cap(scars, all)`: sort by `(score DESC, scope_rank DESC, id ASC)` where `scope_rank` is `factory = 3`, `project = 2`, `conventions = 1`; when `!all`, keep at most 1 top scar per `detector` and truncate to 3.
- Implement `unharvested_shipped(repos: &[PathBuf]) -> Vec<UnharvestedRepo>` scanning `docs/features/*/state.toml` for `status = "shipped"` (capped regular-file reads).

**The trap:** Match `block_answered` JSON keys carefully (`src/events.rs`: `CheckpointBlocked`/`CloseoutBlocked`/`SliceBlocked` carry `block_id`, while `BlockAnswered` carries `id` and `text` — verify exact field names in `src/events.rs`!).

**Acceptance:** Unit tests in `src/learn/detect.rs` verify block-title normalization (`gate red three times at checkpoint 1` == `checkpoint 2`), deterministic ranking order, and 3-scar cap (fails if normalization keeps checkpoint number or ranking tie-breaks differ).

### 2. Wire default `factory learn` flags/output and add `tests/learn.rs` — high — blocked by: 1
**Source**: §6 FR-4: "`factory learn [--repo <path>] [--all-repos] [--all] [--no-sync] [--json]`… prints `no signals above threshold` and exits `0` when clean… `--json` prints `{ sync, due_proposals, scars, unharvested_shipped }`".

`src/cli/learn.rs`, `tests/learn.rs`.
- Extend `LearnArgs` with top-level flags `--repo <path>`, `--all-repos`, `--all`, `--no-sync`, `--json` when no subcommand is given.
- Run `sync` unless `--no-sync`, then `detect`, then `rank_and_cap`; populate `due_proposals: Vec<Value>` as empty array (Slice 05 populates it).
- When `scars.is_empty()` and `due_proposals.is_empty()` and `!json`, print `no signals above threshold` and return `Ok(0)`.
- Create `tests/learn.rs` (zero literal plan-id strings!) with integration test `learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean` proving all 4 criteria of FR-4 Acceptance: (1) clean 2-run DB prints `no signals above threshold` exit 0; (2) 6 `unauthorized test change` blocks across 2 repos (3+3) with 5 `"allow"` answers emits Scope C `rubber_stamp_guard`, and 3 `gate red three times at checkpoint {1,2,3}: err` blocks group into one `block_repeat` scar; (3) 5 red `test` driver gates in repo A emits Scope A `gate_red_rate`; (4) seeding 6 distinct detectors returns `scars.len() == 3` in exact `(score DESC, scope_rank DESC, id ASC)` order by default and `6` with `--all`.

**The trap:** Keep `tests/learn.rs` 100% free of `PRD-\d+`, `FR-\d+`, `AD-\d+`, `BLOCK-\d+`, `slice-\d+` literals (use neutral IDs like `"b1"`, `"d1"` in synthetic JSON payloads) so `factory leaks` is clean!

**Acceptance:** `learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean` passes (fails if default cap is > 3, if clean DB prints non-empty scars, or if cross-repo `rubber_stamp_guard` fails to sum across repos).

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
**Source**: §10 QA plan FR-4.
- `FR-4`: run `learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean`.

**Acceptance:** checkpoint transcript shows the test green.

**Code-review fixes (2026-11-28).**
- `review_signal` rubber-stamping queried impossible `decision`+`verdict` rows — now reads `review` entries with verdicts.
- Per-repo block scars keyed by `repo:key` so one repo's rubber-stamp no longer suppresses another's repeats; duplicate block events deduped by `(run_id, block_id)`.
- Gate red and kept-rate detail strings show human percentages; `--repo` resolved through `canonical_repo_root` for detect/sync scope.
- Gate failure classifier tightened (OOM/env on full excerpt, safer test/lint patterns).
