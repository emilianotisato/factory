# Slice 02 — Learn Plain-Text Output

**Source**: [`prd.md`](prd.md) → §4 (FR-2). **Depends on**: —
**Created**: 2026-11-29

**Progress**: Built plain-text scar formatting helpers (`repo_basename`, `repo_label`, `format_scar_lines`, `format_unharvested_line`) and wired them into `run_default` in `src/cli/learn.rs`, preserving exact `"no signals above threshold"` silence and `--json` output, with unit tests in `src/cli/learn.rs` and integration test `learn_plain_text_renders_scar_details_refs_and_unharvested_footer` in `tests/learn.rs`.
- cp-1/FR-2/gate-transcript.txt
- Inner loop: 2 runs, 1 red, ~1 min (caught: 3 unrelated `git push` fixture tests in `commit::tests` and `docs::preflight::tests` hit the worker `git` shim during full `cargo test -q`; targeted `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test -q --lib cli::learn && cargo test -q --test learn` passed green in 3s; `factory leaks --all` had 0 hits in `src/cli/learn.rs` and `tests/learn.rs`).
- Deliberate red (`learn_plain_text_renders_scar_details_refs_and_unharvested_footer`): reverted `run_default` plain-text rendering to the bare `detector [scope] title` line → failed with `assertion left == right failed` (`left: ["gate_red_rate [project] High checkpoint gate red rate"]`, `right` expecting repo basename, detail, tier/score, capped refs line, and unharvested footer); restored and verified green.
- Deliberate deviations: none.

**Slice**: Enriches plain-text `factory learn` output in `src/cli/learn.rs` so human runs display repo basename, scar `detail`, `recommended_tier`, `score`, capped `evidence_refs`, and a compact `unharvested shipped` footer while keeping `no signals above threshold` and `--json` unchanged. Leaves `src/pack.rs` to slice 01.

## Current code / environment

- **Plain-text rendering**: `src/cli/learn.rs:262-284` (`run_default`). Currently prints `writeln!(out, "{} [{}] {}", s.detector, s.scope, s.title)` and ignores `unharvested` outside `args.json`.
- **Existing tests**: `tests/learn.rs:94-98` asserts exact stdout `"no signals above threshold"` when no scars or due proposals exist; `tests/learn.rs` also asserts `--json` fields. Do not break either.
- **Scar & UnharvestedRepo structs**: Defined in `src/learn/detect.rs` (`Scar` has `detector`, `scope`, `repos`, `title`, `detail`, `evidence_refs`, `recommended_tier`, `score`; `UnharvestedRepo` has `repo`, `count`).
- **Leaks discipline**: Never write plan-id literals or file:line references in Rust source or test strings/comments.

## Tasks

### 1. Render rich plain-text scars and unharvested footer — high — blocked by: —
**Source**: §4 FR-2: "Format each scar with repo basename (or N repos), detail, tier, score, and indented capped refs line, plus a compact unharvested shipped footer when signals or due proposals exist, keeping clean silence and `--json` unchanged."

`src/cli/learn.rs` and `tests/learn.rs`.
1. Add clean formatting helpers in `src/cli/learn.rs` for:
   - `repo_label(repos: &[String]) -> String`: empty for 0 repos, `(<basename>) ` for 1 repo (falling back to full path string if `file_name()` is `None`), `(<N> repos) ` for > 1 repos.
   - `format_scar_lines(s: &Scar) -> Vec<String>`:
     - Line 1: `format!("{} [{}] {}{} — {} (tier: {}, score: {})", s.detector, s.scope, repo_label(&s.repos), s.title, s.detail, s.recommended_tier, s.score)`
     - Line 2 (only when `!s.evidence_refs.is_empty()`): up to first 3 refs joined by `", "`, with `format!(" (+{} more)", rem)` when `s.evidence_refs.len() > 3`, prefixed by `"  refs: "`.
   - `format_unharvested_line(unharvested: &[UnharvestedRepo]) -> Option<String>`: when non-empty, sort by `(Reverse(u.count), basename(u.repo))`, sum `total`, format up to 5 entries as `"{name} ({count})"` joined by `", "` (appending `", ..."` if > 5), returning `format!("unharvested shipped: {total} across {} repo(s) — {items}", unharvested.len())`.
2. Wire these helpers into `run_default` in `src/cli/learn.rs` for the non-`--json` branch when `!capped.is_empty() || !due_proposals.is_empty()`. Preserve `no signals above threshold` verbatim when both are empty, and preserve `--json` verbatim.
3. Add an integration test in `tests/learn.rs` verifying:
   - clean repo still prints exact `"no signals above threshold"`,
   - populated DB plain-text output contains the repo basename, `— <detail>`, `(tier: ..., score: ...)`, `  refs: ` (and `(+N more)` when > 3 refs), and the `unharvested shipped:` footer when a shipped feature folder exists,
   - `--json` output remains valid and unchanged.

**Acceptance:** `cargo test --test learn` passes including the new plain-text output integration test.

### 2. Verify — medium — blocked by: 1
Run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test -q --test learn` and `factory leaks --all` (confirming 0 new hits in `src/cli/learn.rs` and `tests/learn.rs`).

**Acceptance:** inner loop green, one clean commit on `src/cli/learn.rs` and `tests/learn.rs`.

### 3. Prove — at the checkpoint — blocked by: 2
Prove QA plan row `FR-2` at the checkpoint with the full gate and save transcript evidence showing `tests/learn.rs` verifying both clean silence and rich plain-text scar + unharvested output.

**Acceptance:** `FR-2` row has saved transcript evidence and full gate is green.

**Code-review fixes (2026-11-29).**
- `(+N more)` on the refs line used capped `evidence_refs.len()` and hid true totals when `detect` stores more than ten refs; now uses `evidence_count` minus shown refs, with a unit case at 140 total.
- Integration test asserted key scar JSON fields (`id`, `evidence_count`, `suggested_invariant`) and checks the unharvested footer leads with the highest count so count sort is actually exercised.
