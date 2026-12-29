---
title: "The leaks scan never sees polish's own fixes"
state: "open"
added: "2026-12-29"
origin: "harvest 2026-12-29"
---

**Seen in PRD-036.** `factory review collect` runs the leaks check on the committed `main...HEAD` before polish starts. Polish's fixes stay uncommitted until the driver commits them after polish returns. Ship does scan again after that commit (`src/closeout.rs:1475`), but it only stores the figures (`set_run_leaks`) and never blocks. So a plan-numbered name or narrating comment that a polish fix adds ships with nothing stopping it.

*(Corrected at harvest 2026-12-29: the retro said polish fixes go unscanned. The ship scan does see them; it just never acts on a hit.)*

**Want.** When ship's scan reports fix hits that collect's scan did not, the driver blocks before the PR, the way the closeout gate blocks on red (PRD-039).
