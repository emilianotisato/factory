# Slice 01 — Stale live mod is updated, then verified

**Source**: [`prd.md`](prd.md) → §2 root cause, §3 FR-1, §4 QA plan. **Depends on**: — (the only slice)
**Created**: 2026-12-25

**Progress**: Updated `tests/stubs/claude` (`plugin()`) to record the marketplace folder's `plugin.json` version on `install`, accept `marketplace update`, and advance the entry's version on `update` unless `stuck: true`; updated `src/cli/cockpit.rs` (`register` returns `Outcome::{NoClaude, Ready, Updated}`, stale or unversioned user-scope entries run `marketplace update`, `update --scope user`, and re-list to verify or fail loudly with both commands, and updated the `install` doc comment); added `a_stale_live_mod_is_updated_and_verified`, `an_update_that_does_not_move_the_version_fails_loudly`, and `an_entry_without_a_version_is_treated_as_stale` in `tests/cockpit_install.rs`. red if: `install_writes_the_marketplace_once_and_rewrites_the_mod` — red, reverted; red if: `a_stale_live_mod_is_updated_and_verified` — red, reverted. Inner loop: 1 run, 0 red, 3.2 min — caught: nothing. No deviations.
FR-1 evidence: cp-1/FR-1/cockpit-install-drive.txt, cp-1/FR-1/cargo-test-cockpit_install.txt, cp-1/FR-1/checks.txt, cp-1/FR-1/drive.sh

**Slice**: Today `factory cockpit install` stops at "already installed" while Claude Code keeps loading an old cached copy of the mod. After this slice, an installed user-scope entry whose version differs from the crate's is updated through Claude's own CLI. The version is then re-read, and the command fails loudly when it did not move. Nothing else about install changes.

## Current code / environment

- **`install`**: `src/cli/cockpit.rs:34-55`. It writes the marketplace, then `register(dir, out)?` returns `bool`. `true` prints `run /reload-plugins in open sessions` (`:41`) and returns 0. `false` prints the manual commands and returns 1. The doc comment at `:33` claims Claude Code "reads it in place", which is false (prd §2). Rewrite it.
- **`register`**: `src/cli/cockpit.rs:86-136`:
  - the plugin list is read at `:116-119`, and the user-scope entry is found at `:120-122`;
  - `enabled == false` prints the enable hint (`:123-126`);
  - any other entry prints `already installed` (`:127`);
  - with no entry, `INSTALL` runs (`:128-133`).
- **Two callers**: `factory cockpit install` (`:24-27`) and `factory setup` (`src/cli/setup.rs:882-883`), which treats any non-zero return as failed. `tests/setup.rs:111` answers "n", so no setup test changes.
- **`claude()`**: `src/cli/cockpit.rs:149-172`. A non-zero exit becomes `Err("claude … : <status>: <first stderr line>")`. A stuck update must therefore be detected by re-listing, not by an exit code (prd §3 Acceptance).
- **Version to compare**: `env!("CARGO_PKG_VERSION")`. `tests/cockpit_mod.rs:19` `the_mod_carries_the_crates_version` pins the mod's `plugin.json` to it.
- **Real CLI, checked 2026-12-24**:
  - `claude plugin update <plugin> [-s|--scope user]` exists.
  - `claude plugin list --json` entries carry `id`, `version`, `scope`, `enabled`, `folderVersion`, ….
  - Right after an update, with no restart, `list --json` reports the new `version`.
- **The stub**: `tests/stubs/claude:841-864` `plugin()` answers `marketplace list`, `list`, `marketplace add` and `install`. Anything else exits 64. `install` records `version: '0.0.0'` (`:858`). `words` drops `--` flags but keeps their values (`user` after `--scope`).
- **The existing test that pins the matching path**: `tests/cockpit_install.rs:108-160` `install_writes_the_marketplace_once_and_rewrites_the_mod`. Its second install expects `plugin_calls(&fx)[4..] == [marketplace list, list]` (`:155`). That stays true only if the stub's `install` records the folder's real version, so this test needs no edit.
- **Non-changes**:
  - prd §6: "Not handled: `factory upgrade` refreshing the cockpit by itself."
  - The mod's stale-band text (`mods/cockpit/hooks/register.tsx:10`) stays.
  - Project-scope entries are untouched.

## Tasks

### 1. Stub answers update calls with real versions — high — blocked by: —
**Source**: §7: "The new tests need it to report a real version, plus answers for `marketplace update` and `update`." §3 Acceptance: "The stub's `update` exits 0 and leaves the version where it was when `plugins.json` holds `\"stuck\": true`."

