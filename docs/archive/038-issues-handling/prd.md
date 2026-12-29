---
number: 038
slug: issues-handling
title: "GitHub Issues Inbox and PR Auto-Close"
type: feature
created: 2026-12-05
author: Emiliano Tisato
summary: |
  Keeps upstream GitHub issues open on `github.com/emilianotisato/factory` until the PR that fixes them merges, instead of draining them into `docs/ideas/` and closing them early. Adds optional `closes: [N, ...]` PRD frontmatter validated by `factory docs check`, injects `Closes #N` lines idempotently in `closeout.rs` before `gh pr create`/`gh pr edit`, removes `--idea` and `--fold` from `factory upstream pull` (keeping list/`--json` and `--drop`), and updates this repo's `AGENTS.md` and `CLAUDE.md` so agents check GitHub issues alongside `factory docs status` and `docs/ideas/`. Agreed 2026-12-05.
authorized_tests: ["tests/upstream_hardening.rs::upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop"]
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-038 — GitHub Issues Inbox and PR Auto-Close

## 1. Why now

Client repos now file factory friction upstream via `factory upstream post` (`skills/harvest/SKILL.md:34-40`, `skills/reflect/SKILL.md:75-78`), and 12 open issues (`#37`–`#43`, `#46`–`#50`) have landed on `github.com/emilianotisato/factory`. Two gaps make that inbox invisible or misleading today:

1. **Agents in this repo never look at GitHub issues.** Neither `AGENTS.md` nor `CLAUDE.md` mentions `factory upstream pull` or open GitHub issues. Asking "what can we work on next?" reads only `factory docs status` and `docs/ideas/`, leaving all 12 upstream issues unseen.
2. **Existing triage closes unfixed issues as `completed`.** `factory upstream pull --idea` and `--fold` (`src/cli/upstream.rs:203-284`, built in PRD-016) copy an issue into `docs/ideas/` and immediately close it with `--reason completed` (`:234`, `:281`) before any fix ships. That makes unfixed issues appear resolved on GitHub and hides them from `factory upstream check`'s `--state open` duplicate search (`src/upstream.rs:282-298`). Meanwhile, `closeout.rs` never reads linked issues from `prd.md` and never writes `Closes #N` into `pr-body.md`.

**Left alone:** client repos (`assets/docs/convention.md`, `skills/**`), `factory upstream check` / `post`, and GitHub issue labels/comments at PRD time.

## 2. Blast radius

- **`factory upstream pull` CLI contract (`src/cli/upstream.rs:33-63`).** Removing `--idea` and `--fold` is a breaking CLI change for those two factory-maintainer flags. `factory upstream pull` (list), `factory upstream pull --json`, and `factory upstream pull --drop <N> --because <REASON>` stay unchanged, as do `check` and `post`.
- **PR bodies opened by `factory` (`src/closeout.rs:1307-1431`).** Repos whose PRDs omit `closes:` see byte-for-byte identical PR bodies. Any PRD that sets `closes: [N, ...]` gets `Closes #N` lines appended to `pr-body.md` before `gh pr create` and `gh pr edit`, so GitHub closes those issues automatically when the PR merges into the default branch.
- **Bundled skills and client repos.** Untouched. `skills/` and `assets/docs/convention.md` do not change, so `skills/bundle.lock` and the crate version do not need a bump for this feature.

## 3. FR-1 — Optional `closes` frontmatter on `prd.md`, validated by `factory docs check`

**Today.** `src/docs/check.rs:26-29` checks `PRD_KEYS` and `prd_keys` (`src/docs/check.rs:545-635`) validates `authorized_tests` (`:609-634`) as an optional list. There is no `closes` key validation. `src/docs/frontmatter.rs:135-154` already parses flow arrays like `closes: [38, 39]` into `Value::List(vec![Value::Num(38), Value::Num(39)])`, while `Value::as_i64()` (`:19-25`) coerces numeric strings (`"38"` → `Some(38)`).

**Decided 2026-12-05.**

