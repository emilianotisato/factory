---
number: 035
slug: run-and-learn-hardening
title: "Run and learn hardening: testguard, gate classifier, retro sync, local CI, and worker git shim"
type: enhancement
created: 2026-12-01
author: Emiliano Tisato
summary: |
  Fixes five recurring run and learn-loop defects: `testguard` and `factory answer` accept `allow`/`approved` with reasons and `/prd` + `/slice` wire `authorized_tests`; `classify.rs` classifies real gate failures out of `other`, reclassifies existing `other` rows on sync, and populates `evidence_refs`; `retro_steps` sync deduplicates colliding normalized step names by worst verdict; `ci = local` stops stamping `[skip ci]` on commits; and the worker `git` shim allows pushes to local temp remotes outside the run's repo and shared git dir. Agreed 2026-12-01.
from_idea: "2026-12-01-harden-testguard-precision-and-wire-authorized-tes"
authorized_tests: ["tests/closeout.rs::local_ci_skips_watch_stamps_skip_ci_and_reports_local_status", "tests/closeout.rs::a_detached_driver_keeps_the_runs_local_ci_mode_over_an_unset_config", "tests/cockpit.rs::deliver_skill_handles_local_ci_mode", "tests/delivery_hardening.rs::docs_check_feature_ctx_def_generated_leaks_attributes_and_local_pr_note", "tests/skills_bundle.rs::deliver_skill_reminds_to_strip_squash_merge_skip_ci", "tests/skills_bundle.rs::gate_skill_carries_ci_economics_guidance", "tests/worker.rs::universal_path_shims_block_gh_and_git_push_including_pushurl_while_passing_normal_git", "mods/cockpit/tests/cockpit.test.tsx"]
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-035 — Run and learn hardening: testguard, gate classifier, retro sync, local CI, and worker git shim

*Graduates four ideas:* `2026-12-01-harden-testguard-precision-and-wire-authorized-tes`, `2026-12-01-expand-gate-failure-classifier-to-eliminate-false`, `2026-11-28-ci-local-avoid-skip-ci-commit-tags-that-leak-into`, and `2026-11-30-worker-git-shim-allow-pushes-to-a-local-path-remot`, plus the `retro_steps` `UNIQUE` sync bug surfaced live by PRD-034 FR-4 on 2026-12-01.

## 1. Why now

Every FR in this PRD is an observed failure from live `factory` runs and `factory learn --all-repos` on 2026-11-28 through 2026-12-01:

- **`testguard` forces rubber-stamping (scar `rubber_stamp_guard`, score 66, 20/22 short `allow`s across 4 repos).** Both `sync_allow_answers` (`src/testguard.rs:658`) and `factory answer` (`src/cli/answer.rs:154`) accept only the bare five-letter string `"allow"`. When an owner writes a real review justification (`089-20261130-d0fe` `BLOCK-7`: `"allow — reviewed by the cockpit..."`; `041-20261127-9168` `BLOCK-1`: `"Approved by the owner: ..."`), `testguard` ignores it and immediately re-blocks the same checkpoint (`BLOCK-8`, `BLOCK-2`) until the owner replies with bare `"allow"`. Meanwhile `skills/` has zero mentions of `authorized_tests`, so `/prd` and `/slice` rarely populate frontmatter `authorized_tests` even when a PRD intentionally changes existing tested behavior (e.g., PRD-034 `BLOCK-2`).
- **Real gate failures pile into `class:other` (scar `gate_red_rate:factory:class:other`, score 56, 28 reds across `prokeycloud`, `cody-agent`, `flow`, `arca-api`).** Inspecting the actual logs shows `cargo fmt --check` (`diff in ...`), ESLint (`✖ 1 problem`, `--fix`), Vitest (`1 failed`), Pest (`__pest_evaluable_`, exit 143), Pest mutation (`mutating N changed class(es)`), PHP CRAP complexity (`above CRAP 30`), `composer audit` / `npm audit` advisories, and `build:check` asset lag all landing in `"other"`. Cross-repo `class:*` scars also emit empty `evidence_refs: []`, and `sync` never reclassifies existing `"other"` rows.
- **`retro_steps` sync fails on 12 features across 8 repos.** Right after PRD-034 shipped FR-4 error reporting, `factory learn --all-repos` surfaced 12 `UNIQUE constraint failed: retro_steps.repo, retro_steps.feature, retro_steps.step` errors (e.g., `factory-presentation 001` has both `"Polish — second opinion"` = `tune` and `"Polish — second opinion fallback"` = `keep`, which both normalize to `polish_second_opinion`).
- **`ci = local` `[skip ci]` tags leak into `main` squash-merges.** In PR #31 (PRD-016), PR #32 (PRD-031), and PR #44 (PRD-034 on 2026-12-01), GitHub's default squash-merge concatenated `docs(NNN): ship PRD-NNN [skip ci]` into the squash commit body on `main`, silently suppressing both `ci.yml` and `edge.yml`.
- **Worker `git` shim breaks local-temp-repo unit tests (`PRD-033`, `PRD-034 BLOCK-1`).** `GIT_SHIM` (`src/worker.rs:177-200`) refuses every `git push` on `PATH` with exit 126, breaking unrelated `cargo test` fixtures that `git push` into a temporary bare repo on disk and forcing builders onto hand-picked test subsets.

