# Slice 01 — Testguard allow-with-reason, local CI, and skill bundle

**Source**: [`prd.md`](prd.md) → §2, §3 FR-1, §6 FR-4. **Depends on**: — (independent of slices 02 and 03; groups FR-1 and FR-4 together because both edit `skills/` and share the single `0.21.1 → 0.21.2` version bump and `skills/bundle.lock` relock)
**Created**: 2026-12-01

**Progress**: Implemented `testguard::is_allow_answer` and wired it into both `src/testguard.rs::sync_allow_answers` and `src/cli/answer.rs::answer_block` with unit and regression corpus tests; removed `skip_ci` suffixing from `src/closeout.rs` (`ship`, `push`/`refresh_numbers`) and updated `ci_local`, `LOCAL_CI_PR_NOTE`, `src/docs/preflight.rs`, `README.md`, and authorized tests in `tests/closeout.rs`, `tests/delivery_hardening.rs`, `tests/cockpit.rs`, and `tests/skills_bundle.rs`; wired `authorized_tests` guidance into `skills/prd/SKILL.md` and `skills/slice/SKILL.md`, updated `skills/deliver/SKILL.md` and `skills/gate/references/ci.md`, bumped `0.21.1 → 0.21.2` across `Cargo.toml`, `Cargo.lock`, and `mods/cockpit`, and relocked `skills/bundle.lock`. Inner loop: 3 runs, 1 red, 2.6 min — caught 4 full-run push tests in `tests/cockpit` hitting the parent worker `git` shim (skipped per `BLOCK-1` resolution; targeted `--lib` + slice integration suites green). Deliberate deviations: targeted `cargo test` inner loop per `BLOCK-1` resolution (full `cargo test`, `tests/closeout::local_ci*`, and `claude plugin test mods/cockpit` deferred to checkpoint outside the worker `git` shim). Checkpoint cp-1: cp-1/FR-1/transcript.txt, cp-1/FR-1/mutation.txt, cp-1/FR-4/transcript.txt.
- Deliberate red `testguard::tests::is_allow_answer_accepts_allow_or_approved_prefix_and_rejects_negations`: stubbing `is_allow_answer` to exact `"allow"` panicked `expected allow for "allow — reviewed FR-27"`.
- Deliberate red `testguard::tests::testguard_regression_corpus_keeps_unlisted_edits_and_non_allow_answers_denied`: stubbing `is_allow_answer` to exact `"allow"` panicked `reply "allow — reviewed FR-27" did not authorize path` (`[] != ["tests/existing_test.rs"]`).
- Deliberate red `cli::answer::tests::answer_block_syncs_authorized_tests_on_allow_with_reason_and_ignores_negation`: stubbing `is_allow_answer` to exact `"allow"` panicked `left: [] != right: ["tests/existing_test.rs"]`.
- Deliberate red `closeout::tests::local_mode_adds_a_token_free_local_ci_note_once`: reverting `LOCAL_CI_PR_NOTE` panicked `assertion failed: !LOCAL_CI_PR_NOTE.contains("skip-CI")`.
- Deliberate red `tests/delivery_hardening.rs::docs_check_feature_ctx_def_generated_leaks_attributes_and_local_pr_note`: reverting `LOCAL_CI_PR_NOTE` failed the `remote CI watch was skipped; local gates passed on this branch.` assertion.
- Deferred to checkpoint `tests/closeout.rs::local_ci_skips_watch_stamps_skip_ci_and_reports_local_status` & `a_detached_driver_keeps_the_runs_local_ci_mode_over_an_unset_config` (hits parent worker `git` shim per `BLOCK-1`): fails if `skip_ci` still appends `[skip ci]` on `!subject.contains("[skip ci]")` and `count_subject(&fx, "docs(001): ship PRD-001") == 1`.
- Deliberate red `tests/skills_bundle.rs::prd_and_slice_skills_wire_authorized_tests_frontmatter`: removing the recon `authorized_tests` line failed `prd/SKILL.md recon authorized_tests: occurs 0 times, want exactly once`.
- Deliberate red `tests/skills_bundle.rs::deliver_skill_reminds_to_strip_squash_merge_skip_ci`: restoring `[skip ci]` in `skills/deliver/SKILL.md` panicked `deliver/SKILL.md must not mention [skip ci]`.
- Deliberate red `tests/skills_bundle.rs::gate_skill_carries_ci_economics_guidance`: restoring `[skip ci]` in `skills/gate/references/ci.md` failed `occurs 0 times, want exactly once`.
- Deliberate red `tests/cockpit.rs::deliver_skill_handles_local_ci_mode`: restoring `[skip ci]` in `skills/deliver/SKILL.md` panicked `deliver/SKILL.md must not mention [skip ci]`.