- Support optional `closes` frontmatter on `prd.md` as a flow array of positive, unique integers, e.g. `closes: [38, 39]` (omitted or `closes: []` means no linked issues).
- In `prd_keys` (`src/docs/check.rs:545-635`), when `fm.get("closes")` is `Some(v)`:
  - Non-list → `E-FM-INVALID` (`closes must be a list of positive issue numbers`).
  - Each item must match `Value::Num(n)` with `*n > 0` — match `Value::Num` explicitly, never `Value::as_i64()`, so `"38"` and `"#38"` are rejected alongside `0`, negative integers, nulls, and nested lists (`E-FM-INVALID`).
  - Duplicate numbers in the same list (e.g. `[38, 38]`) → `E-FM-INVALID`.
- Provide `pub fn prd_closes(prd_path: &Path) -> Vec<u64>` in `src/closeout.rs` (alongside `pr_title` at `:1533`, keeping `src/docs/frontmatter.rs` pure) that reads `prd_path` (returning an empty `Vec` if unreadable or if `closes` is absent/non-list), collects `Value::Num(n)` where `n > 0` as `u64`, and deduplicates preserving first-seen order. *(Clarified 2026-12-05, adversarial pass: an earlier draft did not name the owning module.)*

**Accepted cost.** Authors and `/prd` write `closes: [N, ...]` directly in `prd.md` frontmatter (same pattern as `authorized_tests`) with no `factory docs new --closes` flag; `factory docs check` catches malformed entries at commit hook and preflight.

**Acceptance.** Unit test `closes_frontmatter_validates_positive_unique_issue_numbers` proves: `factory docs check` produces zero errors on omitted `closes`, `closes: []`, and `closes: [38, 39]`; emits `E-FM-INVALID` for `closes: 38`, `closes: [0]`, `closes: [-1]`, `closes: ["38"]`, `closes: ["#38"]`, and `closes: [38, 38]`; and `prd_closes` returns `[38, 39]` for `closes: [38, 39]` and `[]` when omitted or missing.

## 4. FR-2 — Deterministic `Closes #N` injection in `closeout.rs`

**Today.** `open_pr` (`src/closeout.rs:1307-1431`) creates `fallback_body` when `pr-body.md` is missing (`:1336-1345`), applies `flag_body` (`:1346`) and `ensure_local_ci_note` (`:1347-1349`, implemented at `:1079-1101`), then calls `ci::pr_edit` (`:1373`) on resume or `ci::pr_create` (`:1405`) on first open. It never reads `closes` from `prd.md` and never appends GitHub closing lines.

**External platform guarantee.** GitHub auto-closes linked issues on merge into the default branch only when each issue number has its own closing keyword (`Closes #38\nCloses #39`); comma-separated shorthand (`Closes #38, #39`) only closes `#38`.

**Decided 2026-12-05.**

- Add `pub fn closes_body(text: &str, issues: &[u64]) -> String` and `fn ensure_closes(prd: &Path, body: &Path) -> Result<()>` in `src/closeout.rs`, matching `local_ci_note_body` / `ensure_local_ci_note` (`:1082-1101`).
- Call `ensure_closes(&repo.join(&board.dir).join("prd.md"), &body)?` in `open_pr` right after `ensure_local_ci_note` (`:1349`), before both `ci::pr_edit` and `ci::pr_create`, so first open, resume refresh, polish bodies, fallback bodies, remote CI, and local CI all receive it.
- Behavior of `closes_body(text, issues)`:
  - Deduplicate `issues` preserving first-seen order, ignoring `0`.
  - Skip any issue `n` already present as a **standalone closing line** in `text`: `^(?i)[ \t]*(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?[ \t]+#<n>[ \t]*$` (matching line-by-line against ASCII horizontal whitespace `[ \t]+` and optional colon immediately after the keyword, with no space before `:`). *(Corrected 2026-12-05, adversarial pass: an earlier draft matched mid-line with `\s+:\s*` and Unicode `\s`, which disagreed with its own ASCII-whitespace prose and would wrongly treat `Closes :#38`, `Closes : #38`, or inline code spans like `` `Closes #38` `` as already closing `#38` even when GitHub ignores them. Restricting to standalone lines guarantees idempotency, avoids code-span false positives, and never skips injection on ambiguous prose.)*
  - If no issues remain missing, return `text` unchanged.
  - Otherwise append missing issues as one `Closes #<n>` line per issue (separated by `\n`), preceded by `\n\n` when `text.trim_end()` is non-empty, ending with `\n`.
