# Retro — PRD-033

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | moderate per slice | slice-02: unrelated git-push fixture reds in full `cargo test`; targeted lib/integration tests green | tune |
| Checkpoints (full gate) | one full gate pass | mutation red on omission notice before CP-1; restored green | keep |
| Prove, at checkpoints | low | nothing beyond gate | keep |
| Polish — local review | low | `(+N more)` undercount vs capped refs; weak integration assertions | keep |
| Polish — security pass | skipped | — | cut (no sensitive surface this diff) |
| Polish — UX pass | skipped | — | cut (terminal CLI only, no visual harness) |
| Polish — second opinion (claude:opus) | moderate; two passes | aligned with local triage on test gaps; two PRD-settled items rejected on verify | keep |
| prune | minimal | nothing to prune in scoped tests | keep |
| Worker git shim vs full `cargo test` | recurring tax in lane | three unrelated reds unless suite is scoped | tune |

**A "cut" or "tune" names what the step failed to catch.** A step that caught a real defect is never "cut" on cost alone — say "tune", and how.

## Where I guessed

Nothing material. PRD §3 and §4 settled tail notice scope and basename-only repo labels; polish verified second-opinion claims against those sections before fix vs rebut vs park.

## What I wished existed

A lane-local gate profile that runs the same checks as `docs/project.toml` gate minus tests known to call `git push` through the worker shim, so polish could run one command instead of hand-picking `cargo test --lib pack::` and `--test learn`.

## Project friction → `/gate audit`

Full `cargo test` in worker lanes: high cost, catches nothing on this branch when the reds are pre-existing shim interaction. Evidence: log notes on slices 01–02 and identical failure class at polish time. Tune with an optional scoped gate tier for builder/polish workers, not by dropping the real gate at checkpoints.

## Framework friction → factory

`/polish` second opinion correctly surfaced a misleading omitted-line total, but PRD §3 step 2 defines K only inside the last `max_lines` window — triage needed the PRD in context to avoid "fixing" spec-compliant behavior.

No leaks miss: plan-id discipline held; verdict `clean`.

## Score

4/5 — slices and checkpoint were solid; polish cost was mostly cross-checking settled spec against well-founded low findings and tightening tests, not rework.