---
title: "A Resets-in quota reset is anchored to parse time, not the error's time"
state: "open"
added: "2026-12-30"
origin: "PRD-047 polish"
---

Found by both the local review and the cross-vendor second opinion of PRD-047 (medium, independent agreement).

PRD-047 FR-4 step 3 turns agy's "Resets in 81h11m42s" into `resets_at = clock::unix_now() + secs` inside `detect_rate_limit` (`src/stream.rs`, `resets_in_secs`). The live exit path (`src/worker.rs`, parsed right at exit) is right. Two callers re-parse old streams from disk and get a later reset each time:

- `settle_orphans` (`src/scheduler.rs:1645`, then `settle_limited` at `:1713`): a driver restarted 48 hours after the quota error pauses until restart plus 81 hours, 48 hours past the real reset.
- `factory status` (`src/cli/status.rs:662-665`, `last_rate_limit`): every call shows a reset about 81 hours away, even after it passed.

Today's behaviour is safe to ship (a pause too long, never too short; the owner can resume), which is why it was parked, not fixed.

Options: (a) `summary_from_disk` shifts a message-derived reset by `mtime - now` (needs `RateLimit` to know its reset was guessed: a flag or a separate field); (b) the driver stores the computed reset once at exit (event or column) and orphan settle reads that; (c) agy event timestamps, if a future agy stream carries them. (b) is the robust one. The PRD acceptance pins `detect_rate_limit(msg, None)` to now plus the duration, so the anchor belongs to the caller, not the parser.
