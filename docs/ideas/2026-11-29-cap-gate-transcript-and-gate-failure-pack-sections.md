---
title: "Cap gate_transcript and gate_failure pack sections by char budget and line length"
state: "open"
added: "2026-11-29"
origin: "reflect 2026-11-29"
---

Empirical scar (`pack_or_telemetry_anomaly`, score 420 across `prokeycloud` and `cody-agent`): 140 checkpoint workers exceeded 50,000 chars in `gate_transcript` alone (median 128k in `prokeycloud`, max 166k — ~41k input tokens per checkpoint).

Real inspection (`089-20261127-b934/gates/8-3.log`) shows `tail(&log_text, TAIL_LINES)` in `src/pack.rs` caps line count only, not character count or single-line length, so passing Prettier `(unchanged)` lines and a single 78 KB passing Pest mutation JSON line flood already-green checkpoint packs.

Add a hard character budget (and per-line truncation) to `gate_transcript` (and `gate_failure`) in `src/pack.rs`; the full log path is already cited in the section header when a worker needs to inspect details.
