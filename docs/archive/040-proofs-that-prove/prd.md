---
number: 040
slug: proofs-that-prove
title: "Proofs that prove something"
type: enhancement
created: 2026-12-22
author: Emiliano Tisato
summary: |
  Closes six ways a checkpoint records green on proof that tests nothing. Code: a Human? = yes row still owes machine evidence, every width a row writes as `375px` needs a capture named with it, and the QA Proof column is found by its first word, so PRD-036's named-test check runs on template PRDs. Text: negative assertions carry a positive twin, each build task's Acceptance names a `red if:` mutation the builder runs, and the checkpoint contract covers day-relative proofs, logged observations and in-place a11y states. Closes #54, #57. Agreed 2026-12-22.
from_idea: "2026-12-05-match-proof-on-the-real-surface-header-in-qa-rows"
closes: [54, 57]
authorized_tests: ["tests/checkpoints.rs::a_human_row_needs_no_evidence", "tests/asset_text.rs::checkpoint_evidence_goes_in_one_directory_per_row_key", "tests/skills_bundle.rs::slice_skill_carries_ui_prove_rules", "src/pack.rs::qa_rows_captures_only_exact_proof_header", "src/pack.rs::one_fr_with_three_rows_gets_three_keys", "src/checkpoint.rs::missing_named_tests_walks_only_real_test_files_outside_ignored_dirs", "tests/checkpoint_send_back.rs::a_missing_named_test_blocks_and_a_present_one_closes", "tests/delivery_hardening.rs::checkpoint_defers_pending_slice_frs_and_bundle_carries_prove_rules", "tests/stubs/claude"]
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-040 — Proofs that prove something

Graduates `2026-12-05-match-proof-on-the-real-surface-header-in-qa-rows`. Absorbs GitHub issues #54 and #57.

## 1. Why now

