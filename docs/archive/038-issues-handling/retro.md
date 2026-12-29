# Retro — PRD-038

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | slice-01: 1 run × ~3 min; slice-02: 1 run × 4 min; polish: 1 run × 3 min | nothing real. Slice-02's one red was `tests/worker.rs` hitting the parent worker's `git` push shim, which is an environment fault and not a defect | keep |
| Checkpoints (full gate) | 1 run × 3 min | nothing. The CP-1 mutation (dropping the idempotency check) proved the unit test bites | keep |
| Prove, at checkpoints | 4 rows, transcripts from the green gate log | nothing beyond the gate. Every row was `cargo test <name>` already inside the gate | tune: a gate-only feature's Prove rows re-cite the gate, so let them point at the gate log rather than ask for a separate artifact |
| Polish — local review | 1 pass (`code-review`, medium) | 1 real: a comment claiming GitHub ignores mid-line closing keywords. 3 rebutted as settled by FR-1, FR-2 and FR-3 | keep |
| Polish — security pass | skipped | not run: the diff removes `gh` call paths and reads only the repo's own PRD frontmatter | keep the skip rule |
| Polish — UX pass | skipped | not run: CLI and PR-body text only, no UI | keep the skip rule |
| Polish — second opinion (claude:opus) | 1 pass, 115 s | 2 real: a fenced `Closes #N` silently suppressing the real line (the issue would stay open after merge), and an integration test that could not tell injection before `gh pr create` from injection after it. It also flagged the false comment | keep, but it was same-vendor this run (see Framework friction) |
| prune | done inline, ~1 min | nothing. All 4 added tests and the 1 changed test are QA-plan rows | keep |
| Worker deaths (agy quota) | 4 dead sessions, 2 blocks, 2 owner round-trips | nothing. Pure environment cost | tune: check provider quota before spawning |

## Where I guessed

- `prd.md` § FR-2 specifies the closing-line regex line by line and says nothing about code fences. I added fence skipping (AD-2, `fyi`) because the FR's stated aim is never to skip injection on text GitHub ignores. HTML comments and 4-space-indented code still count as present. The regex's `[ \t]*` prefix is settled, and polish bodies do not indent code.
- `prd.md` § FR-1 says "non-list → E-FM-INVALID" but is silent on a bare `closes:` (null). I read null as non-list, which matches `authorized_tests`.

## What I wished existed

- The `gh` stub keeping each `--body-file` body it received. FR-2's acceptance had to work around this ("reads `pr-body.md` between runs"), and that workaround left the "before `gh pr create`" promise untested. Polish added it to `tests/stubs/gh`, so later features can assert on what `gh` was sent.

## Project friction → `/gate audit`

None with evidence. The gate cost 3 min per run and stayed green. The only red was the worker-shim collision in `tests/worker.rs`, which is an environment fault already recorded in the log's Notes.

## Framework friction → factory

- **The second opinion was not cross-vendor.** After the agy quota ran out (BLOCK-1, BLOCK-2), worker roles switched to claude opus, and `[review]` produced `claude:opus` as the "second opinion". `/polish` § 1 says cross-vendor is "the entire point", but neither `collect.md` nor the plan line warns when the reviewer shares the builder's vendor. `factory review collect` should print `same vendor as the builder` in the plan's `second opinion:` line.
- **testguard forces a test name to lie.** FR-3 had to keep `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop`, which now proves the opposite, because renaming the `fn` line moves the hunk outside the authorized function (`src/testguard.rs` `path::test_name`). `authorized_tests` should accept a rename (`old -> new`).
- **The driver's once-only respawn burns a slot on a known-dead provider.** BLOCK-2 happened because the running driver had loaded the old agy config. `/deliver` § blocker resolution should say that a role or provider change needs a driver restart, or the driver should re-read the config on respawn.

Leaks: none the check missed.

## Score

4 — every FR shipped as specified with a green gate and polish caught three real but low gaps; the run's cost was dominated by four worker deaths to provider quota, not by the work.

## Numbers

<!-- factory:numbers -->
| role | workers | own | subagents | weighted | minutes | turns |
|---|---:|---:|---:|---:|---:|---:|
| build | 1 | 236329 | 0 | 236329 | 6 | 22 |
| checkpoint | 1 | 136211 | 0 | 136211 | 1 | 12 |
| polish | 1 | 416326 | 160567 | 576893 | 7 | 23 |
| total | 3 | 788865 | 160567 | 949431 | 14 | 57 |

Knobs: build claude:opus/high user · fix claude:opus/high user · checkpoint claude:opus/high user · polish claude:opus/high user · budget 30000000 default · lanes 4 · factory 0.21.3 · claude 2.1.337

Hypothesis: none

quality: gate_red 0 · worker_gate_red 0 · fix_commits 0 · ci_red_rounds 0 · ci_reruns 0 · findings high=0 medium=0 low=6 fixed=3 parked=0 · decisions 2 decide 1 blocks 2

Pack (build): slice 9373 · prd_sections 8573 · log 3956 · outline 10465 · lookup 1115 · contract 3810 · autonomy 10282 · lane_env 200 · inner_loop 191 · total 47965 · start_context 28409

Compared with:

| run | feature | weighted | slices | per slice | lines changed | per line | comment share | id hits |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 038-20261205-8160 (this run) | 038 | 949431 | 1 | 949431 | 896 | 1060 | 3.0% | 0 |
| 037-20261205-825e | 037 | 2116920 | 1 | 2116920 | 1303 | 1625 | 0.3% | 0 |
| 036-20261205-3070 | 036 | 2153162 | 1 | 2153162 | 1385 | 1555 | 0.9% | 0 |
| 035-20261201-7dde | 035 | 3934606 | 3 | 1311535 | 2719 | 1447 | 1.4% | 0 |
<!-- /factory:numbers -->

**Owner review (2026-12-05):** 2 kept, 0 changed (AD-1, AD-2)
