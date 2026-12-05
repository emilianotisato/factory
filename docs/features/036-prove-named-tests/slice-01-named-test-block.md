# Slice 01 — Block a Prove run-row whose named test is missing

**Source**: [`prd.md`](prd.md) → §3 FR-1, §5 QA plan. **Depends on**: — (the only slice)
**Created**: 2026-12-05

**Progress**: Added `proof: Option<String>` to `QaRow` (exact `Proof` header match) in `src/pack.rs`; implemented run-row prefix parsing, identifier and 4+-word quoted-string token extraction, `testguard::is_test_path` tree walking (skipping `vendor`, `node_modules`, `target`, `dist`, `.git` and symlinks), and immediate missing-test checkpoint blocking on both the live lane path and `orphan_record_holds` (walking `run.state().repo`) in `src/checkpoint.rs`; added the missing-test rule sentence in `assets/contract-checkpoint.md`; and added `a_missing_named_test_blocks_and_a_present_one_closes` in `tests/checkpoint_send_back.rs` plus unit tests in `src/pack.rs` and `src/checkpoint.rs`. Inner loop: 3 runs, 2 red, 4.4 min — caught 2 `clippy::collapsible_if` lints in `src/checkpoint.rs` (fixed) and 2 unrelated `tests/worker.rs` remote-push tests intercepted by the parent worker `git` shim (resolved via BLOCK-1: `cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q --lib --test checkpoint_send_back --test checkpoints` green — `--lib` 554/554, `tests/checkpoint_send_back` 2/2, `tests/checkpoints` 35/35 in 39s). Deliberate deviations: none.
- Deliberate red `tests/checkpoint_send_back.rs::a_missing_named_test_blocks_and_a_present_one_closes`: stubbing `missing_named_tests` to return empty panicked `expected waiting-owner block, but run finished` after checkpoint 1 emitted done without blocking on the missing quoted test; restoring `missing_named_tests` returned green (23.07s).
- Evidence FR-1: `cp-1/FR-1/gate-transcript.txt`

**Slice**: A Prove run-row whose Proof cell names a test no test file contains blocks the checkpoint on the first miss, for the owner. The worker is not sent back. Prose run-rows, browser rows, and Human rows still close on a non-empty evidence directory. Nothing is left to another slice.

Highest-risk: the block. A send-back here loops, because the worker cannot edit `prd.md`.

## Current code / environment

- **Evidence is the only check**: `unproven_rows` (`src/checkpoint.rs:1457-1476`) accepts a row when `cp-{n}/<key>/` holds any real, non-symlink file. The first short record is sent back inside the worker loop (`:434-461`), which does not call `gate_once`. The block at `:480-484` says the disk decides, whatever **Prove:** says.
- **The Proof cell is dropped**: `QaRow` is `key` and `human` (`src/pack.rs:137-140`). `qa_rows` (`:1060-1120`) finds `Human?` by an exact header match (`:1084`). There is one construction site (`:1113`).
- **Resume uses the same predicate**: `orphan_record_holds` (`src/checkpoint.rs:1502-1506`) reads the PRD from `run.state().repo` and calls `unproven_rows`. A check that lives only on the live path still accepts a missing test on resume.
- **`# Sent back` cannot carry this**: `src/pack.rs:149-176` lists keys and says the evidence was moved aside. Do not put the missing-token case on that path.
- **The worker cannot fix the name**: `assets/contract-checkpoint.md:19` — `prd.md` is off limits.
- **Test paths already exist**: `testguard::is_test_path` (`src/testguard.rs:47-69`). Use it. Do not write a second path list. Skip directory names `vendor`, `node_modules`, `target`, `dist`, and `.git`, and do not follow a symlinked directory.
- **Fixture tables are not scanned**: `tests/checkpoint_send_back.rs:137` and `tests/harness/mod.rs` use the header `Proof on the real surface`. That is not the exact cell `Proof`. Their `run step N in the fixture` cells (`tests/checkpoint_send_back.rs:143`) contain no test-shaped token. Do not retitle those headers. New tests use a header cell that is exactly `Proof`.
- **No pre-existing test asserts this behavior.** Nothing goes in `authorized_tests`. Do not edit tests that only construct a prose run-row.
- **Deliberate non-changes (prd §7)**: *Not handled: a browser row that names a missing test.* Do not scan a Proof cell whose first word is not `run`. *Not handled: the driver re-runs the mutation.* Do not add a mutation re-run. *Not handled: an exit-0 review that only says it will read the diff.* Do not change `src/review.rs`. *Not handled: `#[cfg(test)]` modules that live only in `src/*.rs`.* `is_test_path` is false there; do not parse `#[cfg(test)]`. *Not handled: rewriting prose run-rows so each names a test.* A run-row with no test-shaped token still closes on its evidence directory.