**Slice**: After this slice, both `testguard` and `factory answer` accept `allow` or `approved` answers followed by a reason (eliminating duplicate blocks), `/prd` and `/slice` wire `authorized_tests` frontmatter, `ci = local` stops stamping `[skip ci]` on closeout commits and updates PR/deliver/gate/README wording, and `Cargo.toml`, `Cargo.lock`, `mods/cockpit`, and `skills/bundle.lock` sit cleanly at `0.21.2`. Leaves `learn/` classification and retro sync to Slice 02 and the worker `git` shim to Slice 03.

## Current code / environment

- **Duplicate exact `"allow"` checks**: `src/testguard.rs:658` (`sync_allow_answers`) and `src/cli/answer.rs:154` (`factory answer`) both check `text.trim().eq_ignore_ascii_case("allow")`. Both must call the same `pub fn is_allow_answer(text: &str) -> bool` helper so `factory answer` and checkpoint resume never disagree.
- **No `authorized_tests` guidance in `skills/`**: `skills/prd/SKILL.md:129` (Frontmatter) and `skills/slice/SKILL.md:73` (Recon) never mention `authorized_tests`. Only `assets/autonomy.md:62` mentions it.
- **`[skip ci]` stamping and wording**: `src/closeout.rs:148-154` (`skip_ci`), `:156-165` (`ci_local`), `:1089` (`LOCAL_CI_PR_NOTE`), `:1273` (`ship PRD-{feature}`), `:1502` (`refresh numbers`), `src/docs/preflight.rs:461-463`, `skills/deliver/SKILL.md:45-46`, `skills/gate/references/ci.md:25-28`, `README.md:106`.
- **Skill bundle version lock trap (`src/skills.rs:195-245`)**: `v0.21.1` is tagged. `tests/skills_bundle.rs` fails whenever any file under `skills/` changes until `Cargo.toml` (`:3`) is bumped past `0.21.1` (`0.21.2`) and `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` rewrites `skills/bundle.lock`. Because `0.21.2 > 0.21.1`, `relock` succeeds offline without reaching `origin`. `tests/delivery_hardening.rs:388-399` and `mods/cockpit/tests/cockpit.test.tsx:5` also require `Cargo.lock`, `mods/cockpit/.claude-plugin/plugin.json:3`, `mods/cockpit/hooks/register.tsx:5`, and `mods/cockpit/tests/cockpit.test.tsx:5` to match `0.21.2`.
- **Pre-existing tests authorized in PRD frontmatter**: `tests/closeout.rs::local_ci_skips_watch_stamps_skip_ci_and_reports_local_status` (`:2517-2567`), `tests/closeout.rs::a_detached_driver_keeps_the_runs_local_ci_mode_over_an_unset_config` (`:2570-2587`), `tests/cockpit.rs::deliver_skill_handles_local_ci_mode` (`:829-840`), `tests/delivery_hardening.rs::docs_check_feature_ctx_def_generated_leaks_attributes_and_local_pr_note` (`:309-399`), `tests/skills_bundle.rs::deliver_skill_reminds_to_strip_squash_merge_skip_ci` (`:640-647`), `tests/skills_bundle.rs::gate_skill_carries_ci_economics_guidance` (`:346`), and `mods/cockpit/tests/cockpit.test.tsx`.
- **Deliberate non-changes (prd §11)**: *Not handled: exempting non-test helper functions inside `tests/` from `testguard`.* Do not loosen `parse_diff` line-removal detection. *Not handled: opt-in `[skip ci]` flag for `ci = local`.* Do not add a config knob.

## Tasks

### 1. Accept `allow`/`approved` with reasons in `testguard` and `factory answer` — high — blocked by: —
**Source**: §3 FR-1: "In `src/testguard.rs`, add `pub fn is_allow_answer(text: &str) -> bool` and use it in both `sync_allow_answers` (`src/testguard.rs:658`) and `src/cli/answer.rs:154`. It returns `true` when `text.trim()` starts (case-insensitively) with the whole word `allow` or `approved` — i.e. the trimmed string equals `"allow"` / `"approved"`, or begins with `"allow"` / `"approved"` followed by whitespace, ASCII punctuation (`:`, `-`, `,`, `.`, `;`, `!`, `(`, `/`), or Unicode dash (`—` U+2014, `–` U+2013)."

