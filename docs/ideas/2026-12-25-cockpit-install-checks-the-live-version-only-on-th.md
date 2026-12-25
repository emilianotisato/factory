---
title: "cockpit install checks the live version only on the already-installed enabled path"
state: "open"
added: "2026-12-25"
origin: "PRD-041 polish"
retrigger: "the cockpit band shows mod stale after a cockpit install exited 0"
---

`register` in `src/cli/cockpit.rs` compares Claude Code's recorded `version` with `CARGO_PKG_VERSION` only for a user-scope, enabled entry. Three paths still exit 0 without that check (raised by the polish review, local and cross-vendor):

- **Fresh install.** The `None` arm runs `claude plugin install … --scope user` without `claude plugin marketplace update factory` first, and never re-reads the version. When the `factory` marketplace was already added (plugin uninstalled, marketplace kept), Claude may install from an old marketplace snapshot. The hand fix on 2026-12-24 needed `marketplace update` before `update`, which suggests the snapshot is real. Unverified: whether `install` re-reads a directory marketplace.
- **Disabled entry.** A disabled entry at an old version prints the `claude plugin enable` hint and `run /reload-plugins`; following it loads the old cached copy. PRD-041 FR-1 kept the disabled path unchanged on purpose. Cheapest fix: name the stale version in the disabled message, or run the version check first.
- **Same version, new content.** Claude Code caches per version, so a build that changes `mods/cockpit/` without bumping `CARGO_PKG_VERSION` (a local build, possibly `factory upgrade --edge`) never reaches the cache; install says `already installed`.

Shape: after any install or update, re-read `plugin list --json` and compare; tests in `tests/cockpit_install.rs` would need `marketplace update` before `install` in the pinned call lists.
