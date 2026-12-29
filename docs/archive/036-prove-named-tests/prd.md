---
number: 036
slug: prove-named-tests
title: "A Prove run-row cannot close on a missing test"
type: bugfix
created: 2026-12-04
author: Emiliano Tisato
summary: |
  A checkpoint accepts a Prove run-row when its evidence directory is non-empty, even if the Proof cell names a test that exists nowhere in the suite. A test-shaped token in that cell must occur in a test file, or the checkpoint blocks for the owner. It does not send the worker back: the worker cannot edit the PRD. Prose run-rows, browser rows, and Human rows are unchanged. One slice, because preflight refuses an unsliced feature. Agreed 2026-12-04.
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-036 — A Prove run-row cannot close on a missing test

## 1. Why now

On 2026-11-06, harvesting five delivered features, Prove reported green for a QA plan that named three tests that did not exist. The note does not say which column held the names. The worker ran other tests. Polish caught the drift. The driver still cannot. `unproven_rows` (`src/checkpoint.rs:1457-1476`) accepts a row when `cp-{n}/<key>/` holds any real, non-symlink file. The block text says the disk decides, whatever the record's **Prove:** line says (`src/checkpoint.rs:480-484`). `QaRow` carries `key` and `human` only (`src/pack.rs:137-140`), so the Proof cell never reaches that check. The same predicate is what a resumed driver trusts (`orphan_record_holds`, `src/checkpoint.rs:1502-1506`).

**Left alone:** browser rows, Human rows, mutation re-checked by the driver, and review passes that exit 0 after an opening sentence. Those are §7.

## 2. Blast radius

- **Checkpoint block, not a send-back.** *(Corrected 2026-12-04, adversarial pass.)* An earlier draft reused the missing-evidence send-back (`src/checkpoint.rs:434-461`). That path hands the worker a `# Sent back` section built from row keys only (`src/pack.rs:149-176`) and tells it the evidence was moved aside. The worker cannot fix a wrong name: `prd.md` is off limits (`assets/contract-checkpoint.md:19`). A second worker would hit the same cell, or satisfy a substring check with a comment. A missing token blocks on the first miss. A worker that writes a citation file for a test that does not exist no longer closes the checkpoint, including through `orphan_record_holds`.
- **Which tree.** The live path walks the lane the worker just returned in, so a test file it added and has not landed yet counts. `orphan_record_holds` walks `run.state().repo`, the tree it already reads the PRD from (`src/checkpoint.rs:1502`).
- **Prose run-rows.** The fixture rows at `tests/checkpoints.rs:578-579` and `tests/harness/mod.rs:341` contain no test-shaped token. An apostrophe inside a word is not a quoted string. An identifier is a whole `[A-Za-z0-9_]+` run, so `latest_version` is not `test_version`.
- **The checkpoint contract** (`assets/contract-checkpoint.md`). One sentence in step 2: a missing token blocks for the owner, and a comment that only contains the name is not the fix. The binary is the check.
- **No skill edit, no version bump.** `skills/` stays as it is. `skills/bundle.lock` does not move.

## 3. FR-1 — A run-row's named test has to exist

**Today.** `handed_qa` (`src/pack.rs:1006-1056`) selects rows. `qa_rows` (`src/pack.rs:1060-1118`) finds the `Human?` column by its header (`:1082-1085`) and keeps the row text only long enough to print the pack. The driver then forgets the Proof cell. The contract tells the worker to cite a passing line or to run the row (`assets/contract-checkpoint.md:15`). Nothing resolves the name.

**Decided 2026-12-04.** The driver treats a handed row as unproven when all of these hold:

1. The row is not `Human? = yes`.
2. The Proof cell's first word is `run`. Leading backticks, asterisks, and whitespace are stripped, then the leading `[A-Za-z]+` run is the word. `run:` counts. `running` does not. A cell that only mentions `run` later is not a run-row.
3. That cell contains a test-shaped token that occurs in no test file of the tree for this path.

The Proof column is the header cell that is exactly `Proof`, the same exact match `qa_rows` uses for `Human?` (`src/pack.rs:1084`). A header that only contains the word, such as this document's own `Proof on the real surface`, is not that column. No exact `Proof` column means no tokens, and the evidence directory decides alone.

A test-shaped token is one of:

