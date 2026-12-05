# Slice 01 — Run final at the last checkpoint

**Source**: [`prd.md`](prd.md) → §3 FR-1, §6 QA plan. **Depends on**: — (the only slice)
**Created**: 2026-12-05

**Progress**:
- Built: added optional `[docs] final` key (`Project.r#final`, `KEYS`, `docs check` blank/non-string `E-PROJECT-INVALID`, `Docs::gate_final`); added `factory docs gate set --final "<cmd>"` and `factory docs gate --full` (with `--final` without `set` and `set --full` rejected as usage errors); added `#[serde(default)] cmd` on `GateRun`/`GateCached`, per-command `reds_in_a_row` streaks and block text naming the failing command, last-checkpoint (`all_done`) `final` execution with fix-pack `gate_cmd` forwarding (`AD-1` keeps `gate`'s green log for `# Gate transcript`); pointed `skills/polish/SKILL.md:147` at `factory docs gate --full`, bumped `0.21.2` → `0.21.3` across `Cargo.toml`, `Cargo.lock`, and the three cockpit mod declarations, and relocked `skills/bundle.lock`.
- Inner loop: 1 run, 1 red (4 min) — caught: `tests/worker.rs` (`a_worker_pushes_nowhere_through_the_git_push_off_env` and `worker_env_strips_pat_disables_autocorrect_and_blocks_explicit_pushurl`) hit the parent factory worker's `git` push-blocking shim; `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, all 554 unit tests, and every other integration test suite passed.
- Deliberate reds verified:
  - `factory_docs_gate_full_prints_final_and_a_blank_final_is_invalid`: failed on `--full` with `final` set (`left: (0, "./gate.sh\n")`, `right: (0, "./gate.sh && ./gate.sh --final\n")`) when `--full` printed `gate` only.
  - `a_final_command_runs_only_when_every_slice_is_done`: timed out waiting for `waiting-owner` (run spawned a 3rd fix worker on attempt 6 and reached `finished`) when `reds_in_a_row` reset on any green.
  - `polish_skill_runs_docs_gate_full`: panicked with `polish/SKILL.md: "factory docs gate --full" occurs 0 times, want exactly once` when the fenced command stayed `factory docs gate`.
- Deviations: none.
- Prove (cp-1) FR-1: cp-1/FR-1/gate-transcript.txt, cp-1/FR-1/cli-transcript.txt
- Prove (cp-1) FR-2: cp-1/FR-2/retired.txt

**Slice**: An optional `final` command runs on the checkpoint where every slice is done, and again from `factory docs gate --full` at polish. Earlier checkpoints still run `gate` only. A repo with no `final` key runs the same command it runs today. A red `final` has its own streak, so a green `gate` between reds cannot keep the fix loop alive. Nothing is left to another slice.

Highest-risk: the streak. `reds_in_a_row` resets on any green, and those events carry no command. A green `gate` between red `final`s would never hit `RED_CAP`.

## Current code / environment

- **One command, then the prove worker**: `checkpoint::run` takes `docs.gate()` (`src/checkpoint.rs:110`) and loops `gate_once` until green (`:115-244`). The prove worker starts after that loop (`:246`). A short prove record (`:434-461`) does not call `gate_once`.
- **Re-entry is the whole function**: a resume reruns from `:109`. An answered red-cap block says the gate runs again (`:199-201`). Both re-enter `run`. When `all_done` is set they re-run `final` too. Do not add a path-based skip. FR-2 is retired (prd §4).
- **The streak cannot see the command**: `reds_in_a_row` (`src/checkpoint.rs:607-640`) resets on any green `GateRun` or `GateCached` for that checkpoint. `RED_CAP` is 3 (`:34`). `GateRun` (`src/events.rs:132-138`) and `GateCached` (`:147-152`) have no `cmd`. `GateStarted` does (`:140-145`). The block text always names `` `{gate}` `` (`src/checkpoint.rs:197-199`).
- **Old events have no `cmd`**: hand-built `gate_run` / `gate_cached` JSON in `tests/cockpit.rs:1005`, `tests/live.rs:284`, `tests/live/gate.rs`, `tests/live/now.rs`, `tests/live/timeline.rs`, and `tests/live/redact.rs` omits it. A required field fails those replays. `#[serde(default)]` on `cmd`. An empty `cmd` is the gate command: those events predate `final`.
- **The cache is already per command, and polish never hits it**: `tree_key` includes the command (`src/gatecache.rs:81-83`). The lookup is inside `gate_once` only (`src/checkpoint.rs:660-664`). The cached say-line (`:691-698`) does not print the command. Assert on the gates row `cmd`. `--full` is a different string from `final` alone, and polish runs that shell itself.
- **The fix pack always names `gate`**: `Pack::for_fix_env` writes `docs.gate()` (`src/pack.rs:409-422`). The log path is not the command. When `final` is red, that line and the tail are the `final` command and its log. The inner command stays `docs.gate_inner()`.
- **`all_done` is already on the board**: `src/docs/board.rs:350`, field `src/docs/mod.rs:149`. False when there are no slices. Closeout runs only when `all_done` and nothing is unverified (`src/scheduler.rs:461`). A slice-less feature never reaches this driver. Do not special-case it (prd §8).
- **`[docs]` has ten keys**: `src/docs/project.rs:10-21`. `load` (`:80-101`) does not read `final`. `set` rejects any other name (`:157-163`). `docs check` treats an unknown key as valid (`src/docs/check.rs:375`, `_ => true`) and types `gate` and `inner` as any string (`:326-342`). A blank `gate` is valid today. A blank or whitespace `final` is `E-PROJECT-INVALID`. A non-string `final` uses the same "is not a string" path as `gate`. A misspelled `finl` stays ignored (prd §8). Do not warn on unknown keys.
- **The CLI has no `--full` or `--final`**: `Verb::Gate` is `args` plus `--inner` and `--candidates` (`src/cli/docs.rs:82-88`), passed to `gate::run` (`:317-321`). `set --inner` writes `inner` (`src/docs/gate.rs:445-457`). Any other first arg is a usage error (`:469-472`), and `docs()` turns that `Err` into exit 2. No flag prints the gate string (`:521`). `--inner` prints `inner` or falls back to `gate` (`:476-487`).
- **The fixture script only branches on `--inner`**: `tests/fixture/gate.sh:18-20`. Both `./gate.sh` and `./gate.sh --final` consume `scenario/gate`, in call order. `gate_shape` (`tests/checkpoints.rs:358-364`) asserts every row's `cmd` is `./gate.sh`. Do not send a `final` row through it. Do not add a kind to `gate.sh`.
- **The skill edit cannot relock at `0.21.2`**: `v0.21.2` is tagged. `relock` refuses a new hash at a tagged version (`src/skills.rs:217-245`). `tests/cockpit_mod.rs:19-38` and `tests/delivery_hardening.rs:398-409` require `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx` (`MOD_VERSION`), and `mods/cockpit/tests/cockpit.test.tsx` (`VERSION`) to equal `CARGO_PKG_VERSION`. `Cargo.lock` has to match or the inner loop fails. The fenced command polish runs is `skills/polish/SKILL.md:147`. Line 25 also says `factory docs gate` and stays. The `--full` passage occurs once.
- **No pre-existing test asserts `final`.** New tests are additive. Nothing goes in `authorized_tests`. Do not edit a test whose only failure is a missing `cmd` on a replay fixture; the default covers it.
- **Deliberate non-changes (prd §8)**: *Not handled: a drive-only skip.* Do not skip `gate_once` based on the diff. *Not handled: editing another repo's `composer.json`.* Do not parse it. *Not handled: `final` on the inner loop.* `--inner` never prints or runs `final`. *Not handled: docs-only or test-only fix commits skipping the gate.* A red `gate` still re-runs `gate` before `final` is considered.

## Tasks

### 1. Add `final` and the gate flags — high — blocked by: —
**Source**: §3 FR-1: "`final` is an optional string on `[docs]`, next to `gate` in `KEYS`, `Project`, `load`, `set`, and the type match in `docs check`. Blank or whitespace is `E-PROJECT-INVALID`, not a silent skip. A non-string is the same error `gate` gets." And: "`factory docs gate set --final \"<cmd>\"` writes it, the way `--inner` writes `inner`." And: "`factory docs gate --full` prints `gate` when `final` is absent, and `{gate} && {final}` when it is set, as one line. `factory docs gate` and `factory docs gate --inner` do not change. `factory docs gate --final` without `set` is a usage error."

`src/docs/project.rs`, `src/docs/check.rs`, `src/docs/mod.rs`, `src/cli/docs.rs`, `src/docs/gate.rs`.

`final: Option<String>` on `Project`, read like `gate`. `KEYS` grows by that one name. `Docs` grows a reader the checkpoint can call. `set --final "<cmd>"` writes it. `--full` prints one line. `--final` with no `set` argument is the usage error, including when `--full` is also passed, and exits the way an unknown gate argument exits today. `set --full` is not a write.

**Acceptance:** `factory_docs_gate_full_prints_final_and_a_blank_final_is_invalid`. No `final` key: `--full` prints the gate string alone. `final` set: `--full` prints `{gate} && {final}` and `--inner` does not print `final`. `--final` without `set` exits non-zero with a usage error. `final = ""` and `final = "   "` fail `factory docs check` with `E-PROJECT-INVALID`. `final = 1` fails with the same "is not a string" wording a non-string `gate` gets. Fails if `--full` prints `final` when the key is absent, or if a blank `final` passes `docs check`. Break it by printing `gate` only from `--full`: the set-key case fails. Restore it.

### 2. Run `final` only on the last checkpoint, and count its own reds — high — blocked by: 1
**Source**: §3 FR-1: "A checkpoint with `all_done == false` runs `gate` only, including the fix loop it already has. A checkpoint with `all_done == true` runs `gate` through `gate_once`. When that result is green, it runs `final` through `gate_once` with the `final` string. A red `final` uses the same fix-worker loop as a red `gate`. After the fix worker returns, the driver runs `gate` again and, if that is green, `final` again." And: "`GateRun` and `GateCached` gain `cmd`. `reds_in_a_row` counts a streak per command. A green `gate` resets the `gate` streak and does not reset the `final` streak. The block names the command that was red." And: "When `final` is the red command, that line is the `final` string and the tail is the `final` log. The inner command stays the inner loop."

`src/events.rs`, `src/checkpoint.rs`, `src/pack.rs`, `tests/checkpoints.rs`.

`cmd` on `GateRun` and `GateCached`, default empty. Every emit sets it to the command `gate_once` just ran. `reds_in_a_row` counts one streak per command; empty `cmd` counts as `gate`.

Outer order when `board.all_done` and `final` is set: the existing loop until `gate` is green; one `gate_once` of `final`; on red, the fix worker (`Fixed::Again` spawns another fix worker and does not run `gate` yet, same as today); then back to `gate`, then `final`. A red `gate` never starts `final`. No `final` key: the function is the one loop it is today. `for_fix_env` takes the command that failed.

Set the fixture's `final` to `./gate.sh --final`. Both calls share `scenario/gate` in order. Do not route the `final` row through `gate_shape`.

**The trap**: the attempt counter (`src/checkpoint.rs:652-658`) is every gates row for that checkpoint, not per command. Leave it. Log files stay unique. A second cache, or a streak that still resets on any green, both miss the cap the acceptance blocks on.

**Acceptance:** `a_final_command_runs_only_when_every_slice_is_done` in `tests/checkpoints.rs`.

- No `final` key: the only gates row `cmd` is the gate string.
- `final` set, a slice still pending: no gates row at that checkpoint has the `final` command.
- `final` set, every slice done, both green: a gate row followed by a `final` row.
- A red `gate` with `final` set spawns `FixSpawned` and does not emit a `final` row before the gate is green.
- One red `final` and its fix: the next rows are `gate`, then `final`. The fix pack's `Gate command:` line is the `final` string, and the tail is that log. `Inner command:` is still the inner loop.
- Three red `final`s with a green `gate` between them block. The block names the `final` command. No fourth fix worker. No `CheckpointDone` while `final` is red.

Fails if the pending checkpoint runs `final`, or if the third red `final` starts another fix worker. Break it by leaving `reds_in_a_row` resetting on any green: the three-red case does not block. Restore it and the block is back.

### 3. Point polish at `--full` and bump the patch — high — blocked by: 1
**Source**: §3 FR-1: "The polish skill's gate step runs `factory docs gate --full`." And §2: "A skill edit changes `skills/bundle.lock`. `relock` refuses a new hash at a version whose `v<version>` tag exists, and `Cargo.toml` is `0.21.2`. The builder bumps the patch and relocks."

`skills/polish/SKILL.md`, `Cargo.toml`, `Cargo.lock`, `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, `mods/cockpit/tests/cockpit.test.tsx`, `skills/bundle.lock`.

Change the fenced command at `skills/polish/SKILL.md:147` to `factory docs gate --full`. Leave line 25. Bump `0.21.2` → `0.21.3` in the five version files, then `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle`.

**Acceptance:** `skills/polish/SKILL.md` contains `factory docs gate --full` exactly once. `Cargo.toml` is `0.21.3` and the three cockpit declarations equal it. Fails if the passage is missing or if a second line also says `--full`. Break it by leaving the fenced command as `factory docs gate`: the once-check fails. Restore it.

### 4. Verify — medium — blocked by: 1, 2, 3
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` *(the inner loop; the full gate runs at this slice's checkpoint)*

**Acceptance:** inner loop green, one commit.

### 5. Prove — at the checkpoint — blocked by: 4
**Source**: §6 QA plan, the FR-1 row: "`run` the fixture cases in §3 Acceptance, including the three-red-`final` cap, the fix pack's command line, `--final` without `set`, and the polish skill line."

Below the UI. `run` `a_final_command_runs_only_when_every_slice_is_done` and `factory_docs_gate_full_prints_final_and_a_blank_final_is_invalid`. The expected results are the §3 acceptance bullets, not whatever the command printed. Evidence is the transcripts: gates rows' `cmd`, `FixSpawned`, the block text, `CheckpointDone` absent while `final` is red, and the stdout of `factory docs gate`, `--full`, and `--inner`.

**Acceptance:** the checkpoint's evidence directory holds those transcripts. Fails if a transcript shows `CheckpointDone` while `final` is red, or a `final` row while a slice is still pending. The row is harness-driven; the failure is the block not being written.

**Code-review fixes (2026-12-05).**
- `src/docs/gate.rs`: `--full` joined `{gate} && {final}` bare, which allowed `;`/`||`/standalone `&` in either side to mask a `gate` failure or break syntax, and allowed an unquoted `#` comment in `gate` to silently comment out `&& {final}`. Added quote-aware `compose_full` to keep simple and `&&`-chained commands verbatim (`{gate} && {final}`), wrap compound sides containing unquoted `;`, `||`, or background `&` in `( ... )`, and fail closed on multiline `gate` or unquoted `#` comments in `gate`.
- `src/docs/project.rs`, `src/docs/gate.rs`, `src/docs/check.rs`: `project::set` formatted multiline strings via `toml::Value`'s `"""..."""` display into line-based `edit()`, so a newline in `gate set` could corrupt `docs/project.toml` or strand lines on later edits. Rejected `\n`/`\r` in `gate set`, `project::set`, `docs check` (`final`), and `project::final_cmd`.
- `src/docs/project.rs`, `src/docs/mod.rs`, `src/docs/gate.rs`: non-string `[docs] final` values (such as `1` or an array) silently degraded to `None` via `project::load`, causing `Docs::gate_final` and `factory docs gate --full` to skip `final` instead of failing closed. Added `project::final_cmd` reading the raw TOML table so non-string, blank, and multiline `final` values all fail closed consistently.
- `src/checkpoint.rs`: `stop_requested` before launching `final` checked `run.state()` without reloading from disk, so a concurrent `factory stop` during a cached green `gate` would be missed until after `final` started. Added `run.reload()?` before the check.
- `tests/checkpoints.rs`, `src/checkpoint.rs`: pinned AD-1 in `cp-final-green` (asserting checkpoint 2's pack carries `gates/2-1.log` and not `gates/2-2.log`), extended `cp-final-red-cap` to answer `BLOCK-1` and verify resume runs cached `gate` (`GateCached` with `cmd`) followed by uncached `final` to `finished`, and added a unit test on `reds_in_a_row` for `GateCached` per-command streaks and legacy empty-`cmd` fallback.
- `tests/docs_lifecycle.rs`, `src/docs/project.rs`, `src/docs/gate.rs`: strengthened blank-`final` `docs check` assertions (`must not be blank` and absent `"is not a string"`), and added coverage for `gate --full` invalid `final` errors, `--inner --final` / `--inner --full` mutual exclusion, multiline rejection, and `compose_full` shell hazards.
