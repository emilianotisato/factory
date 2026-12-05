---
title: "Prevent accepted_only from misattributing same-turn worker BLOCK plus CP record as owner-written"
state: "open"
added: "2026-12-05"
origin: "PRD-036 polish"
---

`src/checkpoint.rs:1871-1892` (`accepted_only`) assumes any `CP-n` record positioned after a checkpoint's last `BLOCK` and before that block's `Answer` (`!(r < b || answer.is_some_and(|a| r > a))`) was written by the owner, and keeps it.

PRD-036 polish closed this bypass for `missing_named_tests` by checking `fresh && !missing_tests.is_empty()` before the worker-block branch in `checkpoint::run` (`src/checkpoint.rs:392`), so the driver appends a new block after `CP-n`. However, for `unproven_rows` or missing `covers`, a checkpoint worker that appends a `BLOCK` and then `CP-n` in the same turn still hits `open_checkpoint_blocks` first, emits `CheckpointBlocked` for the worker's block, and once the owner answers that block `accepted_only` treats the worker's `CP-n` as an owner record and skips re-verification.

Recon:
- `src/checkpoint.rs:392-450` (live worker-block vs fresh-record ordering) and `src/checkpoint.rs:1836-1897` (`accepted_only`).
- Fixing generally requires tracking refused worker `CP-n` IDs (or emitting the checkpoint's last log index/record count on `CheckpointBlocked`) rather than inferring owner authorship solely from `r > b`.
