# Slice 02 — Remove upstream pull idea/fold flags and wire agent docs

**Source**: [`prd.md`](prd.md) → §5 (FR-3), §6 (FR-4), §8 (QA plan). **Depends on**: — (independent of Slice 01; touches only `src/cli/upstream.rs`, `src/upstream.rs`, `tests/upstream_hardening.rs`, `AGENTS.md`, `CLAUDE.md`, and `tests/release.rs`).
**Created**: 2026-12-05

**Progress**:
- Built: removed `--idea` and `--fold` from `PullArgs`, simplified `pull`, deleted `pull_idea`, `pull_fold`, `require_ideas_dir`, and unused `crate::commit` / `crate::docs::{ideas, scaffold}` imports, and updated `UpstreamVerb::Pull` doc comment in `src/cli/upstream.rs`; deleted dead `pub fn view_issue` from `src/upstream.rs`; updated `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` in `tests/upstream_hardening.rs` (keeping the function name and `install_pull_gh_stub` untouched) to assert `--idea 42` and `--fold 43 seed` exit non-zero without invoking `gh` while preserving list, `--json`, `--drop --because`, and `FACTORY_BOARD` assertions; added the GitHub issues inbox and `closes:` bullet under `# factory` in `AGENTS.md` and `CLAUDE.md`, synced `/reflect` into `CLAUDE.md`, and added `factory_repo_agent_docs_wire_github_issues_inbox_and_closes` in `tests/release.rs` (`AD-1`).
- Inner loop: 1 run, 1 red (4 min) — caught: `tests/worker.rs` (`a_worker_pushes_nowhere_through_the_git_push_off_env` and `worker_env_strips_pat_disables_autocorrect_and_blocks_explicit_pushurl`) hit the parent factory worker's `git` push-blocking shim; `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, all 557 unit tests, doc-tests, and every other integration test suite (`tests/upstream_hardening`, `tests/release`, etc.) passed.
- Deliberate reds verified:
  - `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop`: panicked at `tests/upstream_hardening.rs:354:5` (`!idea.status.success()` failed because unmodified `factory upstream pull --idea 42` exited 0 and printed `docs/ideas/2026-12-05-track-me.md tracks #42`).
  - `factory_repo_agent_docs_wire_github_issues_inbox_and_closes`: panicked at `tests/release.rs:105:9` (`AGENTS.md` lacked `factory upstream pull` before edits).
  - `docs_steer_upgrades_not_post_merge_cargo_install`: panicked at `tests/release.rs:93:9` (`assertion failed: text.contains("factory upgrade --edge")` when `--edge` was temporarily removed from `AGENTS.md`).
- Deviations: none.
- Checkpoint 1 evidence — FR-3: cp-1/FR-3/gate-transcript.txt
- Checkpoint 1 evidence — FR-4: cp-1/FR-4/gate-transcript.txt

**Slice**: Removes `--idea` and `--fold` (and the now-dead `view_issue` helper) from `factory upstream pull` while keeping list, `--json`, `--drop --because`, and `FACTORY_BOARD` refusal; updates the authorized pre-existing integration test; and wires this repo's `AGENTS.md` and `CLAUDE.md` to treat open GitHub issues (`factory upstream pull`) as the upstream inbox alongside `factory docs status` and `docs/ideas/` (and syncs `/reflect` into `CLAUDE.md`). Leaves `closes:` frontmatter validation and `closeout.rs` PR-body injection to Slice 01.

## Current code / environment

- **`factory upstream pull` CLI**: `src/cli/upstream.rs:10-11` imports `crate::commit` and `crate::docs::{ideas, scaffold}` exclusively for `pull_idea` / `pull_fold`. `UpstreamVerb::Pull(PullArgs)` is at `:33-63`; `pull`, `pull_list`, `require_ideas_dir`, `pull_idea`, `pull_fold`, `pull_drop` are at `:160-302`.
- **Dead helper once `--idea` / `--fold` go**: `src/upstream.rs:232-252` (`pub fn view_issue`) has no callers outside `pull_idea` and `pull_fold`. `list_open` (`:205-230`), `comment_issue` (`:254-266`), `close_issue` (`:268-279`), and `PulledIssue` (`:184-196`) remain live.
- **Pre-existing test & `testguard`**: `tests/upstream_hardening.rs:329-482` (`upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop`) is authorized in `prd.md` frontmatter `authorized_tests`. `src/testguard.rs:136-152` authorizes removed lines ONLY inside that enclosing test function — keeping the exact `fn upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` name and leaving `install_pull_gh_stub` (`:270-302`) and `upstream_hardening_host_stdin_remotes_variants_allow_and_hash` (`:64-268`) unmodified avoids `testguard` violations.
- **Repo agent docs**: `AGENTS.md:1-16` and `CLAUDE.md:1-16` are two separate files (not symlinked). `CLAUDE.md:16` omits `/reflect` while `AGENTS.md:16` includes it. `tests/release.rs:90-99` (`docs_steer_upgrades_not_post_merge_cargo_install`) asserts both files contain `factory upgrade --edge` and do not contain `After a merge, run \`cargo install --path . --locked\``. `src/docs/scaffold.rs:22` notes that no backtick span in agent/convention files may hold `"verify"`.
- **Deliberate non-changes** *(prd §10 Non-goals)*:
  - Do not edit `assets/docs/convention.md` or `skills/**` (avoids touching client repos or triggering `skills/bundle.lock` / crate version bumps).
  - Do not change `factory upstream check`, `factory upstream post`, or `upstream::REPO`.

