# Slice 02 — Named widths need a capture each

**Source**: [`prd.md`](prd.md) → §4 FR-2 (the code half), §10 QA plan. **Depends on**: 01 (same files: `src/pack.rs` `qa_rows` and its marker, `src/checkpoint.rs` `unproven_rows`, `tests/stubs/claude`'s evidence loop, all rewritten by slice 01)
**Created**: 2026-12-22

**Progress**: Parsed `px` widths (240–3840) into `QaRow` and appended `widths:` markers to checkpoint pack lines (`src/pack.rs`), required per-width regular-file captures matched by maximal digit runs in `unproven_rows` with updated second-send-back block copy (`src/checkpoint.rs`), and added stub `widths:` mode plus unit and fixture tests (`tests/stubs/claude`, `tests/checkpoints.rs`) · inner loop: 1 runs, 0 red, 3 min — caught: nothing · deviations: none
- evidence FR-2.1: cp-1/FR-2.1/test-transcript.txt
- evidence FR-2.2: cp-1/FR-2.2/test-transcript.txt

**Slice**: Every width a QA row writes as `375px` needs a capture in that row's evidence directory whose filename carries the number. A missing one sends the checkpoint back, naming the width. The text half of FR-2 belongs to slice 03: telling PRD authors to write `375px`, and the slice skill's `(375px)`. This slice touches no skill or scaffold.

## Current code / environment

- **`QaRow`**: `src/pack.rs:137-141` holds `{ key, human, proof }`. It is built at `src/pack.rs:1166` and as a struct literal in the unit test at `src/checkpoint.rs:2475-2479` (`missing_named_tests_walks_only_real_test_files_outside_ignored_dirs`, authorized). Adding a field breaks that literal until it is updated.
- **Row text**: `qa_rows` has each row's whole `line` in hand (`src/pack.rs:1142-1165`). Parse widths from the whole line, not from the Proof cell: a width may sit in Proof or Evidence.
- **Evidence check**: `unproven_rows` (`src/checkpoint.rs:1634`, as slice 01 left it) returns keys. It only checks that the directory is non-empty, and it rejects links (`real_dir` via `symlink_metadata`, `:1635`; entries `!t.is_symlink()`).
- **Send-back text**: `src/checkpoint.rs:516` `left no evidence for {rows}` and `:525` `with no evidence for {rows}` join the keys. The second-send-back block at `:563` says `` `…/cp-{n}/` holds no non-empty directory for row(s) {rows} ``, which is false for a row holding one capture of two. Option 2 at `:573` never mentions widths.
- **Rotation**: a send-back rotates `cp-{n}/` to `cp-{n}.sent-back-1` (`src/checkpoint.rs:541`), so the respawn writes every capture again.
- **Stub**: `tests/stubs/claude:306-328` writes `proof.txt` per key, with per-key modes `absent`, `file`, `link`, `empty`. It needs a mode that writes width-named files, e.g. `"widths:1280"` → `cap-1280.png`, `"widths:1280,375"` → both.
- **Non-change**: measuring a layout at a width is not handled (prd §12: "FR-2 makes the capture exist, and FR-6 makes what the worker sees in it a defect"). Do not inspect image contents or pixel sizes (prd §4: reading the image's own width lost).

## Tasks

### 1. Parse widths into `QaRow` — high — blocked by: —
**Source**: §4 FR-2: "A width is a number from 240 to 3840 written with `px` (`375px` or `375 px`) anywhere in the QA row's line. `QaRow` gains the row's widths, deduped. … The pack prints the widths after the key: `widths: 1280px, 375px (name each capture with its width)`."

`src/pack.rs`. Add `widths: Vec<u32>` to `QaRow`, in first-seen order and deduped. A width is a run of digits not preceded by a digit or a letter, then an optional single space, then `px` not followed by a letter. Keep it when 240 ≤ n ≤ 3840. Append the `widths:` text to the row's pack line when the list is non-empty. Update the struct literal at `src/checkpoint.rs:2475`.

**Acceptance:** `qa_rows_reads_px_widths_only` asserts:
- `at 1280px and 375 px` → `[1280, 375]`;
- `375 ms`, `1280` with no `px`, `16px` and `4000px` → `[]`;
- a repeated `375px` → one entry;
- the pack line carries `widths: 1280px, 375px`.

red if: the `px` suffix is made optional. `375 ms` then yields `[375]`.

### 2. A width without its capture leaves the row unproven — high — blocked by: 1
**Source**: §4 FR-2: "The row counts as unproven unless, for each width, `cp-{n}/<key>/` holds a regular file (not a link) whose name contains that number as a whole digit run … The send-back names the gap: `left no evidence for FR-3 (375px)`. The second-send-back block stops saying the directory is empty (`src/checkpoint.rs:563`): it reads `holds no evidence for row(s) {rows}`, the rows carrying their missing widths, and its option 2 (`:573`) says to name each capture with its width."

`src/checkpoint.rs`. Make `unproven_rows` report each failing row as `KEY` when the directory is missing or empty, and as `KEY (375px)` (all missing widths, comma-joined) when only widths are missing. A capture matches a width when its file name holds that number as a maximal digit run. Change the block text at `:563` and option 2 at `:573` as quoted. `orphan_record_holds` needs only `is_empty()`, so it follows unchanged.

**The trap**: the keys from `unproven_rows` feed every send-back string and the block title (`:516`, `:525`, `:563`). Keep the bare key for a row with no evidence, so existing send-back assertions in `tests/checkpoints.rs` stay green.

**Acceptance:** `a_capture_counts_for_a_width_only_by_a_whole_digit_run`, a unit test on `unproven_rows`, asserts these cases on a temp dir:
- `home-375.png` satisfies 375;
- `13750.png` does not satisfy 375;
- a symlink named `375.png` does not satisfy 375;
- a row with no widths and any file is proven.

`a_named_width_without_its_capture_is_sent_back` (fixture run, `tests/checkpoints.rs`) asserts:
- a row naming `1280px` and `375px`, where the stub writes `widths:1280` first, is sent back with `(375px)` in `driver.log`;
- the respawn writes `widths:1280,375`, and then `checkpoint_done`.

red if: the digit-run match becomes `name.contains("375")`. `13750.png` then counts, and the unit test goes red.

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
Rows from `prd.md` § QA plan: both **FR-2** rows (`run a_named_width_without_its_capture_is_sent_back`; `run qa_rows_reads_px_widths_only` and `a_capture_counts_for_a_width_only_by_a_whole_digit_run`). Proven below the UI: run each test and keep its transcript.

**Acceptance:** after the checkpoint, each row named here has its test transcript as evidence.

**Code-review fixes (2026-12-22).**
- `px_widths` read `1,280px` (and `0.375px`) as a 280 (375) width, because the digit run after a `,` or `.` qualified; the row then demanded a capture for a width nobody wrote and could block the run. A run that follows a digit and a `,` or `.` no longer counts; `qa_rows_reads_px_widths_only` pins both spellings.
- The doc comment on `unproven_rows` said a capture for *one of* the row's widths was enough, while the code requires one per width, and it did not say width gaps come back as `key (375px, …)`. It now states both, and that the capture sits directly in the row's directory.
- The second-send-back block said "a link or a file counts as missing", wrong for a row whose directory holds a capture but not the width-named one; it now names "a capture not named with a width its row names" too.
