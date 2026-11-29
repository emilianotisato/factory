# Slice 02 — Bundled /reflect skill and 0.21.0 version bump

**Source**: [`prd.md`](prd.md) → §2, §8, §10, §12, §13. **Depends on**: — *(independent of Slice 01: touches zero DB/driver files and can build concurrently on a parallel lane)*
**Created**: 2026-11-28

**Progress**: _(written as it lands — what was built, the gate numbers, what a review caught)_
- cp-1/FR-6/fr-6-tests.txt
- cp-1/FR-6/cockpit-plugin-test.txt

**Slice**: Adds the attended `/reflect` skill (`skills/reflect/SKILL.md`) enforcing the 3-scope separation, 4-tier fix hierarchy, empirical-only challenges, due-proposal subtraction-first workflow, and zero-fatigue cadence; wires it into the embedded skills bundle (`src/skills.rs`), repo symlinks, docs, and bumps crate + `mods/cockpit` version to `0.21.0` with a refreshed `skills/bundle.lock`.

## Current code / environment

- **`src/skills.rs:21-103`**: `NAMES` (`[&str; 10]`), `LINK_DIRS` (`[&str; 11]`, `NAMES` plus `"_shared"`), and `FILES` (`&[(&str, &str)]`, embedded with `include_str!`). `tests/skills_bundle.rs:34-75` verifies byte-for-byte parity between `skills/` on disk and `FILES`, and verifies `.claude/skills/<name>` and `.agents/skills/<name>` symlink to `../../skills/<name>` for every entry in `LINK_DIRS`.
- **`tests/skills_bundle.rs:77-107` (`no_skill_or_asset_asks_for_a_numbered_decision`)**: Fails if **any** line in `skills/` or `assets/` contains the substring `DEC-`. NEVER write `DEC-` anywhere in `skills/reflect/SKILL.md` (say "no numbered headings" instead).
- **`tests/skills_bundle.rs:237-282` (`bundle_lock_matches`) & `src/skills.rs:208-237` (`relock`)**: `Cargo.toml:3` is `0.20.0` and `v0.20.0` is already tagged. Changing `skills/` requires bumping `Cargo.toml:3` to `0.21.0` and running `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` to rewrite `skills/bundle.lock`.
- **`tests/cockpit_mod.rs:19-39` (`the_mod_carries_the_crates_version`)**: Requires `mods/cockpit/.claude-plugin/plugin.json:3` (`"version": "0.21.0"`), `mods/cockpit/hooks/register.tsx:5` (`const MOD_VERSION = '0.21.0'`), and authorized `mods/cockpit/tests/cockpit.test.tsx:5` (`const VERSION = '0.21.0'`) to match `CARGO_PKG_VERSION`.
- **`tests/init.rs:119,227`**: Loops dynamically over `factory::skills::NAMES`, so adding `"reflect"` automatically verifies `factory init` renders `.claude/skills/reflect/SKILL.md` and `.agents/skills/reflect`.
- **`skills/README.md`, `assets/docs/convention.md:9`, `AGENTS.md`**: List the bundled skills.
- **Deliberate non-changes (`prd.md` §12)**: `/reflect` never archives features (points to `/harvest` in one line), never edits rules/gates/skills unattended, and has no "extend window" command (`Leave active for next /reflect` writes nothing).

## Tasks

### 1. Author `skills/reflect/SKILL.md` with exact guardrails and unique passages — high — blocked by: —
**Source**: §8 FR-6: "Create `skills/reflect/SKILL.md`… Attended only… Preflight… Step 1–5… exact unique passages".

`skills/reflect/SKILL.md`.
- Write `skills/reflect/SKILL.md` with YAML frontmatter (`name: reflect`, clear description including triggers like `"reflect"`, `"learn loop"`, `"what should we improve"`, `"challenge the codebase"`, `argument-hint: [--all-repos]`).
- Follow the crisp style of `skills/harvest/SKILL.md` and include each of these exact passages **exactly once** (verified by `assert_unique_passage`):
  - `../_shared/models.md`
  - `../_shared/stale-tooling.md`
  - `the UTC date, \`date -u +%F\``
  - `factory learn --json`
  - `factory learn propose`
  - `factory learn close`
  - `factory upstream post <draft> --hash <hash>`
  - `1. **Deterministic guardrail**`
  - `4. **Prose rule (dead last)**`
  - `**Scope A (\`project\`)**`
  - `**Scope B (\`conventions\`)**`
  - `**Scope C (\`factory\`)**`