## Tasks

### 1. Remove `--idea` and `--fold` from `factory upstream pull` and delete dead `view_issue` — high — blocked by: —
**Source**: §5 FR-3: "Remove `idea` and `fold` fields from `PullArgs` (`src/cli/upstream.rs:38-63`), updating `conflicts_with` so `json` conflicts with `drop` and `drop` requires `because`. Delete `pull_idea`, `pull_fold`, `require_ideas_dir`, and the now-unused `crate::commit` and `crate::docs::{ideas, scaffold}` imports in `src/cli/upstream.rs`. Delete dead `pub fn view_issue` from `src/upstream.rs:232-252`. Update `UpstreamVerb::Pull` doc comment (`src/cli/upstream.rs:33`) to: `List open issues on the factory repo, or drop ones not planned`."

`src/cli/upstream.rs`, `src/upstream.rs`, `tests/upstream_hardening.rs`.
- Edit `PullArgs` to keep only `json` (`conflicts_with = "drop"`), `drop` (`requires = "because"`, `conflicts_with = "json"`), and `because` (`requires = "drop"`).
- Simplify `pull` (`src/cli/upstream.rs:160-172`) to handle `args.drop` or `pull_list`, deleting `require_ideas_dir`, `pull_idea`, `pull_fold`, and unused imports.
- Remove `pub fn view_issue` from `src/upstream.rs:232-252`.
- In `tests/upstream_hardening.rs`, inside `fn upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` (keeping the exact function name and keeping `install_pull_gh_stub` untouched):
  - Keep all assertions for `pull`, `pull --json`, `pull --drop 44 --because duplicate` (comment via `--body-file -`, close `not planned`, no git commit), and `FACTORY_BOARD` refusal.
  - Replace the `--idea`, `--fold`, and `no-ideas-repo` blocks with assertions that `factory upstream pull --idea 42` and `factory upstream pull --fold 43 seed` exit non-zero without invoking `gh` (empty `argv_log`).

**The trap:** Renaming `fn upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` or deleting lines in `install_pull_gh_stub` (`:270-302`) puts removed lines outside the authorized function name and fails `testguard` at checkpoint. Keep the exact function name and leave `install_pull_gh_stub` untouched.

**Acceptance:** Integration test `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` passes, proving `pull`, `pull --json`, `pull --drop 44 --because duplicate`, `FACTORY_BOARD` refusal, and that `--idea 42` and `--fold 43 seed` exit non-zero with empty `gh` argv log. Fails if `--idea` or `--fold` is restored to `PullArgs`: clap accepts the flag and invokes `gh` or exits 0.

### 2. Wire GitHub issues inbox and `closes:` workflow into `AGENTS.md` and `CLAUDE.md` — high — blocked by: —
**Source**: §6 FR-4: "Add one concise bullet under `# factory` in both `AGENTS.md` and `CLAUDE.md`... stating: Open GitHub issues (`factory upstream pull` / `factory upstream pull --json`) are the upstream inbox alongside `factory docs status` and `docs/ideas/` — check all three when asked what to work on next. Keep issues open on GitHub (do not download them into `docs/ideas/`); when a PRD absorbs issues, list their numbers in `closes: [N, ...]` frontmatter so the PR closes them on merge. Drop invalid or duplicate issues with `factory upstream pull --drop <N> --because "…"`. Sync `CLAUDE.md:16` with `AGENTS.md:16` so both list `/reflect`."

`AGENTS.md`, `CLAUDE.md`, `tests/release.rs`.
- Add the new bullet under `# factory` (above `# Product Docs Convention`) in both `AGENTS.md` and `CLAUDE.md`, preserving the existing `factory upgrade --edge` bullet and keeping `"verify"` out of any backtick span.
- Update `CLAUDE.md:16` to include `/reflect` so it matches `AGENTS.md:16`.
- Add `factory_repo_agent_docs_wire_github_issues_inbox_and_closes` in `tests/release.rs` asserting that both `AGENTS.md` and `CLAUDE.md` contain `factory upstream pull`, `closes:`, and `--drop`, and that `CLAUDE.md` contains `/reflect`.

**Acceptance:** `cargo test factory_repo_agent_docs_wire_github_issues_inbox_and_closes` and `cargo test docs_steer_upgrades_not_post_merge_cargo_install` both pass. Fails on unmodified `main`: `AGENTS.md` and `CLAUDE.md` lack `factory upstream pull`, `closes:`, and `--drop`, and `CLAUDE.md` lacks `/reflect`.

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
- **FR-3**: `run` `cargo test upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` — transcript confirms `pull`, `pull --json`, `pull --drop --because`, and `FACTORY_BOARD` refusal pass, and `--idea`/`--fold` exit non-zero without calling `gh`.
- **FR-4**: `run` `cargo test factory_repo_agent_docs_wire_github_issues_inbox_and_closes` and `cargo test docs_steer_upgrades_not_post_merge_cargo_install` — transcripts confirm `AGENTS.md` and `CLAUDE.md` wire `factory upstream pull`, `closes:`, `--drop`, and `/reflect` (in `CLAUDE.md`) while keeping release docs checks green.

**Acceptance:** after the checkpoint, both FR-3 and FR-4 rows have recorded test transcripts in Progress.
