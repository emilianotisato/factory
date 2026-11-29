---
title: "factory learn: disambiguate single-repo labels when basenames collide"
state: "open"
added: "2026-11-29"
origin: "PRD-033 polish"
---

**Chose:** defer — PRD settled on `Path::file_name()` for single-repo scars and unharvested footer entries.

**Over:** parent path segment or shortened absolute path.

**Because:** `factory learn --all-repos` can scan two trees both named `api` under different parents; plain-text lines stay identical except for multi-repo `(N repos)` scars.

**Recon:** `src/cli/learn.rs` `repo_basename` / `repo_label`; §4 FR-2 decision 2026-11-29.
