---
number: 034
slug: learn-loop-hardening
title: "Learn loop hardening: recent scars and safe sync"
type: enhancement
created: 2026-11-30
author: Emiliano Tisato
summary: |
  `factory learn` scars read only each repo's last 10 features by latest activity, so fixed problems age out. The rubber-stamp scar counts `decide` reviews only. Sync reports and survives per-feature errors, and the Cursor repair is one transaction per run. Agreed 2026-11-30.
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-034 — Learn loop hardening: recent scars and safe sync

## 1. Why now

`/reflect` and `factory learn` rank scars to decide what to fix next. Today the two top scars mislead, and sync can lose data or hide failures.

**Bugs hit (2026-11-30, while choosing the next PRD):**

- **Stale scars lead the list.** "Pack bloat: checkpoint/gate_transcript, 140 workers" (score 420) cites October runs (`026-20261015-da46` and `028-20261015-0ad9` from cody-agent, `016-20261020-0bba` from prokeycloud, …). PRD-033 shipped that cap on 2026-11-29. Every detector reads every row ever stored, so a fixed problem never leaves the ranking.
- **The rubber-stamp scar measures the wrong thing.** It reports "Silent rubber-stamping on decide entries — 213/230 kept (93%)" for this repo. The archived logs hold the same 230 reviews: 165 are of `fyi` entries, and keeping an `fyi` is the expected outcome. Since PRD-020, this repo logged only 12 reviews of `decide` entries in total.

**Bugs found by PRD-032's second opinion, parked as an idea, not yet hit:**

- **The Cursor repair can lose telemetry for good.** It deletes a worker's tool calls, then reinserts them, with no transaction. If the insert fails, the `CompletedAtMs` rows that select the run for repair are gone, so the run is never retried.
- **Sync errors vanish.** `sync()` drops each repo's error, and the first error in a repo skips the rest of that repo.

**Left alone:** the proposal evaluator (`src/learn/proposals.rs`), which already has its own `window_runs`. The scar thresholds, weights and the top-3 cap also stay as they are.

## 2. Blast radius

- **`factory learn` and `factory learn --json`, read by `/reflect` and the owner.** Fewer scars, smaller counts and fewer refs, because old rows drop out. `--json` gains one field (FR-3) and `sync` gains an `errors` list (FR-4). Both are additive, and no consumer parses `sync` today beyond printing it.
- **`factory learn sync`.** It gains stderr lines on error. The exit code stays 0.
- **`factory.db`.** No schema change. The Cursor repair writes the same rows, inside a transaction.

## 3. FR-1 — Scars read each repo's last 10 features

**Today.** `detect()` (`src/learn/detect.rs:117`) runs six detectors, and none filters by time. Each query reads its whole table: gates (`:418`), `fix_empty` events (`:549`), block events (`:203`) and their answers (`:258`), findings (`:579`), runs' `findings_high` (`:681`), log entries (`:712`, `:753`), retro steps (`:791`), workers' `pack_parts` (`:846`) and tool calls (`:901`, `:921`, `:925`). Every source carries a repo and a feature, either directly or through `runs` (`run_id` → `runs.repo`, `runs.feature`). The feature ids in `runs`, `findings`, `log_entries` and `retro_steps` are the same zero-padded text (`"033"`). `retros.feature` is an INTEGER, but no detector reads `retros`.

**Decision (2026-11-30).** A feature is *recent* when it is among its repo's 10 most recently active features. A feature's activity is the newest of its runs' `started_at` and its log entries' `ts`. A feature with neither (only retro steps or findings, say) ranks after every dated feature. Ties, and undated features, order by feature id, highest first. Every source query listed above counts only rows that belong to a recent feature, the block answers included. A multi-repo scar is aggregated after the per-repo filter. The two repo-less telemetry scars (`completed_at_ms`, `tool_other_rate`) count only tool calls from recent features' runs. The window is a fixed constant of 10, with no flag.

