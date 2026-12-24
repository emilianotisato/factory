---
title: "factory cockpit install leaves Claude Code on a stale cached mod"
state: "open"
added: "2026-12-24"
origin: "owner"
priority: "high"
---

`factory cockpit install` rewrites the mod under `~/.local/share/factory/mods/cockpit/` (0.22.1 on 2026-12-24), then prints `factory-cockpit@factory: already installed`. Claude Code kept loading its plugin-cache copy at `~/.claude/plugins/cache/factory/factory-cockpit/0.13.2/`, per `installed_plugins.json`, from 2026-11-09 until 2026-12-24. So every "re-run it to upgrade" left the live mod at 0.13.2. The mod's own stale-version band can't catch this either, because the stale copy compares against itself.

Fix found by hand: `claude plugin marketplace update factory` then `claude plugin update factory-cockpit@factory`. That moved it to 0.22.1 ("Restart to apply changes").

Shape: when the plugin is already installed, `cockpit install` runs both commands, then reads `installed_plugins.json` and fails loudly if the recorded version is not the crate's.
