---
title: "Learn sync: transactional Cursor repair and surfaced repo errors"
state: "open"
added: "2026-11-28"
origin: "PRD-032 polish"
---

**Chose:** park for a follow-up PR.
**Over:** patching inline in polish without tests.
**Because:** Second opinion found `delete_worker_tool_calls` commits before reinsert (permanent telemetry loss on failure) and `sync` swallows per-repo errors so one bad `log.jsonl` row skips the rest of the repo silently.
**Applies when:** extending `factory learn sync` or touching Cursor repair again.