`src/testguard.rs`, `src/cli/answer.rs`. Implement `pub fn is_allow_answer(text: &str) -> bool` using char-boundary slicing after matching prefix `"allow"` or `"approved"` case-insensitively, checking the next `char` (when present) for `c.is_whitespace() || matches!(c, ':' | '-' | ',' | '.' | ';' | '!' | '(' | '/' | '\u{2014}' | '\u{2013}')`. Wire it into `sync_allow_answers` (`src/testguard.rs:658`) and `src/cli/answer.rs:154`.

**The trap**: Do not use `char::is_ascii_punctuation()` alone — U+2014 (`—`) and U+2013 (`–`) are non-ASCII, so `"allow—no-space"` would fail.

**Acceptance:**
- Unit test `is_allow_answer_accepts_allow_or_approved_prefix_and_rejects_negations` in `src/testguard.rs` asserts `true` for `"allow"`, `"ALLOW"`, `"allow — reviewed FR-27"`, `"allow—no-space"`, `"allow: helper update"`, `"Approved by the owner: planned in slice 01"`, `"approved."`, and `false` for `"revert"`, `"do not allow"`, `"not approved"`, `"disallow"`, `"allowance"`, `"allowlist"`, `""`. Fails if `is_allow_answer` uses exact equality or omits U+2014.
- Regression corpus test `testguard_regression_corpus_keeps_unlisted_edits_and_non_allow_answers_denied` in `src/testguard.rs` replays unlisted test assertion deletion, unlisted test weakening, and non-allow answers (`"revert"`, `"do not allow"`, `"not approved"`, `"allowance"`), asserting `run.state().authorized_tests` stays empty after `sync_allow_answers` and `testguard::check` still returns the violation; plus a positive case where `"allow — reviewed FR-27"` and `"Approved by the owner: planned"` add the violated path to `run.state().authorized_tests`. Also add a test in `src/cli/answer.rs` proving `factory answer` syncs `authorized_tests` on `"allow — reviewed"` and leaves it unchanged on `"do not allow"`. Fails if either `testguard.rs` or `cli/answer.rs` keeps exact `"allow"`.

### 2. Stop stamping `[skip ci]` in `ci = local` mode — high — blocked by: —
**Source**: §6 FR-4: "Remove `skip_ci` suffixing in `src/closeout.rs` (`:148-154`, `:1273`, `:1502`); closeout commits use the same clean subjects (`docs(NNN): ship PRD-NNN`, `docs(NNN): refresh numbers`) in both `local` and `remote` CI modes. Update `ci_local`, `LOCAL_CI_PR_NOTE`, `src/docs/preflight.rs:461-463`, `skills/deliver/SKILL.md:45-46`, `skills/gate/references/ci.md:28`, and `README.md:106`."

`src/closeout.rs`, `src/docs/preflight.rs`, `README.md`, `tests/closeout.rs`, `tests/delivery_hardening.rs`.
- Remove `skip_ci` (`src/closeout.rs:148-154`) and pass plain subjects at `:1273` (`ship PRD-{feature}`) and `:1502` (`refresh numbers`).
- Update `ci_local` (`src/closeout.rs:156-165`) to report `"ci: local mode — remote CI watch skipped at {}; local gates passed on this branch"` (no `[skip ci]` mention).
- Update `LOCAL_CI_PR_NOTE` (`src/closeout.rs:1089`) to `"> Local CI mode: remote CI watch was skipped; local gates passed on this branch."`.
- Update `src/docs/preflight.rs:461-463` to describe `local` as skipping the GitHub Actions watch and relying on draft-silent PR workflows (`if: github.event.pull_request.draft == false`), with no `[skip ci]` mention.
- Update `README.md:106` to `2. Merge to \`main\`.` (remove the parenthetical about stripping `[skip ci]`).
- Update the authorized tests in `tests/closeout.rs` (`:2517-2587`) and `tests/delivery_hardening.rs` (`:373-388`) and unit tests in `src/closeout.rs:2870-2877` so they assert clean ship subjects with no `[skip ci]`, `gh pr checks` still skipped, `EventKind::CiLocal` still emitted, and updated `LOCAL_CI_PR_NOTE`.

**Acceptance:** `cargo test --test closeout local_ci` and `cargo test --test delivery_hardening` pass, asserting `count_subject(&fx, "docs(001): ship PRD-001") == 1`, `!subject.contains("[skip ci]")`, `gh_calls(&fx, "pr checks").is_empty()`, and `of_kind(&dir, "ci_local").len() == 1`. Fails if `skip_ci` still appends `[skip ci]`.

