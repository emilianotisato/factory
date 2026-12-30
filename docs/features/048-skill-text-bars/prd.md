---
number: 048
slug: skill-text-bars
title: "Skill text: contradictions and bars"
# type: feature | bugfix | enhancement | refactor
type: enhancement
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Draft. Four text edits: `_shared/models.md` and `/harvest` agree on where model choices live (#42), `/prd`'s blast radius names readers that rely on a broken invariant, the Autonomy `decide` bar names what is not `decide`, and the Never lists carry the CI-workflow defect-fix exception that already exists.
  Held by OPEN-1 (the bar's wording) and OPEN-3 (the workflow exception's scope). Needs a version bump and relock.
from_idea: "2026-11-29-tighten-decide-vs-fyi-escalation-bar-in-build-cont"
closes: [42]
authorized_tests: ["mods/cockpit/tests/cockpit.test.tsx"]
---

# PRD-048 — Skill text: contradictions and bars

## From idea 2026-11-29-tighten-decide-vs-fyi-escalation-bar-in-build-cont

Empirical scar (`review_signal`, score 230 in `factory`, and recurring across client repos in `factory learn --all-repos --all`): `213/230` (`93%`) of `decide`-flagged ADs in `factory` were kept unchanged during `/deliver` review interviews.

Tighten the build/polish contract (`assets/contract-build.md` and skill guidance) so `decide` is reserved strictly for external contracts, CLI/schema/format choices, security boundaries, or hard-to-undo architecture, while routine internal implementation choices default to `fyi`. Pair with a deterministic check or cap if noise persists.

## From idea 2026-11-28-polish-allow-fixing-high-severity-defects-in-workf

In PRD-016 polish, second opinion flagged a high-severity defect (BSD `sed -i` breaking macOS legs) in `.github/workflows/edge.yml` — a workflow file added by PRD-016 itself. Because Autonomy Never forbids workers from editing `.github/workflows/**`, polish had to park the bug instead of fixing it.

**Shape:** allow polish to fix high-severity defects in workflow files that were added or modified by the feature diff itself (`git diff <base>...HEAD`), while still forbidding edits to untouched CI workflows or changes that relax checks.

## 1. Why now

**Bugs someone hit.**

- **#42: two bundled skill files contradict each other on model configuration.** `skills/_shared/models.md:22` says "There is no setup command and no interview". `skills/harvest/SKILL.md:28` says "A model role … lives in each owner's `~/.config/factory/config.toml` (`factory setup workers`)". The owner filed it against v0.21.0. Both are true, each about a different thing: see FR-1.
- **PRD-016 polish parked a fix it was allowed to make** (`docs/archive/016-factory-as-a-consumer/log.jsonl` AD-1, `decide`). The owner's review changed it to "patched `edge.yml` … added a regression test". The retro (`retro.md:24,41`) blames the Never list. It happened once in 42 archived features.

**Improvements.**

- **`decide` entries the owner keeps unchanged.** Re-measured 2026-12-30 from the archive logs and `factory.db`. In `factory`, 63 of 72 reviewed `decide` ADs were kept (87.5%); since PRD-021 it is 17 of 18. Across the 15 repos in `factory.db` it is 419 of 471 (89%), and `review_signal` still fires in 4 of them. A kept AD is not proof the flag was wrong: the owner may agree with a choice he still wanted to see. What proves it is which ADs were changed. Every `decide` AD changed in `factory` since PRD-003 was a CI-workflow edit (PRD-013 AD-2, PRD-016 AD-1) or text a user sees (PRD-024 AD-16, "what does live say while CI checks have not registered"). The kept ones include internal how-choices: PRD-021 AD-4, AD-6 and AD-8; PRD-023 AD-2; PRD-026 AD-7; and PRD-039 AD-4.
- **#59 (bullet: "`/prd` blast radius lists writers, not readers that rely on an invariant").** In one client feature, a stored amount stopped being linear in minutes. The PRD listed the column's writers. The readers that assumed linearity surfaced only in the second opinion. It was seen once, and the owner filed it.

**Left alone:** the other #59 bullets belong to PRD-043, PRD-044, PRD-045 and PRD-047. The `decide` AD that `testguard` writes itself (`src/testguard.rs:952-1000`) is binary behaviour: see OPEN-2.

**Correction (2026-12-30).** The folded idea says `213/230 (93%)` of `factory`'s `decide` ADs were kept. That figure does not reproduce. The same query `review_signal` runs (`src/learn/detect.rs:885-897`) gives 63/72 for `factory` today, and so does a count of `docs/archive/*/log.jsonl`. At 87.5%, `factory` sits below the detector's 90% line (`src/learn/detect.rs:921`). The idea also names `assets/contract-build.md`, but no such file exists. The bar lives once, in `assets/autonomy.md:29`, and every contract defers to it ("`--flag` is the Autonomy `Review:` value", `assets/contract-slice.md:13`, `contract-fix.md:12`, `contract-merge.md:14`, `contract-polish.md:17`, `contract-ci-fix.md:11`).

**Correction (2026-12-30).** The workflow idea says Autonomy forbids the PRD-016 fix. That is half true. `assets/autonomy.md:54` has allowed "a CI workflow the PRD ordered may get a defect fix a review found" since PRD-018 (`820d21b`, 2026-11-12), 15 days before PRD-016 ran. The polish pack carried it (`git show 41e4517:assets/autonomy.md:54`), and PRD-016 ordered `edge.yml` (its §3 FR-1). The flat lines are `autonomy.md:50` ("CI workflow files") and `:63` ("edit a CI workflow"), and a worker reading the Never list stops there. So the FR is a wording fix, not a new permission.

## 2. Blast radius

- **Every unattended worker** reads `assets/autonomy.md` in its pack: builders get the cut copy (`src/pack.rs:78-79`), and polish, fix, checkpoint and CI-fix get the whole file. FR-3 changes which ADs land at the top of the PR body (`assets/pr-body.md:15`) and in `/deliver` §8's "Only the d decide ones" round (`skills/deliver/SKILL.md:43`). Fewer `decide`, more `fyi`. Nothing reads the flag except the PR body, `factory docs log show --decide` and `review_signal`.
- **The `review_signal` trend breaks at the merge.** Kept rates after FR-3 are not comparable with those before it. That cost is accepted: the detector exists to find this bar.
- **Consumer repos** get FR-1 and FR-2 through `factory skills update` after the bump. A repo that hand-edited `_shared/models.md`, as §Overrides tells it to, is refused by that update until it restores the file (`src/cli/skills.rs:56-65`). FR-1 stops telling them to.
- **Shared files with the parallel drafts.** All six of 043-048 edit `skills/`, so each needs a bump. `Cargo.toml`, `Cargo.lock`, `skills/bundle.lock` and the cockpit pins (`mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, `mods/cockpit/tests/cockpit.test.tsx`) collide on every merge, so whichever lands second rebumps. PRD-044 (worker hook guard) touches `src/worker.rs` / `src/cli/hook.rs` and so does not overlap FR-4, which is text only. PRD-045 (testguard `authorized_tests`) owns `src/testguard.rs`, where the binary-written `decide` AD lives (OPEN-2). PRD-043 edits `skills/polish/SKILL.md`, which this PRD leaves alone. `assets/autonomy.md` is likely shared with PRD-044 (slow-gate contract) and PRD-045 (checkpoint Prove citations, fix-worker tier). FR-3 and FR-4 touch only lines 29, 50 and 63.

## 3. FR-1 — `models.md` and `/harvest` name the same homes for model choices

**Today.** Three different choices are called "model" in the family, and each has its own home:

- The skills' subagent roles (judgment, mechanical, vision) live only in the table at `skills/_shared/models.md:9-14`. No config key reads them. In a consumer repo, editing that table makes `factory skills update` refuse with `hand-edited: _shared/models.md … restore each with git` (`src/cli/skills.rs:56-65`; the hash check is at `src/skills.rs:500-506`). So the advice at `models.md:22` to "edit the table above" works only in this source checkout.
- The model each unattended worker runs is in `[workers]` / `[workers.<role>]` in `~/.config/factory/config.toml`, written by `factory setup workers [--role default|build|fix|checkpoint|polish]` (`src/cli/setup.rs:22,47-60,77-96`; table names at `:89-96`).
- The second opinion is in `[review]`, written by `factory setup review` (`src/cli/setup.rs:23`). `models.md:28` already says so.

`models.md:22` ("no setup command") is right about the first. `harvest/SKILL.md:28` is right about the second but calls it "a model role", which is the first's vocabulary.

**Change.** Rewrite §Overrides in `models.md` to name all three homes in three lines. The four roles are factory's own defaults: change them by editing this file in the factory repo, which in a consumer repo means an upstream issue, because a local edit blocks `factory skills update`. A worker's model is `[workers]`, set with `factory setup workers`. The second opinion is `[review]`, set with `factory setup review`. At `harvest/SKILL.md:28`, replace "A model role" with "A worker's model" and add that the subagent roles in `_shared/models.md` route as factory itself. Accepted cost: §Overrides loses its one-line argument against a setup interview. Nothing in the code depends on that sentence.

**Acceptance.** `models.md` contains `factory setup workers` and no longer contains "There is no setup command". `harvest/SKILL.md` no longer says "A model role is not one". The needles `skills_are_harness_neutral_and_distinguish_disabled_review` pins in `models.md` stay unchanged (`tests/skills_bundle.rs:144-175`).

## 4. FR-2 — `/prd`'s blast radius names the readers of a broken invariant

**Today.** `skills/prd/SKILL.md:59` (the interview's Blast radius item) and `:132` (§Write it, Blast radius) ask what the change can break: "the surface being changed, external contracts … cost or operational surface". Neither line asks about code that reads the changed thing and assumes a property of it, and §3 Recon (`:84-96`) checks claims, not consumers.

**Change.** Add one clause to each of `:59` and `:132`: when an FR changes a property of stored data or a return value (its unit, its linearity, its ordering, whether it can be null), the blast radius lists the readers that rely on the old property, found by searching for its reads, not its writes. Accepted cost: a few more lines of recon on data-shape PRDs. A PRD that changes no stored property pays nothing.

**Acceptance.** Both passages in `prd/SKILL.md` carry the readers clause once each. `the_prd_skill_offers_the_build_and_drops_the_clear_advice` stays green unchanged.

## 5. FR-3 — The `decide` bar names what is not `decide`

**Today.** `assets/autonomy.md:29` defines `decide` as "a deviation from what the slice or an acceptance criterion said, a schema or public interface shape the PRD did not specify, a new runtime dependency". It gives examples only for `no`, and it warns about `fyi` noise ("A run that flags forty `fyi` entries…"). Nothing says what is not `decide`. The kept internal ADs listed in §1 were each read as "a deviation" or "a shape". PRD-021 AD-6 ("which records the driver's view refuses, and where it is applied") is a typical one.

**Change.** Recommended option of OPEN-1. Keep the three categories. Add the two that the changed ADs show matter: an edit to a CI workflow, and text or output format a user of the tool sees (CLI output, JSON, a file format) that the PRD did not specify. Add a security boundary, which the idea names. Then add one sentence: how the code reaches an FR the PRD specified (which records, how to count, where a check sits, which helper) is `fyi` at most, even when the slice was silent. Accepted cost: an internal choice that would have been worth the owner's eye now sits in the `fyi` list. The data says the owner kept 162 of 172 reviewed `fyi` ADs in `factory`, and `/deliver` §8 still offers "Review all n now (Recommended)".

**Acceptance.** `autonomy.md`'s `Review:` paragraph names CI-workflow edits, user-facing output and security boundaries under `decide`, and carries the "how … is `fyi` at most" sentence once. Builders still see it: the paragraph stays above `<!-- builder: cut -->`. After two runs, `factory learn` shows a lower share of `decide` among new ADs. That is a post-merge signal, not a gate row.

## 6. FR-4 — The Never lists carry the workflow defect-fix exception

**Today.** `assets/autonomy.md:50` lists "CI workflow files" under Never, and `:63` lists "edit a CI workflow" under "Never, to get green", both flatly. The exception is at `:54`: "a CI workflow the PRD ordered may get a defect fix a review found, never an edit that makes a red check pass". Only the contract text enforces any of it. The worker hook matches `Bash|Read` only (`src/worker.rs:752-755`), the deny rules cover `gh` and `git push` (`src/worker.rs:24`), and nothing in the driver checks `.github/` paths. So the text alone made PRD-016's polish park the fix.

**Change.** Put the exception where the worker stops reading. At `:50`, "CI workflow files, except a defect fix a review found in one the PRD ordered, with an `AD` marked `decide`". At `:63`, "edit a CI workflow to make a check pass". `:54` stays as it is. Accepted cost: the exception is stated in three places instead of one. The alternative, a pointer from `:50` to `:54`, is the shape that already failed once. Scope stays "the PRD ordered" (OPEN-3).

**Acceptance.** The `**Never:**` line of `autonomy.md` and the "Never, to get green" bullet each carry the exception or its limit once. `autonomy_names_research_notes_runbooks_and_sign_offs` (`tests/asset_text.rs:20-42`) stays green unchanged, which means its needle at `:54` stays unique in the May-write section. `tests/merge.rs`'s single `PROJECT_TOML_GUARD` sentence is untouched (`:67`).

## 7. Decisions log

- **OPEN-1** — How far does FR-3 move the bar? **(a) Recommended:** add CI-workflow edits, user-facing output and security boundaries to `decide`, plus the "how is `fyi` at most" sentence. It costs one paragraph, and the trend resets. **(b)** Also cap `decide` per run, for example a checkpoint note past five. It costs binary work in `src/docs/log` and the checkpoint, and there is no evidence a cap is needed: the text has never been tried. **(c)** Leave the text and rely on `/deliver`'s "Only the d decide ones". It costs nothing, and the noise stays as it is.
- **OPEN-2** — Should `testguard`'s own AD drop to `fyi`? It writes "unlisted pre-existing test edits:" as `decide` (`src/testguard.rs:952-1000`). Both such ADs in the archive were kept: PRD-040 AD-4 and PRD-042 AD-2, both edits to cockpit pins after a version bump. **Recommended: leave it to PRD-045**, which owns `testguard` and `authorized_tests`. Fixing it here costs a binary change and a test in a file another draft is rewriting.
- **OPEN-3** — How wide is FR-4's exception? **(a) Recommended:** keep today's scope, a workflow the PRD ordered and any defect a review found. That is the one case that happened. **(b)** The idea's shape: any workflow in `git diff <base>...HEAD`, high severity only. Evidence for widening: none, since PRD-016's file was ordered by its PRD. Recommend leaving it out. It also lets a builder's unordered workflow edit buy itself a later fix.
- **OPEN-4** — Should the subagent roles get a config key, so a consumer can override them without a hand edit? Evidence: none. Nobody has asked, and the failing advice was never hit. Recommend leaving it out. FR-1 sends the change upstream instead.

## 8. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: skill and contract text, as an agent reads it: `.claude/skills/` in a repo and `# Autonomy` in a worker's pack.
**Harness**: gate-only. Nothing user-visible changes, and the text tests in `tests/skills_bundle.rs` and `tests/asset_text.rs` read the shipped files.
**Seed state**: none needed.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test models_md_and_harvest_name_the_same_homes_for_model_choices` | test transcript | no |
| FR-2 | run `cargo test prd_blast_radius_names_readers_of_a_changed_invariant` | test transcript | no |
| FR-3 | run `cargo test autonomy_decide_bar_names_what_is_not_decide` (reads `pack::builder_autonomy()`, so the builder's copy carries it) | test transcript | no |
| FR-4 | run `cargo test autonomy_never_lists_carry_the_workflow_defect_fix` | test transcript | no |
| bump | run `cargo test --test skills_bundle bundle_lock_matches` after `FACTORY_BUNDLE_WRITE=1` relock at the next version | test transcript | no |

## 9. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 10. Non-goals

- **The other #59 bullets.** Test authorization by function goes to PRD-045. The subdirectory resolution and the hook's stdin false positive go to PRD-044. Second-opinion pass size goes to PRD-043, and the `factory report` under-count to PRD-047.
- **`skills/polish/SKILL.md`.** Its Park row ("files outside the feature", `:123`) did not cause PRD-016's park; the Never list did. Polish reads `# Autonomy` from its pack, so FR-4 reaches it without a polish edit.
- **A hook or driver guard on `.github/workflows/**`.** Enforcement stays as text, as it is today.
- **Not handled: a deterministic `decide` cap or check.** Accepted 2026-12-30: the idea offers it "if noise persists", and the text has not been tried. Revisit if `review_signal` still fires for `factory` two harvests after FR-3 merges.
- **Not handled: `fyi` noise.** 162 of 172 `fyi` ADs were kept, and `autonomy.md:29` already says "when unsure between `no` and `fyi`, choose `no`". Accepted 2026-12-30: FR-3 moves entries into `fyi`, so judge the `fyi` list after it lands. Revisit if a PR body's `fyi` count passes the "forty" the paragraph warns about.

## 11. Verification notes

Checked on branch `drafts/2026-12-30` at `53e614f`, 2026-12-30. **Re-verify at slice entry.**

- `skills/_shared/models.md:22`: "There is no setup command and no interview". `:28`: `[review]` "configured via `factory setup`".
- `skills/harvest/SKILL.md:28`: "A model role is not one: it lives in each owner's `~/.config/factory/config.toml` (`factory setup workers`)."
- `src/cli/setup.rs:22-23`: `setup workers [--role <default|build|fix|checkpoint|polish>] …` and `setup review`. `:77-96`: the role tables are `workers` and `workers.<role>`. There is no config key for judgment, mechanical or vision (grep over `src/`).
- `src/cli/skills.rs:56-65`: a hand-edited file makes `factory skills update` exit 1 with `git checkout --` lines. `src/skills.rs:500-506` is the hash check.
- `skills/prd/SKILL.md:59,132`: the Blast radius items; neither names readers.
- `assets/autonomy.md:29`: the `Review:` definitions. `:50`: Never, "CI workflow files". `:54`: the workflow defect-fix exception. `:63`: "edit a CI workflow". `:67`: the `PROJECT_TOML_GUARD` sentence.
- `git log -S` puts the `:54` exception in `820d21b` (PRD-018, 2026-11-12). PRD-016 merged as `41e4517` (2026-11-27), and its `assets/autonomy.md:54` already carried it.
- `src/worker.rs:24`: `DENY_RULES = ["Bash(gh)", "Bash(gh *)", "Bash(git push*)"]`. `:752-755`: the `PreToolUse` matcher is `Bash|Read`. Nothing guards Edit or Write on `.github/`.
- `src/pack.rs:58-90`: one `AUTONOMY` include. Builders get the copy cut between `<!-- builder: cut -->` and `<!-- builder: end -->`, and `:29` sits above the cut.
- `src/learn/detect.rs:885-897`: `review_signal` joins reviews to `flag = 'decide'` decisions. `:921`: it fires at n ≥ 10 and rate ≥ 0.9, or n ≥ 5 with all kept.
- `factory.db` (read-only query, 2026-12-30): `factory` has 63 kept and 9 changed reviewed `decide` ADs, and 162 kept and 10 changed reviewed `fyi`. All repos: 419 kept and 52 changed, over 15 repos.
- `docs/archive/*/log.jsonl` (001-042): 72 reviewed `decide` ADs, 63 kept, which matches the database. Changed `decide` since PRD-003: 013 AD-2, 016 AD-1, 024 AD-16.
- `src/testguard.rs:952-1000`: `record_modified_decision` writes `flag = Decide`.
- `tests/asset_text.rs:20-42` and `tests/skills_bundle.rs:144-175,284-297` pin text near FR-3, FR-4, FR-1 and FR-2. The changes above keep every pinned needle, so only the cockpit pins are authorized.
- `Cargo.toml:3` and `skills/bundle.lock` are at 0.22.3, and `v0.22.3` is tagged, so the skills edit needs a bump to 0.22.4 or whatever is next when this lands.
