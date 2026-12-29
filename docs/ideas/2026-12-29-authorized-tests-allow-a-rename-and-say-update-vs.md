---
title: "authorized_tests: allow a rename, and say update vs delete"
state: "open"
added: "2026-12-29"
origin: "harvest 2026-12-29"
---

**Seen in 3 retros (PRD-038, 039, 042).**
- `path::test_name` authorizes edits inside one function. Renaming its `fn` line moves the hunk outside, so testguard flags it. Tests ship with names that state the opposite of what they assert: `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` (038) and `polish_starts_ux_first_and_holds_tests` (042).
- The list cannot say whether prune may delete a listed test (039).
- No dry run tells a polish worker which test edits will be flagged, so workers add a new test instead of strengthening one (039).

**Want.**
- `authorized_tests` accepts `path::old -> new`.
- An entry can be marked deletable.
- `factory docs testguard --check` previews what landing will flag.
