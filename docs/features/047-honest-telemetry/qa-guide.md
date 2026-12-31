# QA guide — PRD-047 Telemetry that counts what ran

One check, about 3 minutes, at review. It comes from the only Human row in [`prd.md`](prd.md) § 10 QA plan. Everything else is proven below the CLI by named tests at the checkpoints.

## 1. #59's polish reads its wall clock (FR-1) — matters most, ~3 min

The run `138-20261212-ed30` belongs to another repo, and its store is yours (`~/.local/share/factory/factory.db`). An unattended build cannot reach it, which is why this row is yours.

1. On this branch, from the repo root: `cargo run -- report 138-20261212-ed30`. Use `cargo run`: the installed `factory` binary does not have the change until it is released.
2. Find the `polish_minutes:` line.

**Expected:** `polish_minutes: 17.50`. Before this PRD it read `0.28`. The 17.50 is that polish worker's stored `started_at` 18:53:39Z to `ended_at` 19:11:09Z (prd §4 Acceptance), not the provider's `duration_ms` of 16,815.

**If it reads 0.28:** the report still sums `duration_ms`, so slice 01's task 2 did not land on this path. **If it reads anything else:** compare it with that row's `ended_at - started_at` in the store before calling it wrong.

Tokens for this run do not move here until `factory report 138-20261212-ed30 --recount` is run (prd §2). That is not part of this check.