- `ensure_closes` reads `prd_closes(prd)`; if empty, returns `Ok(())` without reading or touching `body`. Otherwise reads `body`, computes `want = closes_body(&text, &issues)`, and writes atomically via `scheduler::write_atomic(body, &want)?` only when `want != text`.

**Accepted cost.** Appending `Closes #N` at the tail of `pr-body.md` puts closing lines after the Retro / Local CI note rather than inside a custom prose block, in exchange for 100% deterministic GitHub auto-close even when polish omits them or `fallback_body` stands in.

**Acceptance.**
- Unit test `closes_body_appends_missing_closing_lines_idempotently_with_boundaries` proves: empty `issues` returns input unchanged; `[38, 39]` appends `Closes #38\nCloses #39\n`; repeated invocation is a no-op; `Closes #38` does not suppress `Closes #3`; standalone `fixes #38` and `Closes: #38` lines are not duplicated; `Closes :#38`, ``see `Closes #38` ``, and `recloses #38` do NOT suppress `Closes #38`; empty body produces `Closes #38\n`.
- Integration test `open_pr_injects_closes_lines_on_create_fallback_and_resume_edit` (in `tests/closeout.rs`, using `tests/stubs/gh`) proves: (1) on a polish-written run with `closes: [38, 39]`, `gh.log` records `pr create --body-file <pr-body.md>` and reading `<pr-body.md>` right after that run contains `Closes #38` and `Closes #39` once each; (2) on a separate `fallback_body` run with `closes: [38, 39]`, reading `<pr-body.md>` right after `pr create` contains `Closes #38` and `Closes #39` once each; (3) after stripping the `Closes #` lines from `<pr-body.md>` and resuming (so `gh.log` records `pr edit`), reading `<pr-body.md>` shows `Closes #38` and `Closes #39` re-injected once each; (4) when `closes` is omitted, no `Closes #` line is added. *(Corrected 2026-12-05, adversarial pass: `tests/stubs/gh:34-35` logs argv only, not `--body-file` contents, and `<pr-body.md>` is overwritten in place between create and resume edit, so the test reads `<pr-body.md>` between runs rather than inspecting `gh.log` for body text.)*

## 5. FR-3 — Remove `--idea` and `--fold` from `factory upstream pull`

**Today.** `PullArgs` (`src/cli/upstream.rs:38-63`) exposes `--json`, `--idea <NUMBER>`, `--fold <NUMBER> <IDEA_ID>`, and `--drop <NUMBER> --because <REASON>`. `pull_idea` (`:203-237`) and `pull_fold` (`:239-284`) copy issues into `docs/ideas/` and immediately close them on GitHub with `--reason completed`. `upstream::view_issue` (`src/upstream.rs:232-252`) is called only by `pull_idea` and `pull_fold`.

**Decided 2026-12-05.**