`tests/stubs/claude` (`plugin()` and its header comment at `:78-81`).
- `install` records `version` from `<marketplace path>/cockpit/.claude-plugin/plugin.json`. Use the `path` of the marketplace named after the `@` in the id, and fall back to `'0.0.0'` when the file is missing.
- `marketplace update <name>` is recorded and exits 0.
- `update <id>` sets that entry's `version` to the same folder version, unless `state.stuck` is true. Either way it exits 0.

**Acceptance:** `install_writes_the_marketplace_once_and_rewrites_the_mod` still passes unchanged. Its second install records only `[marketplace list, list]`.

red if: `install` keeps recording `'0.0.0'`. FR-1 then sees a stale entry on the second install, adds update calls, and that test goes red.

### 2. A stale entry is updated, then verified — high — blocked by: 1
**Source**: §3 FR-1. A user-scope, enabled entry whose `version` differs from `env!("CARGO_PKG_VERSION")` is stale. For a stale entry:
1. `claude plugin marketplace update factory`.
2. `claude plugin update factory-cockpit@factory --scope user`.
3. `claude plugin list --json` again.
   - It now matches: print `factory-cockpit@factory: updated <old> → <new>` (`<old>` is `unknown` with no `version`). `install()` then prints the last line `restart open Claude Code sessions to load it`.
   - It still differs: `install()` exits non-zero with `factory-cockpit@factory is still <v> after update, want <crate>`, followed by the two commands.

`register` returns which of three outcomes happened (not on PATH, ready, updated) instead of a `bool`. The doc comment at `:33` says Claude Code loads a cached copy per version.

`src/cli/cockpit.rs`.
- Replace `register`'s `bool` with an enum: `NoClaude`, `Ready`, `Updated`.
- The still-stale case returns `Err(Error::Msg(...))` naming `claude plugin marketplace update factory` and `claude plugin update factory-cockpit@factory --scope user`, so both callers already treat it as a failure.
- A missing or non-string `version` counts as stale.

**The trap**: `install()` is also `factory setup`'s cockpit step (`src/cli/setup.rs:883`). Keep `install`'s signature, `Result<i32>`, so setup compiles and behaves as before on the ready path.

**Acceptance:**
- `a_stale_live_mod_is_updated_and_verified` (`tests/cockpit_install.rs`) seeds a user-scope entry at `0.13.2` with the marketplace at the data dir's `mods`. It asserts:
  - the calls after the two lists are `[marketplace update factory]`, `[update factory-cockpit@factory --scope user]` and `[list --json]`, in order;
  - stdout holds `updated 0.13.2 → <crate version>`;
  - the last line is `restart open Claude Code sessions to load it`;
  - the exit is 0.
- `an_update_that_does_not_move_the_version_fails_loudly` seeds the same entry plus `"stuck": true`. It asserts a non-zero exit, and stderr naming both commands and `still 0.13.2`.

red if: the version comparison is dropped, so a stale entry takes the `already installed` path. The first test then sees no update calls.

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
Row from `prd.md` § QA plan: **FR-1**. Run `a_stale_live_mod_is_updated_and_verified`, `an_update_that_does_not_move_the_version_fails_loudly` and `install_writes_the_marketplace_once_and_rewrites_the_mod`, and keep the transcript. It is proven below the UI: the real cache is the owner's, checked after release (prd §4).

**Acceptance:** after the checkpoint, the row has its test transcript as evidence.

**Code-review fixes (2026-12-25).**
- `factory setup` quit on a cockpit install error. The still-stale `Err` (and any `claude` error from the new update calls) went through `install(...)?` in `cockpit_step`, so setup exited before `save` and dropped the provider choice and the later steps. It now prints `cockpit mod: <error>`, marks the run failed and carries on (AD-1).
- The doc comment on `install` read as advice to run `claude plugin update` by hand and hid the new `Err`. It now says the code moves a stale install and errors when the version does not move.
- `UPDATE` sat beside `MARKETPLACE_UPDATE` without saying which update it ran; it is `PLUGIN_UPDATE`.
- The `claude` stub's header said `marketplace update` recorded state, and its branch took any name. The header now says what each verb sets, and `marketplace update` fails for a marketplace that was never added, as the real CLI does.
- The unversioned-entry test checked only stdout, so skipping the update calls would have passed. It is now a case of `a_stale_live_mod_is_updated_and_verified`, which pins the full call list for both seeds.
