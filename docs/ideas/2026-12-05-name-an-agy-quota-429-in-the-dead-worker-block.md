---
title: "Name an agy quota 429 in the dead-worker block"
state: "open"
added: "2026-12-05"
origin: "PRD-038 deliver"
---

A Gemini (agy) worker that hits its quota exits with `AGY_ERROR {... "error_code":429, "status":"RESOURCE_EXHAUSTED" ...}` on stderr and `status: ERROR` in its result. `src/quota.rs` only recognizes Claude's `api_error_status 429`, so the driver records a plain dead worker, respawns once (which also dies in ~2 s), and opens "Two workers died on slice NN" with no cause.

A pause would not help when the reset is days away (81 h on PRD-038, 2026-12-05). The win is the block body naming the cause and reset ("agy quota exhausted, resets in 81h — switch providers with `factory setup workers`"), and skipping the doomed respawn.