- Remove `idea` and `fold` fields from `PullArgs` (`src/cli/upstream.rs:38-63`), updating `conflicts_with` so `json` conflicts with `drop` and `drop` requires `because`.
- Delete `pull_idea`, `pull_fold`, `require_ideas_dir`, and the now-unused `crate::commit` and `crate::docs::{ideas, scaffold}` imports in `src/cli/upstream.rs`.
- Delete dead `pub fn view_issue` from `src/upstream.rs:232-252`.
- Update `UpstreamVerb::Pull` doc comment (`src/cli/upstream.rs:33`) to: `List open issues on the factory repo, or drop ones not planned`.
- Keep `factory upstream pull` (list), `factory upstream pull --json` (returns full issue objects including `body`), `factory upstream pull --drop <N> --because <REASON>` (comments `Dropped: <reason>` via `--body-file -`, closes `--reason "not planned"`, no git commit), and the `FACTORY_BOARD` in-run refusal (`src/cli/upstream.rs:66-73`).
- Update pre-existing test `tests/upstream_hardening.rs::upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` (authorized in frontmatter `authorized_tests`; **keep the function name unchanged** — renaming the `fn` line puts the diff hunk under the preceding `factory_pull` helper and trips `testguard`) to replace the `--idea`, `--fold`, and `no-ideas-repo` sections with assertions that `--idea 42` and `--fold 43 seed` exit non-zero without invoking `gh`, while retaining all assertions for `pull`, `pull --json`, `pull --drop 44 --because duplicate`, and `FACTORY_BOARD` refusal. Leave `install_pull_gh_stub` (`:270-302`) and `upstream_hardening_host_stdin_remotes_variants_allow_and_hash` (`:64-268`) untouched.

**Accepted cost.** Removes two CLI flags from `factory upstream pull`; accepted because they are factory-maintainer-only and actively contradict the keep-issues-open-until-merge rule.

**Acceptance.** Integration test `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` proves: (1) `factory upstream pull` and `factory upstream pull --json` list open issues from `github.com/emilianotisato/factory`; (2) `factory upstream pull --drop 44 --because duplicate` comments `Dropped: duplicate` via `--body-file -`, closes `#44` with `not planned`, and makes no git commit; (3) `factory upstream pull --idea 42` and `factory upstream pull --fold 43 seed` exit non-zero without invoking `gh`; (4) `FACTORY_BOARD` set refuses without invoking `gh`.

## 6. FR-4 — Point this repo's agents to GitHub issues as the upstream inbox

**Today.** `AGENTS.md:1-7` and `CLAUDE.md:1-7` (the `# factory` section above `# Product Docs Convention`) never mention GitHub issues or `factory upstream pull`. `CLAUDE.md:16` also omits `/reflect` from the skills list while `AGENTS.md:16` includes it. `tests/release.rs:90-99` asserts both files contain `factory upgrade --edge`.

**Decided 2026-12-05.**

- Add one concise bullet under `# factory` in both `AGENTS.md` and `CLAUDE.md` (preserving the existing `factory upgrade --edge` bullet and keeping `"verify"` out of any backtick span per `src/docs/scaffold.rs:22`) stating:
  - Open GitHub issues (`factory upstream pull` / `factory upstream pull --json`) are the upstream inbox alongside `factory docs status` and `docs/ideas/` — check all three when asked what to work on next.
  - Keep issues open on GitHub (do not download them into `docs/ideas/`); when a PRD absorbs issues, list their numbers in `closes: [N, ...]` frontmatter so the PR closes them on merge. Drop invalid or duplicate issues with `factory upstream pull --drop <N> --because "…"`.
- Sync `CLAUDE.md:16` with `AGENTS.md:16` so both list `/reflect`.

**Accepted cost.** Scoped to this repo's `AGENTS.md` and `CLAUDE.md` only; client repos do not inherit GitHub-issue inbox guidance.

**Acceptance.** Test `factory_repo_agent_docs_wire_github_issues_inbox_and_closes` (in `tests/release.rs`) proves all four changes that fail on `main` today now pass: both `AGENTS.md` and `CLAUDE.md` contain `factory upstream pull`, `closes:`, and `--drop`, and `CLAUDE.md` contains `/reflect` — while `tests/release.rs::docs_steer_upgrades_not_post_merge_cargo_install` stays green. *(Corrected 2026-12-05, adversarial pass: `docs/ideas/` at line 14 of both files and `/reflect` at `AGENTS.md:16` already pass on `main`, so they are not counted as proof of this change.)*

## 7. Decisions log

No open decisions.

