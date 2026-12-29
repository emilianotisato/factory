---
title: "Polish: wait mechanism for a background collect, dead second-batch clause, wider drive hazards"
state: "open"
added: "2026-12-29"
origin: "PRD-042 polish"
---

Three things the PRD-042 polish review raised that its settled FRs did not cover. Each is a genuine choice, not a forced fix.

1. **Waiting on a background collect, headless.** `skills/polish/SKILL.md` §1 now starts the review batch only when the plan is known, which on the attended or `collect failed` path is the background collect's exit. The skill forbids polling and sleeping, and background work gets at most a 10-minute grace after a turn ends. It never says how a headless worker waits for that collect. Today the collect writes `collect.md` in one go at the end (`src/collect.rs:469`), so no partial plan exists to start from. Options: a foreground Bash call with a 600 s timeout, a Monitor until-loop, or a collect that writes the `## Plan` part first so the batch can start before the second-opinion passes finish.
2. **A dead clause.** Because of (1), FR-2's "when a collect that is still running ends up owing them, they run as a second foreground batch" can never fire. The same goes for "the background collect" in §1's list of things running beside `/ux`. Option 3 of (1) would bring both back to life. Otherwise drop them in a PRD that amends FR-2.
3. **Wider drive hazards.** FR-1 names two hazards: a database write, and an edit to sources the build reads. A test run that rebuilds the served bundle or binary (`vite build`, `cargo test` rebuilding a CLI the harness drives), or one that flushes a shared Redis, cache or queue, is not named in either. FR-1 settled the wording (OPEN-1), so widening it is the owner's call. Also open: a cap on the post-fix UX re-drive. Each re-fix "inside the same Fix item" owes another re-drive, and nothing says when to stop.
