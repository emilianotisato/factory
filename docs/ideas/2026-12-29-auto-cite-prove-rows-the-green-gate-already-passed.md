---
title: "Auto-cite Prove rows the green gate already passed"
state: "open"
added: "2026-12-29"
origin: "harvest 2026-12-29"
---

**Seen in 3 retros (PRD-038, 040, 042).** On gate-only PRDs, every Prove row is `run cargo test <name>`. The checkpoint's green gate had already run each one. The worker then hand-writes a citation file per row (`assets/contract-checkpoint.md:9`), which adds time and no signal.

**Want.** When step 1 left the tree unchanged and a handed `run` row names a test the green gate log shows passing, the driver writes that row's citation file itself. The worker only drives the rows that are left. Mutation probes (`red if:`) stay the builder's job.
