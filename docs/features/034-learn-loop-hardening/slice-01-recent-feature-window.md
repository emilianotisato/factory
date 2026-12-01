# Slice 01 — Recent-feature window and decide-only scar

**Source**: [`prd.md`](prd.md) → §3 FR-1, §4 FR-2, §5 FR-3. **Depends on**: — (the spine: it fixes the ranking that triggered the PRD)
**Created**: 2026-11-30

**Progress**: Built `WINDOW_FEATURES = 10` and `recent_features()` per-repo activity ranking in `src/learn/detect.rs`, wired it into all 6 detectors (including block answers, `detect_finding_blind_spot` fallback `runs`, and `CompletedAtMs`/`tool_other_rate` telemetry), joined `detect_review_signal`'s `kept:` query to `log_entries` decisions with `kind = 'decision' AND flag = 'decide'`, and added the window header, empty message, and `LearnJson.window_features` in `src/cli/learn.rs`. Added `learn_scars_count_only_each_repos_last_ten_features` and `rubber_stamp_scar_ignores_fyi_reviews` plus window assertions in `tests/learn.rs` and unit tests in `src/learn/detect.rs`. Deliberate reds verified: removing the gate window filter failed `learn_scars_count_only_each_repos_last_ten_features` (`gate_red_rate` fired on `win-run-001`/`win-run-002`); dropping the `flag = 'decide'` join failed `rubber_stamp_scar_ignores_fyi_reviews` (`kept:` scar fired at `12/12 kept (100%)`); reverting the empty/header lines failed `learn_plain_text_renders_scar_details_refs_and_unharvested_footer` (got `"no signals above threshold"`). Inner loop: 3 runs, 2 red, 2 min — run 1 caught `pack_doc: bool` in a new unit test; run 2 hit BLOCK-1 (worker `git push` shim rejecting 4 pre-existing tests); run 3 (after BLOCK-1 Option 3 resolution: `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q --test learn --test docs_log && cargo test -q --lib -- --skip resolve_base_ref --skip default_branch_reads_origin_main`) passed in 7s (`docs_log` 10/10, `learn` 5/5, `--lib` 536/536 with 4 skipped). Deviations: none (targeted inner loop per BLOCK-1 resolution; full gate runs at checkpoint). cp-1 FR-1.1: cp-1/FR-1.1/transcript.txt · FR-2: cp-1/FR-2/transcript.txt · FR-3: cp-1/FR-3/transcript.txt · FR-1.2: deferred (Human? = yes).

**Slice**: After this slice, every `factory learn` scar counts only rows from each repo's 10 most recently active features. The rubber-stamp `review_signal` `kept:` scar counts only reviews of `decide`-flagged decisions. The output names the window. Sync behaviour is untouched and belongs to slice 02.

## Current code / environment

- **`detect()` has no filter**: `src/learn/detect.rs:117-126` runs six detectors, and each reads its whole source. The sources are gates `:418`, `fix_empty` events `:549`, block events `:203` and answers `:258`, findings `:579`, runs' `findings_high` `:681`, log entries `:712` and `:753`, retro steps `:791`, workers' `pack_parts` `:846`, and tool calls `:901`, `:921` and `:925`. Every one of them must take the window, or a scar keeps its lifetime count.
- **Repo and feature keys**: `runs(repo, feature, started_at)` (`src/db.rs:18-27`). `log_entries(repo, feature, entry_id, ts, flag, ref_id, verdict)` (`:127-142`). `findings(repo, feature)` (`:112-124`). `retro_steps(repo, feature)` (`:143-150`). Events, gates, workers and tool calls reach repo and feature through `run_id → runs`. Feature ids are zero-padded text (`"033"`) in all of these. `retros.feature` is an INTEGER, but no detector reads it.
- **The window rule (prd §3)**: a feature's activity is the newest of `MAX(runs.started_at)` and `MAX(log_entries.ts)` for its `(repo, feature)`. A feature with neither ranks after every dated one. Ties and undated features order by feature id, highest first. The 10 top-ranked features per repo are recent. The window is a fixed constant of 10, with no flag (prd §8 OPEN-2).
- **Rubber-stamp query**: `src/learn/detect.rs:753` selects `kind = 'review' AND ref_id IS NOT NULL AND verdict IS NOT NULL` with no join to the decision's flag. The decision is the `log_entries` row with `entry_id = review.ref_id` in the same `(repo, feature)`, and its `flag` is `'decide'`, `'fyi'` or NULL. The same function emits the overturn scar (`:712-750`, id `…:overturn:<repo>`). Leave that scar's logic alone, but it takes the window too.
- **Output today**: `src/cli/learn.rs:239-291`. `LearnJson` is at `:81-86`. The empty case prints `no signals above threshold` (`:263-264`). The scars print through `format_scar_lines` (`:282-286`), after the proposal lines.
- **Existing test**: `tests/learn.rs:80-404` (`learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean`). `seed_run_at` (`:27-35`) hard-codes feature `'001'`. Retro steps for `002` and `003` have no runs or logs (`:322-336`). Under the undated rule all three stay inside the window, and the test's 6 detectors must still fire. `tests/learn.rs:713` asserts plain-text output: update its expected lines for the header from FR-3.
- **Deliberate non-changes**: thresholds, weights, `rank_and_cap` and the proposal evaluator (`src/learn/proposals.rs`) stay as they are (prd §1, §11). *Not handled: a configurable window or lifetime view* (prd §11). Do not add a flag.

