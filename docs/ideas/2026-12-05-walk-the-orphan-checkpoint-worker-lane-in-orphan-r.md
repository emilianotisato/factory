---
title: "Walk the orphan checkpoint worker lane in orphan_record_holds"
state: "open"
added: "2026-12-05"
origin: "PRD-036 polish"
---

`src/checkpoint.rs:1776-1780` (`orphan_record_holds`) walks `run.state().repo` (the main repo) as specified by PRD-036 §2 and §3.

If the owner answers option 2 on a missing-test block ("the test should exist, next checkpoint worker may add it"), the checkpoint worker adds the test file in its lane and records `CP-n`, and the driver crashes before landing that lane, resuming walks `main` (which does not yet hold the worker's unlanded test file). `orphan_record_holds` returns `false`, opens another missing-test block, and `settle_checkpoint_orphan` discards the worker's lane.

Recon:
- Caller `settle_checkpoint_orphan` (`src/scheduler.rs:1733-1743`) already has `w.lane`, so the lane directory is available if `orphan_record_holds` accepts the lane path (falling back to `run.state().repo` if the lane directory no longer exists).
- Matches the live path's rationale in PRD-036 §2 ("so a test file it added and has not landed yet counts").
