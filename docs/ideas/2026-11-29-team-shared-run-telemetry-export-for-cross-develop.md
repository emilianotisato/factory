---
title: "Team-shared run telemetry export for cross-developer factory learn"
state: "open"
added: "2026-11-29"
origin: "owner"
retrigger: "when /reflect on a team repo misses gate-red, pack-bloat, or finding scars from teammates' runs"
---

`factory learn sync` already indexes every teammate's committed `log.jsonl` and `retro.md` (`review_signal`, `block_repeat`, `retro_tune_cluster`), but raw `runs`, `workers`, `gates`, and `findings` rows stay inside each developer's local `~/.local/share/factory/factory.db`.

Options to explore when retriggered:
- Emit a compact, privacy-safe summary record per shipped feature (e.g. gate red counts/classes, pack section peaks, structured findings counts — no prompts, paths, or tokens/costs unless opted in) that rides in the feature folder and is ingested by `factory learn sync`.
- Or provide an optional `factory learn export/import` JSONL snapshot for syncing metrics across a team without committing anything to the repo.