## Tasks

### 1. Block when a run-row names a test no test file contains — high — blocked by: —
**Source**: §3 FR-1: "The driver treats a handed row as unproven when all of these hold: the row is not Human? = yes; the Proof cell's first word is run; that cell contains a test-shaped token that occurs in no test file of the tree for this path." And: "The miss blocks on the first time, with no send-back and no second worker."

`src/pack.rs`, `src/checkpoint.rs`, `assets/contract-checkpoint.md`, `tests/checkpoint_send_back.rs` (new test, do not retitle the existing table header).

Keep the Proof cell on the row. First word: strip leading backticks, asterisks, and whitespace, then the leading `[A-Za-z]+`. `run:` counts. `running` does not. Tokens, from that cell only:

- a whole identifier, one maximal `[A-Za-z0-9_]+` run, matching `[A-Z][A-Za-z0-9_]*Test`, `Test[A-Z][A-Za-z0-9_]*`, `test_[A-Za-z0-9_]+`, or `it_[A-Za-z0-9_]+`
- a quoted string of four or more words, opening quote not preceded by `[A-Za-z0-9_]`, whitespace collapsed

The live walk is the lane the worker just returned in. `orphan_record_holds` walks `run.state().repo`. A miss blocks immediately: the body names the row key, the token, and which tree was walked. Options: (1) the Proof cell names the wrong test — the owner fixes `prd.md` and answers, the checkpoint runs again; (2) the test should exist — the owner answers that, and the next worker may add the test file. Recommended is 1. Do not reuse the missing-evidence block's "fresh checkpoint is handed the slices". An empty evidence directory still takes the existing send-back, even when every token resolves.

One sentence in contract step 2: a missing token blocks for the owner, and a comment that only contains the name is not the fix.

**The trap**: `unproven_rows` does not know which tree to walk (`src/checkpoint.rs:1457`). The live caller has the lane; `orphan_record_holds` has `run.state().repo` (`:1502`). A check that always walks the main repo misses a test file the worker just wrote in the lane and has not landed.

**Acceptance:** `a_missing_named_test_blocks_and_a_present_one_closes` in `tests/checkpoint_send_back.rs`. With a non-empty evidence directory:

- `` `run` — Postgres CHECK constraints; `ClientMerge` moves notes `` and a cell containing `the worker's notes` reach `CheckpointDone`
- `run the test "a stored credential never appears in a response or a log line"` blocks, naming that sentence, when the lane has no such test file, and reaches `CheckpointDone` when a test file contains it
- `run PendingTrayTimingTest` blocks when the lane lacks it, and reaches `CheckpointDone` when `tests/Feature/PendingTrayTimingTest.php` contains it
- a Proof cell that does not start with `run` and names an absent `PendingTrayTimingTest` reaches `CheckpointDone`
- a `Human? = yes` row whose Proof starts with `run` and names an absent `PendingTrayTimingTest` reaches `CheckpointDone`
- an empty evidence directory is still sent back (`with no evidence for`) when the token exists
- a resume whose record cites a missing token does not land (`orphan_record_holds` false) and blocks, walking the main repo

