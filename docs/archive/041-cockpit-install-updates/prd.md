---
number: 041
slug: cockpit-install-updates
title: "cockpit install updates a stale live mod"
type: bugfix
created: 2026-12-25
author: Emiliano Tisato
summary: |
  `factory cockpit install` rewrites the mod folder but leaves Claude Code loading an old cached copy, because it treats "already installed" as done. When Claude's live version differs from factory's, it now runs `claude plugin marketplace update factory` and `claude plugin update factory-cockpit@factory --scope user`, then re-reads the version and fails loudly if it still differs. One FR, one slice. Agreed 2026-12-25.
from_idea: "2026-12-24-factory-cockpit-install-leaves-claude-code-on-a-st"
authorized_tests: ["tests/stubs/claude"]
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-041 — cockpit install updates a stale live mod

Graduates `2026-12-24-factory-cockpit-install-leaves-claude-code-on-a-st`.

## 1. What happens vs what should

**Happens.** `factory cockpit install` rewrites `~/.local/share/factory/mods/cockpit/` to the binary's version, then prints `factory-cockpit@factory: already installed` and exits 0. Claude Code keeps loading its own cached copy. On this machine the cached copy was **0.13.2 from 2026-11-09 until 2026-12-24**, through roughly ten releases. Every "re-run it to upgrade" (the verb's own help text) did nothing to the live mod.

**Should.** After `cockpit install` exits 0, Claude Code's recorded version of `factory-cockpit@factory` at user scope equals the binary's version.

## 2. Root cause

- `register` (`src/cli/cockpit.rs:116-134`) lists plugins and, on a user-scope entry, only prints `already installed` (`:127`). It never compares versions.
- The doc comment on `install` (`src/cli/cockpit.rs:33`) says "Claude Code reads it in place, so a rewrite reaches a session on `/reload-plugins`". **That is false.** Claude Code copies a directory-marketplace plugin into `~/.claude/plugins/cache/<marketplace>/<plugin>/<version>/` and loads that copy. `claude plugin list --json` shows both numbers: `"version": "0.13.2"` (the live copy) next to `"folderVersion": "0.22.1"` (the folder factory wrote).
- The fix found by hand on 2026-12-24 was `claude plugin marketplace update factory`, then `claude plugin update factory-cockpit@factory`. Claude printed `updated from 0.13.2 to 0.22.1 for scope user. Restart to apply changes.`