*Accepted cost:* a lifetime view is gone. Anyone wanting it has to query `factory.db` by hand. A problem that stopped happening still shows until 10 newer features replace the old ones in that repo, and a dormant repo keeps its scars. That is deliberate: nothing in that repo proved the fix yet. *Why the alternatives lost:* a day window drops a quiet repo's scars while nothing changed, and shrinks a busy repo to a few features. The highest feature number is wrong when PRDs ship out of number order, which the docs convention allows.

**Acceptance.** Seed a repo with 12 features, where the 2 oldest by activity hold the only gate reds (or pack bloat). `factory learn --repo <it>` prints no such scar. Move those reds into a recent feature and the scar returns. Seed one feature with a high number but the oldest activity: its rows are excluded while a lower-numbered, newer feature's rows count.

## 4. FR-2 — The rubber-stamp scar counts `decide` reviews only

**Today.** `detect_review_signal` (`src/learn/detect.rs:753`) selects every `log_entries` row with `kind = 'review'` and a verdict, whatever the flag of the entry it reviews. It then titles the scar "Silent rubber-stamping on decide entries". The flag lives on the decision row (`log_entries.flag`), and a review points at it by `ref_id` = the decision's `entry_id`, within the same repo and feature.

**Decision (2026-11-30).** Count a review only when its referenced decision in the same `(repo, feature)` has `flag = 'decide'`. Reviews of `fyi` entries, of unflagged entries, or with a dangling ref are not counted. Thresholds stay (`n >= 5`, `rate >= 0.9` at `n >= 10`, or all kept). The FR-1 window applies.

*Accepted cost:* small repos rarely reach `n >= 5` `decide` reviews in 10 features, so the scar will mostly be silent. That is the honest reading of today's data.

**Acceptance.** The scar in question is `review_signal` with id `review_signal:conventions:kept:<repo>`, not the overturn scar (`…:overturn:<repo>`) and not `rubber_stamp_guard`. Seed 10 kept `fyi` reviews plus 2 kept `decide` reviews: no `kept:` scar. Seed 6 kept `decide` reviews: the `kept:` scar fires with `6/6 kept`, and its refs are those 6 reviews only.

## 5. FR-3 — The output names the window

**Today.** Plain-text `factory learn` prints proposals, then scars, then the unharvested footer (`src/cli/learn.rs:263-290`). With nothing to show it prints `no signals above threshold`. `LearnJson` (`:81`) has no window field.

**Decision (2026-11-30).** When scars print, the line `scars from each repo's last 10 features` comes before the first scar line. The empty message becomes `no signals above threshold in each repo's last 10 features`. `--json` gains `"window_features": 10` at the top level. Proposal lines are unchanged, since they have their own window.

**Acceptance.** Plain-text output with scars starts its scar block with the header line. The empty output prints the new message. `--json` carries `window_features: 10`.

## 6. FR-4 — Sync reports errors and keeps going

**Today.** `sync()` discards each repo's error (`src/learn/sync.rs:51-53`, `let _ = e`). Inside `sync_repo` (`:58-99`, the `?`s on `:88-95`), the first `?` from `sync_feature_log`, `sync_feature_retro`, `backfill_red_gates` or `repair_cursor_runs` ends that repo, and later features are never synced. A malformed log row is already skipped by the log parser (`src/docs/log.rs:159`), so only IO and database errors reach here. `repair_cursor_runs` (`:333-345`) counts an `Err` as skipped and drops its message.

**Decision (2026-11-30).** An error is caught at the smallest unit that failed: one feature's log, one feature's retro, a repo's gate backfill, or one Cursor run's repair. That unit is skipped, and sync continues with the next one. Each error becomes one entry `{repo, feature (or null), step, message}` in a new `SyncSummary.errors` list. The step is one of `log`, `retro`, `gates` or `cursor`. Each error also prints one stderr line, `learn sync: <repo> <feature|-> <step>: <message>`, from both `factory learn sync` and `factory learn`. Both still exit 0, and scars still print. A Cursor repair error is still counted in `cursor_skipped`, and its message is kept too.

*Accepted cost:* a broken repo syncs partially, and its scars may read from a mix of fresh and stale rows. The stderr line is what tells the owner.

