# Retro — PRD-041

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | one slice, green each run | nothing | keep |
| Checkpoints (full gate) | one run, about 3 min | nothing | keep: a one-slice bugfix gives it nothing to catch, and it is cheap here |
| Prove, at checkpoints | three tests plus a stub-driven install | nothing new; it confirmed the stub argv the tests already pin | keep |
| Polish — local review | one forked `code-review` at high | the `factory setup` abort (medium, real), a misleading doc comment, a stub comment claiming state it never writes, a test that skipped its call assertion | keep |
| Polish — security pass | skipped | n/a: the new `claude` argv is constant and nothing is built from input | keep the skip rule |
| Polish — UX pass | skipped | n/a: the surface is CLI text, there is no `verify-*` harness, and `mods/cockpit` did not change | keep the skip rule |
| Polish — second opinion (claude:opus) | one pass, 82 s | the same `factory setup` abort on its own, plus two edge gaps worth parking | keep |
| prune | one consolidation | the unversioned-entry test duplicated the stale test's setup; merged into one table, coverage kept | keep |
| Full gate after fixes | one run, about 3 min | nothing | keep |

The one real defect, the setup abort, was caught twice in polish and missed by the slice. The slice's own text says the still-stale `Err` lets "both callers already treat it as a failure". That is true for `factory cockpit install`, and false for setup, which propagates it with `?`.

## Where I guessed

- **Slice-01 § "The trap"** said that keeping `install`'s signature was enough for setup to behave as before. It never said what setup should do with the new `Err`. I made setup catch it, print it, mark the run failed and carry on (AD-1, fyi). The other option was `Ok(1)` for the stuck case only.
- **Contract § review collect / second-opinion config**: the second opinion ran on `claude:opus`, the same vendor as the local review. The skill says cross-vendor is the point. I counted it as a counted pass, as the collected plan did, and weighted the agreement on the setup abort lower than a cross-vendor match would earn.

## What I wished existed

A seam for driving `factory setup`'s cockpit step under a stub `claude`. `run_with` runs in-process with the process `PATH` and data dir, and a subprocess with piped stdin is refused as not a TTY. So the setup fix ships with no regression test. Either `Env.path` reaching `cockpit::claude`, or a test-only TTY override for the subprocess, would close that gap.

## Project friction → `/gate audit`

None with evidence. The gate cost about 3 min a run and caught nothing in this feature, but a one-FR bugfix is no evidence against any tier.

## Framework friction → factory

- **`/slice` recon on callers.** The slice named the second caller of `install()` and then asserted its behaviour without reading the `?` at `src/cli/setup.rs:883`. The slicing skill could require that each named caller's error handling is quoted, not summarised, when a slice adds a new `Err` to a shared function.
- **`[review]` config.** The second opinion resolved to `claude:opus`. `/polish` § 1 says cross-vendor is the entire point. Either `factory review collect` should flag a same-vendor second opinion in its `second opinion:` line, or the setting should say why it is same-vendor.

The leaks check had nothing to catch: no added comment or name points at the plan.

## Score

4. One FR, one slice, green throughout. Polish found one real defect the slice's recon had waved through, and fixed it, but the fix ships without a regression test because setup has no seam to stub `claude`.
