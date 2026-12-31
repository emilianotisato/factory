---
title: "Worker wall-clock minutes count driver downtime on a late settle"
state: "open"
added: "2026-12-30"
origin: "PRD-047 polish"
---

Found by both the local review and the cross-vendor second opinion of PRD-047 (medium, independent agreement).

PRD-047 FR-1 made worker minutes wall clock: `report::worker_ms` (`src/cli/report.rs:544`) reads `ended_at - started_at`, used by `build_minutes`/`polish_minutes` and the retro role table (`src/retro.rs:110`), and FR-5 now copies those into the `retros` row each time the branch is sent upstream. But `ended_at` is not the worker's exit: every `finish_worker` caller stamps `clock::now_rfc3339()` at settle time (`src/scheduler.rs:1908`, `src/checkpoint.rs:1620`, `src/closeout.rs:3018`). Two paths settle late:

- `settle_orphans` (`src/scheduler.rs:1605`, re-reads the stream at `:1645`) and `closeout::settle_orphan`: a worker that exited while the driver was down gets `ended_at` = the next driver's start. A polish killed at 19:11 and resumed at 09:00 reads about 829 min.
- `land_slice` returning `Landed::Waiting` on a dirty main tree (`src/scheduler.rs:1113`): settle waits for the owner.

PRD §13 assumed `ended_at` is "the driver's clock at exit"; that holds only when the live driver settles at once.

Options: (a) record the exit time when the driver first sees the process end (a new column or event); (b) cap wall clock at the stream file's mtime (no schema change); (c) cap at `started_at` plus the stream's last event. (b) is cheapest. Measure first: count workers whose `ended_at` is more than N minutes past their stream's mtime.
