# Slice 03 — Proof rules in skills and contracts

**Source**: [`prd.md`](prd.md) → §4 FR-2 (the text half), §6 FR-4, §7 FR-5, §8 FR-6, §10 QA plan. **Depends on**: 01 (same files: slice 01 rewrites the Prove and Record steps of `assets/contract-checkpoint.md` and the test `tests/asset_text.rs::checkpoint_evidence_goes_in_one_directory_per_row_key`). Independent of 02: no shared file.
**Created**: 2026-12-22

**Progress**: Added the positive-twin rule (`skills/harness/references/skill-template.md`, `assets/contract-checkpoint.md`), the `red if:` rule and builder red-check step (`skills/slice/SKILL.md`, `assets/docs/slice.scaffold.md`, `assets/contract-slice.md`), the three checkpoint Prove passages for day-relative proofs, observed defects, and in-place accessibility states (`assets/contract-checkpoint.md`), and the `375px` width convention (`skills/prd/SKILL.md`, `assets/docs/prd.scaffold.md`, `skills/slice/SKILL.md`), with unique-passage tests (`tests/skills_bundle.rs`, `tests/asset_text.rs`, `tests/delivery_hardening.rs`) and relocked `skills/bundle.lock` · inner loop: 1 run, 0 red, 4 min — caught: nothing · deviations: AD-1 (bumped `0.22.0` → `0.22.1` in `Cargo.toml`, `Cargo.lock`, and `mods/cockpit/*` so `skills/bundle.lock` could relock past tagged `v0.22.0`)
- red if: negative_checks_carry_a_positive_twin — red, reverted
- red if: acceptance_lines_name_a_red_if_the_builder_runs — red, reverted
- red if: checkpoint_prove_covers_dates_observations_and_in_place_states — red, reverted
- evidence FR-4: cp-1/FR-4/test-transcript.txt
- evidence FR-5: cp-1/FR-5/test-transcript.txt
- evidence FR-6: cp-1/FR-6/test-transcript.txt
- red if: widths_are_written_with_px — red, reverted

