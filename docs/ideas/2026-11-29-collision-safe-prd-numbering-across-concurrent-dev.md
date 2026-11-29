---
title: "Collision-safe PRD numbering across concurrent developers"
state: "open"
added: "2026-11-29"
origin: "owner"
retrigger: "when two developers allocate the same PRD number on unmerged branches"
---

`factory docs new` allocates `{NNN}` by scanning local `docs/features/`, `docs/archive/`, and `.git/docs-next-number`. When two developers run `factory docs new` concurrently on separate machines before either merges to `main`, both can claim the same `{NNN}` and collide at merge time.

Options to explore when retriggered:
- Scan fetched remote branches / open PRs (`git ls-remote` / `gh pr list`) during `factory docs new` to skip numbers already claimed on open branches.
- Add a clean `factory docs renumber <old> <new>` helper for resolving a collision mechanically when one slips through offline.
