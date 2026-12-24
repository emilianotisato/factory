# Slice 01 — Human rows owe evidence; Proof column by first word

**Source**: [`prd.md`](prd.md) → §3 FR-1, §5 FR-3, §10 QA plan. **Depends on**: — (the spine: slices 02 and 03 edit the same pack, driver, stub and contract lines this one rewrites)
**Created**: 2026-12-22

**Progress**: Human rows now owe evidence and named-test checks (`src/pack.rs`, `src/checkpoint.rs`, `assets/contract-checkpoint.md`, `tests/stubs/claude`, `tests/asset_text.rs`, `tests/checkpoints.rs`, `tests/checkpoint_send_back.rs`), and the QA Proof column matches by its first whitespace-separated word `Proof` · inner loop: 2 runs, 1 red, 4 min — caught: `clippy::useless-vec` in `tests/checkpoint_send_back.rs` · deviations: none
- evidence FR-1: cp-1/FR-1/test-transcript.txt
- evidence FR-3: cp-1/FR-3/test-transcript-unit.txt, cp-1/FR-3/test-transcript-fixture.txt

**Slice**: A `Human? = yes` QA row stops being "deferred" at checkpoints. The driver demands its evidence directory and checks its named tests like any other row, and the person judges the capture on top. The QA Proof column is found when its header's first word is `Proof`, so PRD-036's named-test check runs on PRDs made from the template. Widths (FR-2) are slice 02's. The skill and contract rules of FR-4 to FR-6 are slice 03's.

## Current code / environment

- **The pack marker**: `src/pack.rs:1158-1165` appends ` (deferred: Human? = yes)` to a human row's line. `src/pack.rs:1154` sets `human`. The stub finds human rows by this exact text: `tests/stubs/claude:300` matches `/ key: `([^`]+)`( \(deferred)?/`. Change the regex together with the marker, or the stub silently treats every row as non-human.
- **The evidence check**: `src/checkpoint.rs:1634-1652` `unproven_rows` filters `.filter(|r| !r.human)` at `:1639`. It is called by the checkpoint (`:415`) and by `orphan_record_holds` (`:2021`), so one change covers both.
- **The named-test check**: `src/checkpoint.rs:1852-1858` `missing_named_tests` does `if r.human { continue; }` at `:1856`.
- **The handed line**: `src/checkpoint.rs:2024-2047` `handed_line` prints `N rows handed, evidence owed for …, deferred (Human? = yes): …`. `tests/checkpoints.rs:2004` expects `evidence owed for FR-1, FR-2`; keep the `N rows handed, evidence owed for ` prefix.
- **The Proof column**: `src/pack.rs:1132-1134` matches `*c == "Proof"` only. The template header is `Proof on the real surface` (`assets/docs/prd.scaffold.md:43`).
- **The contract text**: `assets/contract-checkpoint.md:9` (Prove step) says "every row not marked `(deferred: Human? = yes)` left a non-empty directory there … a deferred row needs none". `:11` (Record step) says "a deferred row as `<key>: deferred (Human? = yes)`". `tests/asset_text.rs:97-120` `checkpoint_evidence_goes_in_one_directory_per_row_key` pins both passages.
- **Stub evidence modes**: `tests/stubs/claude:306-328`. A plan step `{"outcome": "checkpoint", "evidence": {"FR-2": "absent"}}` (`tests/checkpoints.rs:1943`) leaves that key's directory missing; the default writes `proof.txt`. The record line is `${key}: cp-${cp}/${key}/proof.txt` (`:327`).
- **Tests that change** (all in `authorized_tests`):
  - `tests/checkpoints.rs:2266` `a_human_row_needs_no_evidence` asserts the old behavior. Rewrite it as `a_human_row_owes_evidence`.
  - `src/pack.rs:1529` `one_fr_with_three_rows_gets_three_keys` asserts the old marker at `:1543`.
  - `src/pack.rs:1554` `qa_rows_captures_only_exact_proof_header` asserts `proof == None` for the template header.
  - `tests/checkpoint_send_back.rs:309` `a_missing_named_test_blocks_and_a_present_one_closes`, case 1, row 4 (`:328`), is `run PendingTrayTimingTest` with `Human? = yes`. It expects no block, and after this slice it blocks. Give that row a prose proof, or move the token to a row the case expects to block.
- **FR-3 leaves one fixture green**: `tests/checkpoint_send_back.rs:137` `rows_table` already uses the template header. Its cells read `run step {i} in the fixture`, which has no test-shaped token.
- **Non-change**: PRD-036 extracts only CamelCase `…Test`, `test_…` and `it_…` tokens (`is_test_identifier`, `src/checkpoint.rs:1678`; `proof_test_tokens`, `:1733`). Bare snake_case names stay unchecked (prd §5 accepted cost). Do not widen the token rule here.