*(Corrected 2026-12-25: the idea said the mod's stale band "compares against itself". It does not. `mods/cockpit/hooks/register.tsx:48` compares the mod's `MOD_VERSION` with `factory status --json`'s `factory` field, so a 0.13.2 mod under a 0.22 binary shows `mod stale: factory cockpit install, then /reload-plugins`. The band was right; the command it names did not work.)*

## 3. FR-1 — A stale live mod is updated, then verified

**Decision (2026-12-25).** The surface is `install()` (`src/cli/cockpit.rs:34`), which serves both `factory cockpit install` and `factory setup`'s cockpit step (`src/cli/setup.rs:882-883`). In `register`, a user-scope, enabled entry whose `version` differs from `env!("CARGO_PKG_VERSION")` is stale. `tests/cockpit_mod.rs::the_mod_carries_the_crates_version` already pins the mod's version to the crate's. For a stale entry:

1. Run `claude plugin marketplace update factory`.
2. Run `claude plugin update factory-cockpit@factory --scope user`.
3. Run `claude plugin list --json` again.
   - If the entry's `version` now equals the crate's, print `factory-cockpit@factory: updated <old> → <new>`, where `<old>` is `unknown` when the entry had no `version`. `install()` then prints the last line `restart open Claude Code sessions to load it`, Claude's own advice, in place of `run /reload-plugins in open sessions`. `register` returns which of the three outcomes happened (not on PATH, ready, updated) instead of a `bool`, because `install()` prints the last line (`:40-43`).
   - If it still differs, `install()` exits non-zero with `factory-cockpit@factory is still <v> after update, want <crate>`, followed by the two commands to run by hand.

A matching version keeps today's `already installed` path and its `run /reload-plugins in open sessions` last line. The disabled path (`:123-126`) is unchanged. The doc comment at `:33` is rewritten to say what is true: Claude Code loads a cached copy per version, so an upgrade needs `claude plugin update`.

**Accepted cost.** Three more `claude` calls (`marketplace update`, `update`, a second `list --json`), and only when the versions differ. An entry with no `version` field counts as stale and goes through the update. Comparing with `folderVersion` instead lost: the crate version is what the binary just wrote, and `folderVersion` is a field Claude Code may rename.

**Premise, checked 2026-12-24.** Right after `claude plugin update`, with no restart, `claude plugin list --json` already reported `"version": "0.22.1"` and the new `installPath`. So the re-check in step 3 sees the update. A restart is needed only for a running session to load the new copy.

**Acceptance.** Tests live in `tests/cockpit_install.rs`.
- With the stub reporting an installed user-scope entry at `0.13.2`, the install issues `marketplace update factory`, `update factory-cockpit@factory --scope user` and a second `list --json`, in that order. It prints `updated 0.13.2 → <crate>`, and its last line is `restart open Claude Code sessions to load it`.
- The stub's `update` exits 0 and leaves the version where it was when `plugins.json` holds `"stuck": true`. Under that seed, the install exits non-zero, and stderr names both commands. A non-zero exit from the stub would hit `claude()`'s own error first (`src/cli/cockpit.rs:166-170`), which names neither command, so the stub must not fail here.
- With a matching version, the calls are exactly today's `[marketplace list, list]`.

## 4. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI, `factory cockpit install`.
**Harness**: gate-only. The real bug lives in Claude Code's cache, which the gate cannot touch without rewriting the owner's own Claude config. So the proof is the stub's recorded argv. The real check is one owner command after the release, `claude plugin list --json`, showing `version` equal to `folderVersion`. The `claude` stub (`tests/stubs/claude`, its `plugin()` handler) answers every `claude plugin …` call from `plugins.json` and records it, as `tests/cockpit_install.rs` already uses it.
**Seed state**: `plugins.json` in the stub dir, written per test.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `a_stale_live_mod_is_updated_and_verified`, `an_update_that_does_not_move_the_version_fails_loudly` and `install_writes_the_marketplace_once_and_rewrites_the_mod` (the matching-version path, unchanged) | test transcript: the recorded `claude plugin` argv lists and stdout lines | no |

No row is human, so there is no `qa-guide.md`.

## 5. Slices

One slice, because a `factory` run builds it: stub answers for the update calls, then the stale-entry update and its re-check in `register`. One branch (`feat/cockpit-install-updates`), one PR, one commit, Prove at the final checkpoint. No QA row is human, so there is no `qa-guide.md`.

## 6. Non-goals

- **Not handled: `factory upgrade` refreshing the cockpit by itself.** Accepted 2026-12-25 (owner): the old process would install the old binary's mod, so it needs an exec of the new binary and tests for both install paths. Revisit if the mod lags behind a release again after this ships.
- **The mod's stale-band text** (`mods/cockpit/hooks/register.tsx:10`, `then /reload-plugins`) stays. Whether `/reload-plugins` picks up a new cache version is unverified, and the install's own last line now names the restart.
- **Project-scope entries** are untouched: `register` installs at user scope over a project-scope entry, as `install_refuses_a_factory_marketplace_from_elsewhere_and_installs_over_project_scope` pins.

## 7. Verification notes

Checked against `main` at bd80540 (plus the idea commit be17016), 2026-12-25. **Re-verify at slice entry.**

- Adversarial pass 2026-12-25 (`factory review second`, claude:opus): 12 findings. Taken:
  - the `factory setup` caller;
  - the call count;
  - the last line printed by `install()`, not `register`;
  - the stuck-update seed;
  - `<old>` with no version;
  - the test file;
  - the last-line acceptance;
  - the off-surface proof;
  - two line refs.

  The unverified-premise finding was already settled by the 2026-12-24 manual run (see FR-1). No authorized test was missing.
- `src/cli/setup.rs:882-883` — `factory setup` calls `install()`; `tests/setup.rs:111` answers "n", so no setup test changes.
- `src/cli/cockpit.rs:14-16` — `MARKETPLACE = "factory"`, `PLUGIN = "factory-cockpit@factory"`, and `INSTALL` (argv for `plugin install … --scope user`).
- `src/cli/cockpit.rs:86-136` — `register`: marketplace list/add (`:87-115`), then plugin list (`:116-122`), disabled (`:123-126`), already installed (`:127`), install (`:128-133`).
- `src/cli/cockpit.rs:149-172` — `claude()` returns `None` when `claude` is not on PATH, and errors on a non-zero exit with the first stderr line.
- `tests/stubs/claude:841-864` — `plugin()`:
  - It answers `marketplace list`, `list`, `marketplace add` and `install`, and nothing else (exit 64).
  - `install` records `version: '0.0.0'` (`:858`). The new tests need it to report a real version, plus answers for `marketplace update` and `update`.
- `tests/cockpit_install.rs:108-160` — `install_writes_the_marketplace_once_and_rewrites_the_mod`: its second install expects exactly `[marketplace list, list]` (`:155`). With the stub's `install` still at `0.0.0`, FR-1 would see a stale entry and add update calls. So the stub's `install` must record the folder's real version, `<marketplace path>/cockpit/.claude-plugin/plugin.json`, for this test to stay as it is.
- `claude plugin list --json` (Claude Code, 2026-12-24) entry fields: `id`, `version`, `scope`, `enabled`, `installPath`, `readFromFolder`, `folderVersion`, `installedAt`, `lastUpdated`, `projectEnabled`.
- `claude plugin update --help`: `<plugin>`, `-s/--scope <user|project|local|managed>`, `--json`, `-y`. A directory marketplace declares no command, so no `-y` is needed.
- `mods/cockpit/hooks/register.tsx:5`, `:10`, `:48` — `MOD_VERSION`, the `STALE` text, and the version comparison.
