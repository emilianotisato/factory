---
number: 033
slug: pack-cap-and-learn-output
title: "Cap gate pack tails and enrich factory learn plain-text output"
type: enhancement
created: 2026-11-29
author: Emiliano Tisato
summary: |
  Caps gate transcript/failure sections in worker packs by character budget and single-line length (resolving reflect proposal #2) and enriches plain-text `factory learn` output with repo name, counts/detail, tier/score, evidence refs, and unharvested shipped counts while keeping `--json` unchanged.
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-033 — Cap gate pack tails and enrich factory learn plain-text output

## 1. Why now

1. **Pack bloat (reflect proposal #2, `pack_or_telemetry_anomaly`, score 420):** `140` checkpoint workers across `prokeycloud` and `cody-agent` exceeded `50,000` characters in `# Gate transcript` alone (median `128,580` chars, max `166,255` chars — ~41K input tokens per checkpoint). `src/pack.rs` uses `tail(&log_text, TAIL_LINES)` (`200` lines) with no character or per-line cap, so minified passing JSON lines (e.g. a single `78 KB` Pest mutation JSON line) and verbose `(unchanged)` formatter lines flood already-green checkpoint packs even though the full log path is already printed in the header comment.
2. **Bare plain-text `factory learn` output (PRD-032 live QA):** Running `factory learn` or `factory learn --all-repos` without `--json` prints only `<detector> [<scope>] <title>`, omitting the repo name, `detail` counts, `recommended_tier`, `score`, `evidence_refs`, and `unharvested_shipped`. In `--all`, per-repo scars across different repos render as identical lines.

## 2. Blast radius

- **Worker packs (`src/pack.rs`):** `Pack::for_checkpoint` (`# Gate transcript`), `Pack::for_fix` (`# Gate failure`), and `Pack::for_ci_fix` (`# CI failure`) switch from `tail` to a character- and line-bounded tail helper. Existing `pub fn tail(text: &str, n: usize) -> String` remains intact so existing callers (`src/checkpoint.rs`) and tests stay backwards-compatible.
- **`factory learn` CLI (`src/cli/learn.rs`):** Only plain-text output changes when scars or due proposals exist. `--json` schema is untouched. When no scars and no due proposals exist, stdout remains exactly `no signals above threshold`.

## 3. FR-1 — Cap gate pack tails by character budget and single-line length

Today `src/pack.rs:120` defines `TAIL_LINES = 200` and `src/pack.rs:868-872` defines `tail(text, n)` which slices the last `n` lines without bounding line length or total character count. `Pack::for_fix` (`src/pack.rs:421`), `Pack::for_checkpoint` (`src/pack.rs:653`), and `Pack::for_ci_fix` (`src/pack.rs:839`) all call `tail(&log_text, TAIL_LINES)`.

**Decision (2026-11-29):**
1. Add constants in `src/pack.rs`:
   - `pub const GATE_TAIL_MAX_CHARS: usize = 16_000;`
   - `pub const GATE_TAIL_MAX_LINE_CHARS: usize = 400;`
2. Add `pub fn tail_capped(text: &str, max_lines: usize, max_line_chars: usize, max_chars: usize) -> String`:
   - Considers at most the last `max_lines` lines of `text`.
   - Any line with more than `max_line_chars` Unicode scalar values (`chars().count()`) is truncated safely on a char boundary to a prefix plus `... [truncated N chars]` (where `N` is the omitted char count), such that the resulting line is bounded and never panics on multi-byte UTF-8.
   - Walks backwards from the last line, keeping lines while the joined result stays within `max_chars` (always keeping at least the final truncated line even if `max_chars` is smaller than that single line).
   - When earlier lines from the last `max_lines` window are dropped due to `max_chars`, prepends a single notice line `... [K earlier lines omitted; see full log]` (counted inside the budget when space permits, or keeping output strictly `<= max_chars` when `max_chars` is large enough for the notice plus the final line).
3. Switch `Pack::for_fix` (`# Gate failure`), `Pack::for_checkpoint` (`# Gate transcript`), and `Pack::for_ci_fix` (`# CI failure`) to call `tail_capped(&log_text, TAIL_LINES, GATE_TAIL_MAX_LINE_CHARS, GATE_TAIL_MAX_CHARS)`.
4. Keep `pub fn tail(text: &str, n: usize) -> String` unchanged.

**Acceptance:**
- A `100 KB` single-line JSON gate log produces a `# Gate transcript` / `# Gate failure` / `# CI failure` tail well under `GATE_TAIL_MAX_CHARS` with a `[truncated ... chars]` marker and valid UTF-8.
- A `200`-line gate log whose lines total `40 KB` is capped to `<= GATE_TAIL_MAX_CHARS` chars, preserves the final lines of the log, and includes the omitted-lines notice.
- Short gate logs (`<= max_lines`, every line `<= max_line_chars`, total `<= max_chars`) are returned byte-for-byte identical to `tail`.

## 4. FR-2 — Enrich plain-text `factory learn` output

Today `src/cli/learn.rs:280-282` prints each scar as `writeln!(out, "{} [{}] {}", s.detector, s.scope, s.title)` and omits `unharvested` in plain-text mode.

**Decision (2026-11-29):**
1. Keep `no signals above threshold` byte-for-byte unchanged when `capped.is_empty() && due_proposals.is_empty()`.
2. Keep `--json` output 100% unchanged.
3. For each scar `s` in plain-text `run_default`:
   - Format a repo label from `s.repos`:
     - `0` repos → omitted
     - `1` repo → `(<basename>) ` using `Path::new(&s.repos[0]).file_name()` (falling back to the full string if no filename)
     - `> 1` repos → `(<N> repos) `
   - Print primary line:
     `{detector} [{scope}] {repo_prefix}{title} — {detail} (tier: {recommended_tier}, score: {score})`
   - When `!s.evidence_refs.is_empty()`, print an indented second line showing up to the first `3` refs joined by `, `, plus ` (+{rem} more)` when `s.evidence_refs.len() > 3`:
     `  refs: ref1, ref2, ref3 (+7 more)`
4. When `!unharvested.is_empty()` and (`!capped.is_empty() || !due_proposals.is_empty()`), print one compact trailing line summarizing unharvested shipped features (sorted by count descending, repo basename ascending, showing up to 5 repos and `...` when more exist):
   `unharvested shipped: {total} across {n} repo(s) — {repo1} ({c1}), {repo2} ({c2})`

**Acceptance:**
- Clean DB still prints exact `no signals above threshold`.
- Non-empty `factory learn` plain-text output includes repo basename, `detail`, `tier:`, `score:`, `refs:` (with `(+N more)` when > 3), and `unharvested shipped:` when shipped features exist.
- `--json` output schema and fields are unchanged.

## 5. Decisions log

No open decisions — all details settled from reflect proposal #2 and PRD-032 live QA.

## 6. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI (`factory learn`) and driver worker pack files (`Pack::for_checkpoint`, `Pack::for_fix`, `Pack::for_ci_fix`).
**Harness**: Existing Rust unit and CLI integration harness (`src/pack.rs` unit tests and `tests/learn.rs`).

| FR | Check | Surface | How | Human? |
|---|---|---|---|---|
| FR-1 | Oversized single-line and multi-line gate logs are capped under `GATE_TAIL_MAX_CHARS` in checkpoint, fix, and CI-fix packs without breaking short logs or UTF-8 | Worker packs (`src/pack.rs`) | `cargo test --lib pack::` exercising `tail_capped`, `Pack::for_checkpoint`, `Pack::for_fix`, and `Pack::for_ci_fix` with 100 KB single-line + 40 KB multi-line + UTF-8 inputs | no |
| FR-2 | `factory learn` plain-text prints repo basename, detail, tier/score, capped evidence refs, and unharvested shipped footer while preserving clean silence and `--json` | CLI (`factory learn`) | `cargo test --test learn` asserting exact plain-text lines on clean and populated fixture DBs plus `--json` parity | no |

## 7. Slices

- `slice-01-pack-gate-tail-cap.md` — FR-1 (`src/pack.rs`, deps: —)
- `slice-02-learn-plain-text-output.md` — FR-2 (`src/cli/learn.rs`, `tests/learn.rs`, deps: —)
