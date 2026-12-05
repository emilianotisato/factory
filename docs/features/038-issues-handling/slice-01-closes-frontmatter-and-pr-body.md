# Slice 01 — Closes frontmatter and PR auto-close injection

**Source**: [`prd.md`](prd.md) → §3 (FR-1), §4 (FR-2), §8 (QA plan). **Depends on**: — (independent of Slice 02; touches only `src/docs/check.rs`, `src/closeout.rs`, and `tests/closeout.rs`).
**Created**: 2026-12-05

**Progress**:
- Built: `prd_keys` validates optional `closes` (list of positive, unique `Value::Num`; strings like `"38"` rejected). `src/closeout.rs` gains `prd_closes`, `closes_body` (standalone-line regex, exact number boundary, CR-tolerant) and `ensure_closes`, called in `open_pr` right after the local-CI note, before both `pr edit` and `pr create`.
- Inner loop: 1 run, 0 red, ~3 min (fmt + clippy + full `cargo test -q` green, `tests/worker.rs` included).
- Seen red once each: `closes_frontmatter_validates_positive_unique_issue_numbers` failed with `expected invalid for closes: 38: []` with the `closes` check disabled; `closes_body_appends_missing_closing_lines_idempotently_with_boundaries` failed `left == right` (body without `Closes #38\nCloses #39`) with `closes_body` stubbed to return `text`; `open_pr_injects_closes_lines_on_create_fallback_and_resume_edit` failed with `"Closes #38\n"` count 0 in `pr-body.md` with the `ensure_closes` call removed. All green once restored.
- Integration test drives three fixture runs: polish body + flaky-twice CI block, strip `Closes #` lines, answer → resume `pr edit` re-injects; fallback body (`skip: body`); and no `closes` → no `Closes #` line.
- Deviations: none. FR-1 and FR-2 Prove rows are left for the checkpoint.
- Checkpoint 1 evidence — FR-1: cp-1/FR-1/gate-transcript.txt
- Checkpoint 1 evidence — FR-2: cp-1/FR-2/gate-transcript.txt

**Slice**: Adds optional `closes: [N, ...]` validation to `factory docs check`, adds `prd_closes` and `closes_body` / `ensure_closes` to `src/closeout.rs`, and wires `ensure_closes` into `open_pr` before both `gh pr create` and `gh pr edit` so PR bodies deterministically carry standalone `Closes #N` lines. Leaves `factory upstream pull` and repo agent docs (`AGENTS.md` / `CLAUDE.md`) to Slice 02.

## Current code / environment

- **`Value::as_i64()` coerces numeric strings**: `src/docs/frontmatter.rs:19-25` matches both `Value::Num(n)` and `Value::Str(s) => s.parse().ok()`. Validation for `closes` must match `Value::Num(n)` directly so `"38"` is rejected.
- **Flow array parsing**: `src/docs/frontmatter.rs:135-154` parses `closes: [38, 39]` into `Value::List(vec![Value::Num(38), Value::Num(39)])`, `closes: []` into `Value::List(vec![])`, and `closes: 38` into `Value::Num(38)`.
- **PRD frontmatter validation**: `src/docs/check.rs:545-635` (`prd_keys`) validates `authorized_tests` at `:609-634` via `invalid(r, prd, key, why)` (`E-FM-INVALID`). Unit test helper `set_prd_line` and `authorized_tests_frontmatter_rules` sit at `src/docs/check.rs:1505-1537`.
- **PR body preparation**: `src/closeout.rs:1079-1101` defines `local_ci_note_body` and `ensure_local_ci_note` (atomic write via `scheduler::write_atomic` only when `want != text`). `open_pr` (`src/closeout.rs:1307-1431`) writes `fallback_body` (`:1336-1345`), calls `flag_body` (`:1346`) and `ensure_local_ci_note` (`:1347-1349`), then calls `ci::pr_edit` (`:1373`) or `ci::pr_create` (`:1405`). `pr_title` (`:1533-1551`) reads `repo.join(&board.dir).join("prd.md")` (`:1403`).
- **Stub `gh` logs argv only**: `tests/stubs/gh:34-35` records argv lines to `gh.log` without copying `--body-file` contents, and `<run-dir>/pr-body.md` is updated in place between create and resume edit. Tests inspect `<run-dir>/pr-body.md` immediately after each run. Existing closeout test helpers (`Fixture`, `start`, `gh_calls`, `only_run_dir`, `wait_until`) live in `tests/closeout.rs:40-366`.
- **Deliberate non-changes** *(prd §10 Non-goals)*:
  - Do not add `--closes` or `--from-issue` flags to `factory docs new`.
  - Do not post GitHub comments or add `in-progress` labels when a PRD declares `closes:`.
  - Do not modify `assets/pr-body.md`, `assets/docs/convention.md`, or `skills/**`.

