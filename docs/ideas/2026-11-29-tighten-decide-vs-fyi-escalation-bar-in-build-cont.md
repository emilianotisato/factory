---
title: "Tighten decide-vs-fyi escalation bar in build contract to eliminate review rubber-stamping"
state: "open"
added: "2026-11-29"
origin: "reflect 2026-11-29"
---

Empirical scar (`review_signal`, score 230 in `factory`, and recurring across client repos in `factory learn --all-repos --all`): `213/230` (`93%`) of `decide`-flagged ADs in `factory` were kept unchanged during `/deliver` review interviews.

Tighten the build/polish contract (`assets/contract-build.md` and skill guidance) so `decide` is reserved strictly for external contracts, CLI/schema/format choices, security boundaries, or hard-to-undo architecture, while routine internal implementation choices default to `fyi`. Pair with a deterministic check or cap if noise persists.