- ~~Issue lifecycle: download into `docs/ideas/` vs. keep open on GitHub until PR merge?~~ Settled 2026-12-05: keep open on GitHub until PR merge (`Closes #N`); no local download into `docs/ideas/`; retire `upstream pull --idea`/`--fold`.
- ~~GitHub in-progress state when a PRD claims an issue?~~ Settled 2026-12-05: none at PRD time; let the draft PR's `Closes #N` link it automatically once `/deliver` opens the PR.
- ~~Repo scope: all factory repos or factory repo only?~~ Settled 2026-12-05: inbox instructions (`AGENTS.md`/`CLAUDE.md`) and `factory upstream` stay scoped to `emilianotisato/factory`; FR-1 (`closes:` validation) and FR-2 (`Closes #N` PR-body injection) ship in the binary as optional features that are a no-op when `closes:` is absent. *(Clarified 2026-12-05, adversarial pass.)*

## 8. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI (`factory docs check`, `factory upstream pull`), closeout PR-body pipeline (`src/closeout.rs`), and repo agent instructions (`AGENTS.md`, `CLAUDE.md`).
**Harness**: gate-only — CLI/unit/integration tests via `cargo test` with stub `gh`. No `/harness` slice.
**Seed state**: fixture repos created by `tests/harness/mod.rs` and unit-test tempdirs.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | `run` `cargo test closes_frontmatter_validates_positive_unique_issue_numbers` | test transcript showing valid `closes` lists pass `factory docs check`, invalid shapes emit `E-FM-INVALID`, and `prd_closes` extracts deduplicated numbers | no |
| FR-2 | `run` `cargo test closes_body_appends_missing_closing_lines_idempotently_with_boundaries` and `cargo test open_pr_injects_closes_lines_on_create_fallback_and_resume_edit` | test transcripts showing idempotent, boundary-safe `Closes #N` lines injected into `pr-body.md` before `gh pr create` (polish + fallback) and `gh pr edit` | no |
| FR-3 | `run` `cargo test upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` | test transcript showing `pull`, `pull --json`, `pull --drop --because`, `FACTORY_BOARD` refusal pass, and `--idea`/`--fold` exit non-zero without calling `gh` | no |
| FR-4 | `run` `cargo test factory_repo_agent_docs_wire_github_issues_inbox_and_closes` and `cargo test docs_steer_upgrades_not_post_merge_cargo_install` | test transcript confirming `AGENTS.md` and `CLAUDE.md` wire `factory upstream pull`, `closes:`, `--drop`, and `/reflect` (in `CLAUDE.md`) without breaking release docs checks | no |

## 9. Slices

Two mutually independent slices that build in parallel across two lanes, with one checkpoint (`CP-1`) covering both:

- **`slice-01-closes-frontmatter-and-pr-body`** (FR-1, FR-2; deps: —) — validates optional `closes: [N, ...]` frontmatter in `src/docs/check.rs`, adds `prd_closes` / `closes_body` / `ensure_closes` in `src/closeout.rs`, wires `ensure_closes` into `open_pr` before `gh pr create` and `gh pr edit`, and proves both via unit and integration tests (`tests/closeout.rs`).
- **`slice-02-upstream-pull-and-agent-docs`** (FR-3, FR-4; deps: —) — removes `--idea` and `--fold` (and dead `view_issue`) from `factory upstream pull`, updates `tests/upstream_hardening.rs::upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` (authorized in frontmatter), wires this repo's `AGENTS.md` and `CLAUDE.md` to check GitHub issues via `factory upstream pull` and use `closes:`, syncs `/reflect` into `CLAUDE.md`, and adds `tests/release.rs::factory_repo_agent_docs_wire_github_issues_inbox_and_closes`.

Zero file overlap between slices (`src/docs/check.rs`, `src/closeout.rs`, `tests/closeout.rs` vs `src/cli/upstream.rs`, `src/upstream.rs`, `tests/upstream_hardening.rs`, `AGENTS.md`, `CLAUDE.md`, `tests/release.rs`), so both run in parallel and converge at `CP-1` (`checkpoint_every = 2`). One branch (`feat/issues-handling`), one PR, one commit per slice, Prove at `CP-1`.

No `qa-guide.md`: no QA plan row is Human.

## 10. Non-goals