## Tasks

### 1. Validate `closes` frontmatter in `factory docs check` — high — blocked by: —
**Source**: §3 FR-1: "Support optional `closes` frontmatter on `prd.md` as a flow array of positive, unique integers, e.g. `closes: [38, 39]`... In `prd_keys` (`src/docs/check.rs:545-635`), when `fm.get("closes")` is `Some(v)`: Non-list → `E-FM-INVALID`... Each item must match `Value::Num(n)` with `*n > 0`... Duplicate numbers in the same list (e.g. `[38, 38]`) → `E-FM-INVALID`."

`src/docs/check.rs`. In `prd_keys` right after the `authorized_tests` block (`:609-634`), validate `fm.get("closes")`:
- Non-`Value::List` → `invalid(r, prd, "closes", "must be a list of positive issue numbers".into())`.
- For each item in the list, require `Value::Num(n)` with `*n > 0` (reject `0`, negatives, `Value::Str`, `Value::Null`, `Value::List` with `E-FM-INVALID`).
- Track seen numbers in a `HashSet<i64>` and emit `E-FM-INVALID` on duplicates (e.g. `format!("duplicate issue number {n}")`).

**The trap:** Calling `item.as_i64()` (`src/docs/frontmatter.rs:19-25`) silently accepts `closes: ["38"]`. Match `Value::Num(n)` directly.

**Acceptance:** Unit test `closes_frontmatter_validates_positive_unique_issue_numbers` in `src/docs/check.rs` (beside `authorized_tests_frontmatter_rules` at `:1515`) proves: `run(root).is_clean()` on omitted `closes`, `closes: []`, and `closes: [38, 39]`; `run(root).codes().contains(&"E-FM-INVALID")` on `closes: 38`, `closes: [0]`, `closes: [-1]`, `closes: ["38"]`, `closes: ["#38"]`, and `closes: [38, 38]`; and `crate::closeout::prd_closes(&prd_path)` returns `vec![38, 39]` for `closes: [38, 39]` and empty when omitted or when the file does not exist. Fails when the `closes` check in `prd_keys` is removed: invalid inputs return clean instead of `E-FM-INVALID`.

### 2. Add `prd_closes`, `closes_body`, and `ensure_closes` in `closeout.rs` and wire into `open_pr` — high — blocked by: 1
**Source**: §3 FR-1 + §4 FR-2: "Provide `pub fn prd_closes(prd_path: &Path) -> Vec<u64>` in `src/closeout.rs`... Add `pub fn closes_body(text: &str, issues: &[u64]) -> String` and `fn ensure_closes(prd: &Path, body: &Path) -> Result<()>` in `src/closeout.rs`, matching `local_ci_note_body` / `ensure_local_ci_note` (`:1082-1101`). Call `ensure_closes(&repo.join(&board.dir).join("prd.md"), &body)?` in `open_pr` right after `ensure_local_ci_note` (`:1349`), before both `ci::pr_edit` and `ci::pr_create`."

`src/closeout.rs` and `tests/closeout.rs`.
- Add `pub fn prd_closes(prd: &Path) -> Vec<u64>` beside `pr_title` (`:1533`): reads `prd` via `fs::read_to_string(prd).unwrap_or_default()`, parses via `crate::docs::frontmatter::parse`, extracts `Value::Num(n)` with `*n > 0` as `u64` from `fm.get("closes")` when it is `Value::List`, deduplicating while preserving first-seen order.
- Add `pub fn closes_body(text: &str, issues: &[u64]) -> String` beside `local_ci_note_body` (`:1082`):
  - Deduplicate `issues` preserving first-seen order, ignoring `0`.
  - Skip any issue `n` already present as a standalone closing line in `text`: check each line (trimmed of trailing `\r`) against `^(?i)[ \t]*(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?[ \t]+#<n>[ \t]*$` (ASCII horizontal whitespace `[ \t]+`, optional `:` immediately after keyword with no space before `:`, exact number boundary).
  - If no issues remain missing, return `text.to_string()`.
  - Otherwise format missing lines as `Closes #{n}` joined by `\n`; if `text.trim_end().is_empty()`, return `format!("{lines}\n")`, else `format!("{}\n\n{lines}\n", text.trim_end())`.