**Acceptance.** With two features where the first's `log.jsonl` is unreadable (a directory in its place, or mode 000), `factory learn sync` exits 0 and syncs the second feature's entries. It prints one `learn sync:` stderr line naming the repo, the first feature and `log`. `--json` lists the same error in `errors`. A clean sync has `errors: []`.

## 7. FR-5 — The Cursor repair is one transaction per run

**Today.** `repair_one_cursor_run` (`src/learn/sync.rs:359-411`) loops over a run's ended Cursor workers (`:394-410`). Per worker it calls `delete_worker_tool_calls` (`src/db.rs:989`, a bare `DELETE`), then `update_worker_usage`, then `metrics::insert_calls`, each committing on its own. `insert_calls` reaches `Db::insert_tool_calls`, which opens its own `unchecked_transaction` (`src/db.rs:1183-1184`). A failure after the delete leaves the worker with no tool calls and no `CompletedAtMs` row. `cursor_broken_runs` (`:347`) then no longer selects the run, so the loss is permanent. The pattern for a transaction already exists in `replace_run_findings` (`src/db.rs:995-997`, `unchecked_transaction`).

**Decision (2026-11-30).** All of a run's worker repairs (delete, usage update, reinsert) run in one transaction, committed only when every worker succeeded. Any error rolls back the whole run, which leaves it selectable for the next sync, and reports it through FR-4. Reading the stream files stays outside the transaction, before it starts. SQLite refuses a `BEGIN` inside an open transaction, so the inner write paths this repair calls (`insert_tool_calls` at least) must nest. They switch to a `SAVEPOINT`, which opens a transaction when none is open and nests inside one that is. Every other caller keeps its behaviour. *Corrected 2026-11-30:* an earlier draft pointed at `replace_run_findings` as the pattern to copy. Wrapping the run in a plain `unchecked_transaction` would make every repair fail on the nested `BEGIN`.

*Accepted cost:* one bad worker stream blocks the repair of its run's other Cursor workers until it is fixed. A partly repaired run would be worse: it would never be retried.

**Acceptance.** The existing Cursor repair fixture (`tests/docs_log.rs:546-627`) has one Cursor worker per run. Extend it, or add one beside it, to a broken run with two Cursor workers. In that test DB, a trigger makes `INSERT INTO tool_calls` fail for the second Cursor worker. After `factory learn sync`, both workers' original tool-call rows, including `CompletedAtMs`, are still present and byte-identical in content. The run is still selected by `cursor_broken_runs`, and the error appears in `errors` with step `cursor`. Without the trigger, the same fixture repairs both workers, as today.

## 8. Decisions log

- ~~**OPEN-1** — window unit~~ — 2026-11-30: features per repo, ranked by latest activity.
- ~~**OPEN-2** — window size and override~~ — 2026-11-30: fixed 10, no flag.
- ~~**OPEN-3** — rubber-stamp scope~~ — 2026-11-30: `decide` reviews only.
- ~~**OPEN-4** — sync error policy~~ — 2026-11-30: report, skip the failing unit, continue, exit 0.

## 9. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI, `factory learn` and `factory learn sync`, plain text and `--json`.
**Harness**: gate-only. The CLI integration tests in `tests/learn.rs` drive the real binary against a fixture data dir. No new harness.
**Seed state**: `tests/learn.rs` helpers (`seed_run_at`, `red_gate`, log fixtures) and a temp data dir. Nothing touches the owner's live `factory.db`.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `factory learn --repo <fixture>` over 12 seeded features: old-only reds absent, recent reds present, out-of-number-order feature excluded by activity | test transcript | no |
| FR-2 | run `factory learn --json` over fyi-heavy and decide-only review fixtures: scar absent, then `6/6 kept` with 6 refs | test transcript | no |
| FR-3 | run `factory learn` plain and `--json`: header line, empty-window message, `window_features: 10` | test transcript | no |
| FR-4 | run `factory learn sync --json` with one unreadable feature log: exit 0, second feature synced, one stderr line, one `errors` entry | test transcript | no |
| FR-5 | run `factory learn sync` with an insert-failing trigger: original rows intact, run still broken-selectable, `cursor` error listed | test transcript plus DB read-back | no |
| FR-1–3 | after merge, run `factory learn --all-repos` on the live store: no scar cites cody-agent's October runs 026 and 028 or prokeycloud's 016, the 213/230 count is gone, and the remaining scars look current. A pack scar may remain on recent prokeycloud features; that one is real. | owner's eye, ~2 min | yes |