One batch of eight delivered features in a consumer repo had real defects pass checkpoints. Polish or the owner found each one later. All six cases below happened once in that batch (issues #54 and #57). The seventh, the Proof header, is happening today in every PRD made from the template.

- **A Human row hid a high-severity bug (#57.1).** A row read `Human? = yes` with a screenshot in its Evidence column. The checkpoint skipped it as deferred, so nothing opened that state, and polish found the bug.
- **A width was skipped (#54.2).** A row named 1280 and 375. Only 1280 was captured. At 375 the page scrolled sideways, which the acceptance forbade.
- **A negative check was vacuous (#54.1).** "Owner-only control count is 0" passed for every role, because no element carried that selector.
- **Tests stayed green when their behavior broke (#54.3).** A second opinion found twelve such gaps in one feature. No Acceptance line said how it could fail.
- **A day-relative proof was green on one weekday (#57.2).** It would have gone red the next morning.
- **An observation stayed a note (#57.3).** A layout overlap logged at a checkpoint was acted on only in polish. A heading-order row ran with no edit form open, so it missed the heading the edit added.
- **PRD-036's named-test check is off for template PRDs (idea).** `qa_rows` finds the Proof column only when its header is exactly `Proof` (`src/pack.rs:1132-1134`). The template header is `Proof on the real surface` (`assets/docs/prd.scaffold.md:43`), so `proof` is `None` on every row and `missing_named_tests` checks nothing.

Left alone: polish's own review passes, and the gate's tiers.

## 2. Blast radius

- **Other repos' checkpoints after upgrade.** FR-1 makes Human rows owe evidence, and FR-2 makes `px` widths owe a named capture. A run already in flight on an older PRD can now get a checkpoint sent back for a row it used to skip. That is the intent. The send-back text names the row and the missing width, so the worker can fix it in one pass.
- **PRDs whose Proof cells now get read (FR-3).** PRDs made from the template start having their test-shaped tokens checked (PRD-036). A token naming no real test blocks for the owner, as PRD-036 decided.
- **No external contract moves.** The pack's row marker and the checkpoint record line change text. Only factory's own stub and tests read them.

## 3. FR-1 — A Human row still owes machine evidence

Today `qa_rows` marks a `Human? = yes` row ` (deferred: Human? = yes)` in the pack (`src/pack.rs:1158-1165`). `unproven_rows` filters human rows out of the evidence check (`src/checkpoint.rs:1639`), `missing_named_tests` skips them (`src/checkpoint.rs:1856`), and `handed_line` lists them as `deferred` (`src/checkpoint.rs:2038-2045`). The checkpoint contract tells the worker a deferred row needs no evidence (`assets/contract-checkpoint.md:9`, `:11`).

**Decision (2026-12-22).** A Human row is driven and captured like any other row. The person judges the capture on top, through `qa-guide.md` as today. The pack marker becomes ` (Human? = yes: evidence owed, a person also judges it)`. `unproven_rows` and `missing_named_tests` stop skipping human rows. `handed_line` keeps its `N rows handed, ` prefix and reads `2 rows handed, evidence owed for FR-1, FR-2; a person also judges FR-2`. The contract's Prove and Record steps drop "deferred": a Human row's record line is `<key>: cp-{n}/<key>/<file> (Human? = yes)`.

**Accepted cost.** A row with truly nothing to capture gets sent back, then blocks for the owner. The PRD scaffold (`assets/docs/prd.scaffold.md:47`) and the slice skill limit `Human? = yes` to feel, copy and mobile, and each of those has a state to screenshot. *(Corrected 2026-12-22: an earlier draft credited this limit to `skills/prd/SKILL.md`, which only says "a judgment a machine cannot make" (`:135`).)* A `Human? = only` value lost: every author would have to learn a new value, and the reported row would have been written `yes` anyway.

**Acceptance.** A checkpoint handed a Human row whose `cp-{n}/<key>/` is empty is sent back, naming that key. With the directory filled, it lands (`checkpoint_done`). The record lists the row as `<key>: cp-{n}/<key>/<file> (Human? = yes)`. A Human `run` row naming a test that exists nowhere now blocks, as a non-human row does.

## 4. FR-2 — Every named width needs a capture

Today evidence is checked only for a non-empty row directory (`src/checkpoint.rs:1634-1652`). A row that names two widths passes with one capture.

**Decision (2026-12-22).** A width is a number from 240 to 3840 written with `px` (`375px` or `375 px`) anywhere in the QA row's line. `QaRow` gains the row's widths, deduped. The row counts as unproven unless, for each width, `cp-{n}/<key>/` holds a regular file (not a link) whose name contains that number as a whole digit run (`edit-375.png`, `375px.png`, but not `13750.png`). The pack prints the widths after the key: `widths: 1280px, 375px (name each capture with its width)`. The send-back names the gap: `left no evidence for FR-3 (375px)`. The second-send-back block stops saying the directory is empty (`src/checkpoint.rs:563`): it reads `holds no evidence for row(s) {rows}`, the rows carrying their missing widths, and its option 2 (`:573`) says to name each capture with its width. `/prd` §QA plan and the PRD scaffold say to write widths as `375px`. The slice skill's narrow-screen rule becomes `(375px)`.

**Accepted cost.** A row that mentions a non-width pixel size of 240px or more (a `300px` banner height) is asked for a capture named with it. The author writes that size differently. Reading the image's own pixel width lost: full-page shots and 2x or 3x pixel ratios give false misses. A text-only rule lost: the width was already written in the row, and the worker skipped it.

**Acceptance.** A row naming `1280px` and `375px` with only `home-1280.png` is sent back with `(375px)` in the text. The send-back rotates `cp-{n}/` away (`src/checkpoint.rs:541`), so the respawn writes both files, and then it lands. A row with no `px` width behaves as today. `375 ms` and `13750.png` do not count.

## 5. FR-3 — The Proof column is found by its first word

Today `proof_col` matches a header cell equal to `Proof` only (`src/pack.rs:1132-1134`), and the unit test `qa_rows_captures_only_exact_proof_header` (`src/pack.rs:1554-1569`) pins that a `Proof on the real surface` header yields `proof = None`.

**Decision (2026-12-22).** A header cell whose first word is `Proof` is the Proof column. The unit test `qa_rows_captures_only_exact_proof_header` is renamed `qa_rows_finds_the_proof_column_by_its_first_word` and asserts both header spellings yield the cell.

**Accepted cost.** Every template PRD in flight starts getting PRD-036's named-test check. A Proof cell naming a test that does not exist now blocks. Renaming the template header lost: old PRDs would stay unchecked. PRD-036 extracts only CamelCase `…Test`, `test_…` and `it_…` tokens, so bare Rust snake_case test names stay unchecked; that is PRD-036's scope, not this one's.

**Acceptance.** A template-header QA table whose `run` row names a test that exists nowhere blocks the checkpoint for the owner. `qa_rows` returns the cell for both header spellings.

## 6. FR-4 — A negative assertion carries a positive twin

Today the harness proof standards (`skills/harness/references/skill-template.md:76-83`, copied verbatim into each generated verify skill's Evidence) say nothing about negative checks, and neither does the checkpoint contract's Prove step (`assets/contract-checkpoint.md:9`).

**Decision (2026-12-22).** One proof standard, in the harness template and in the checkpoint Prove step: a check that something is absent (a selector matches nothing, a count is 0, a line is missing) runs its positive twin in the same script. The same selector, run as the role or state that should see it, matches at least once. A negative check with no twin is vacuous and does not count as evidence.

**Accepted cost.** Each negative row drives one extra state. Text only: a vacuous check can still slip past a worker who ignores the rule.

**Acceptance.** The passage occurs exactly once in `skills/harness/references/skill-template.md` and exactly once in `assets/contract-checkpoint.md`.

## 7. FR-5 — Each build task's Acceptance names the mutation that turns it red, and the builder runs it

Today the slice skill asks for "a test that could fail" (`skills/slice/SKILL.md:89`) but never says how. Nothing in factory runs a mutation; the issue's "checkpoints already run a mutation" describes the reporting repo's gate, not factory. The builder contract has no red check (`assets/contract-slice.md:8-15`).

**Decision (2026-12-22).** `/slice` §4 writes, under each build task's Acceptance (code or skill text; not the scaffold's Verify and Prove tasks, `slice.scaffold.md:28`, `:33`), `red if: <the smallest one-line change to the code under test that breaks the behavior>`. A skill-text Acceptance's `red if:` is deleting the quoted passage. The slice scaffold's Acceptance placeholder carries the `red if:` line (`assets/docs/slice.scaffold.md:23`). The builder contract adds a step: for each `red if:`, apply the change, run only the named test, see it red, revert, see it green. Progress lists each as `red if: <test> — red, reverted`. A test that stays green under its mutation is fixed before the slice is done. Mutation runs are not inner-loop runs: they do not count toward the inner loop's runs or reds, its three-attempts rule (`assets/contract-slice.md:9`), or the `INNER:` line.

**Accepted cost.** One targeted test run per Acceptance line, about seconds on PHP and 30-60 seconds per cargo rebuild here. Naming the mutation without running it lost: a named mutation nobody runs is the 12-gap case again.

**Acceptance.** The `red if:` rule occurs exactly once in `skills/slice/SKILL.md` and in `assets/docs/slice.scaffold.md`, and the red check occurs exactly once in `assets/contract-slice.md`. Enforcement is text only: the driver does not check that a builder ran its mutations. The surface that shows it is the `red if:` lines in each slice's Progress, read at polish.

## 8. FR-6 — Checkpoint rules for day-relative proofs, observations and in-place states

Today the checkpoint Prove step (`assets/contract-checkpoint.md:9`) covers none of these.

**Decision (2026-12-22).** Three passages in the Prove step:

- A proof whose expected result depends on today runs under two dates, a weekday and a weekend day, or computes its expectation from the app's own clock.
- Anything wrong the worker sees while driving is a defect even when no row names it: fixed like a failing row and listed under **Fixed**, or, when the worker cannot fix it, a block.
- An accessibility row first opens each in-place state the covered slices add (an edit form, a composer, a dialog), then checks.

**Accepted cost.** A day-relative row drives twice. An observed defect the worker cannot fix stops the run for the owner. Text only. *(Corrected 2026-12-22: an earlier draft sent unfixed observations to `unreached:`, which the return format reserves for rows, `assets/contract-checkpoint.md:19`.)*

**Acceptance.** Each of the three passages (two dates or the app clock; an observation is a defect; open each in-place state first) occurs exactly once in `assets/contract-checkpoint.md`.

## 9. Decisions log

- ~~**OPEN-1** — Human rows: always owe evidence, owe only when Evidence names a capture, or a new `also` value?~~ **2026-12-22: always owe evidence** (FR-1).
- ~~**OPEN-2** — Widths: code check, image pixel width, or text only?~~ **2026-12-22: code check, `px` in the row, width in the filename** (FR-2).
- ~~**OPEN-3** — Mutation: name and run, name only, or leave out?~~ **2026-12-22: the slice names it, the builder runs it** (FR-5).
- ~~**OPEN-4** — Proof header: match first word, rename the template, or leave out?~~ **2026-12-22: match first word** (FR-3).

## 10. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI. The `factory run` driver's checkpoint step, and the skill and contract text workers read.
**Harness**: gate-only. The driver is proven through the fixture repo and the stub worker (`tests/harness/mod.rs`, `tests/stubs/claude`), as PRD-036 and PRD-039 were.
**Seed state**: the fixture repo, with QA tables written per test.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `a_human_row_owes_evidence`: a fixture run hands a `Human? = yes` row; the stub leaves its directory empty, then fills it on the respawn | test transcript: `driver.log` shows the send-back naming the key and the `a person also judges` handed line, then `checkpoint_done`; the CP record lists `<key>: cp-1/<key>/<file> (Human? = yes)` | no |
| FR-2 | run `a_named_width_without_its_capture_is_sent_back`: a row naming `1280px` and `375px`, the stub writes only the 1280 file, then both on the respawn | test transcript: send-back carries `(375px)`, then `checkpoint_done` | no |
| FR-2 | run `qa_rows_reads_px_widths_only` and `a_capture_counts_for_a_width_only_by_a_whole_digit_run`: `375 ms`, no `px`, and `13750.png` add no width; the pack line carries `widths:` | test transcript | no |
| FR-3 | run `qa_rows_finds_the_proof_column_by_its_first_word`, plus a fixture checkpoint under the template header whose `run` row names a missing test | test transcript: the block names the missing token | no |
| FR-4 | run `skills_bundle`: the positive-twin passage occurs once in the harness template and once in the checkpoint contract | test transcript | no |
| FR-5 | run `skills_bundle`: the `red if:` rule occurs once in the slice skill and the scaffold, and the red check once in the slice contract | test transcript | no |
| FR-6 | run `asset_text`: each of the three Prove passages occurs once in the checkpoint contract | test transcript | no |

No row is human, so there is no `qa-guide.md`.

## 11. Slices

Three slices, one branch (`feat/proofs-that-prove`), one PR, one commit per slice, Prove at the checkpoints.

- **01, the spine**: Human rows owe evidence and the Proof column is found by its first word (FR-1, FR-3). It rewrites the pack marker, `unproven_rows`, `missing_named_tests`, `handed_line`, the stub's evidence loop and the checkpoint contract's Prove and Record steps. Both later slices build on those lines, so it goes first and alone.
- **02**: named widths need a capture each (FR-2's code half). It depends on 01 for the same pack, driver and stub code.
- **03**: the proof rules in skills and contracts (FR-4, FR-5, FR-6, and FR-2's text half). It depends on 01 for the same contract line and `tests/asset_text.rs`. It shares no file with 02, so 02 and 03 build in parallel.

Checkpoints fall after the second done slice and once at the end. No QA row is human, so there is no `qa-guide.md`.

## 12. Non-goals

- **Polish's review passes.** They found these defects late; this PRD moves the catch earlier and leaves polish alone.
- **Running mutations at the checkpoint or in the gate.** FR-5 runs them in the build, one per Acceptance line. A mutation tier is `/gate`'s business per repo.
- **Not handled: measuring a layout at a width (overflow, a cut-off banner).** Accepted 2026-12-22: FR-2 makes the capture exist, and FR-6 makes what the worker sees in it a defect. Revisit if a captured width still hides an overflow nobody reports.
- **Not handled: the driver checking that a builder ran its `red if:` mutations.** Accepted 2026-12-22: the stub cannot simulate it and Progress shows it. Revisit if polish finds a `red if:` line whose test never went red.
- **Not handled: enforcing the positive twin, the two dates or the in-place states in code.** Accepted 2026-12-22: no parser can tell a negative check or a day-relative proof from prose. Revisit if one of them recurs after this ships.

## 13. Verification notes

Checked against `main` at 67692ed, 2026-12-22. **Re-verify at slice entry.**

- An earlier note (the idea file, 2026-12-05) cited the Proof column match at `src/pack.rs:1087-1089`. It now sits at `src/pack.rs:1132-1134`; the behavior is unchanged.
- `src/pack.rs:1106-1172` — `qa_rows`: builds keys, the Human flag (`:1154`), the Proof cell (`:1155-1157`), and the deferred marker (`:1158-1165`).
- `src/pack.rs:137-141` — `QaRow { key, human, proof }`.
- `src/checkpoint.rs:1634-1652` — `unproven_rows`, `.filter(|r| !r.human)` at `:1639`. Used by the checkpoint (`:415`) and by `orphan_record_holds` (`:2021`).
- `src/checkpoint.rs:1852-1858` — `missing_named_tests` skips human rows.
- `src/checkpoint.rs:2024-2047` — `handed_line`, the `deferred (Human? = yes)` text.
- `src/checkpoint.rs:505-530` — the send-back text `left no evidence for {rows}`.
- `tests/stubs/claude:300-312` — the stub reads ` (deferred` from the pack and skips evidence for human rows.
- `tests/checkpoints.rs:2266` `a_human_row_needs_no_evidence`, `tests/asset_text.rs:97` `checkpoint_evidence_goes_in_one_directory_per_row_key`, `src/pack.rs:1529` `one_fr_with_three_rows_gets_three_keys` and `src/pack.rs:1554` `qa_rows_captures_only_exact_proof_header` assert today's behavior and change with FR-1 and FR-3.
- `tests/skills_bundle.rs:616` `slice_skill_carries_ui_prove_rules` and `tests/delivery_hardening.rs:292` `checkpoint_defers_pending_slice_frs_and_bundle_carries_prove_rules` pin `(375 px)`, which FR-2 changes to `(375px)`.
- `tests/checkpoint_send_back.rs:328-351` `a_missing_named_test_blocks_and_a_present_one_closes` hands a `Human? = yes` row naming `PendingTrayTimingTest` and expects no block; FR-1 makes it block.
- `src/checkpoint.rs:2475-2479` builds `QaRow` as a struct literal; FR-2's widths field changes it.
- `src/checkpoint.rs:541` rotates `cp-{n}/` on a send-back; `:563` and `:573` are the second-send-back block text.
- `tests/checkpoints.rs:2004` expects `evidence owed for FR-1, FR-2`; FR-1 keeps that prefix.
- `tests/checkpoint_send_back.rs:137` already uses the template header; its Proof cells are prose with no test-shaped token, so FR-3 leaves it green.
- Adversarial pass 2026-12-22 (`factory review second`, claude:opus): 15 findings, all taken — three unauthorized tests, the empty-directory block text, the rotated evidence dir, mutation runs vs inner-loop reds, observations vs `unreached:`, the Human-limit source, FR-5's scope and enforcement, FR-3's test name, missing proof rows for FR-1/FR-2, FR-6's passage count, one line ref.
- No `mutation` runner exists in `src/` or `assets/`; the harness template's "Mutation proof" (`skill-template.md:83`) means a data write, not a code mutation.