## Tasks

### 1. A Human row owes evidence — high — blocked by: —
**Source**: §3 FR-1: "A Human row is driven and captured like any other row. … The pack marker becomes ` (Human? = yes: evidence owed, a person also judges it)`. `unproven_rows` and `missing_named_tests` stop skipping human rows. `handed_line` keeps its `N rows handed, ` prefix and reads `2 rows handed, evidence owed for FR-1, FR-2; a person also judges FR-2`. The contract's Prove and Record steps drop "deferred": a Human row's record line is `<key>: cp-{n}/<key>/<file> (Human? = yes)`."

`src/pack.rs`, `src/checkpoint.rs`, `assets/contract-checkpoint.md`, `tests/stubs/claude`.
- Change the marker in `qa_rows`.
- Drop the human filters in `unproven_rows` and `missing_named_tests`.
- Make `handed_line` list every row under "evidence owed", then add `; a person also judges <human keys>` when there are any.
- In the contract's Prove step, every handed row leaves a non-empty directory, and a Human row also goes to a person. In the Record step, a Human row is `<key>: cp-{n}/<key>/<file> (Human? = yes)`.
- In the stub, match the new marker. Write human rows' evidence like any other row, and record them with the ` (Human? = yes)` suffix.

**The trap**: `QaRow.human` stays. `qa-guide.md` generation and `handed_line` still need it, so do not delete the field when the filters go.

**Acceptance:** `a_human_row_owes_evidence` (rewritten from `a_human_row_needs_no_evidence`) asserts these, in order:
- a plan where the first checkpoint leaves the Human row's directory `absent` gets that checkpoint sent back, naming the key;
- the respawn fills it, and `checkpoint_done` follows;
- `driver.log` holds `2 rows handed, evidence owed for FR-1, FR-2; a person also judges FR-2`;
- the CP record holds `FR-2: cp-1/FR-2/proof.txt (Human? = yes)`.

`checkpoint_evidence_goes_in_one_directory_per_row_key` asserts the two new contract passages once each.

red if: `unproven_rows` keeps `.filter(|r| !r.human)`. The checkpoint then lands with no send-back, and the test goes red.

### 2. A Human run-row's named test is checked — high — blocked by: 1
**Source**: §3 FR-1 Acceptance: "A Human `run` row naming a test that exists nowhere now blocks, as a non-human row does."

`tests/checkpoint_send_back.rs`. Rework case 1 of `a_missing_named_test_blocks_and_a_present_one_closes` so it still covers the prose, apostrophe and non-run exemptions. Add a case where a `Human? = yes` row's proof is `run PendingTrayTimingTest` with no such test file, and it blocks on the first miss.

**Acceptance:** the new case asserts a block whose body names `PendingTrayTimingTest`, and the reworked case 1 still reaches `checkpoint_done` with no block.

red if: `missing_named_tests` keeps `if r.human { continue; }`. The Human case then finishes with no block.

### 3. The Proof column is found by its first word — high — blocked by: —
**Source**: §5 FR-3: "A header cell whose first word is `Proof` is the Proof column. The unit test `qa_rows_captures_only_exact_proof_header` is renamed `qa_rows_finds_the_proof_column_by_its_first_word` and asserts both header spellings yield the cell."

`src/pack.rs:1132-1134`. Match a header cell whose first whitespace-separated word is `Proof`. A cell `Proofs` or `Proofreading` is not a match.

**Acceptance:** `qa_rows_finds_the_proof_column_by_its_first_word` asserts `Some("run PendingTrayTimingTest")` for both `Proof` and `Proof on the real surface` headers. A fixture case in `tests/checkpoint_send_back.rs` uses the template header with a `run` row naming a test that exists nowhere, and asserts the block names the token.

red if: the match stays `*c == "Proof"`. The template-header assertion then gets `None`.

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
Rows from `prd.md` § QA plan: **FR-1** (`run a_human_row_owes_evidence`) and **FR-3** (`run qa_rows_finds_the_proof_column_by_its_first_word` plus the template-header fixture case). Both are proven below the UI: run each test and keep its transcript.

**Acceptance:** after the checkpoint, each row named here has its test transcript as evidence.

**Code-review fixes (2026-12-22).**
- The `a_missing_named_test_blocks_and_a_present_one_closes` case-1 fixture was still named `named-test-prose-and-exempt` after its exempt human row left; a reader would look for a row that no longer exists and infer human rows are still exempt. It is now `named-test-prose-and-non-run`.