- Cover: Attended-only header; Preflight (model bar + `factory docs doctor`); Step 1 (`factory learn --json` / `--all-repos`, stop with zero proposals when `due_proposals` and `scars` are empty, one-line mention of `unharvested_shipped` pointing to `/harvest` without archiving); Step 2 (settle `fail_now`, `pass_due`, `prose_review_due` proposals first — `Verify & close`, `Delete/revert stale prose rule`, `Mark failed & close`, or `Leave active for next /reflect` which writes nothing); Step 3 (present up to 3 scars grouped by Scope A/B/C citing `evidence_refs`, forbidding ungrounded generic architectural advice); Step 4 (strict 4-tier fix hierarchy: `1. **Deterministic guardrail**`, `2. **Config / structural knob**`, `3. **Architectural refactor challenge**`, `4. **Prose rule (dead last)**` always paired with `--tier prose --window 5`; Scope B promotes standing principles to `docs/decisions.md` in heading-anchor format with no numbered headings; Scope C files via `factory docs idea add --origin "reflect {date}"` in source checkout or `factory upstream check` + `factory upstream post <draft> --hash <hash>` elsewhere); Step 5 (apply only owner-approved diffs, never push, record accepted fixes with `factory learn propose`).

**The trap:** Never put the substring `DEC-` anywhere in `skills/reflect/SKILL.md`, and ensure none of the 12 pinned passages appears twice!

**Acceptance:** Every one of the 12 exact passages occurs once in `skills/reflect/SKILL.md`, and `no_skill_or_asset_asks_for_a_numbered_decision` passes (fails if any passage is missing/duplicated or if `DEC-` appears).

### 2. Register `reflect` in bundle, symlinks, docs, bump version to `0.21.0`, relock, and add skill-text test — high — blocked by: 1
**Source**: §8 FR-6: "Update `src/skills.rs:21-103`… Create repo symlinks… Bump `Cargo.toml:3` from `0.20.0` to `0.21.0`, update all three `mods/cockpit` version declarations… regenerate `skills/bundle.lock`".

`src/skills.rs`, `.claude/skills/reflect`, `.agents/skills/reflect`, `skills/README.md`, `assets/docs/convention.md`, `AGENTS.md`, `Cargo.toml`, `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, `mods/cockpit/tests/cockpit.test.tsx`, `skills/bundle.lock`, `tests/skills_bundle.rs`.
- In `src/skills.rs:21-103`: add `"reflect"` to `NAMES` (`[&str; 11]`), `LINK_DIRS` (`[&str; 12]`, keeping `"_shared"` last per `src/skills.rs:1128-1129`!), and `("reflect/SKILL.md", include_str!("../skills/reflect/SKILL.md"))` to `FILES` (in alphabetical position).
- Create relative symlinks `.claude/skills/reflect -> ../../skills/reflect` and `.agents/skills/reflect -> ../../skills/reflect`.
- Add `/reflect` to `skills/README.md`, `assets/docs/convention.md:9`, and `AGENTS.md`.
- Bump `Cargo.toml:3`, `mods/cockpit/.claude-plugin/plugin.json:3`, `mods/cockpit/hooks/register.tsx:5`, and authorized `mods/cockpit/tests/cockpit.test.tsx:5` from `0.20.0` to `0.21.0`.
- Run `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle` to rewrite `skills/bundle.lock`.
- Append test `reflect_skill_carries_guardrails_scopes_hierarchy_and_utc_date` to the bottom of `tests/skills_bundle.rs` (do not modify existing tests!) asserting `assert_unique_passage` on all 12 exact strings from Task 1.

**The trap:** Keep `"_shared"` as the LAST element of `LINK_DIRS` (`src/skills.rs:1128-1129` asserts `LINK_DIRS[..NAMES.len()] == NAMES` and `LINK_DIRS[NAMES.len()..] == ["_shared"]`). Also check if `tests/docs_v3.rs` or any other test pins the text of `assets/docs/convention.md` before changing line 9!

**Acceptance:** `cargo test --test skills_bundle --test init --test cockpit_mod` passes including `reflect_skill_carries_guardrails_scopes_hierarchy_and_utc_date` (fails if any symlink, bundle entry, `bundle.lock`, cockpit version, or unique passage is missing).

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
**Source**: §10 QA plan FR-6.
- `FR-6`: run `cargo test --test skills_bundle --test init --test cockpit_mod` (including `reflect_skill_carries_guardrails_scopes_hierarchy_and_utc_date`).

**Acceptance:** checkpoint transcript shows all three test suites and `claude plugin validate/test mods/cockpit` green at `0.21.0`.

**Code-review fixes (2026-11-28).**
- `/reflect` prose tier documents the full `factory learn propose` flags and valid tier names; `skills/bundle.lock` hash refreshed.
