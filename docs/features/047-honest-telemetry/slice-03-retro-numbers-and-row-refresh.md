# Slice 03 — Retro numbers and the row refresh

**Source**: [`prd.md`](prd.md) → §6 FR-3, §8 FR-5, §2 Blast radius, §9 OPEN-3, §10 QA plan, §12 Non-goals. **Depends on**: 01 (both edit `src/retro.rs`: 01 switches `role_rows`' minutes to wall clock, and this slice adds the `Inner loop:` line to `numbers` in the same file. FR-5's row then carries 01's wall-clock minutes from the first push.) Independent of 02. This slice touches none of `src/stream.rs`, `src/metrics.rs` or `src/quota.rs`, and 02 touches neither `src/retro.rs` nor `src/closeout.rs`. Both lanes can build at once. FR-3's line reads agy reds and minutes correctly only once 02 lands too (prd §6 Accepted cost), but its tests build their own `gates` rows, so they do not wait on 02.
**Created**: 2026-12-30

**Progress**: Built `inner_loop` in `src/retro.rs` (written after the quality line in `retro::numbers`) with `the_retro_numbers_print_the_inner_loop`, and updated `retro_row` + `refresh_numbers` in `src/closeout.rs` to rewrite the `retros` row before `## Numbers` while preserving stored `shipped_at` and `score`, with `a_push_after_a_ci_round_rewrites_the_retro_row`. · red if: `the_retro_numbers_print_the_inner_loop` — red, reverted; red if: `a_push_after_a_ci_round_rewrites_the_retro_row` — red, reverted. · inner loop: 1 run, 0 red, 3.5 min — caught: nothing. · deviations: none.
- Checkpoint 1 · FR-3: `cp-1/FR-3/the_retro_numbers_print_the_inner_loop.txt` (ok; prints the four `Inner loop:` lines of prd §6)
- Checkpoint 1 · FR-5: `cp-1/FR-5/a_push_after_a_ci_round_rewrites_the_retro_row.txt` (ok; `ci_cycles 1`, seeded `shipped_at`, `score` unchanged)

**Slice**: Today the store has one `gates` row per worker inner-loop run, but nothing prints them. The retro's `## Numbers` shows only `worker_gate_red` on the quality line. And the store's `retros` row is written once at ship, so CI fix rounds after ship never reach its `ci_cycles` or token columns. After this slice `retro::numbers` writes one `Inner loop: N runs, R red, M min (role n, …)` line after the quality line, from the run's worker `gates` rows. And every push's `refresh_numbers` first rewrites the `retros` row from a fresh `report::compute`, keeping the stored `shipped_at` and `score`. The exit-text reds and agy minutes those rows hold are slice 02.

## Current code / environment

- **`numbers`**: `src/retro.rs:153-221`. After the role table come `Knobs:`, `Hypothesis:`, then `s.push_str(&r.quality_line()); s.push_str("\n\n");` (`:190-191`), then `Pack (build): {pack}\n\n` (`:194-203`), then `Compared with`. The doc comment says "Deterministic on the same store and tree: no time, no version but the run's own" (`:152`). The new line must read only the store.
- **The rows to read**: `db.gates(run_id)` (`src/db.rs:962`) returns `GateRow`s (`:374-389`) with `source`, `red: bool`, `minutes: f64` and `worker_id: Option<i64>`. Worker rows are `source == "worker"`, written by `record_exit` with `worker_id: Some(worker_id)` (`src/metrics.rs:598-610`). `db.workers(run_id)` gives `WorkerRow { id, role, … }` (`src/db.rs:275-296`) to map `worker_id` to role. `report::compute` already filters the same rows as `worker_gates` (`src/cli/report.rs:562`) and counts `worker_gate_runs`/`worker_gate_red` (`:628-629`).
- **The role order**: `pub const ROLE_ORDER` = `build, merge, fix, checkpoint, polish` (`src/cli/report.rs:459`), already imported by `retro.rs` (`:6`). `Workers::text` (`:461-477`, private `fn text`) lists `ROLE_ORDER` roles, then any other by name, as `role n` joined with `, `. But it prints `{total} (none)` when empty, which is not the PRD's no-rows form. Reuse its ordering, not its empty case.
- **Tests that read the Numbers text** stay green with an added line: `tests/closeout.rs:593-608` checks `contains` on `Compared with: …`, `Hypothesis: none\n` and `\nquality: gate_red 0 · `. `:609-619` asserts a second `factory retro` leaves `retro.md` byte-identical. The line comes from the store, so it is stable. `role_weighted` (`:846-856`) reads only the role table. No test asserts what follows the quality line.
- **The row writer**: `retro_row(run, board, r)` (`src/closeout.rs:1522-1545`) upserts a `RetroRow` from a `Report`, with `shipped_at: Some(crate::docs::scaffold::today())` (`:1529`) and `score: None`. `ship` calls it once (`:1495`). `upsert_retro` (`src/db.rs:1259-1290`) overwrites every column on conflict except `score`, which is `COALESCE(excluded.score, retros.score)`. A `None` score keeps the stored one. `db.retro(repo, feature)` (`src/db.rs:1300`) reads the row back. The repo key is `run.state().repo.to_string_lossy()`, as `retro_row` writes it.
- **The refresh**: `push` calls `refresh_numbers(run, board, out)?` before `git push` (`src/closeout.rs:1697`). `refresh_numbers` (`:1723-1752`) returns early when `retro.md` is absent. It then computes `retro::numbers` and writes it. On failure it says `push: no ## Numbers written — {e}` and carries on. On success it commits `docs(NNN): refresh numbers`. A failed commit still returns `Err` (`?` on `commit::commit`). Pushes happen only after ship (`src/closeout.rs:132-143`: `ship`, then `open_pr`, then `watch_ci`), so a stored row exists by then.
- **What reads the row**: `factory docs retro <NNN>` prints every column (`src/docs/retro.rs:34-37`, `:60-90`). `factory retro` reads only `score` (`src/cli/retro.rs:59-67`). The ship test (`tests/closeout.rs:536-575`) asserts the row's twelve numbers equal `report --json` within 0.005. With the row rewritten at the last push, which comes after every worker has ended in that test, they still match.
- **Fixtures**: the tests here build their own store. A `Run::create` temp run (as `src/quota.rs:231-236`), `db.insert_worker(run_id, role, slice, checkpoint, session_id, model, effort, started_at)` (`src/db.rs:713-723`) and `db.insert_gate(&GateInsert { … })` (`src/db.rs:925`, fields at `:354-371`). `numbers(db, run_id, root)` takes a `root` that need not be a git repo: `tracked_rows` uses `unwrap_or_default()` on its `git ls-files` (`src/retro.rs:229-238`).
- **No `authorized_tests` needed.** The new tests go in `src/retro.rs` and `src/closeout.rs`'s `#[cfg(test)]` modules, and testguard watches only test paths (`src/testguard.rs:101-123`). No existing test is edited.
- **Deliberate non-change: no report key.** prd §2: "**`factory report --json` keys are unchanged.** FR-3 adds a line to the retro's `## Numbers`, not a report key; the key order `tests/metrics.rs::report_prints_the_retro_keys_then_the_run_keys` pins stays." Add nothing to `Report`, `KEYS` or `EXTRA_KEYS`, and do not change `quality_line`.
- **Deliberate non-change: no new event.** prd §6: "the store has had per-run inner-loop records all along, so no new `inner_run` event is needed." Add no `EventKind`.
- **Not handled (prd §12), quoted. Each is on this slice's path, so do not build it:**
  - "**Not handled: lines changed and the leaks figures after a CI round** (OPEN-3). Accepted 2026-12-30: each push would rerun `retro::changed_lines` and `leaks::scan` against the base (`src/closeout.rs:1467-1482`) for the `(this run)` row of `Compared with`, and no run has been shown to mislead with it." The refresh rewrites the `retros` row only. Leave `set_run_lines` and `set_run_leaks` in `ship`.
  - "**Not handled: a hand-edited inner command** (PRD-023's `-q` and subshell). … Revisit if FR-3's line reads 0 runs on a run whose slices report inner-loop runs." The line counts what the classifier recognised, so do not widen the classifier here.
  - "**Not handled: a backgrounded gate run's verdict and minutes** … a backgrounded run stores green with the start call's seconds." It counts as one green run (prd §6 Accepted cost).
  - "**Not handled: a deliberate red counted as red** (idea 2026-11-23's flag)." Add no flag and no exclusion.
  - "**Not handled: rewriting history in bulk.** … the `retros` rows of features shipped before FR-1 keep their ship-time minutes and tokens." Only a run that pushes again gets its row rewritten.
- **No ids in code.** `factory leaks` flags `PRD-NNN`, `FR-n` and `slice N` in comments and strings.

## Tasks

### 1. The retro's Numbers print the inner loop — high — blocked by: —
**Where**: `src/retro.rs` (`numbers`, after `:190-191`; a test in `mod tests`).

**Source**: §6 FR-3 Change: "`retro::numbers` writes one line after the quality line, separated from it and from `Pack (build):` by a blank line, from the run's worker `gates` rows, each counted under its worker's role (`gates.worker_id` → `workers.role`): with rows: `Inner loop: N runs, R red, M min (role n, …)`. `M` is the rows' summed minutes to one decimal, or `—` when every row's minutes is 0. The breakdown lists roles in `ROLE_ORDER` (`build, merge, fix, checkpoint, polish`, `src/cli/report.rs:459`), then any other role by name, as `Workers::text` does (`:462-477`), and leaves out a role with no rows, so the counts always sum to `N`. With no rows: `Inner loop: 0 runs`."

**What and how**: A small function, e.g. `fn inner_loop(db, run_id) -> Result<String>`. Take `db.gates(run_id)?` filtered to `source == "worker"`, and build a `worker id → role` map from `db.workers(run_id)?`. Count rows per role in a `BTreeMap`, count reds, and sum minutes. Format `M` as `{:.1}`, or `—` when every row's minutes is `0.0`. Order the breakdown as `ROLE_ORDER` first, then the remaining map keys. In `numbers`, push the line plus `"\n\n"` right after the quality line's `"\n\n"`, so a blank line sits on each side.

**The trap**: `—` is for "every row's minutes is 0", not for "the sum rounds to 0.0". A run whose rows sum to 0.04 min prints `0.0 min`. And the no-rows form is the bare `Inner loop: 0 runs`, with no `0 red`, no minutes and no parentheses. Reusing `Workers::text` as is would print `0 (none)`.

**Acceptance:** `the_retro_numbers_print_the_inner_loop`. Over four `Run::create` temp runs, each with its own workers and worker gate rows, the `Inner loop:` line of `numbers(...)`'s output reads:
- four `build` worker rows, one red, minutes 0.5 + 1.0 + 0.75 + 0.75: `Inner loop: 4 runs, 1 red, 3.0 min (build 4)`;
- three `build` rows and one `fix` row: `… (build 3, fix 1)`, with the `fix` row's worker inserted first, so the order comes from `ROLE_ORDER` and not from insertion;
- two `build` rows with minutes 0.0 each: `Inner loop: 2 runs, 0 red, — min (build 2)`;
- no worker gate rows (a `driver` gate row present, which must not count): `Inner loop: 0 runs`.

In the first case the line sits between the quality line and `Pack (build):`, with exactly one blank line on each side (`\n\nInner loop: 4 runs, 1 red, 3.0 min (build 4)\n\nPack (build): `).

red if: the filter on `source == "worker"` is dropped, so the driver row is counted.

### 2. Every push rewrites the store's retro row — high — blocked by: —
**Where**: `src/closeout.rs` (`refresh_numbers` at `:1723-1752`, `retro_row` at `:1522-1545`; a test in `mod tests`).

**Source**: §8 FR-5 Change: "`refresh_numbers` calls `retro_row` with a fresh `report::compute` before it writes the Numbers, carrying the stored row's `shipped_at` forward. A compute or upsert failure is said (`push: no retro row written — {e}`) and the push goes on, as the refresh already does. Lines changed and the leaks figures stay ship-time (§12)." Accepted cost: "`retro_row` stamps `shipped_at` with today, which is why the refresh carries the stored date: otherwise a CI round a day later moves the ship date."

**What and how**: Give `retro_row` the ship date as a parameter (`shipped_at: Option<String>`). `ship` passes `Some(today())` as it does now. In `refresh_numbers`, after the `retro.exists()` guard and before `retro::numbers`, read `run.db().retro(&repo_key, board.number)` and take its `shipped_at`, falling back to today when there is no row. Then `report::compute(run.db(), run.id().as_str(), None)` and `retro_row(run, board, &report, shipped_at)`. Chain the read, the compute and the upsert so that any `Err` is said as `push: no retro row written — {e}`. Do not use `?`. Then go on to the Numbers write exactly as today.

**The trap**: `?` on the compute or the upsert would turn a store hiccup into a stopped push. The PRD says it is said and the push goes on, like the Numbers failure next to it. And `retro_row` stamps today at `:1529`. Calling it unchanged from the refresh passes every same-day test while moving the ship date on any CI round that lands the next day. Only a test that seeds an earlier `shipped_at` catches that.

**Acceptance:** `a_push_after_a_ci_round_rewrites_the_retro_row` (`src/closeout.rs`'s `mod tests`). On a `Run::create` temp run, with `board = Status { number: 1, slug: "x".into(), dir: "docs/features/001-x".into(), ..Default::default() }` (as `unfinished_flags_missing_status_or_done_without_retro` builds one, `:3476-3481`), seed the row with `upsert_retro` (`shipped_at` `Some("2026-01-02")`, `ci_cycles` `Some(0)`) and `set_retro_score(repo, 1, "x", 4)`. Emit `EventKind::CiFixCommitted { round: 1, sha: "abc".into(), files: vec![] }`. Write a `retro.md` in the feature dir that holds two `retro::OPEN` markers, so the Numbers write refuses and no git commit is attempted. This is the same trick as `tests/closeout.rs:1159-1180`. Then call `refresh_numbers(&run, &board, &mut out)`. It returns `Ok`. `db.retro(repo, 1)` reads `ci_cycles` `Some(1)`, `shipped_at` `Some("2026-01-02")`, `score` `Some(4)`. The output holds `push: no ## Numbers written — `, which proves the row was rewritten before, and independently of, the Numbers write.

red if: `refresh_numbers` passes today instead of the stored `shipped_at` (the row reads today's date).

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
§10 QA plan rows, proven below the CLI (no harness, prd §10):

- **FR-3**: `run cargo test the_retro_numbers_print_the_inner_loop`. The transcript shows the four written `Inner loop:` lines, so run it with `-- --nocapture` and have the test print each line, or put them in the assertion messages. The expected lines come from prd §6's Acceptance, not from the test's output.
- **FR-5**: `run cargo test a_push_after_a_ci_round_rewrites_the_retro_row`. Keep the transcript. The expected `ci_cycles 1`, the seeded `shipped_at` and the unchanged `score` come from prd §8's Acceptance.

**Acceptance:** after the checkpoint, each row's transcript is in this slice's Progress.