Fails if the missing-token path sends the worker back, or if `ClientMerge` or `the worker's notes` blocks. Break the feature by treating every non-empty directory as proven: the missing-token cases reach `CheckpointDone` and the block is absent. Restore it and those cases block again.

### 2. Verify — medium — blocked by: 1
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` *(the inner loop; the full gate runs at this slice's checkpoint)*

**Acceptance:** inner loop green, one commit.

### 3. Prove — at the checkpoint — blocked by: 2
**Source**: §5 QA plan, the FR-1 row: "`run` a fixture checkpoint for each acceptance row in §3".

Below the UI. `run` the fixture test `a_missing_named_test_blocks_and_a_present_one_closes`. The expected results are the §3 acceptance bullets, not whatever the command printed. Evidence is the test transcript: a miss writes a checkpoint block naming the token; an accept emits `CheckpointDone`; an empty directory still emits `with no evidence for`; a resume of a bad record leaves `orphan_record_holds` false.

**Acceptance:** the checkpoint's evidence directory holds that transcript. Fails if the transcript shows `CheckpointDone` on a missing token. The row is harness-driven; the failure is the block not being written.

**Code-review fixes (2026-12-05).**
- Possessive apostrophes after closing backticks, emphasis, or parentheses (for example `` `ClientMerge`'s ``) opened a fake single-quoted string in `proof_test_tokens` and could block a checkpoint on a 4-word fragment up to a later apostrophe; `opens_quote` now checks delimiter parity for `` ` `` / `*` and rejects `'` after `)`, while still accepting single-quoted strings wrapped in inline code (`` `'...'` ``).
- `find_tokens_in_test_files` walked the tree recursively with raw `fs::read_dir` and `fs::read` without `.gitignore`, size caps, binary filtering, or `O_NOFOLLOW | O_NONBLOCK`, which risked OOM on large/binary fixtures under `tests/`, symlink/FIFO TOCTOU, stack depth growth, and false passes from gitignored artifacts that `git add -A` drops on landing; it now walks iteratively with `ignore::WalkBuilder` (`follow_links(false)`, `git_ignore(true)`, `parents(false)`, `SKIP_WALK_DIRS`) and reads through `read_test_file` (`O_NOFOLLOW | O_NONBLOCK` on Unix, 2 MiB cap, NUL-byte binary skip).
- A checkpoint worker that wrote both a `BLOCK` and a `CP-n` in the same turn hit `open_checkpoint_blocks` before `block_missing_tests`, allowing `accepted_only` to treat `CP-n` as owner-written after the block was answered; `checkpoint::run` now checks `newest.is_some() && fresh && !missing_tests.is_empty()` before the worker-block branch.
- `block_missing_tests` wrapped quoted tokens in single backticks without sanitizing control characters or internal backticks; `sanitize_token` and `inline_code` now strip control characters and use a backtick fence longer than any run in the token.
- When `orphan_record_holds` wrote a missing-test block and returned `false`, `settle_checkpoint_orphan` (`src/scheduler.rs`) settled the orphan worker as `Done` and logged `"the checkpoint runs again"` even though `checkpoint::run` immediately parks on the new block; it now settles `WorkerOutcome::Blocked` and logs the missing-test block.
- Hardened `tests/checkpoint_send_back.rs::a_missing_named_test_blocks_and_a_present_one_closes` and `src/checkpoint.rs` unit tests: the live hit case now creates `tests/Feature/PendingTrayTimingTest.php` only inside the checkpoint worker's lane via `wait_sh` (proving `lane_dir` is walked instead of `main`); the resume miss case also creates the file in the orphan's lane via `wait_sh` (proving `orphan_record_holds` walks `main` and asserting `WorkerOutcome::Blocked` + log wording); block-body assertions now pin the exact `` `FR-1` (`<token>`) `` entry rather than bare `FR-1`; and the unit test now covers symlinked files, `.gitignore`, binary files, and >2 MiB files.
