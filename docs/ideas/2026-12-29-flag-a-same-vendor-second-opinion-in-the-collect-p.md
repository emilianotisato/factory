---
title: "Flag a same-vendor second opinion in the collect plan"
state: "open"
added: "2026-12-29"
origin: "harvest 2026-12-29"
---

**Seen in 5 retros (PRD-038 to PRD-042).** `[review]` resolved to `claude:opus` while the builders and the local review ran on Claude. `/polish` §1–§2 weigh "independent agreement" up because the second opinion is cross-vendor (`skills/_shared/models.md:26`). Every polish worker had to notice by hand that the premise was false. Some still counted 4-of-5 agreement as signal.

**Want.** `factory review collect` compares the second-opinion provider with the worker provider. When they share a vendor, the plan's `second opinion:` line says `same vendor as the builder`. Polish §2 then says that agreement on such a pass is not weighted up.
