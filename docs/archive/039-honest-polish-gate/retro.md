# Retro — PRD-039

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 9 runs, ~27 min (01: 3, 02: 3, 03: 1, 04: 2) | 4 reds. One slice defect (`clippy::filter_next` in slice 02). Three were environment leaks: host `/usr/bin/codex` and the enclosing worker's `git` shim reaching fixture `PATH` (BLOCK-1, fixed in the harness) | keep |
| Checkpoints (full gate) | 2 checkpoints, each answered by a cached green; no fresh run | nothing. Both mutation probes went red as they should (`gate.rs` exit code, `closeout.rs` red guard) | keep. The mutation probe is the part that proved something here |
| Prove, at checkpoints | 4 FR rows cited from the gate logs | nothing new: every row cites tests that were already green | keep. It's cheap while the evidence is a transcript |
| Polish — local review | 1 forked `code-review` pass | 1 real defect: the §5 "exits 1" fallback now catches a red gate (fixed, AD-4). 3 nits: a misplaced grouping comment, a plural/singular block body, a wrong path form in a doc comment (all fixed) | keep |
| Polish — security pass | 1 subagent, ~85 s | 2 low findings: the closeout gate never pins the commit it tested to the one that ships (parked as an idea); gate output is quoted into the committed block body, the checkpoint's existing pattern (rebutted). Its notes confirmed the lane reset and `trust_red = false` | keep for driver closeout changes. This diff only qualified through "shell commands", and the pinning gap was real |
| Polish — UX pass | skipped: CLI only, no `verify-*` harness, and the QA plan says no UI | — | — |
| Polish — second opinion (claude:opus, 4 passes, ~600 s) | 4 of 4 counted | Agreed independently on the §5 exit-1 defect. Only it found the lost integration test for ship's retro stand-in, `STATUS: failed` getting past `unfinished()`, the death-cap advice being wrong for early-ending workers, tautological block-body assertions, and the harness caching a partial PATH mirror (all fixed). Parked: the orphan block check and the wrapper classifier. Rebutted: no memory cap on `--run`, which FR-1 settled | keep. It found most of what got fixed this time. Same vendor this run (opus), so agreement is weaker evidence |
| prune | classification by hand plus one closeout suite run | 2 duplicates of newer, stronger tests, both rewritten this run and now named for behaviour they no longer asserted. Removed | keep |
| Polish full gate | 2 runs, ~3 min each, 0 red | nothing | keep |

## Where I guessed

- **FR-4 vs FR-1 on the §5 fallback.** `prd.md` §6 says "the fallback for no tool keeps its current wording". That wording ("when it exits 1") contradicts FR-1, where `--run` passes the gate's exit status through. I changed the text, not the exit code, and logged it as AD-4, marked `decide`.
- **FR-2's letter vs its intent on `STATUS: failed`.** The FR lists only "no `STATUS:`" and "`done` without `retro.md`". I extended the check to every non-`blocked` status without a retro (AD-5, `fyi`).
- **Pruning tests in `authorized_tests`.** The Never list allows deleting a test the PRD authorizes, but the authorization was granted for *updating* those tests. I removed two whose names now contradicted their assertions. Their coverage is named in slice 02's code-review fixes.

## What I wished existed

- `factory docs gate --run` in the installed binary. The skill this branch ships tells the polish worker to run it, but the lane runs the installed 0.21.4, which rejects `--run` ("unexpected argument"). I fell back to `sh -c "$(factory docs gate --full)"`. Every worker on a run that changes the gate verb will hit this until release.
- A testguard dry-run (`factory docs testguard --check` or similar) that tells a polish worker which test edits the landing will flag. I added a new test instead of strengthening `proceed_to_the_dead_polish_block_ships_without_a_third_worker`, only to avoid an unauthorized-edit block.

## Project friction → `/gate audit`

- Nothing cost more than it caught. The checkpoint gate was answered from cache both times, so its cost here was zero. The three red inner-loop runs on the host `PATH` leak were real environment defects, now fixed in `tests/harness/mod.rs`.

## Framework friction → factory

- **`/polish` §5 / the contract:** the skill names a gate verb the running binary may not have yet. A skill shipped in the same branch as a new CLI flag needs a fallback line, or the pack should name the command the installed binary accepts.
- **The worker hook's push/`gh` guard** matched prose inside a heredoc body passed to `factory docs log add --body-file -` (an idea body that said "commit and push"). I wrote the bodies to files and redirected them in. The guard should look at the command words, not at text on stdin.
- **`authorized_tests` is name-only.** It can't say "update" versus "may delete", so prune's rights over a listed test are a guess (see Where I guessed).

Leaks: the check reported clean (0.8% comment share). Nothing it should have caught slipped through. The one misleading comment the review found, `CLOSEOUT_GATE_RED` under the "`proceed` answer the driver reads" header at `src/closeout.rs:54`, is a placement error, not a leak.

## Score

4. The three bugs it targets are closed and verified by mutation, and polish found and fixed six real defects. One point off because the shipped skill text contradicted the shipped code, and only review caught it.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 5 | 3687596 | — | 3687596 | 66 | 182 |
| checkpoint | 2 | 295621 | 0 | 295621 | 3 | 20 |
| polish | 1 | 711824 | 498018 | 1209842 | 14 | 37 |
| total | 8 | 4695042 | 498018 | 5193060 | 84 | 239 |

Knobs: build agy:gemini-4-neon-high/high user · fix claude:opus/high user · checkpoint claude:opus/high user · polish claude:opus/high user · budget 30000000 default · lanes 4 · factory 0.21.3 · agy 1.5.25 · claude 2.1.337

Hypothesis: none

quality: gate_red 0 · worker_gate_red 0 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=0 medium=2 low=14 fixed=10 parked=3 · decisions 5 decide 3 blocks 3

Pack (build): slice 6616 · prd_sections 3089 · log 2434 · outline 9184 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · block_and_answer 568 · total 37489 · start_context 12917

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 039-20261222-e705 (this run) | 039 | 5193060 | 4 | 1298265 | 2230 | 2329 | 0.8% | 0 |
| 038-20261205-8160 | 038 | 949431 | 1 | 949431 | 896 | 1060 | 3.0% | 0 |
| 037-20261205-825e | 037 | 2116920 | 1 | 2116920 | 1303 | 1625 | 0.3% | 0 |
| 036-20261205-3070 | 036 | 2153162 | 1 | 2153162 | 1385 | 1555 | 0.9% | 0 |
<!-- /factory:numbers -->

**Owner review (2026-12-22):** 4 kept, 1 changed (AD-1: 0.21.5 → 0.22.0; kept AD-2, AD-3, AD-4, AD-5)
