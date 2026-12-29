# Retro — PRD-040

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 4 runs, 11 min over three slices | one red: a `clippy::useless-vec` in a new fixture test (slice 01) | keep |
| Checkpoints (full gate) | 1 run, 4 min | nothing | keep: one checkpoint for three slices is already the floor |
| Prove, at checkpoints | 7 rows, all `run` rows citing gate transcripts | nothing. Every row was a test the gate had already run, so Prove repeated the gate | tune: when every handed row is a `run` row the green gate already passed, the citation route could be the default. That would save the worker's time, not the driver's |
| Polish — local review | one `code-review` fork at high effort | 6 findings, 2 real defects: `1,280px` read as a 280px width, and width captures in a subfolder never counted (that one shared with the second opinion) | keep |
| Polish — security pass | skipped | n/a. The diff touches no auth, no outside input and no path the repo controls. The evidence dir is the driver's run dir, and row keys come from `fr_ids` | keep the skip rule |
| Polish — UX pass | skipped | n/a. CLI and skill text only, no UI | keep the skip rule |
| Polish — second opinion (claude:opus) | 1 pass, 198 s | 3 findings, all real. One no other reviewer raised: the new red-check step said "revert" while the slice's work is uncommitted, so a `git restore` revert would wipe the slice | keep. It is same-vendor here, so its agreement with the local review counts for less |
| prune | about 2 min of reading | nothing to cut. Each new test proves a different QA row or surface | keep, since it was cheap |
| Bundle relock + version bump (AD-1) | one extra test run per skill-text edit, plus five files of version churn | nothing. It is bookkeeping | tune: see Framework friction |

**A "cut" or "tune" names what the step failed to catch.** Prove at this checkpoint caught nothing the gate had not already caught. All seven rows were `run` rows, so for a gate-only PRD the checkpoint's Prove adds no signal beyond the gate.

## Where I guessed

- **PRD §4 (FR-2) and the nested captures.** The decision says "`cp-{n}/<key>/` holds a regular file". It does not say whether a file in a subfolder counts. I kept the top-level reading and wrote the rule into the contract (AD-2) instead of walking the directory recursively.
- **PRD §4, `1,280px`.** The rule says "a number from 240 to 3840 written with `px`" and says nothing about thousands separators. I chose to read no width there (AD-3) over reading 1280.
- **`/polish` §1, the second opinion.** It says the second opinion must be cross-vendor, but `[review]` here names `claude:opus`. I treated it as configured and said in the PR body that it is same-vendor.
- **Polish's Fix bucket vs PRD-pinned text.** The pack marker `(name each capture with its width)` is quoted word for word in FR-2. So I fixed the top-level-capture gap in the contract instead of the marker, which would have deviated from the PRD.

## What I wished existed

- A check in `factory docs check`, or at the checkpoint, that flags a slice built after the `red if:` rule shipped whose Progress has no `red if:` lines. Slices 01 and 02 have none, which is fine because the rule landed in slice 03. But polish can only see that by reading the dates.
- A way to say in a slice's Recon that a contract sentence pins a PRD-quoted string. That would make it obvious which text polish may reword and which needs an AD.

## Project friction → `/gate audit`

- `skills_bundle::bundle_lock_matches` refuses to relock at a tagged version. Any skill-text PRD therefore drags a version bump through `Cargo.toml`, `Cargo.lock` and three `mods/cockpit` files (AD-1). It caught nothing in this run. It is worth asking whether the lock needs to tie to the crate version before release time.

## Framework friction → factory

- **`/polish` §1, second opinion.** The skill assumes the configured provider is cross-vendor. When `[review]` names the same vendor as the local model, the plan's `second opinion:` line could say so. Then the "agreement across vendors" weighting in §2 would not be applied by mistake.
- **`assets/contract-checkpoint.md` Prove step.** It is one paragraph of about 600 words, and this PRD added four more sentences to it. A worker skimming it is the failure mode this PRD exists to prevent. Splitting it into sub-bullets (`run` rows, evidence layout, negative checks, dates, observations) would make each rule findable.
- Leaks: nothing it should have caught. The verdict was clean, and I found no plan-numbered name or narrating comment in the diff.

## Score

4/5. The spine landed clean, with one checkpoint and no red gate. But two width-parsing gaps and a revert trap in the new contract text reached polish, because no slice's Acceptance exercised a separator or a nested capture.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 3 | 1432637 | — | 1432637 | 24 | 93 |
| checkpoint | 1 | 127837 | 0 | 127837 | 1 | 9 |
| polish | 1 | 505718 | 318754 | 824472 | 12 | 29 |
| total | 5 | 2066192 | 318754 | 2384945 | 36 | 131 |

Knobs: build agy:gemini-4-neon-high/high user · fix claude:opus/high user · checkpoint claude:opus/high user · polish claude:opus/high user · budget 30000000 default · lanes 4 · factory 0.22.0 · agy 1.5.25 · claude 2.1.337

Hypothesis: none

quality: gate_red 0 · worker_gate_red 0 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=0 medium=3 low=5 fixed=7 parked=0 · decisions 4 decide 1 blocks 0

Pack (build): slice 7426 · prd_sections 5830 · log 53 · outline 6096 · lookup 1115 · contract 2920 · autonomy 9186 · lane_env 200 · inner_loop 191 · total 33018 · start_context 12915

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 040-20261222-934f (this run) | 040 | 2384945 | 3 | 794982 | 1049 | 2274 | 1.6% | 0 |
| 039-20261222-e705 | 039 | 5193060 | 4 | 1298265 | 2230 | 2329 | 0.8% | 0 |
| 038-20261205-8160 | 038 | 949431 | 1 | 949431 | 896 | 1060 | 3.0% | 0 |
| 037-20261205-825e | 037 | 2116920 | 1 | 2116920 | 1303 | 1625 | 0.3% | 0 |
<!-- /factory:numbers -->

**Owner review (2026-12-22):** 3 kept, 0 changed (AD-1, AD-2, AD-4 kept)