**Left alone:** `testguard`'s line-removal detection inside test files (no heuristic exemption for non-test helpers), `factory upgrade` cross-repo doctor (separate idea `2026-11-30-factory-upgrade-runs-doctor-across-known-repos`), `review_signal` `decide` bar tightening (separate idea `2026-11-29-tighten-decide-vs-fyi-escalation-bar-in-build-cont`), and `factory.db` schema changes (none needed).

## 2. Blast radius

- **Bundled skills & version lock (`skills/bundle.lock`, `Cargo.toml`, `Cargo.lock`, `mods/cockpit`).** FR-1 edits `skills/prd/SKILL.md` and `skills/slice/SKILL.md`, and FR-4 edits `skills/deliver/SKILL.md` and `skills/gate/references/ci.md`. Because `v0.21.1` is already tagged, `src/skills.rs:195-245` (`relock`, covered by unit test `:973-986` and `tests/skills_bundle.rs`) refuses to relock `skills/bundle.lock` until `Cargo.toml` is bumped past `0.21.1`. `tests/delivery_hardening.rs:388-399` also requires `MOD_VERSION` in `mods/cockpit/hooks/register.tsx` (`:5`), `mods/cockpit/.claude-plugin/plugin.json` (`:3`), `mods/cockpit/tests/cockpit.test.tsx` (`:5`), and `skills/bundle.lock` to match `CARGO_PKG_VERSION`. Bumping `0.21.1 → 0.21.2` across `Cargo.toml`, `Cargo.lock`, the three `mods/cockpit` files, and `skills/bundle.lock` keeps the gate green. *(Corrected 2026-12-01, adversarial pass: added `Cargo.lock` and pointed at `src/skills.rs:195-245` for the relock refusal logic rather than the unit test at `:973-986`.)*
- **Repos using `ci = local` without draft-silent PR workflows.** After FR-4 removes `[skip ci]` from closeout and owner-review commits, pushing a draft PR in `ci = local` mode no longer suppresses GitHub `pull_request` workflows via commit tags. Repos that want zero cloud minutes on draft PRs use `if: github.event.pull_request.draft == false` as already documented in `skills/gate/references/ci.md:25`. *(Corrected 2026-12-01, adversarial pass: an earlier draft wrote `if: !github.event.pull_request.draft`, which is invalid YAML because a leading `!` starts a YAML tag; `ci.md:25` uses `if: github.event.pull_request.draft == false`.)*
- **Worker push guard (`src/worker.rs`).** FR-5 loosens `GIT_SHIM` for local filesystem/`file://` push destinations strictly outside the run's own repo and shared `git-common-dir` (including lane worktrees whose `.git` file points into the shared git dir). Network pushes, `git send-pack`, `gh`, `-c`/`--config-env` push overrides, and pushes targeting the run's own repo, lane worktree, `git-common-dir`, or configured remotes remain refused with exit 126; configured remote URLs and network URL prefixes also remain double-guarded by `push_off_env_for_repo` (`src/worker.rs:121-153`). *(Corrected 2026-12-01, adversarial pass: narrowed the `push_off_env_for_repo` double-guard claim to configured remotes/network prefixes rather than direct local path pushes.)*
- **Existing tests updated (declared in frontmatter `authorized_tests`).** Eight pre-existing test targets pin the old `[skip ci]` strings, old `GIT_SHIM` local-`pushurl` refusal, or `0.21.1` mod version and are listed in this PRD's frontmatter `authorized_tests`. *(Corrected 2026-12-01, adversarial pass: an earlier draft listed six and missed `tests/skills_bundle.rs::deliver_skill_reminds_to_strip_squash_merge_skip_ci` and `tests/skills_bundle.rs::gate_skill_carries_ci_economics_guidance`.)*

## 3. FR-1 — `testguard` and `factory answer` accept `allow`/`approved` with reasons, and `/prd` + `/slice` wire `authorized_tests`

**Today.**
- `sync_allow_answers` (`src/testguard.rs:652-684`) checks `text.trim().eq_ignore_ascii_case("allow")` (`:658`), and `factory answer` (`src/cli/answer.rs:153-158`) gates its call to `sync_allow_answers` on a duplicate `text.trim().eq_ignore_ascii_case("allow")` (`:154`). Any trailing explanation (`"allow — reviewed FR-27"`) or leading `"Approved by the owner: ..."` fails the equality check, so `run.add_authorized_tests` never runs and the next checkpoint immediately raises a duplicate block for the same paths. *(Corrected 2026-12-01, adversarial pass: an earlier draft missed the second exact `"allow"` gate at `src/cli/answer.rs:154`.)*
- `skills/prd/SKILL.md` and `skills/slice/SKILL.md` contain zero mentions of `authorized_tests` (only `assets/autonomy.md:62` mentions it to builders). `skills/prd/SKILL.md:129` lists frontmatter fields without `authorized_tests`, and `skills/slice/SKILL.md:73` tells the slicer to find test files asserting changed behavior without recording them in PRD frontmatter.

