# Slice 01 — Pack Gate Tail Cap

**Source**: [`prd.md`](prd.md) → §3 (FR-1). **Depends on**: —
**Created**: 2026-11-29

**Progress**: Added `GATE_TAIL_MAX_CHARS`, `GATE_TAIL_MAX_LINE_CHARS`, and `tail_capped` in `src/pack.rs`, wired `Pack::for_fix`, `Pack::for_checkpoint`, and `Pack::for_ci_fix` to call it, and added 4 unit tests · 3 runs, 1 red (unrelated `commit`/`preflight` unit tests hit worker `git push` shim under unfiltered `cargo test`; targeted `pack::`, `fmt`, `clippy`, and `leaks` all green), 2 min · no deliberate deviations
- cp-1/FR-1/gate-transcript.txt
- `tail_capped_matches_tail_for_short_logs`: failed with empty-stub `tail_capped` (`left: ""` vs `right: "line 1\nline 2\nline 3"`).
- `tail_capped_truncates_oversized_ascii_and_utf8_lines_safely`: failed with `tail`-only stub (`assertion failed: got.chars().count() < GATE_TAIL_MAX_CHARS`).
- `tail_capped_caps_multiline_log_and_omits_earlier_lines`: failed with `tail`-only stub (`got 40199 chars`).
- `gate_packs_cap_oversized_gate_logs`: failed with `tail`-only stub (`gate_transcript had 100100 chars`).

**Slice**: Adds a character- and line-length-bounded tail helper (`tail_capped`) to `src/pack.rs` and wires it into `Pack::for_checkpoint` (`# Gate transcript`), `Pack::for_fix` (`# Gate failure`), and `Pack::for_ci_fix` (`# CI failure`) so oversized passing or failing gate logs can never bloat worker packs past `16,000` chars. Leaves `factory learn` CLI formatting to slice 02.

## Current code / environment

- **`TAIL_LINES` and `tail()`**: `src/pack.rs:120` (`TAIL_LINES = 200`) and `src/pack.rs:868-872` (`pub fn tail(text: &str, n: usize) -> String`). `tail` slices the last `n` lines with no per-line or total character cap.
- **Call sites to switch**: `Pack::for_fix` (`src/pack.rs:421`), `Pack::for_checkpoint` (`src/pack.rs:653`), and `Pack::for_ci_fix` (`src/pack.rs:839`).
- **Backwards compatibility**: Keep `pub fn tail(text: &str, n: usize) -> String` unchanged — `src/checkpoint.rs:191` and existing tests call it.
- **Leaks discipline**: Never write plan-id literals or file:line references in Rust source or test strings/comments (`factory leaks --all` must stay clean).

## Tasks

### 1. Implement `tail_capped` and wire into gate pack sections — high — blocked by: —
**Source**: §3 FR-1: "Add `GATE_TAIL_MAX_CHARS = 16_000`, `GATE_TAIL_MAX_LINE_CHARS = 400`, and `pub fn tail_capped(text: &str, max_lines: usize, max_line_chars: usize, max_chars: usize) -> String`, and switch `Pack::for_fix`, `Pack::for_checkpoint`, and `Pack::for_ci_fix` to call it."

`src/pack.rs`.
1. Add `pub const GATE_TAIL_MAX_CHARS: usize = 16_000;` and `pub const GATE_TAIL_MAX_LINE_CHARS: usize = 400;` next to `TAIL_LINES`.
2. Implement `pub fn tail_capped(text: &str, max_lines: usize, max_line_chars: usize, max_chars: usize) -> String`:
   - Collect at most the last `max_lines` lines from `text.lines()`.
   - For each line, if `line.chars().count() > max_line_chars`, truncate on a char boundary and append `... [truncated N chars]` so the truncated line fits cleanly (taking care not to slice mid-UTF-8 char).
   - Walk backwards from the last line, accumulating lines while adding the next line keeps total length `<= max_chars` (always keeping the final line even if `max_chars` is tiny).
   - When earlier lines within the `max_lines` window were dropped to fit `max_chars`, prepend `... [K earlier lines omitted; see full log]` (accounting for its length in the `max_chars` budget so the total returned string stays `<= max_chars` whenever `max_chars` can hold the notice plus the final line).
3. Update `Pack::for_fix`, `Pack::for_checkpoint`, and `Pack::for_ci_fix` to call `tail_capped(&log_text, TAIL_LINES, GATE_TAIL_MAX_LINE_CHARS, GATE_TAIL_MAX_CHARS)`.
4. Add unit tests in `src/pack.rs` covering:
   - short log identical to `tail`,
   - single `100 KB` line (and multi-byte UTF-8 line) truncated with `[truncated ... chars]` marker and no panic,
   - `200`-line `40 KB` log capped `<= GATE_TAIL_MAX_CHARS`, keeping final lines and emitting `[K earlier lines omitted; see full log]`,
   - `Pack::for_checkpoint`, `Pack::for_fix`, and `Pack::for_ci_fix` all produce gate sections bounded under `GATE_TAIL_MAX_CHARS` (plus small header overhead) when given a `100 KB` gate log.

**Acceptance:** `cargo test --lib pack::` passes with all new tests green.

### 2. Verify — medium — blocked by: 1
Run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test -q --lib pack::` and `factory leaks --all` (confirming 0 new hits in `src/pack.rs`).

**Acceptance:** inner loop green, one clean commit on `src/pack.rs`.

### 3. Prove — at the checkpoint — blocked by: 2
Prove QA plan row `FR-1` at the checkpoint with the full gate and save transcript evidence showing `pack::` tests passing against oversized single-line, multi-line, and UTF-8 gate logs.

**Acceptance:** `FR-1` row has saved transcript evidence and full gate is green.