- a whole identifier, one maximal `[A-Za-z0-9_]+` run, matching `[A-Z][A-Za-z0-9_]*Test`, `Test[A-Z][A-Za-z0-9_]*`, `test_[A-Za-z0-9_]+`, or `it_[A-Za-z0-9_]+`. `latest_version` is one run and matches none. `exit_code` does not yield `it_code`.
- a quoted string of four or more words. The opening `'` or `"` is not preceded by `[A-Za-z0-9_]`, so the apostrophe in `worker's` is not a quote. The closer is the next same quote. Inside, whitespace collapses to one space.

Every such token in the cell must occur. One miss fails the row. A run-row with none of these tokens is unchanged: the evidence directory is still enough. `ClientMerge` and `PurgeTenantAction` are not tokens.

A test file is a path for which `testguard::is_test_path` (`src/testguard.rs:47-69`) is true. That already includes `tests/`, `test/`, `__tests__/`, `spec/`, `*_test.*`, `*.test.*`, `*.spec.*`, and `*Test.*` / `*Tests.*`. The walk skips directory names `vendor`, `node_modules`, `target`, `dist`, and `.git`, and does not follow a symlinked directory, so a vendored suite does not count. The token is a literal substring of the file after the same whitespace collapse.

*(Corrected 2026-12-04, adversarial pass.)* An earlier draft listed a narrower set of paths and would have missed `src/Foo.spec.ts`, which `is_test_path` already counts. It also said the row is sent back. The miss blocks on the first time, with no send-back and no second worker. The block names the row key and the token, and says which tree was walked. Its options are: (1) the Proof cell names the wrong test — the owner fixes `prd.md` and answers, and the checkpoint runs again; (2) the test should exist — the owner answers that, and the next worker may add the test file. Recommended is 1. Option 1 of the missing-evidence block ("a fresh checkpoint is handed the slices") is the wrong recommendation here, and this block does not reuse it. An empty evidence directory still fails on its own, on the send-back path it already has, even when every token resolves.

The live walk is the lane directory the worker just returned in. `orphan_record_holds` walks `run.state().repo`. A record whose row fails this check does not hold.

**Accepted cost.** A test that exists only as a `#[cfg(test)]` function in `src/foo.rs` is invisible, because `is_test_path` is false for that file. A quoted test name of three words or fewer is not a token. A token that appears only in a comment inside a test file counts as present, so a worker told to add the test could satisfy the check with a comment. The contract forbids that. The check does not catch it. A browser row that names `PendingTrayTimingTest` is not checked, because its Proof cell does not start with `run`. A four-word quoted argument of a `run` command is a token even when it is not a test name.

**Acceptance.** In a fixture repo, with a non-empty evidence directory for the row. The driver's block is the surface for a miss. `CheckpointDone` is the surface for an accept.

- Proof `` `run` — Postgres CHECK constraints; `ClientMerge` moves notes `` reaches `CheckpointDone`. So does a cell containing `the worker's notes`, which is not a quoted string.
- Proof `run the test "a stored credential never appears in a response or a log line"` blocks, naming that sentence, when no test file in the lane contains it, and reaches `CheckpointDone` when one does.
- Proof `run PendingTrayTimingTest` blocks when that identifier is absent from the lane, and reaches `CheckpointDone` when `tests/Feature/PendingTrayTimingTest.php` in the lane contains it.
- A Proof cell that does not start with `run` and that names an absent `PendingTrayTimingTest` reaches `CheckpointDone`.
- A `Human? = yes` row whose Proof starts with `run` and names an absent `PendingTrayTimingTest` reaches `CheckpointDone`.
- An empty evidence directory is still sent back when the token exists. The surface is the existing `with no evidence for` line, not the new block.
- A resume whose record cites a missing token does not land. `orphan_record_holds` is false, and the checkpoint blocks with the same text, walking the main repo.

## 4. Decisions log

No open decisions.

- ~~OPEN-1 — which rows, and what counts as a name?~~ Settled 2026-12-04: run-rows only, test-shaped tokens only. Forcing every run-row to name a test would turn existing prose rows red, including this repo's fixture. Resolving every CamelCase word would treat `ClientMerge` as a test.
- ~~OPEN-2 — the driver re-runs the mutation, and an exit-0 opening sentence stops counting as a review.~~ Settled 2026-12-04: neither. See §7.