- **Not handled: client-repo GitHub issue inbox (`assets/docs/convention.md`, `skills/**`, generic `gh` repo resolution for `factory upstream pull`).** Accepted 2026-12-05: owner chose factory-repo-only scope to keep client repos untouched and avoid a skills bundle bump. Revisit if client repos start tracking work primarily in GitHub issues.
- **Not handled: GitHub comments or `in-progress` labels when a PRD claims an issue.** Accepted 2026-12-05: draft PR `Closes #N` links the issue automatically without stale labels to clean up when a PRD is parked or retired. Revisit if concurrent sessions or collaborators collide on claiming the same issue.
- **Not handled: closing issues only after a tagged release rather than on PR merge.** Accepted 2026-12-05: native GitHub `Closes #N` on PR merge is zero-infrastructure and matches `main` state. Revisit if external users wait on tagged releases and confuse merged with released.
- **Not handled: `factory docs new --closes` or `--from-issue` CLI flags.** Accepted 2026-12-05: extras gate left it out; writing `closes: [N, ...]` directly in `prd.md` frontmatter matches `authorized_tests` and avoids coupling `factory docs new` to `gh`/network. Revisit if manual `closes:` edits repeatedly trip `E-FM-INVALID`.
- **Not handled: pulling GitHub issues into `docs/ideas/` (even without closing).** Explicitly rejected 2026-12-05 to keep one source of truth on GitHub with no drift against `docs/ideas/`.

## 11. Verification notes

Checked against `main` (`8bfa68d`) on 2026-12-05. **Re-verify at slice entry.**

- `src/docs/frontmatter.rs:19-25` — `Value::as_i64()` parses `Value::Str` too; `closes` validation must match `Value::Num(n)` directly.
- `src/docs/frontmatter.rs:135-154` — `scalar` parses `[38, 39]` into `Value::List(vec![Value::Num(38), Value::Num(39)])`.
- `src/docs/check.rs:26-29`, `:545-635` — `PRD_KEYS` and `prd_keys` (`authorized_tests` check at `:609-634`; unit test at `:1515-1535`).
- `src/closeout.rs:1079-1101` — `LOCAL_CI_PR_NOTE`, `local_ci_note_body`, `ensure_local_ci_note`.
- `src/closeout.rs:1336-1350`, `:1373`, `:1405` — `open_pr` prepares `pr-body.md` before `ci::pr_edit` and `ci::pr_create`.
- `src/closeout.rs:1403`, `:1533-1551` — `pr_title` reads `repo.join(&board.dir).join("prd.md")`.
- `src/cli/upstream.rs:10-11`, `:33-63`, `:160-302` — `PullArgs`, `pull_idea`, `pull_fold`, `require_ideas_dir`, `pull_drop`, and imports used only by `pull_idea`/`pull_fold`.
- `src/upstream.rs:10`, `:205-279` — `REPO` constant, `list_open` (returns `body`), `view_issue` (`:232-252`, dead once `pull_idea`/`pull_fold` are removed), `comment_issue`, `close_issue`.
- `src/testguard.rs:136-152` — `path::test_name` authorizes removed lines only inside that enclosing test function; keep `install_pull_gh_stub` (`tests/upstream_hardening.rs:270-302`) unmodified.
- `tests/upstream_hardening.rs:329-482` — `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` (listed in `authorized_tests`).
- `AGENTS.md:1-16`, `CLAUDE.md:1-16` — two separate files (not symlinked); `CLAUDE.md:16` lacks `/reflect`.
- `tests/release.rs:90-99` — `docs_steer_upgrades_not_post_merge_cargo_install` reads both `AGENTS.md` and `CLAUDE.md`.
- `src/docs/scaffold.rs:22` — no backtick span in convention/agent files may hold `"verify"`.
- `tests/stubs/gh:34-35` — logs argv only (not `--body-file` text), so FR-2's integration test reads `pr-body.md` immediately after each run.
- `src/docs/preflight.rs:285-287` — `factory docs preflight` refuses an unsliced feature, so `/deliver` will slice this PRD before running.
