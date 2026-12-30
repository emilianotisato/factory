---
number: 048
slug: skill-text-bars
title: "Skill text: contradictions and bars"
# type: feature | bugfix | enhancement | refactor
type: enhancement
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Agreed pending the final read; every OPEN settled. Four text edits: `_shared/models.md` §Overrides names the three homes of model choices and `/harvest` agrees (#42); `/prd`'s blast radius names the readers of a changed property; the Autonomy `decide` bar adds CI-workflow edits, user-facing output, security boundaries and external contracts, with internal "how" `fyi` at most (OPEN-1 a); both Never lines name the two CI-workflow edits Autonomy already allows.
  Needs a version bump and relock.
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

- **`decide` entries the owner keeps unchanged.** Re-measured 2026-12-30 from the archive logs and `factory.db`. All time, in `factory`, 63 of 72 reviewed `decide` ADs were kept (87.5%); since PRD-021 it is 17 of 18. Across the 15 repos in `factory.db` it is 419 of 471 (89%). In the detector's window (each repo's last 10 features), `factory` has 6 of 6 kept (033-042) and the 15 repos 166 of 188 (88%); `review_signal` fires in 5 of them, `factory` included. *Corrected 2026-12-30 (adversarial pass): an earlier draft said it "still fires in 4"; that was not the windowed count the detector uses.* A kept AD is not proof the flag was wrong: the owner may agree with a choice he still wanted to see. What proves it is which ADs were changed. Every `decide` AD changed in `factory` since PRD-003 was a CI-workflow edit (PRD-013 AD-2, PRD-016 AD-1) or text a user sees (PRD-024 AD-16, "what does live say while CI checks have not registered"). The kept ones include internal how-choices: PRD-021 AD-4, AD-6 and AD-8; PRD-023 AD-2; PRD-026 AD-7; and PRD-039 AD-4.
- **#59 (bullet: "`/prd` blast radius lists writers, not readers that rely on an invariant").** In one client feature, a stored amount stopped being linear in minutes. The PRD listed the column's writers. The readers that assumed linearity surfaced only in the second opinion. It was seen once, and the owner filed it.

**Left alone:** the other #59 bullets belong to PRD-043, PRD-044, PRD-045 and PRD-047. The `decide` AD that `testguard` writes itself (`src/testguard.rs:952-1000`) is binary behaviour, left out (§10).

**Correction (2026-12-30).** The folded idea says `213/230 (93%)` of `factory`'s `decide` ADs were kept. That figure does not reproduce in any count. *Corrected 2026-12-30 (adversarial pass): an earlier draft said the query `review_signal` runs gives 63/72 for `factory`, so it "sits below the detector's 90% line". 63/72 is the all-time count (it matches `docs/archive/*/log.jsonl`). The detector keeps only each repo's last 10 features (`WINDOW_FEATURES = 10`, `src/learn/detect.rs:14`; ranking `:28-87`; filter `:907`). Today that window is 033-042 and holds 6 reviewed `decide` ADs (PRD-038 1, PRD-039 3, PRD-040 1, PRD-042 1), all kept, so `review_signal` fires for `factory` on the n ≥ 5, all-kept rule (`:921`). The idea's 93% understates today's window rather than overstating it, but the window's n is 6.* The idea also names `assets/contract-build.md`, but no such file exists. The bar lives once, in `assets/autonomy.md:29`, and every contract defers to it ("`--flag` is the Autonomy `Review:` value", `assets/contract-slice.md:13`, `contract-fix.md:12`, `contract-merge.md:14`, `contract-polish.md:17`, `contract-ci-fix.md:11`).

**Correction (2026-12-30).** The workflow idea says Autonomy forbids the PRD-016 fix. That is half true. `assets/autonomy.md:54` has allowed "a CI workflow the PRD ordered may get a defect fix a review found" since PRD-018 (`820d21b`, 2026-11-12), 15 days before PRD-016 ran. The polish pack carried it (`git show 41e4517:assets/autonomy.md | sed -n 54p`; *corrected 2026-12-30 (adversarial pass): an earlier draft gave `git show 41e4517:assets/autonomy.md:54`, which git reads as a path and refuses*), and PRD-016 ordered `edge.yml` (its §3 FR-1). The flat lines are `autonomy.md:50` ("CI workflow files") and `:63` ("edit a CI workflow"), and a worker reading the Never list stops there. A second workflow permission sits at `:67`: when a gate extension makes CI need a toolchain it lacks, the run adds the setup step, with an `AD` marked `decide`. So the FR is a wording fix, not a new permission.