**Decision (2026-12-01).**
1. In `src/testguard.rs`, add `pub fn is_allow_answer(text: &str) -> bool` and use it in **both** `sync_allow_answers` (`src/testguard.rs:658`) and `src/cli/answer.rs:154`. It returns `true` when `text.trim()` starts (case-insensitively) with the whole word `allow` or `approved` — i.e. the trimmed string equals `"allow"` / `"approved"`, or begins with `"allow"` / `"approved"` followed by whitespace, ASCII punctuation (`:`, `-`, `,`, `.`, `;`, `!`, `(`, `/`), or Unicode dash (`—` U+2014, `–` U+2013). Any other leading text (including `"do not allow"`, `"not approved"`, `"revert"`, `"deny"`, empty string, or `"allowing"` / `"allowance"`) returns `false`. *(Corrected 2026-12-01, adversarial pass: an earlier draft lumped U+2014 `—` under "ASCII punctuation"; em/en dashes are explicitly handled and tested without surrounding spaces.)*
2. Update `skills/prd/SKILL.md` (§3 Recon and §6 Frontmatter) so that when recon finds pre-existing tests under `tests/` (or `*Test.*`/`*.test.*`) that assert behavior an FR intentionally changes, the PRD lists their exact `path` or `path::test_name` entries in frontmatter `authorized_tests: [...]`.
3. Update `skills/slice/SKILL.md` (§Recon around `:73`) so when slicing uncovers an unlisted pre-existing test file or function that a slice's FR legitimately changes, it adds that entry to the PRD's frontmatter `authorized_tests` (still validated by `factory docs check`) before the run starts.

*Accepted cost:* `testguard` keeps its strict line-removal check inside test files (no heuristic exemption for helper functions inside `tests/`), so unlisted helper refactors still trigger a block; the alternative (exempting non-test helpers) lost because a worker could weaken a shared assertion helper (`assert_clean()`) undetected. Accepting leading `"approved"` is slightly looser than `"allow"` alone, which matches real owner replies (`041-20261127-9168`) while still rejecting negations and non-approval answers.

**Acceptance.**
- Unit tests in `src/testguard.rs` prove `is_allow_answer` accepts `"allow"`, `"ALLOW"`, `"allow — reviewed FR-27"`, `"allow—no-space"`, `"allow: helper update"`, `"Approved by the owner: planned in slice 01"`, `"approved."`, and rejects `"revert"`, `"do not allow"`, `"not approved"`, `"disallow"`, `"allowance"`, `"allowlist"`, and `""`.
- **Regression corpus (loosened guard):** everything the old guard denied that this FR does not mean to allow stays denied — replay a corpus covering unlisted test assertion deletion, unlisted test weakening, and non-allow answers (`"revert"`, `"do not allow"`, `"not approved"`, `"allowance"`), and assert that `run.state().authorized_tests` remains unchanged after `sync_allow_answers` (and `factory answer`) and that `testguard::check` still returns the unlisted violation. *(Corrected 2026-12-01, adversarial pass: named the observable state — `run.state().authorized_tests` unchanged plus `testguard::check` violation — rather than saying `sync_allow_answers` "refuses".)*
- Skill checks verify `skills/prd/SKILL.md` and `skills/slice/SKILL.md` document `authorized_tests` frontmatter wiring (and `skills/bundle.lock` passes `tests/skills_bundle.rs`).

## 4. FR-2 — Expand gate failure classifier, reclassify `other` rows on sync, and populate cross-repo `evidence_refs`

**Today.**
- `classify_gate_failure` (`src/learn/classify.rs:43-52`) calls `excerpt::excerpt(bytes, project_patterns)` and runs `pick_class(&lines, oom)` (`:54-77`) with 7 classes (`oom`, `timeout`, `env`, `lint`, `types`, `browser`, `test`) plus fallback `"other"`.
- `excerpt::excerpt` (`src/excerpt.rs:93-135`, `CONTEXT = 2`) *does* keep the `Script … returned with error code N` line as a context line (`hit = false`) right after `before_exit`, but `pick_class` (`src/learn/classify.rs:73,79-82`) matches `lint`, `types`, `browser`, and `test` **only** on `hit = true` lines (or `^=== \d+\.` tier headers), ignoring those context lines. Meanwhile real failure outputs from `cargo fmt --check` (`Diff in ...`), ESLint (`✖ N problem`, `potentially fixable with the --fix`), Vitest (`(N tests | M failed)`), Pest (`__pest_evaluable_`, `vendor/bin/pest` exit 143), Pest mutation (`mutating N changed class(es)`), PHP CRAP (`above CRAP` / `artisan test:crap`), dependency audits (`composer audit`, `npm audit`, `CVE-`, `advisories`, `deps:audit`), and asset build checks (`build:check: public/build lags`) all fall through to `"other"`. *(Corrected 2026-12-01, adversarial pass: an earlier draft claimed `excerpt` dropped `Script … returned with error code`; `excerpt` keeps it as a `hit = false` context line, and `pick_class` ignored non-hit lines for lint/types/browser/test.)*
- `unclassified_red_gates` (`src/learn/sync.rs:322-334`) selects only `AND g.failure_class IS NULL`, so existing `"other"` rows in `factory.db` are never reclassified when `classify.rs` improves.
- `detect_gate_red_rate` (`src/learn/detect.rs:601-642`) passes `Vec::new()` as `evidence_refs` for cross-repo `class:{class}` scars (`:633`).

