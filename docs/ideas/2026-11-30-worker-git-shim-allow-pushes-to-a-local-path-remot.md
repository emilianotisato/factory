---
title: "Worker git shim: allow pushes to a local-path remote"
state: "open"
added: "2026-11-30"
origin: "harvest 2026-11-30"
---

**What happened.** In PRD-033 every lane ran into 3 unrelated red tests under a full `cargo test`. These were `commit::tests::resolve_base_ref_*` and `docs::preflight::tests::default_branch_reads_origin_main_when_local_main_is_gone`. Their fixtures run `git push -q origin main` into a temp bare repo. The worker `git` shim (`ensure_shims`, `src/worker.rs`) refuses every `git push` that goes through `PATH`, so builders and polish fell back to hand-picked `cargo test --lib pack::` / `--test learn`. The retro asked for a "scoped gate tier for workers". That request goes away if the shim stops blocking pushes that cannot leave the machine.

**What it should do.** The shim lets a push through when its target resolves to a local filesystem path (a bare path, a `file://` URL, or a remote whose url is one). It still refuses network remotes. `push_off_env` already rewrites network prefixes to `factory-no-push://`, so network pushes stay doubly blocked.

**Why the binary, not the tests.** The shim is written into each run's folder at run start. It is never seeded into a repo, so one binary fix reaches every project after `factory upgrade`. Fixing the fixtures here would leave every other project whose tests push to a temp remote with the same red.

**Watch.** A local path could be the lane's own repo or the main checkout's `.git`. Decide whether a push into the run's own repository stays refused, since the driver owns that branch.
