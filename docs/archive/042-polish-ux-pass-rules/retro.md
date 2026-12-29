# Retro — PRD-042

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 1 run × 4 min | nothing (the slice's red-if checks were deliberate and reverted) | keep |
| Checkpoints (full gate) | 1 run × 4 min | nothing | keep: one checkpoint on a one-slice text change costs little |
| Prove, at checkpoints | 5 rows, each citing the green gate log | nothing new: each row is a passage test the gate had already run | tune: when every Prove row is a named test the green gate passed, the citation file is all it adds, so it could be automatic |
| Polish — local review | one `code-review` fork, a few minutes | 4 real defects (collect timing, hazards missing from the reviewer briefs, two staleness holes) plus 3 parked choices and 1 test-pinning gap | keep |
| Polish — security pass | skipped: skill text only, nothing security-sensitive | n/a | keep the skip rule |
| Polish — UX pass | skipped: no user-visible surface (the cockpit files moved only a version string; the gate's `claude plugin validate`/`test` covered them) | n/a | keep the skip rule |
| Polish — second opinion (claude:opus) | 1 pass, 104 s | 5 claims, all real; 4 matched the local review independently, 1 was half right | keep, but see Framework friction: it was not cross-vendor |
| prune | read-only classification, no extra runs (the polish gate stood in) | nothing to remove | keep |
| Polish gate re-run | 1 full run × 3 min, 0 red | nothing | keep |

## Where I guessed

- **`skills/polish/SKILL.md` §1 vs PRD-042 FR-2.** FR-2 starts the batch when the collect exits, but :34 still said "the local review can run meanwhile". FR-2 is settled, so I changed :34 to match it with no AD. That leaves FR-2's own "collect still running → second batch" clause unable to fire, because `factory review collect` writes its file only at the end. The clause is FR text, so I left it and parked the question.
- **The reviewed date.** The contract's step 5 gives the literal `reviewed=2026-12-28`. Polish §8 says every date is the UTC date, which was already 2026-12-29 when this ran. I followed the contract for `reviewed` and the skill for the slice's *Code-review fixes* heading. So the feature now carries both dates.
- **Renaming `polish_starts_ux_first_and_holds_tests`.** It no longer holds tests. The slice ordered keeping it and the PRD's `authorized_tests` names it, so I kept the name.

## What I wished existed

- A `factory review collect` that writes `## Plan` first and the second-opinion passes after, so a worker on the collect-failed path could start the batch without guessing how to wait.
- A cap on the post-fix UX re-drive loop, stated once in Autonomy § Caps.

## Project friction → `/gate audit`

None. The gate took 3–4 min a run and stayed green. The bundle-lock relock after a skill edit (`FACTORY_BUNDLE_WRITE=1`) is a known step, and its failure message says exactly what to run.

## Framework friction → factory

- **The second opinion was same-vendor.** `[review]` resolved to `claude:opus:high`. `/polish` §1 and §2 weigh agreement up because it is cross-vendor, but here four of five claims "agreed independently" with a Claude local review on the same model. That is correlation, not the signal the skill counts on. `factory review collect` could say in the plan when the provider is the same vendor as the worker.
- **`/prd` adversarial pass.** It corrected FR-2 three times and still let through a clause that the collect's write-once file makes dead (`src/collect.rs:469`). A verification note should check every "while X is still running" clause against how X actually produces its output.
- **Contract date vs skill date** (above). The contract template hard-codes the driver's local date. `/polish` §8 says the UTC date.

Leaks: nothing it should have caught. The diff adds no comments, and every new name describes behaviour.

## Score

4. A small text change shipped green on the first pass. Review found four real defects in the new rules, all fixed. One point off because the PRD's own FR-2 carried a clause that can never fire, and only the review caught it.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 1 | 534536 | — | 534536 | 8 | 41 |
| checkpoint | 1 | 112039 | 0 | 112039 | 1 | 7 |
| polish | 1 | 360199 | 183390 | 543589 | 12 | 18 |
| total | 3 | 1006774 | 183390 | 1190164 | 21 | 66 |

Knobs: build agy:gemini-4-neon-high/high user · fix claude:opus/high user · checkpoint claude:opus/high user · polish claude:opus/high user · budget 30000000 default · lanes 4 · factory 0.22.2 · agy 1.5.25 · claude 2.1.337

Hypothesis: none

quality: gate_red 0 · worker_gate_red 0 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=1 medium=5 low=5 fixed=6 parked=4 · decisions 2 decide 1 blocks 0

Pack (build): slice 13798 · prd_sections 14103 · log 53 · outline 8276 · lookup 1115 · contract 3540 · autonomy 9186 · lane_env 200 · inner_loop 191 · total 50462 · start_context 12920

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 042-20261228-b4be (this run) | 042 | 1190164 | 1 | 1190164 | 540 | 2204 | 0.0% | 0 |
| 041-20261225-31e7 | 041 | 931009 | 1 | 931009 | 520 | 1790 | 1.1% | 0 |
| 040-20261222-934f | 040 | 2384945 | 3 | 794982 | 1049 | 2274 | 1.6% | 0 |
| 039-20261222-e705 | 039 | 5193060 | 4 | 1298265 | 2230 | 2329 | 0.8% | 0 |
<!-- /factory:numbers -->

**Owner review (2026-12-29):** 2 kept, 0 changed (AD-1, AD-2 kept)