## 10. Slices

Two slices, one branch (`feat/learn-loop-hardening`), one PR, one commit per slice. Prove runs at the single checkpoint after slice 02.

- **Slice 01: recent-feature window and decide-only scar** (FR-1, FR-2, FR-3). This is the spine. It fixes the misleading ranking that triggered this PRD, and it touches `src/learn/detect.rs`, the output in `src/cli/learn.rs` and `tests/learn.rs`.
- **Slice 02: sync errors and transactional Cursor repair** (FR-4, FR-5). It depends on 01 only because both edit the `learn` output paths and `tests/learn.rs`. Its highest-risk task changes `insert_tool_calls` to a savepoint, which every worker-end metrics write goes through.

`qa-guide.md` holds the one human row: a 2-minute look at `factory learn --all-repos` on the live store after merge.

## 11. Non-goals

- **The proposal evaluator** (`src/learn/proposals.rs`) keeps its own `window_runs`. Did a fix work? is its job, not the scar window's.
- **The `decide` bar itself.** `assets/autonomy.md:29` already narrows it. Idea `2026-11-29-tighten-decide-vs-fyi-…` is judged after this ships, on the corrected count.
- **The basename collision in `learn` labels** stays idea `2026-11-29-factory-learn-disambiguate-…`.
- **Not handled: a configurable window or lifetime view.** Accepted 2026-11-30: no evidence anyone needs one. Revisit if `/reflect` needs an all-time comparison twice.
- **Not handled: reporting malformed log rows skipped by the parser.** Accepted 2026-11-30: `factory docs check` already validates logs. Revisit if a scar goes missing because of a skipped row.

## 12. Verification notes

Checked against `main` at `b86fc49`, 2026-11-30. **Re-verify at slice entry.**

- `src/learn/detect.rs:117-126`: `detect()` runs six detectors, with no time or feature filter in any query.
- `src/learn/detect.rs:753`: the rubber-stamp query selects `kind = 'review' AND ref_id IS NOT NULL AND verdict IS NOT NULL`, with no join to the decision's flag.
- `src/learn/detect.rs:901-943`: the two repo-less telemetry scars count all `tool_calls`.
- Live store: cody-agent has 15 features with runs (its October 026 and 028 are its oldest), and prokeycloud has 35 (its last 10 by activity run 047 to 090, Nov 18–30). The window drops the October refs from both.
- `src/db.rs:18-27,127-150`: `runs.started_at`, `log_entries.ts`, `log_entries.flag/ref_id/entry_id`. Live store: feature ids are `"NNN"` text in `runs`, `findings`, `log_entries` and `retro_steps`.
- Archived logs in this repo: reviews by referenced flag give `fyi` 165 (kept 159), `decide` 65 (kept 57), 216 kept in all. The store reports 213 kept of the same 230. The 3-row gap is the store's sync, not this PRD's concern. From PRD-020 on: `decide` 12 (kept 11).
- `src/learn/sync.rs:51-53`: `let _ = e` drops the repo error. `:89-97`: the `?`s end the repo early.
- `src/docs/log.rs:159`: `numbered()` returns malformed rows as `Skipped`, not as errors.
- `src/learn/sync.rs:394-410` and `src/db.rs:989-993`: delete, update and reinsert with no transaction around them. `src/db.rs:1183-1184`: `insert_tool_calls` opens its own transaction. `src/learn/sync.rs:347-357`: the broken-run selector keys on `CompletedAtMs` rows.
- `src/db.rs:995-997`: `replace_run_findings` is the existing `unchecked_transaction` pattern.
- `tests/learn.rs:80-404`: the existing scar test seeds runs for feature `001` only (`seed_run_at`, `:31`) and retro steps for `002` and `003` with no runs or logs (`:322-336`). Under FR-1's undated rule, all three stay inside the window and the test's 6 detectors still fire.
