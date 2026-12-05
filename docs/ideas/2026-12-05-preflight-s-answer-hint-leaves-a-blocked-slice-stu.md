---
title: "Preflight's answer hint leaves a blocked slice stuck"
state: "open"
added: "2026-12-05"
origin: "PRD-038 deliver"
---

With a run stopped and a slice `blocked`, `factory run NNN` preflight refuses with "open blocker(s): BLOCK-n — answer each in the log (`factory docs log add NNN --kind answer --ref BLOCK-n`)" (`src/docs/preflight.rs:313`). Following that advice records the answer but leaves the slice `blocked` in `state.toml`. The next `factory run NNN` starts, prints "nothing ready", and parks at waiting-owner with `open: none`: there is nothing left to answer. Doctor then warns W-BLOCKED-NO-ENTRY.

Seen on PRD-038 (2026-12-05): unstuck only by stopping the run, then `factory docs set 038 slices.1.status=building`, a commit, and a third `factory run`.

Fix direction: either the preflight hint points at a command that also flips the slice (as `factory answer` does on a live run), or the run start treats a blocked slice whose every block is answered as resumable.