## 2. Blast radius

- **Every unattended worker** reads `assets/autonomy.md` in its pack: builders get the cut copy (`src/pack.rs:78-79`, `:357`), and polish, fix, checkpoint, CI-fix and merge get the whole file (`src/pack.rs:446`, `:552`, `:701`, `:821`, `:910`). FR-3 changes which ADs land at the top of the PR body (`assets/pr-body.md:15`) and in `/deliver` §3's "Only the d decide ones" round (`skills/deliver/SKILL.md:43`). Fewer `decide`, more `fyi`. *Corrected 2026-12-30 (adversarial pass): an earlier draft cited "`/deliver` §8", copied from the stale "§ 8" at `assets/pr-body.md:15`; the review interview is §3 (`skills/deliver/SKILL.md:39`). The stale reference in `pr-body.md` is not fixed here.*
- **Readers of the flag.** The PR body, `factory docs log show --decide`, `review_signal`, and the run's counts: `LogSummary.decide` (`src/docs/board.rs:391-394`) is stored on the run row at ship (`src/closeout.rs:1459`, `src/db.rs:651-660`, column `runs.decide` at `:201`) and printed by `factory report <run>`'s quality line, `decisions N decide M` (`src/cli/report.rs:713-726`), which each retro also carries (`src/retro.rs:190`). *Corrected 2026-12-30 (adversarial pass): an earlier draft said "nothing reads the flag except" the first three.* All of them only count the flag, so none breaks; the counts drop.
- **The `review_signal` window mixes old and new.** Its last-10-features window holds pre-FR-3 runs until 10 features have shipped after the merge, so its kept rate is not comparable across that span. Accepted: the detector exists to find this bar.
- **Consumer repos** get FR-1 and FR-2 through `factory skills update` after the bump. A repo that hand-edited `_shared/models.md`, as §Overrides tells it to, is refused by that update until it restores the file (`src/cli/skills.rs:56-65`). FR-1 stops telling them to.
- **Shared files with the parallel drafts.** *Corrected 2026-12-30 (adversarial pass): an earlier draft said all six of 043-048 edit `skills/`, that PRD-044 touches only `src/worker.rs` / `src/cli/hook.rs`, and that 044 likely shares `assets/autonomy.md`.* In fact:
  - **The bump.** Only 043 and 048 edit `skills/` for sure (045 and 047 only on options they do not recommend; 044 and 046 not at all). Those two collide on `Cargo.toml`, `Cargo.lock`, `skills/bundle.lock` and the cockpit pins (`mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, `mods/cockpit/tests/cockpit.test.tsx`); whichever lands second rebumps.
  - **`assets/autonomy.md`.** PRD-045 adds one line next to `:62` (`045/prd.md:96`), directly above FR-4's `:63` edit, and its FR-3, on its recommended OPEN-3 option, adds a rule about newer skill flags (`045/prd.md:133`). Land one, rebase the other. PRD-044 edits the foreground rule in five `assets/contract-*.md` files (`044/prd.md:98`), not `autonomy.md`.
  - **`skills/_shared/models.md`.** PRD-043 leaves it alone (`043/prd.md:280`).
  - **Misattributions in the other drafts, for whoever lands them:** 043 says 048 edits `skills/polish/SKILL.md` (`043/prd.md:275`); 044 says 048 edits `contract-slice.md` and `contract-polish.md` (`044/prd.md:49`); 045 says 048 edits a `contract-build` that does not exist (`045/prd.md:81`); 047 calls the builder contract's inner-loop wording 048's ground (`047/prd.md:69`, `:163`). This PRD edits none of those files.

## 3. FR-1 — `models.md` and `/harvest` name the same homes for model choices

**Today.** Three different choices are called "model" in the family, and each has its own home:

- The skills' subagent roles (judgment, mechanical, vision) live only in the table at `skills/_shared/models.md:9-14`. No config key reads them. In a consumer repo, editing that table makes `factory skills update` refuse with `hand-edited: _shared/models.md … restore each with git` (`src/cli/skills.rs:56-65`; the hash check is at `src/skills.rs:500-506`). So the advice at `models.md:22` to "edit the table above" works only in this source checkout.
- The model each unattended worker runs is in `[workers]` / `[workers.<role>]` in `~/.config/factory/config.toml`, written by `factory setup workers [--role default|build|fix|checkpoint|polish]` (`src/cli/setup.rs:22,47-60,77-96`; table names at `:89-96`).
- The second opinion is in `[review]`, written by `factory setup review` (`src/cli/setup.rs:23`). `models.md:28` already says so.

`models.md:22` ("no setup command") is right about the first. `harvest/SKILL.md:28` is right about the second but calls it "a model role", which is the first's vocabulary.

**Change.** Rewrite §Overrides in `models.md` to name the three homes, one line each: the judgment, mechanical and vision roles live in the table above; the second opinion lives in `[review]`; worker models live in `[workers]` (`factory setup workers`). The table line adds that the table is factory's own default, changed by editing this file in the factory repo, which in a consumer repo means an upstream issue, because a local edit makes `factory skills update` refuse. *Corrected 2026-12-30 (adversarial pass): an earlier draft said "the four roles … change them by editing this file", which contradicts §3 Today and `models.md:28`: the second opinion is not in the table.* At `harvest/SKILL.md:28`, replace "A model role" with "A worker's model" and append: "The skills' subagent roles are factory's own defaults in `_shared/models.md`; a change to them goes upstream." Accepted cost: §Overrides loses its one-line argument against a setup interview. Nothing in the code depends on that sentence.

**Acceptance.** `models.md`'s §Overrides names "judgment, mechanical and vision" with the table, `[review]` with the second opinion, and `[workers]` with `factory setup workers`, each once, and `models.md` no longer contains "There is no setup command". `harvest/SKILL.md` no longer says "A model role is not one", says "A worker's model is not one", and still names `factory setup workers`. The needles `skills_are_harness_neutral_and_distinguish_disabled_review` pins in `models.md` stay unchanged (`tests/skills_bundle.rs:144-175`).

## 4. FR-2 — `/prd`'s blast radius names the readers of a broken invariant

**Today.** `skills/prd/SKILL.md:59` (the interview's Blast radius item) and `:132` (§Write it, Blast radius) ask what the change can break: "the surface being changed, external contracts … cost or operational surface". Neither line asks about code that reads the changed thing and assumes a property of it, and §3 Recon (`:84-96`) checks claims, not consumers.

**Change.** Add one clause to each of `:59` and `:132`: when an FR changes a property of stored data or a return value (its unit, its linearity, its ordering, whether it can be null), the blast radius lists the readers that rely on the old property, found by searching for its reads, not its writes. Accepted cost: a few more lines of recon on data-shape PRDs. A PRD that changes no stored property pays nothing.

**Acceptance.** Both passages in `prd/SKILL.md` carry the readers clause once each. `the_prd_skill_offers_the_build_and_drops_the_clear_advice` stays green unchanged.

## 5. FR-3 — The `decide` bar names what is not `decide`

**Today.** `assets/autonomy.md:29` defines `decide` as "a deviation from what the slice or an acceptance criterion said, a schema or public interface shape the PRD did not specify, a new runtime dependency". It gives examples only for `no`, and it warns about `fyi` noise ("A run that flags forty `fyi` entries…"). Nothing says what is not `decide`. The kept internal ADs listed in §1 were each read as "a deviation" or "a shape". PRD-021 AD-6 ("which records the driver's view refuses, and where it is applied") is a typical one.

**Change (OPEN-1 settled 2026-12-30: option a, text only).** Rewrite the `decide` clause of `autonomy.md:29` to read: "`decide` — the owner must answer before this ships: a deviation from what the slice or an acceptance criterion said, a schema, public interface or other external contract the PRD did not specify, a new runtime dependency, an edit to a CI workflow, text or an output format a user of the tool sees (CLI output, JSON, a file format) that the PRD did not specify, a security boundary (who may read, write or run what). How the code reaches an FR the PRD specified — which records, how to count, where a check sits, which helper — is `fyi` at most, even where the slice was silent." The `fyi` and `no` clauses stay as they are. The CI-workflow and user-facing-output categories are the two the changed ADs show matter (§1); security boundaries and external contracts are the idea's. Accepted cost: an internal choice that would have been worth the owner's eye now sits in the `fyi` list. The owner kept 162 of 172 reviewed `fyi` ADs in `factory`, and `/deliver` §3 still offers "Review all n now (Recommended)". The alternatives lost: a per-run cap costs binary work with no evidence it is needed before the text is tried, and leaving the text keeps the noise.

**Acceptance.** `autonomy_decide_bar_names_what_is_not_decide` (`tests/asset_text.rs`) reads `pack::builder_autonomy()`, so the builder's copy is the one checked, and finds once each, in the `Review:` paragraph (the one line starting `**Every`): "a schema, public interface or other external contract the PRD did not specify", "an edit to a CI workflow", "text or an output format a user of the tool sees", "a security boundary", and "How the code reaches an FR the PRD specified". That test is FR-3's whole acceptance.

**Observed after ship, not by a run.** Whether the share of `decide` drops is the owner's call over the next runs, read from each run's `factory report <run>` quality line (`decisions N decide M`, §2) or its retro. Baseline, `factory` runs 033-042: 6 `decide` of 18 decisions. No run can check this, so it has no QA row.

## 6. FR-4 — The Never lists name both CI-workflow edits Autonomy allows

**Today.** `assets/autonomy.md:50` lists "CI workflow files" under Never, and `:63` lists "edit a CI workflow" under "Never, to get green", both flatly. Two exceptions live elsewhere: `:54`, "a CI workflow the PRD ordered may get a defect fix a review found, never an edit that makes a red check pass", and `:67`, the toolchain setup step a gate extension needs, "with the `AD` marked `decide`. Never remove, skip or weaken a CI step." `:52` lets an FR order any Never write, a workflow included. Only the contract text enforces any of it. The worker hook matches `Bash|Read` only (`src/worker.rs:752-755`), the deny rules cover `gh` and `git push` (`src/worker.rs:24`), and nothing in the driver checks `.github/` paths. So the text alone made PRD-016's polish park the fix.

**Change.** Put both exceptions where the worker stops reading, so neither line reads as the full list. *Corrected 2026-12-30 (adversarial pass): an earlier draft named only the `:54` exception at `:50` and rewrote `:63` as "edit a CI workflow to make a check pass", which forbids the `:67` setup step, whose purpose is making CI pass.*

- At `:50`, the item becomes: "CI workflow files, except the two edits this file allows, each with an `AD` marked `decide`: a defect fix a review found in a workflow the PRD ordered, and the toolchain setup step a gate extension needs".
- At `:63`, the bullet becomes: "edit a CI workflow, except the two edits above (a defect fix a review found in a workflow the PRD ordered, and the toolchain setup step a gate extension needs); neither may remove, skip or weaken a CI step".
- `:54` and `:67` stay as they are. `:52` already covers an FR that orders a workflow, for every Never item, so neither line repeats it.

Accepted cost: each exception is stated in three places instead of one. The alternative, a pointer from `:50` to `:54`, is the shape that already failed once. Scope stays "the PRD ordered" (OPEN-3, left out).

**Acceptance.** `autonomy_never_lists_name_both_workflow_edits` (`tests/asset_text.rs`, reading `pack::builder_autonomy()`): the line starting `**Never:**` and the bullet starting `- edit a CI workflow` each contain "a defect fix a review found in a workflow the PRD ordered" and "the toolchain setup step a gate extension needs" once, and the bullet contains "neither may remove, skip or weaken a CI step". `autonomy_names_research_notes_runbooks_and_sign_offs` (`tests/asset_text.rs:20-42`) stays green unchanged: the new wording repeats none of its needles, including the `:54` one. `tests/merge.rs:358`'s `PROJECT_TOML_GUARD` sentence, at `autonomy.md:67`, is untouched. *Corrected 2026-12-30 (adversarial pass): an earlier draft placed that constant at `tests/merge.rs:67`.*

## 7. Decisions log

- ~~**OPEN-1** — How far does FR-3 move the bar?~~ Settled 2026-12-30: (a), text only. `decide` names CI-workflow edits, user-facing output, security boundaries and external contracts; internal "how" is `fyi` at most (FR-3). Lost: (b) a per-run `decide` cap, binary work in `src/docs/log` and the checkpoint before the text was ever tried; (c) no change, which keeps the noise.
- ~~**OPEN-2** — Should `testguard`'s own AD drop to `fyi`?~~ Settled 2026-12-30: left out (§10). *Corrected 2026-12-30 (adversarial pass): an earlier draft recommended leaving it to PRD-045, but 045 keeps that AD `decide` (`045/prd.md:96`) and does not discuss it; no draft owns it.*
- ~~**OPEN-3** — How wide is FR-4's exception?~~ Settled 2026-12-30: left out; the scope stays a workflow the PRD ordered (§10). Lost: the idea's shape, any workflow in `git diff <base>...HEAD`, high severity only. PRD-016's file was ordered by its PRD, and the wider rule would let an unordered workflow edit buy itself a later fix.
- ~~**OPEN-4** — Should the subagent roles get a config key, so a consumer can override them without a hand edit?~~ Settled 2026-12-30: left out (§10). FR-1 sends the change upstream instead.

## 8. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: skill and contract text, as an agent reads it: `.claude/skills/` in a repo and `# Autonomy` in a worker's pack.
**Harness**: gate-only. Nothing user-visible changes, and the text tests in `tests/skills_bundle.rs` and `tests/asset_text.rs` read the shipped files.
**Seed state**: none needed.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test --test skills_bundle models_md_and_harvest_name_the_same_homes_for_model_choices` | test transcript | no |
| FR-2 | run `cargo test --test skills_bundle prd_blast_radius_names_readers_of_a_changed_invariant` | test transcript | no |
| FR-3 | run `cargo test --test asset_text autonomy_decide_bar_names_what_is_not_decide` (reads `pack::builder_autonomy()`, so the builder's copy carries it) | test transcript | no |
| FR-4 | run `cargo test --test asset_text autonomy_never_lists_name_both_workflow_edits` | test transcript | no |

**The bump is not a checkpoint row.** `qa_rows` hands a checkpoint only rows starting `| FR-` (`src/pack.rs:1107-1110`). The skills edit owes a version bump and a `FACTORY_BUNDLE_WRITE=1` relock; the gate's `cargo test` runs `bundle_lock_matches`, so a missed relock reds the gate. *Corrected 2026-12-30 (adversarial pass): an earlier draft listed the bump as a QA row, which no checkpoint would have received.*

## 9. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 10. Non-goals

- **The other #59 bullets.** Test authorization by function goes to PRD-045. The subdirectory resolution and the hook's stdin false positive go to PRD-044. Second-opinion pass size goes to PRD-043, and the `factory report` under-count to PRD-047.
- **`skills/polish/SKILL.md`.** Its Park row ("files outside the feature", `:123`) did not cause PRD-016's park; the Never list did. Polish reads `# Autonomy` from its pack, so FR-4 reaches it without a polish edit.
- **A hook or driver guard on `.github/workflows/**`.** Enforcement stays as text, as it is today.
- **Not handled: a deterministic `decide` cap or check.** Accepted 2026-12-30 (OPEN-1): the idea offers it "if noise persists", and the text has not been tried. `review_signal` fires for `factory` today (6 of 6 kept in 033-042, §1). Its window is the last 10 features, so it reflects only post-FR-3 runs once 10 features have shipped after the merge. Revisit if it still fires then. *Corrected 2026-12-30 (adversarial pass): an earlier draft said "still fires … two harvests after", against an all-time count.*
- **Not handled: `testguard`'s own AD to `fyi`.** Accepted 2026-12-30 (OPEN-2): `record_modified_decision` writes "unlisted pre-existing test edits:" as `decide` (`src/testguard.rs:952-1000`). Both in the archive were kept: PRD-040 AD-4 (the cockpit pin test and two tests in `tests/checkpoints.rs`, `docs/archive/040-proofs-that-prove/log.jsonl:5`) and PRD-042 AD-2 (the cockpit pin test). No other PRD owns it. Fixing it is a binary change and a test. Revisit if those ADs come to fill a run's `decide` list, or once 10 post-FR-3 features have shipped and `review_signal` still fires on them.
- **Not handled: a wider CI-workflow exception.** Accepted 2026-12-30 (OPEN-3): the idea's "any workflow in the feature diff, high severity" has no case behind it. Revisit if a run parks a defect in a workflow its feature added without the PRD ordering it.
- **Not handled: a config key for the subagent roles.** Accepted 2026-12-30 (OPEN-4): nobody has asked, and the failing advice was never hit. Revisit on an upstream issue asking to override judgment, mechanical or vision in a consumer repo.
- **Not handled: `fyi` noise.** 162 of 172 `fyi` ADs were kept, and `autonomy.md:29` already says "when unsure between `no` and `fyi`, choose `no`". Accepted 2026-12-30: FR-3 moves entries into `fyi`, so judge the `fyi` list after it lands. Revisit if a PR body's `fyi` count passes the "forty" the paragraph warns about.

## 11. Verification notes

Checked on branch `drafts/2026-12-30` at `53e614f`, 2026-12-30; re-checked at `dececcc` after the adversarial pass, same day. **Re-verify at slice entry.**

- `skills/_shared/models.md:22`: "There is no setup command and no interview". `:28`: `[review]` "configured via `factory setup`".
- `skills/harvest/SKILL.md:28`: "A model role is not one: it lives in each owner's `~/.config/factory/config.toml` (`factory setup workers`)."
- `src/cli/setup.rs:22-23`: `setup workers [--role <default|build|fix|checkpoint|polish>] …` and `setup review`. `:77-96`: the role tables are `workers` and `workers.<role>`. There is no config key for judgment, mechanical or vision (grep over `src/`).
- `src/cli/skills.rs:56-65`: a hand-edited file makes `factory skills update` exit 1 with `git checkout --` lines. `src/skills.rs:500-506` is the hash check.
- `skills/prd/SKILL.md:59,132`: the Blast radius items; neither names readers.
- `assets/autonomy.md:29`: the `Review:` definitions. `:50`: Never, "CI workflow files". `:54`: the workflow defect-fix exception. `:63`: "edit a CI workflow". `:67`: the toolchain setup-step exception and the `PROJECT_TOML_GUARD` sentence (pinned at `tests/merge.rs:358`).
- `git log -S` puts the `:54` exception in `820d21b` (PRD-018, 2026-11-12). PRD-016 merged as `41e4517` (2026-11-27), and its `assets/autonomy.md:54` already carried it.
- `src/worker.rs:24`: `DENY_RULES = ["Bash(gh)", "Bash(gh *)", "Bash(git push*)"]`. `:752-755`: the `PreToolUse` matcher is `Bash|Read`. Nothing guards Edit or Write on `.github/`.
- `src/pack.rs:58-90`: one `AUTONOMY` include. Builders get the copy cut between `<!-- builder: cut -->` and `<!-- builder: end -->`, and `:29` sits above the cut.
- `src/learn/detect.rs:885-897`: `review_signal` joins reviews to `flag = 'decide'` decisions; `:907` keeps only features in each repo's last `WINDOW_FEATURES = 10` (`:14`, ranked by latest run or log timestamp, `:28-87`). `:921`: it fires at n ≥ 10 and rate ≥ 0.9, or n ≥ 5 with all kept.
- Windowed replica of that query on a copy of `factory.db`, 2026-12-30: `factory`'s window is 033-042, 6 reviewed `decide`, 6 kept (038 1, 039 3, 040 1, 042 1). All repos: 166 of 188 kept; fires for `factory`, `cody-agent`, `nycase`, `prokeycloud`, `prokeycloud-go`.
- `runs` rows for `factory` 033-042 (`decisions`, `decide`): 18 decisions, 6 `decide`. Written at ship by `src/closeout.rs:1459`; printed by `src/cli/report.rs:713-726`.
- `src/pack.rs:1107-1110`: `qa_rows` keeps only lines starting `| FR-`.
- `skills/deliver/SKILL.md`: sections 1-4; the review interview is §3 (`:39`), its first choice at `:43`.
- `factory.db` (read-only query, 2026-12-30): `factory` has 63 kept and 9 changed reviewed `decide` ADs, and 162 kept and 10 changed reviewed `fyi`. All repos: 419 kept and 52 changed, over 15 repos.
- `docs/archive/*/log.jsonl` (001-042): 72 reviewed `decide` ADs, 63 kept, which matches the database. Changed `decide` since PRD-003: 013 AD-2, 016 AD-1, 024 AD-16.
- `src/testguard.rs:952-1000`: `record_modified_decision` writes `flag = Decide`.
- `tests/asset_text.rs:20-42` and `tests/skills_bundle.rs:144-175,284-297` pin text near FR-3, FR-4, FR-1 and FR-2. The changes above keep every pinned needle, so only the cockpit pins are authorized.
- `Cargo.toml:3` and `skills/bundle.lock` are at 0.22.3, and `v0.22.3` is tagged, so the skills edit needs a bump to 0.22.4 or whatever is next when this lands.
