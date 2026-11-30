---
title: "factory upgrade runs doctor across known repos"
state: "open"
added: "2026-11-30"
origin: "harvest 2026-11-30"
---

**What happened.** At the 2026-11-30 harvest the owner asked how a fix to something factory seeds into a repo reaches every repo: the skills (`factory skills update`), the docs pre-commit hook (`factory docs hook`), and `project.toml` knobs. `factory docs doctor` already reports stale skills and drift, but only in the repo it runs in, and only when someone remembers to run it. `factory upgrade` does not call it.

**What it should do.**
- `factory upgrade` ends by running doctor over every repo it knows about. `factory learn --all-repos` already keeps that list. It prints one line per stale repo with the one command that fixes it, and changes nothing on its own.
- Doctor checks the seeded pre-commit hook against the one the current binary would install, as it does for skills.
- Optional: a `factory doctor --all-repos` that runs the same check on demand.

**Not in scope.** Things the binary writes at run time, like the worker git shim in the run folder, need none of this. Upgrading the binary updates them.