**Slice**: Text only. The harness proof standards and the checkpoint Prove step require a positive twin for every negative check (FR-4). The slice skill, the slice scaffold and the builder contract add the `red if:` mutation each build task names and the builder runs (FR-5). The checkpoint Prove step gains three passages: two dates, observations are defects, and in-place states first (FR-6). The PRD skill, the PRD scaffold and the slice skill write widths as `375px` (FR-2's text half). Each rule gets a test asserting its passage occurs exactly once.

## Current code / environment

- **Harness proof standards**: `skills/harness/references/skill-template.md:76-83`. Each generated verify skill copies this list verbatim (`skills/harness/SKILL.md` §3 Evidence). Add the twin rule as one bullet in that list.
- **Checkpoint Prove step**: `assets/contract-checkpoint.md:9`, one long numbered line, as slice 01 left it. FR-4's twin rule and FR-6's three passages go in this step. `tests/asset_text.rs` reads it with `line_starting(…, "2. **Prove**")` (`:7`, `:99-103`).
- **Slice skill**: `skills/slice/SKILL.md:89-90`, the `**Acceptance:**` bullet and its skill-text sub-bullet; FR-5's `red if:` rule goes there. `:59` reads `(375 px)`.
- **Slice scaffold**: `assets/docs/slice.scaffold.md:23`, the build task's Acceptance placeholder. `:28` (Verify) and `:33` (Prove) get no `red if:` (prd §7: "not the scaffold's Verify and Prove tasks").
- **Builder contract**: `assets/contract-slice.md:7-15`, the `Do:` list. `:9` is the inner-loop rule: "Red → fix and rerun; 3 attempts on the same failure → block". `:11` is Progress, and `:21` is the `INNER:` return line.
- **PRD skill and scaffold**: `skills/prd/SKILL.md:135` (§QA plan bullet) and `assets/docs/prd.scaffold.md:47` (the note under the QA table) get the `375px` convention.
- **Tests pinning old text** (authorized):
  - `tests/skills_bundle.rs:616` `slice_skill_carries_ui_prove_rules` and `tests/delivery_hardening.rs:215` `checkpoint_defers_pending_slice_frs_and_bundle_carries_prove_rules` (`:292`) both pin `(375 px)`.
- **Bundle lock**: editing anything under `skills/` changes `skills/bundle.lock`. Rewrite it with `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` (`tests/skills_bundle.rs:237-253`), or the inner loop goes red on the lock.
- **Name clash**: the harness template's "Mutation proof" (`skill-template.md:83`) means a read-back of a data write. FR-5's code mutation is called `red if:` everywhere, never "mutation proof".
- **Non-changes**:
  - prd §12: "Not handled: the driver checking that a builder ran its `red if:` mutations."
  - prd §12: "Not handled: enforcing the positive twin, the two dates or the in-place states in code."
  - Text only. Add no driver code.

## Tasks

### 1. Positive twin for negative checks — high — blocked by: —
**Source**: §6 FR-4: "One proof standard, in the harness template and in the checkpoint Prove step: a check that something is absent (a selector matches nothing, a count is 0, a line is missing) runs its positive twin in the same script. The same selector, run as the role or state that should see it, matches at least once. A negative check with no twin is vacuous and does not count as evidence."

`skills/harness/references/skill-template.md` (proof standards list), `assets/contract-checkpoint.md` (Prove step). The same rule goes in both, worded to fit each.

**Acceptance:** `negative_checks_carry_a_positive_twin` in `tests/skills_bundle.rs` asserts the twin passage occurs exactly once in each file.

red if: the passage is deleted from either file.

### 2. `red if:` per build task, run by the builder — high — blocked by: —
**Source**: §7 FR-5: "`/slice` §4 writes, under each build task's Acceptance (code or skill text; not the scaffold's Verify and Prove tasks …), `red if: <the smallest one-line change to the code under test that breaks the behavior>`. A skill-text Acceptance's `red if:` is deleting the quoted passage. The slice scaffold's Acceptance placeholder carries the `red if:` line. The builder contract adds a step: for each `red if:`, apply the change, run only the named test, see it red, revert, see it green. Progress lists each as `red if: <test> — red, reverted`. A test that stays green under its mutation is fixed before the slice is done. Mutation runs are not inner-loop runs: they do not count toward the inner loop's runs or reds, its three-attempts rule, or the `INNER:` line."

`skills/slice/SKILL.md` (a sub-bullet under `**Acceptance:**`, `:89`), `assets/docs/slice.scaffold.md:23` (one `red if:` placeholder line under the build task's Acceptance), `assets/contract-slice.md` (one `Do:` bullet).

**Acceptance:** `acceptance_lines_name_a_red_if_the_builder_runs` in `tests/skills_bundle.rs` asserts the `red if:` rule occurs exactly once in `skills/slice/SKILL.md` and once in `assets/docs/slice.scaffold.md`. It also asserts the red-check bullet, including "not inner-loop runs", occurs exactly once in `assets/contract-slice.md`.

red if: the contract bullet is deleted.

### 3. Three checkpoint Prove passages — high — blocked by: 1
**Source**: §8 FR-6:
- "A proof whose expected result depends on today runs under two dates, a weekday and a weekend day, or computes its expectation from the app's own clock."
- "Anything wrong the worker sees while driving is a defect even when no row names it: fixed like a failing row and listed under **Fixed**, or, when the worker cannot fix it, a block."
- "An accessibility row first opens each in-place state the covered slices add (an edit form, a composer, a dialog), then checks."

`assets/contract-checkpoint.md`, the Prove step. Blocked by 1 because it is the same line.

**Acceptance:** `checkpoint_prove_covers_dates_observations_and_in_place_states` in `tests/asset_text.rs` asserts each of the three passages occurs exactly once in the Prove step.

red if: any one passage is deleted.

### 4. Widths written as `375px` — medium — blocked by: 2
**Source**: §4 FR-2: "`/prd` §QA plan and the PRD scaffold say to write widths as `375px`. The slice skill's narrow-screen rule becomes `(375px)`."

`skills/prd/SKILL.md:135`, `assets/docs/prd.scaffold.md:47`, `skills/slice/SKILL.md:59`. Update `tests/skills_bundle.rs:616` and `tests/delivery_hardening.rs:292` to the new `(375px)` passage. Blocked by 2 because both edit `skills/slice/SKILL.md`. Then relock `skills/bundle.lock`.

**Acceptance:** `slice_skill_carries_ui_prove_rules` asserts `narrow-screen drive (375px).` once. `widths_are_written_with_px` asserts the `375px` convention occurs exactly once in `skills/prd/SKILL.md` and once in `assets/docs/prd.scaffold.md`.

red if: the PRD skill line is deleted.

### 5. Verify — medium — blocked by: 1, 2, 3, 4
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 6. Prove — at the checkpoint — blocked by: 5
Rows from `prd.md` § QA plan: **FR-4** and **FR-5** (`run skills_bundle`) and **FR-6** (`run asset_text`). Proven below the UI: run each test target and keep its transcript.

**Acceptance:** after the checkpoint, each row named here has its test transcript as evidence.

**Code-review fixes (2026-12-22).**
- The checkpoint contract's Prove step described the driver's check as "a non-empty directory" only, so a worker following it could save unnamed captures, nest them in a copied harness folder, or cite the gate with `gate-transcript.txt`, and be sent back then blocked on a row naming widths. It now says a row carrying `widths:` needs, per width, a regular file directly in its directory whose name holds that number, citation files included (`gate-transcript-375.txt`); `checkpoint_evidence_goes_in_one_directory_per_row_key` pins the passage.
- The slice contract's red check said "revert" without how. The builder's work is uncommitted, so a `git checkout`/`git restore` revert would wipe the slice, and a rerun matching zero tests would read as green. It now says to edit the one change back, never `git checkout`, `git restore` or `git stash`, and that green means the named test reported passed.