**Decision (2026-12-01).**
1. Expand `src/learn/classify.rs` to match failure classes across **all** excerpted lines (both hit and context lines, so `Script … handling the <event> event returned with error code <N>` context lines kept by `excerpt` participate directly) — falling back to scanning the last 40 non-empty lines of `bytes` only when `excerpt` returns empty — with this taxonomy and priority order:
   - `oom` (unchanged: `oom` flag or `OOM_TEXT`)
   - `timeout` (unchanged: `TIMEOUT`, plus `returned with error code 124`)
   - `env` (unchanged: `ENV`)
   - `deps` (**new**): `composer audit`, `deps:audit`, `npm audit`, `cargo audit`, `CVE-\d{4}-`, `github\.com/advisories/`, `affected by [1-9]\d* vulnerabilit`
   - `complexity` (**new**): `above CRAP`, `test:crap`, `handling the crap event`
   - `build` (**new**): `build:check`, `public/build lags`, `handling the build(?::check)? event`
   - `lint` (expanded): existing `LINT` patterns plus `^Diff in ` (`cargo fmt --check`), ESLint summary lines (`✖ \d+ problem`, `potentially fixable with the .*--fix`)
   - `types` (unchanged: `TYPES`)
   - `browser` (unchanged: `BROWSER`)
   - `test` (expanded): existing `TEST` patterns plus Pest (`__pest_evaluable_`, `vendor/bin/pest`, `handling the test event`, `mutating \d+ changed class`), Vitest (`\|\s*[1-9]\d*\s+failed\b`), and `mutation` / `mutate` script failures
   - `other`: fallback only when none match.
2. In `src/learn/sync.rs` (`unclassified_red_gates`, `:322-334`), widen the filter from `AND g.failure_class IS NULL` to `AND (g.failure_class IS NULL OR g.failure_class = 'other')` and only count/update a row in `backfill_red_gates` when the newly classified `(class, sig)` differs from the stored `(failure_class, failure_sig)` (or stored was `NULL`), so idempotent re-syncs report `gates_classified: 0` when nothing changed.
3. In `src/learn/detect.rs` (`detect_gate_red_rate`, `:601-642`), collect the qualifying `run_id`s per class across qualifying repos (deduped in deterministic order, capped to the same ref limit as other scars) and pass them into `make_scar` instead of `Vec::new()`.

*Accepted cost:* `factory learn sync` re-reads gate log files on disk for any remaining true `"other"` rows (bounded by `MAX_FILE` = 2 MiB; typically a handful of files, taking milliseconds). Mapping `deps`/`complexity`/`build` into `lint` lost because a dependency advisory or stale `public/build` commit needs a completely different fix tier than a formatter/linter violation. Leaving existing `"other"` rows stale lost because the live scar would stay misleading for up to 10 features per repo.

**Acceptance.**
- Unit tests in `src/learn/classify.rs` replay fixtures modeled on the real failure logs (`cargo fmt` `Diff in ...`, ESLint `✖ 1 problem` / `--fix`, Vitest `(4 tests | 1 failed)`, Pest `__pest_evaluable_` and `vendor/bin/pest` exit 143, Pest `mutating 45 changed class(es)`, `1 method(s) above CRAP 30` / `artisan test:crap`, `composer audit` CVE table, `npm audit` advisory, and `build:check: public/build lags`) and assert each resolves to its target class (`lint`, `test`, `complexity`, `deps`, `build`) rather than `"other"`.
- Integration test in `tests/learn.rs` seeds a red gate row already stamped `failure_class = 'other'` whose log on disk contains a `composer audit` failure (or `Diff in `), runs `factory learn sync --json`, and asserts the row is reclassified to `deps` (or `lint`), `gates_classified == 1`, and a second sync reports `gates_classified == 0`.
- Integration test in `tests/learn.rs` asserts a cross-repo `gate_red_rate` `class:*` scar populates non-empty `evidence_refs` naming the qualifying `run_id`s.

## 5. FR-3 — `retro_steps` sync deduplicates colliding normalized step names by worst verdict