### 3. Update skills (`prd`, `slice`, `deliver`, `gate`), bump version to `0.21.2`, and relock `skills/bundle.lock` — high — blocked by: 1, 2
**Source**: §2 Blast radius, §3 FR-1, §6 FR-4.

`skills/prd/SKILL.md`, `skills/slice/SKILL.md`, `skills/deliver/SKILL.md`, `skills/gate/references/ci.md`, `Cargo.toml`, `Cargo.lock`, `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, `mods/cockpit/tests/cockpit.test.tsx`, `skills/bundle.lock`, `tests/cockpit.rs`, `tests/skills_bundle.rs`.
- In `skills/prd/SKILL.md` (§3 Recon and §6 Frontmatter around `:129`), add concise guidance that whenever recon finds pre-existing tests asserting behavior an FR intentionally changes, list their exact `path` or `path::test_name` entries in frontmatter `authorized_tests: [...]`.
- In `skills/slice/SKILL.md` (§3 Recon around `:73`), add that any unlisted pre-existing test file or function a slice's FR legitimately changes must be added to the PRD's frontmatter `authorized_tests` before the run starts.
- In `skills/deliver/SKILL.md:45-46`, remove the instructions to end the owner-review commit with `[skip ci]` and strip skip-CI tags on squash-merge; replace with a concise note that in `ci` `"local"` remote CI watch was skipped and draft-silent PR workflows (`if: github.event.pull_request.draft == false`) keep draft pushes quiet without commit tags.
- In `skills/gate/references/ci.md:28`, remove the `[skip ci]` clause (`unless the head commit says [skip ci]...`) so it simply states marking the PR ready for review triggers the check without needing commit tags.
- Bump `0.21.1` → `0.21.2` in `Cargo.toml`, `Cargo.lock`, `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, and `mods/cockpit/tests/cockpit.test.tsx`, then run `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` to regenerate `skills/bundle.lock`.
- Update `tests/cockpit.rs::deliver_skill_handles_local_ci_mode`, `tests/skills_bundle.rs::deliver_skill_reminds_to_strip_squash_merge_skip_ci`, and `tests/skills_bundle.rs::gate_skill_carries_ci_economics_guidance` (all in `authorized_tests`) to assert the new exact-once passages (no `[skip ci]`), and add `prd_and_slice_skills_wire_authorized_tests_frontmatter` in `tests/skills_bundle.rs` asserting exact-once passages in `skills/prd/SKILL.md` and `skills/slice/SKILL.md` via `assert_unique_passage`.

**The trap**: Keep `skills/gate/references/ci.md:25`'s valid YAML `if: github.event.pull_request.draft == false` — never write `if: !github.event.pull_request.draft`.

**Acceptance:** `cargo test --test skills_bundle`, `cargo test --test cockpit deliver_skill_handles_local_ci_mode`, and `claude plugin test mods/cockpit` (at checkpoint) pass; `assert_unique_passage` fails if the `authorized_tests` passages are removed from `skills/prd/SKILL.md` or `skills/slice/SKILL.md`, or if `[skip ci]` reappears in `skills/deliver/SKILL.md` or `skills/gate/references/ci.md`.

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
Rows **FR-1** and **FR-4** of [`prd.md`](prd.md) §9 QA plan:
- **FR-1:** run `cargo test --lib testguard`, `cargo test --lib cli::answer`, and `cargo test --test skills_bundle` — verify the allow/approved-with-reason corpus (including `"allow—no-space"`) passes in both `testguard` and `cli::answer`, the regression corpus leaves `authorized_tests` unchanged and unlisted violations reported, and `/prd` + `/slice` `authorized_tests` wiring + `skills/bundle.lock` pass.
- **FR-4:** run `cargo test --test closeout local_ci`, `cargo test --test cockpit deliver_skill_handles_local_ci_mode`, `cargo test --test delivery_hardening`, and `cargo test --test skills_bundle` — verify `ci = local` commits clean subjects without `[skip ci]`, skips `gh pr checks`, emits `ci_local`, and updates PR note, README, and skill wording.

**Acceptance:** after the checkpoint, transcripts for FR-1 and FR-4 are recorded in **Progress**.

**Code-review fixes (2026-12-01).**
- Multi-path `BLOCK-n` bodies with a reasoned `allow …` reply no longer authorize every listed test path; only bare `allow` / `approved` widens multi-path blocks (`src/testguard.rs`).