## 5. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: the checkpoint driver. Nothing a person sees in an app.
**Harness**: gate-only. The fixture repo under `tests/` is the surface. No `/harness` slice.
**Seed state**: the checkpoint fixtures already used by `tests/checkpoints.rs` and `tests/checkpoint_send_back.rs`.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | `run` a fixture checkpoint for each acceptance row in §3 | a miss writes a checkpoint block naming the token; an accept emits `CheckpointDone`; an empty directory still emits `with no evidence for`; a resume of a bad record leaves `orphan_record_holds` false | no |

## 6. Slices

One slice, `slice-01-named-test-block`. It is the whole FR: the Proof cell stays on the row, a missing test-shaped token blocks on the first miss, and the contract tells the worker that. No second slice. Checkpoint after 01, which is also the end (`checkpoint_every` is 2). One branch, one PR, one commit for the slice, Prove at that checkpoint.

No `qa-guide.md`. The QA plan has no Human row.

*(Corrected 2026-12-04, adversarial pass.)* An earlier draft said no slices. `factory docs preflight` refuses an unsliced feature that is not resuming (`src/docs/preflight.rs:285-287`).

## 7. Non-goals

- **Not handled: a browser row that names a test the suite does not have.** Accepted 2026-12-04: the check is run-rows only. Revisit if polish again catches a missing test that lived in a non-run row.
- **Not handled: the driver re-runs the worker's mutation.** The contract already orders one mutation check per checkpoint (`assets/contract-checkpoint.md:15`). Revisit if a **Mutation:** line claims a red test that the transcript does not show.
- **Not handled: an exit-0 review that only says it will read the diff.** `body` counts that pass (`src/review.rs:1583-1586`). The test `each_ending_has_its_marker_and_only_text_that_finished_counts` pins exit 0 plus `I'll read the diff.` as counted (`src/review.rs:1766-1772`). A killed pass does not count (`:1564-1574`). Revisit if a finished exit-0 pass with no review body is what polish has to throw out.
- **Not handled: `#[cfg(test)]` modules that live only in `src/*.rs`.** Accepted 2026-12-04. `is_test_path` is false there. Revisit if a real run-row names one of those functions and blocks while the test exists.
- **Not handled: rewriting prose run-rows so each names a test.** They stay valid.
- A draft cap, splitting long Rust files, and the learn loop are not this feature.

## 8. Verification notes

Checked against `main` on 2026-12-04. **Re-verify at slice entry.**

- `src/checkpoint.rs:1457-1476` — a row is unproven only when its evidence directory is missing, empty, or reached through a symlink.
- `src/checkpoint.rs:434-461` — the first short record is sent back inside the worker loop. That loop does not call `gate_once`.
- `src/checkpoint.rs:480-484` — the block says the disk decides, whatever **Prove:** says.
- `src/pack.rs:137-140` — `QaRow` has `key` and `human`. The Proof cell is not kept.
- `src/pack.rs:1082-1085` — the `Human?` column is found by header. The Proof column can be found the same way.
- `assets/contract-checkpoint.md:15` — the worker may cite the gate log, and must leave a non-empty evidence directory.
- `tests/checkpoints.rs:578-579`, `tests/harness/mod.rs:341` — existing fixture Proof cells are `run slice NN …` with no test-shaped token.
- `src/review.rs:1584-1587` — exit 0 with text and no error counts. The test that pins `I'll read the diff.` is `src/review.rs:1766-1772`. Out of scope.
- `src/pack.rs:1060-1120` — `qa_rows` ends at the joined row text. An earlier draft said `:1118`.
- `src/pack.rs:149-176` — `# Sent back` carries keys, and says the evidence was moved aside.
- `src/checkpoint.rs:1502-1506` — `orphan_record_holds` reads the PRD from `run.state().repo` and then calls `unproven_rows`.
- `src/testguard.rs:47-69` — `is_test_path`. The walk uses this instead of a second path list.
- `src/docs/preflight.rs:285-287` — an unsliced feature is refused.
- `assets/contract-checkpoint.md:19` — `prd.md` is off limits to the worker.
- The 2026-11-06 note is still `docs/ideas/2026-11-06-harvest-feedback-ten-frictions-from-five-delivered.md`. This PRD takes item 3 only. The file stays. It does not say the three names were in run-rows.