## Tasks

### 1. A recent-feature set every detector filters on — high — blocked by: —
**Source**: §3 FR-1: "A feature is *recent* when it is among its repo's 10 most recently active features. … Every source query listed above counts only rows that belong to a recent feature, the block answers included."

`src/learn/detect.rs`. Add `pub const WINDOW_FEATURES: usize = 10`. Compute the recent `(repo, feature)` set once in `detect()`, from `runs` and `log_entries` plus the undated features that appear only in `findings` and `retro_steps`, ranked per the rule above. Then pass it to every detector. Filter either in SQL (a CTE or temp table joined on `repo, feature`) or in Rust after the query. Pick one way and use it in every detector. Rows that reach repo and feature through `run_id` join `runs`. The repo-less telemetry queries (`:901`, `:921`, `:925`) count only tool calls whose run is in a recent feature.

**The trap**: `detect_finding_blind_spot`'s second pass enumerates `SELECT DISTINCT repo FROM runs` and then `runs … findings_high` (`:672-690`). Both need the window, or a repo's old runs still average in.

**Acceptance:** a new test `learn_scars_count_only_each_repos_last_ten_features` seeds one repo with 12 features. The 2 oldest by activity hold the only red checkpoint gates. `factory learn --repo <it> --json` has no gate-red scar. Moving those reds onto a recent feature's run makes the scar appear. A second case seeds feature `050` with the oldest activity and `005` with the newest: `050`'s rows are excluded while `005`'s count. It fails, with the scar present for the old reds, if the filter is removed from the gate query.

### 2. The rubber-stamp scar counts `decide` reviews only — high — blocked by: 1
**Source**: §4 FR-2: "Count a review only when its referenced decision in the same `(repo, feature)` has `flag = 'decide'`. … Thresholds stay."

`src/learn/detect.rs:753`. Join each review to its decision (`d.repo = r.repo AND d.feature = r.feature AND d.entry_id = r.ref_id AND d.kind = 'decision' AND d.flag = 'decide'`), then apply the window. Keep the scar's id, title and thresholds.

**Acceptance:** a new test `rubber_stamp_scar_ignores_fyi_reviews` seeds, inside the window, 10 kept reviews of `fyi` decisions plus 2 kept reviews of `decide` decisions. `factory learn --json --all` has no scar with id `review_signal:conventions:kept:<repo>`. Seeding 6 kept `decide` reviews instead gives that scar with detail `6/6 kept (100%)` and exactly those 6 review ids in refs. It fails if the flag join is dropped, because the first case then fires at 12/12.

### 3. The output names the window — medium — blocked by: 1
**Source**: §5 FR-3: "When scars print, the line `scars from each repo's last 10 features` comes before the first scar line. The empty message becomes `no signals above threshold in each repo's last 10 features`. `--json` gains `"window_features": 10` at the top level."

`src/cli/learn.rs`. Build both strings from `WINDOW_FEATURES`. Add `window_features` to `LearnJson`. Proposal lines stay as they are and come before the header.

**Acceptance:** `tests/learn.rs:713`'s plain-text test asserts the header occurs exactly once, directly before the first scar line. The silent case asserts the new empty message. A `--json` assertion checks `window_features == 10`. Each fails on today's output.

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q`. This is the inner loop. The full gate runs at this slice's checkpoint.

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
Rows FR-1, FR-2 and FR-3 of `prd.md` §9. Run the three tests above and keep their transcripts. The human real-data row (FR-1–3, `factory learn --all-repos` on the live store) is the owner's, after merge, through `qa-guide.md`. Do not run it against the live store from a lane.

**Acceptance:** after the checkpoint, each row has its test transcript in Progress.