**Today.**
- `retro_steps` (`src/db.rs:143-151`) declares `PRIMARY KEY (repo, feature, step)` (which raises SQLite's `UNIQUE constraint failed: retro_steps.repo, retro_steps.feature, retro_steps.step` on duplicate keys). *(Corrected 2026-12-01, adversarial pass: wording precision — `PRIMARY KEY`, not a separate `UNIQUE` clause.)*
- `parse_retro_steps` (`src/learn/sync.rs:183-214`) normalizes each `## Cost vs catch` row with `normalize_step` (`:235-263`) and emits one `RetroStepRow` per markdown table row without deduplicating. When a retro contains two rows that normalize to the same `step` — such as `"Polish — second opinion"` (`tune`) and `"Polish — second opinion fallback"` (`keep`), seen in `factory-presentation 001` and 11 other retros across 8 repos — `db.replace_feature_retro_steps` (`src/db.rs:1083-1114`) fails and rolls back the entire feature's retro steps.

**Decision (2026-12-01).**
- In `parse_retro_steps` (`src/learn/sync.rs:183-214`), deduplicate rows by normalized `step` within the feature before returning them, preserving first-seen order.
- When two rows share the same normalized `step`, keep the row with the **higher-severity verdict** under `cut > tune > keep > other` (on a tie, keep the earlier row). This preserves every `tune` or `cut` scar signal without requiring a schema change.

*Accepted cost:* When a retro logs two variants of the same normalized step (e.g. primary second opinion + fallback), `retro_steps` stores one merged verdict (the worse one) rather than two separate rows; dropping the primary-key uniqueness via a schema migration lost because no detector distinguishes two rows of the same step within one feature, and last-row-wins lost because a later `keep` fallback row would erase an earlier `tune` verdict.

**Acceptance.**
- Unit test in `src/learn/sync.rs` parses a retro table with two rows normalizing to `polish_second_opinion` (`tune` then `keep`, and `keep` then `cut`) and asserts `parse_retro_steps` returns one row with verdict `tune` (and `cut` respectively).
- Integration test in `tests/learn.rs` writes a `retro.md` with duplicate normalized step rows, runs `factory learn sync --json`, asserts exit 0, `errors: []`, `retro_steps` > 0, and verifies the stored verdict in `factory.db` is the worst verdict (`tune`/`cut`).

## 6. FR-4 — `ci = local` stops stamping `[skip ci]` on commits

**Today.**
- `skip_ci` (`src/closeout.rs:148-154`) appends ` [skip ci]` to closeout commit subjects (`:1273` `ship PRD-{feature}`, `:1502` `refresh numbers`) when `ci = local`.
- `ci_local` (`src/closeout.rs:156-174`), `src/docs/preflight.rs:461-463`, `skills/deliver/SKILL.md:45-46`, and `skills/gate/references/ci.md:28` instruct stamping `[skip ci]` and pushing an empty commit before merge; `LOCAL_CI_PR_NOTE` (`src/closeout.rs:1089-1110`) and `README.md:106` warn the owner to strip `[skip ci]` tags from GitHub's squash-merge commit message. *(Corrected 2026-12-01, adversarial pass: separated `LOCAL_CI_PR_NOTE` as a strip-warning only and added `README.md:106`.)*
- In practice (PR #31, PR #32, PR #44), GitHub's default squash-merge copies every commit subject into the squash commit body on `main`, so `[skip ci]` leaks onto `main` and silently suppresses `ci.yml` and `edge.yml`.

**Decision (2026-12-01).**
1. Stop stamping `[skip ci]` anywhere in `ci = local` mode:
   - Remove `skip_ci` suffixing in `src/closeout.rs` (`:148-154`, `:1273`, `:1502`); closeout commits use the same clean subjects (`docs(NNN): ship PRD-NNN`, `docs(NNN): refresh numbers`) in both `local` and `remote` CI modes.
   - Update `ci_local` (`src/closeout.rs:156-165`) and `src/docs/preflight.rs:461-463` so they state that `ci = local` skips watching remote GitHub Actions (trusting the local gate and opening a draft PR; draft-silent PR workflows avoid draft cloud minutes), with no mention of `[skip ci]`.
   - Update `LOCAL_CI_PR_NOTE` (`src/closeout.rs:1089`) to a clean local-CI note (`> Local CI mode: remote CI watch was skipped; local gates passed on this branch.`) with no skip-CI / squash-merge warning.
   - Update `skills/deliver/SKILL.md:45-46`, `skills/gate/references/ci.md:28`, and `README.md:106` to remove the instructions to append `[skip ci]` on owner-review commits and strip skip-CI tags on squash-merge; note instead that draft-silent PR workflows (`if: github.event.pull_request.draft == false`) keep draft pushes quiet without commit tags.
2. Keep every other `ci = local` behavior intact: `EventKind::CiLocal { head }` still emits, `gh pr checks` is still skipped, `status --json` / `live --json` still report `"local"`, and the PR still opens as a draft.

*Accepted cost:* A repository whose `pull_request` workflow does *not* guard against drafts will trigger one CI run when the draft PR opens in `ci = local` mode until it adds `if: github.event.pull_request.draft == false`. Keeping `[skip ci]` behind an opt-in config flag lost because it adds a knob for a mechanism that repeatedly broke `main` CI and `edge.yml` releases.

**Acceptance.**
- `tests/closeout.rs::local_ci_skips_watch_stamps_skip_ci_and_reports_local_status` and `a_detached_driver_keeps_the_runs_local_ci_mode_over_an_unset_config` (updated under `authorized_tests`) assert that in `ci = local` mode the ship commit subject is `docs(001): ship PRD-001` (contains no `[skip ci]`), `gh pr checks` is not called, `EventKind::CiLocal` is recorded, and `status`/`live` report `local`.
- `tests/cockpit.rs::deliver_skill_handles_local_ci_mode`, `tests/delivery_hardening.rs::docs_check_feature_ctx_def_generated_leaks_attributes_and_local_pr_note`, `tests/skills_bundle.rs::deliver_skill_reminds_to_strip_squash_merge_skip_ci`, and `tests/skills_bundle.rs::gate_skill_carries_ci_economics_guidance` (updated under `authorized_tests`) assert `skills/deliver/SKILL.md`, `skills/gate/references/ci.md`, and `local_ci_note_body` contain no `[skip ci]` / skip-CI squash-merge instructions.

## 7. FR-5 — Worker `git` shim allows pushes to local-path temp remotes outside the run's repo and shared git dir

**Today.**
- `GIT_SHIM` (`src/worker.rs:177-200`), installed by `ensure_shims(run_dir)` (`:204-223`, called only at `:519` where `run.state().repo` is in scope at `:526`), intercepts every `git push` and `git send-pack` on `PATH` and exits 126.
- Any project whose test suite runs `git push` against a temporary bare repo on disk (such as `factory`'s own pre-existing `commit::tests::resolve_base_ref_*` and `preflight` fixtures in PRD-033 and PRD-034 `BLOCK-1`) fails inside worker lanes, forcing ad-hoc test filters.

**Decision (2026-12-01).**
1. Pass the run's repo path into `ensure_shims(run_dir: &Path, repo: &Path)` (`src/worker.rs:204`, `:519`). Bake the run's forbidden local destinations directly into the generated `git` shim script (tamper-proof — cannot be bypassed by unsetting env vars):
   - canonical path of the run's repo working tree,
   - canonical path of the run's `git-common-dir` (`git rev-parse --path-format=absolute --git-common-dir`), and
   - any canonical local-path remote URLs configured on the run's repo (`remote.*.url` and `remote.*.pushurl`).
2. Keep `git send-pack` unconditionally refused (exit 126), keep `gh` unconditionally refused (exit 126), and **unconditionally refuse `git -c … push` and `git --config-env … push`** (exit 126) so inline config flags cannot smuggle `url.*.insteadOf` or `url.*.pushInsteadOf` rewrites past the shim. *(Corrected 2026-12-01, adversarial pass: an earlier draft ignored `-c` / `--config-env` during lookup, which broke both the `git -c url… push` regression test and allowed `-c url.git@github.com:o/r.insteadOf=/tmp/x push /tmp/x`.)*
3. For `git push` (with no `-c`/`--config-env` global option):
   - Collect global git path options (`-C <dir>`, `--git-dir <dir>`, `--git-dir=<dir>`, `--work-tree <dir>`, `--work-tree=<dir>`) that precede `push` so remote resolution runs against the target repository, not only `$PWD`.
   - Identify the push remote target from `--repo=<r>` / `--repo <r>` or the first positional non-option argument after `push` (skipping push flags that take a value such as `--receive-pack`, `--exec`, `-o`, `--push-option`). If omitted, resolve the effective push remote in git's actual precedence order: `branch.<cur>.pushRemote` → **`remote.pushDefault`** → `branch.<cur>.remote` → `origin`. *(Corrected 2026-12-01, adversarial pass: an earlier draft put `branch.<cur>.remote` before `remote.pushDefault`, contradicting git's real precedence.)*
   - Resolve all push URLs via `"$real" [global opts] remote get-url --push --all "$remote"`. When `$remote` is not a configured remote name (so `remote get-url` fails), treat `$remote` itself as a raw URL/path **only after** verifying that no configured `url.<base>.insteadOf` or `url.<base>.pushInsteadOf` entry in the target repo (outside `factory-no-push://`) rewrites `$remote`; if any does, refuse with exit 126. *(Corrected 2026-12-01, adversarial pass: closes repo-config `insteadOf` bypasses on raw path arguments.)*
   - Allow `exec "$real" "$@"` **only if** at least one URL was resolved and **every** resolved URL:
     - is a local filesystem path or `file:///...` (or `file://localhost/...`) URL — never a network scheme (`http://`, `https://`, `ssh://`, `git://`, `factory-no-push://`, etc.) and never SCP-like `host:path`,
     - resolves via `(CDPATH= cd -P -- "$dir" 2>/dev/null && pwd -P)` (resolving relative paths against the effective `-C` / working dir) to an existing local directory *(Corrected 2026-12-01, adversarial pass: added `CDPATH=` and `cd -P --` so `CDPATH` cannot pollute stdout)*,
     - is **neither** equal to nor nested inside any forbidden path (run repo root, run `git-common-dir`, or any local remote of the run's repo), and
     - whose own `"$real" -C "$resolved" rev-parse --path-format=absolute --git-common-dir 2>/dev/null` (canonicalized via `CDPATH= cd -P -- … && pwd -P`) does **not** equal or lie inside the run's forbidden `git-common-dir`. *(Corrected 2026-12-01, adversarial pass: blocks `git push . HEAD:refs/heads/x` from a lane worktree under `data/lanes/<key>/lane-N`, whose path sits outside the main checkout but shares its `git-common-dir`.)*
   - On any empty, ambiguous, non-existent, network, or forbidden target, fail closed: print the `NEVER_HINT` message to stderr and exit 126.

*Accepted cost:* `ensure_shims` runs `git rev-parse --git-common-dir` and a remote config lookup on each worker spawn (fast; `write_script` `:239-242` skips rewriting the shim file on disk when its content is unchanged, though the git lookups themselves still execute per spawn). *(Corrected 2026-12-01, adversarial pass: removed the inaccurate claim that the git lookups were cached.)* Refusing `-c` / `--config-env` before `push` blocks benign inline config on push (e.g. `git -c advice... push`), which no real test fixture needs and which closes inline `insteadOf` smuggling cleanly. Allowing *all* local paths without the forbidden-repo and `git-common-dir` checks lost because a worker could push directly into the main checkout or via a lane worktree's `.git` pointer.

**Acceptance.**
- New and updated tests in `tests/worker.rs` (including `universal_path_shims_block_gh_and_git_push_including_pushurl_while_passing_normal_git` under `authorized_tests`) prove:
  - A worker running `git push origin main` (and `git -C <seed> push origin main`, and `file://` URL) into a temporary bare repo *outside* the run's repo succeeds (exit 0) and updates the bare repo's ref.
  - **Regression corpus (loosened guard):** everything the old guard denied that this FR does not mean to allow stays denied with exit 126 — replay a corpus covering `gh pr list`, `gh api`, `git push` to `https://...`, `ssh://...`, `git@host:org/repo.git`, a remote with a network `pushurl`, `git -c url.git@github.com:o/r.insteadOf=/tmp/x push /tmp/x`, a target repo with a configured `url.https://example.invalid/.insteadOf` rewriting a raw path, a `git push` (direct path, `file://`, and `pushurl`) targeting the run's own repo working tree, its `.git` / `git-common-dir`, a lane worktree (`git push . HEAD:refs/heads/x`), or the run's own local `origin` bare repo, `git push` with `remote.pushDefault` set to a network remote while `branch.main.remote` is local, `git push` to a non-existent path, and `git send-pack`.

## 8. Decisions log

- ~~**OPEN-1** — Bundle scope~~ — 2026-12-01: bundle all 5 items (testguard, gate classifier + re-backfill + `evidence_refs`, `retro_steps` dedup, `ci = local` `[skip ci]` removal, worker git shim local-path remotes).
- ~~**OPEN-2** — `testguard` loosening boundary~~ — 2026-12-01: keep line-removal check strict; accept leading `allow` or `approved` (case-insensitive word prefix) with trailing reason in both `testguard.rs` and `cli/answer.rs`, and wire `authorized_tests` into `/prd` and `/slice`.
- ~~**OPEN-3** — Gate classifier taxonomy & backfill~~ — 2026-12-01: add `deps`, `complexity`, `build` classes; map `cargo fmt`/ESLint → `lint` and Pest/Vitest/mutation → `test`; reclassify existing `other` rows on `factory learn sync`.
- ~~**OPEN-4** — `retro_steps` duplicate step handling~~ — 2026-12-01: deduplicate in `parse_retro_steps` keeping worst verdict (`cut > tune > keep > other`); no schema migration.
- ~~**OPEN-5** — `ci = local` `[skip ci]` removal~~ — 2026-12-01: stop stamping `[skip ci]` on commits; rely on draft-silent PR workflows (`if: github.event.pull_request.draft == false`).
- ~~**OPEN-6** — Worker git shim boundary~~ — 2026-12-01: allow local filesystem/`file://` pushes strictly outside the run's own repo, `git-common-dir` (checked on destination too so lane worktrees stay blocked), and own remotes; refuse `-c`/`--config-env` and `insteadOf`-rewritten raw paths; fail closed on everything else.

## 9. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI (`factory learn`, `factory learn sync`, `factory run --ci local`, `factory answer`), driver `testguard` & worker `PATH` shims, and bundled skills (`skills/`).
**Harness**: gate-only. Existing CLI/driver integration tests (`tests/learn.rs`, `tests/closeout.rs`, `tests/worker.rs`, `tests/cockpit.rs`, `tests/delivery_hardening.rs`, `tests/skills_bundle.rs`) and `src/` unit tests exercise the real binary, real git shim, and real SQLite store. No new harness.
**Seed state**: Temp git/SQLite fixtures in `tests/` and `src/` unit tests. Nothing touches the live store during automated tests.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test --lib testguard`, `cargo test --lib cli::answer`, and `cargo test --test skills_bundle`: allow/approved-with-reason corpus (including em-dash without space) passes in both `testguard` and `factory answer`, negated/unlisted test-weakening corpus leaves `authorized_tests` unchanged and violation reported, `/prd` + `/slice` `authorized_tests` wiring present and bundle lock valid | test transcript | no |
| FR-2 | run `cargo test --lib learn::classify` and `cargo test --test learn`: real-log fixtures classify to `deps`/`complexity`/`build`/`lint`/`test`, `sync` reclassifies an existing `other` row once (`gates_classified: 1` then `0`), cross-repo `class:*` scar carries non-empty `evidence_refs` | test transcript | no |
| FR-3 | run `cargo test --lib learn::sync` and `cargo test --test learn`: duplicate normalized retro step rows sync with exit 0, `errors: []`, and store the worst verdict (`cut > tune > keep > other`) | test transcript | no |
| FR-4 | run `cargo test --test closeout local_ci`, `cargo test --test cockpit deliver_skill_handles_local_ci_mode`, `cargo test --test delivery_hardening`, and `cargo test --test skills_bundle`: `ci = local` commits clean subjects without `[skip ci]`, skips `gh pr checks`, emits `ci_local`, and updates PR note, README, and skill wording | test transcript | no |
| FR-5 | run `cargo test --test worker universal_path_shims`: worker `git push` to temp local bare repo (including `-C` and `file://`) succeeds, while full regression corpus (network URLs, network `pushurl`, `-c url... push`, repo-configured `insteadOf` on raw path, `remote.pushDefault` precedence, own repo/`.git`/lane worktree/own origin bare repo, `send-pack`, `gh`) exits 126 | test transcript | no |
| FR-2–3 | after merge and `factory upgrade --edge`, run `factory learn --all-repos` on the live store: the 12 `retro_steps` `UNIQUE` sync errors are gone, and `gate_red_rate` `other` rows reclassify cleanly into `deps`/`complexity`/`build`/`lint`/`test` | owner's eye, ~2 min | yes |

## 10. Slices

Three mutually independent slices, one branch (`feat/run-and-learn-hardening`), one PR, one commit per slice. All three can build in parallel across lanes with zero file overlap; Prove runs at checkpoints (`checkpoint_every = 2`: CP-1 after two slices land, CP-2 after the third).

- **Slice 01: testguard allow-with-reason, local CI, and skill bundle** (FR-1, FR-4). Groups both skill-editing FRs together so the `0.21.1 → 0.21.2` bump (`Cargo.toml`, `Cargo.lock`, `mods/cockpit/*`) and `skills/bundle.lock` relock happen once offline (`Ordering::Greater` skips `git ls-remote origin`). Touches `src/testguard.rs`, `src/cli/answer.rs`, `src/closeout.rs`, `src/docs/preflight.rs`, `skills/`, `README.md`, `mods/cockpit/`, and their tests.
- **Slice 02: gate failure classifier, other backfill, and retro step dedup** (FR-2, FR-3). Self-contained inside `src/learn/{classify,detect,sync}.rs` and `tests/learn.rs`.
- **Slice 03: worker git shim local-path remote allowance** (FR-5). Highest-risk slice (loosens a POSIX `/bin/sh` push isolation guard), isolated to `src/worker.rs` and `tests/worker.rs`.

`qa-guide.md` holds the one human row: a ~2-minute live `factory learn --all-repos` check after merge and upgrade.

## 11. Non-goals

- **Exempting non-test helper functions inside `tests/` from `testguard`.** Not handled (2026-12-01): loosening line-removal inside test files risks silently weakening shared assertion helpers; fixing `allow`-with-reason and wiring `authorized_tests` into `/prd` + `/slice` addresses the real root causes first. Revisit if `rubber_stamp_guard` still fires after both fixes land.
- **Opt-in `[skip ci]` flag for `ci = local`.** Not handled (2026-12-01): draft-silent workflows (`if: github.event.pull_request.draft == false`) avoid draft cloud minutes without risking squash-merge leaks on `main`. Revisit if a repo cannot edit its workflow triggers and needs commit-level skipping twice.
- **Schema migration to drop `PRIMARY KEY (repo, feature, step)` on `retro_steps`.** Not handled (2026-12-01): worst-verdict dedup fixes all 12 live errors with zero schema change. Revisit if a detector ever needs distinct counts for duplicate rows of the same step within one feature.
- **`factory upgrade` running doctor across known repos.** Separate idea (`docs/ideas/2026-11-30-factory-upgrade-runs-doctor-across-known-repos.md`).
- **Tightening the `decide` vs `fyi` escalation bar.** Separate idea (`docs/ideas/2026-11-29-tighten-decide-vs-fyi-escalation-bar-in-build-cont.md`).

## 12. Verification notes

Checked against `main` at `6130f49`, 2026-12-01; adversarial pass (`claude:opus`) folded 2026-12-01. **Re-verify at slice entry.**

- `src/testguard.rs:652-684` and `src/cli/answer.rs:153-158`: both gate `sync_allow_answers` on exact `text.trim().eq_ignore_ascii_case("allow")`, causing duplicate blocks on `089-20261130-d0fe` (`BLOCK-7`→`BLOCK-8`) and `041-20261127-9168` (`BLOCK-1`→`BLOCK-2`).
- `skills/prd/SKILL.md:129` and `skills/slice/SKILL.md:73`: zero occurrences of `authorized_tests` anywhere under `skills/`; `assets/autonomy.md:62` is the only prose mention.
- `src/learn/classify.rs:8-87` and `src/excerpt.rs:93-135`: `excerpt` retains `Script … returned with error code` as a `hit = false` context line (`CONTEXT = 2`), while `pick_class` (`:73,79-82`) checks only hit/tier lines for `lint`/`types`/`browser`/`test`. Live `factory.db` `class:other` logs verified: `041-20261127-9168/gates/1-1.log` (CRAP 30 / `artisan test:crap`), `089-20261127-b934/gates/8-1.log` (`vendor/bin/pest` exit 143), `034-20261126-a548/gates/6-1.log` (`composer audit` CVE table), `032-20261127-b5e2/gates/1-2.log` (`build:check: public/build lags`).
- `src/learn/sync.rs:322-334`: `unclassified_red_gates` filters `AND g.failure_class IS NULL` only.
- `src/learn/detect.rs:601-642`: cross-repo `gate_red_rate` `class:{class}` scar passes `Vec::new()` at `:633`.
- `src/learn/sync.rs:183-263` and `src/db.rs:143-151,1083-1114`: `retro_steps` has `PRIMARY KEY (repo, feature, step)`; `parse_retro_steps` emits duplicate normalized steps (e.g. `factory-presentation 001` lines 17–18 both normalize to `polish_second_opinion`), triggering 12 sync errors across 8 repos.
- `src/closeout.rs:148-174,1089-1110,1273,1502`, `src/docs/preflight.rs:461-463`, `skills/deliver/SKILL.md:45-46`, `skills/gate/references/ci.md:25-28`, `README.md:106`: all `[skip ci]` stamping, warning, and guidance sites. Affected tests: `tests/closeout.rs:2517-2587`, `tests/cockpit.rs:829-840`, `tests/delivery_hardening.rs:309-387`, `tests/skills_bundle.rs:346,640-647`.
- `src/worker.rs:121-223,519,526` and `src/lanes.rs:197,257`: `GIT_SHIM` unconditionally exits 126 on `push|send-pack`; `ensure_shims` has one caller at `:519` with `run.state().repo` available at `:526`; lane worktrees live under `data/lanes/<key>/lane-N` pointing to the shared `git-common-dir`. Affected test: `tests/worker.rs:602-725` (`bare` temp repo is currently used as a refused `pushurl` target).
- `Cargo.toml:3`, `Cargo.lock`, `mods/cockpit/.claude-plugin/plugin.json:3`, `mods/cockpit/hooks/register.tsx:5`, `mods/cockpit/tests/cockpit.test.tsx:5`, `src/skills.rs:195-245`, `tests/delivery_hardening.rs:388-399`: `v0.21.1` is tagged; editing `skills/` requires bumping version to `0.21.2` across those files and regenerating `skills/bundle.lock` via `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle`.
