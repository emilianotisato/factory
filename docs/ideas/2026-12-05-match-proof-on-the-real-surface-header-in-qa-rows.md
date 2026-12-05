---
title: "Match Proof on the real surface header in qa_rows or rename scaffold header"
state: "open"
added: "2026-12-05"
origin: "PRD-036 polish"
---

`src/pack.rs:1087-1089` resolves the QA-plan Proof column by exact header match (`*c == "Proof"`), as specified by PRD-036 §3. However, the PRD template (`assets/docs/prd.scaffold.md:43`) and recent PRDs (`034`, `035`, `036`, `037`) use `| FR | Proof on the real surface | Evidence | Human? |`.

Because of that mismatch, any feature created with `factory docs new` gets `proof = None` on every `QaRow`, silently skipping `missing_named_tests` unless the author renames the header to `Proof`.

Options for the owner:
1. Match the Proof column header when its first word is `Proof` (e.g. `Proof` or `Proof on the real surface`), updating `qa_rows_captures_only_exact_proof_header` and checking whether existing fixtures (`tests/checkpoint_send_back.rs:137`, `tests/harness/mod.rs:341`) stay green (their prose `run step N in the fixture` cells have no test-shaped tokens).
2. Rename the column header in `assets/docs/prd.scaffold.md:43` (and new PRDs) from `Proof on the real surface` to `Proof`.