- Add `fn ensure_closes(prd: &Path, body: &Path) -> Result<()>`: calls `prd_closes(prd)`; if empty returns `Ok(())`; otherwise reads `body`, computes `want = closes_body(&text, &issues)`, and calls `scheduler::write_atomic(body, &want)?` when `want != text`.
- Call `ensure_closes(&repo.join(&board.dir).join("prd.md"), &body)?` in `open_pr` right after `ensure_local_ci_note(&body)?` (`:1349`).

**The trap:** Do not use `text.contains(&format!("Closes #{n}"))` (falsely skips `#3` when `#38` is present) and do not match mid-line or inside backticks (GitHub ignores `` `Closes #38` `` and `Closes :#38`).

**Acceptance:**
- Unit test `closes_body_appends_missing_closing_lines_idempotently_with_boundaries` in `src/closeout.rs` proves: empty `issues` leaves text unchanged; `[38, 39]` appends `Closes #38\nCloses #39\n`; repeated call is a no-op; `Closes #38` does not suppress `Closes #3`; standalone `fixes #38` and `Closes: #38` lines are not duplicated; `Closes :#38`, ``see `Closes #38` ``, and `recloses #38` do not suppress `Closes #38`; empty body produces `Closes #38\n`. Fails when `closes_body` is stubbed to return `text.to_string()`.
- Integration test `open_pr_injects_closes_lines_on_create_fallback_and_resume_edit` in `tests/closeout.rs` proves: (1) on a polish-written run with `closes: [38, 39]`, `gh_calls(&fx, "pr create")` runs and reading `<run-dir>/pr-body.md` immediately after the run shows `Closes #38` and `Closes #39` once each; (2) on a `fallback_body` run with `closes: [38, 39]`, reading `<run-dir>/pr-body.md` immediately after `pr create` shows `Closes #38` and `Closes #39` once each; (3) after stripping the `Closes #` lines from `<run-dir>/pr-body.md` and resuming (so `gh_calls(&fx, "pr edit")` is non-empty), reading `<run-dir>/pr-body.md` shows `Closes #38` and `Closes #39` re-injected once each; (4) when `closes` is omitted, `<run-dir>/pr-body.md` contains no `Closes #` line. Fails when the `ensure_closes` call in `open_pr` is removed: `<run-dir>/pr-body.md` lacks `Closes #38` / `Closes #39`.

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
- **FR-1**: `run` `cargo test closes_frontmatter_validates_positive_unique_issue_numbers` — transcript confirms valid `closes` lists pass `factory docs check`, invalid shapes emit `E-FM-INVALID`, and `prd_closes` extracts deduplicated positive numbers.
- **FR-2**: `run` `cargo test closes_body_appends_missing_closing_lines_idempotently_with_boundaries` and `cargo test open_pr_injects_closes_lines_on_create_fallback_and_resume_edit` — transcripts confirm idempotent, boundary-safe `Closes #N` injection in `pr-body.md` for polish create, fallback create, and resume edit.

**Acceptance:** after the checkpoint, both FR-1 and FR-2 rows have recorded test transcripts in Progress.

**Code-review fixes (2026-12-05).**
- `closes_on_own_line` counted a `Closes #N` line inside a fenced code block as present, so the real line was never appended and GitHub, which ignores keywords in code, would leave the issue open after merge. Lines between ```` ``` ```` or `~~~` fences are now skipped. Two fenced cases and one closed-fence case were added to `closes_body_appends_missing_closing_lines_idempotently_with_boundaries`.
- The comment above `closes_on_own_line` said GitHub ignores a closing keyword mid-line, which is false. It now states the real reason: a keyword in code never closes, and a keyword in prose costs at most a redundant line.
- `open_pr_injects_closes_lines_on_create_fallback_and_resume_edit` read `pr-body.md` only after the run, so moving `ensure_closes` below `gh pr create` would have stayed green. `tests/stubs/gh` now copies each `pr <verb> --body-file` body to `$FACTORY_STUB_DIR/pr-<verb>-body.md`, and the test checks the body `gh` actually received on create, fallback create and resume edit. It went red with the call moved after `pr_create`, then green again once restored.
