---
title: "Lanes run an installed binary older than the skill text they read"
state: "open"
added: "2026-12-29"
origin: "harvest 2026-12-29"
---

**Seen in 2 retros (PRD-037 `--full`, PRD-039 `--run`), in this repo.** A PRD that adds a CLI flag also ships skill text that tells polish to use it. The lane runs the installed `factory`, which rejects the flag ("unexpected argument"). The worker improvises a fallback.

**Want.** The pack names the command the running binary accepts. A dogfooding run (repo == factory checkout) could also put the lane's own `target/` build first on the worker PATH. Either way, no worker should hit an unknown flag from skill text on its own branch.
