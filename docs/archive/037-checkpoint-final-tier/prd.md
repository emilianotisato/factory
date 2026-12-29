---
number: 037
slug: checkpoint-final-tier
title: "A slow gate tier runs once, at the last checkpoint"
type: feature
created: 2026-12-04
author: Emiliano Tisato
summary: |
  Every checkpoint runs the whole `gate` command. An optional `final` command runs on the checkpoint where every slice is done, and `factory docs gate --full` prints it for polish. A repo with no `final` key runs the same command it runs today. A red `final` counts its own streak, so a green `gate` in between cannot keep the fix loop alive. One slice, because preflight refuses an unsliced feature. Agreed 2026-12-04. Ships after PRD-036.
from_idea: "2026-11-20-gate-allow-a-tier-that-runs-only-at-the-last-check"
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-037 — A slow gate tier runs once, at the last checkpoint

Graduates `2026-11-20-gate-allow-a-tier-that-runs-only-at-the-last-check`.

## 1. Why now

The driver runs one command at every checkpoint: `docs.gate()` (`src/checkpoint.rs:108`), then `gate_once` until it is green (`:113-242`). Prokey Cloud's command is `composer verify` (`Prokey/prokeycloud/docs/project.toml`). `verify` runs `composer ci:check` (`composer.json:160-164`), and `ci:check` ends in `@mutation` (`composer.json:131`, script at `:181-183`). The 2026-11-20 idea measured that tier at 400 to 550 seconds, catching nothing the inner loop had not already caught, across 8 checkpoint runs on 3 features. Across the local store, checkpoint gates are 23% red and have taken about 67 hours; slice gates are 3% red. The slow tier is in the command that runs on the red ones and the green ones.

`all_done` is every slice `done`, and it is false when there are no slices (`src/docs/board.rs:350`). A checkpoint is due when unverified slices remain and either enough of them have piled up or `all_done` is set (`:374`). The last checkpoint is the one where `all_done` is true. Earlier ones are not.

**Corrected 2026-12-04.** An earlier draft of this PRD, taken from the 2026-11-06 harvest (binary 0.13.0), said a Prove fix that touches only the drive re-runs the full gate, 3 of 11 runs on one feature. The prove path does not. The gate loop exits before the prove worker starts (`src/checkpoint.rs:128-171`, worker loop at `:246`). A short prove record is sent back inside that worker loop (`:434-461`) and does not call `gate_once`. A fix worker on a red gate does (`:226-238`, `fix_once` at `:1058-1059`). *(Corrected again the same day, adversarial pass.)* That is not the only re-entry. `checkpoint::run` starts again at `:108` on a resume (the comment at `:107`) and when an answered block says the gate runs again (`:199`). Those re-run `gate`, and they re-run `final` when `all_done` is set. FR-2 stays retired: the thing the harvest measured, a prove-worker edit causing another gate, is not a path in this driver.

**Left alone:** editing Prokey's `composer.json`. Shipping this PRD does not make the next Prokey run faster. That repo's `gate` string keeps calling `@mutation` until someone there moves the tier into `final`. `verify:checkpoint` in that `composer.json` is not a command factory runs.

## 2. Blast radius

- **Repos that set `final`.** The last checkpoint and polish run an extra command. A red `final` is a red checkpoint: fix worker, then `gate`, then `final` again. Earlier checkpoints do not run it.
- **Repos that do not set `final`.** The checkpoint command stays `docs.gate()`, one call, same string. `factory docs gate` with no flag prints that string, as it does now (`src/docs/gate.rs:489-525`). A script that executes that print does not start running `final`.
- **The inner loop.** `factory docs gate --inner` never prints or runs `final`.
- **Polish, the bundle, the version.** `skills/polish/SKILL.md` tells the worker to run `factory docs gate` (`:144-150`). This PRD changes that line to `factory docs gate --full`. A skill edit changes `skills/bundle.lock`. `relock` (`src/skills.rs:217-245`) refuses a new hash at a version whose `v<version>` tag exists, and `Cargo.toml` is `0.21.2`. The builder bumps the patch and relocks. `tests/delivery_hardening.rs:398-403` and `tests/cockpit_mod.rs:20-38` require `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, and `mods/cockpit/tests/cockpit.test.tsx` to carry the same version.
- **PRD-036.** Both edit `src/checkpoint.rs`. 036 ships first. This branch merges that check. It does not rewrite it.

## 3. FR-1 — `final` runs at the last checkpoint and at polish

**Today.** `[docs]` keys are the ten in `src/docs/project.rs:10-21`. `load` reads those fields (`:80-101`). `set` rejects any other name (`:157-163`). `docs check` allows an unknown key as valid (`src/docs/check.rs:375`, `_ => true`) and would not see a `final` field `load` does not read. `factory docs gate` prints `gate` (`src/docs/gate.rs:521`). The cache key is the tree id plus the command string (`src/gatecache.rs:81-83`), so two commands cache apart. Polish runs whatever `factory docs gate` prints (`skills/polish/SKILL.md:144-150`).

**Decided 2026-12-04.**

- `final` is an optional string on `[docs]`, next to `gate` in `KEYS`, `Project`, `load`, `set`, and the type match in `docs check`. Blank or whitespace is `E-PROJECT-INVALID`, not a silent skip. A non-string is the same error `gate` gets.
- `factory docs gate set --final "<cmd>"` writes it, the way `--inner` writes `inner` (`src/docs/gate.rs:445-457`).
- A checkpoint with `all_done == false` runs `gate` only, including the fix loop it already has.
- A checkpoint with `all_done == true` runs `gate` through `gate_once`. When that result is green, it runs `final` through `gate_once` with the `final` string. A red `final` uses the same fix-worker loop as a red `gate`. After the fix worker returns, the driver runs `gate` again and, if that is green, `final` again. A green cache hit on an unchanged tree still applies, per command, inside `gate_once` only.
- `GateRun` and `GateCached` gain `cmd`, the string `GateStarted` already carries (`src/events.rs:140-144` has it; `:132-138` and `:147-152` do not). `reds_in_a_row` (`src/checkpoint.rs:576-609`) counts a streak per command. A green `gate` resets the `gate` streak and does not reset the `final` streak. `RED_CAP` stays 3 (`src/checkpoint.rs:32`). The block names the command that was red, not always `` `{gate}` `` (`:196`).
- The fix pack names the command that failed. `Pack::for_fix_env` writes `docs.gate()` today (`src/pack.rs:408-419`). When `final` is the red command, that line is the `final` string and the tail is the `final` log. The inner command stays the inner loop.
- `factory docs gate --full` prints `gate` when `final` is absent, and `{gate} && {final}` when it is set, as one line. `factory docs gate` and `factory docs gate --inner` do not change. `factory docs gate --final` without `set` is a usage error. It does not print.
- The polish skill's gate step runs `factory docs gate --full`. Polish is a worker running that shell command. It does not consult the gate cache. *(Corrected 2026-12-04, adversarial pass.)* An earlier draft said the polish run of `final` is a cache hit when the last checkpoint just ran it. `gate_once` is the only cache lookup (`src/checkpoint.rs:629-630`), and `--full` is a different string from `final` alone. Polish pays for `final` again. The saving this FR is for is the checkpoints that are not the last one.

`final` is not removed from `gate`. A project that wants the saving moves the slow tier out of `gate` and into `final`. Factory does not parse `composer.json`.

**Accepted cost.** A red `final` pays for another `gate` plus `final`, because the fix changed the tree and the gate cache misses. The last checkpoint and polish can both run `final`, and polish pays the full `final` command again. A feature with no slices never reaches a driver checkpoint or driver polish: `all_done` is false (`src/docs/board.rs:350`) and closeout runs only when `all_done` is set and nothing is unverified (`src/scheduler.rs:461`). Its `final` runs only when someone executes `factory docs gate --full` by hand. A misspelled key such as `finl` is ignored, the same way a misspelled `inner` is ignored today. The supported write is `factory docs gate set --final`.

**Acceptance.** On a fixture project:

- No `final` key: the checkpoint's gates row `cmd` is the `gate` string, and `factory docs gate --full` prints that string alone. A cache hit's say-line does not name the command (`src/checkpoint.rs:663`); the row does.
- `final` set, slices still pending: no gates row at that checkpoint has the `final` command.
- `final` set, every slice done: a green `gate` row is followed by a `final` row. A red `final` emits `FixSpawned`. There is no `CheckpointDone` while `final` is red. The fix pack's `Gate command:` line is the `final` string.
- Three red `final`s with a green `gate` between them block, and the block names the `final` command. The surface is the block, not a fourth fix worker.
- After one red `final` and its fix, the next rows are `gate`, then `final`.
- `factory docs gate --inner` prints `inner` (or `gate` when `inner` is unset) and does not print `final`. `factory docs gate --final` without `set` exits with a usage error.
- An empty `final` value fails `factory docs check` with `E-PROJECT-INVALID`.
- `skills/polish/SKILL.md` contains `factory docs gate --full`.

The old guard stays: a red `gate` still runs the fix worker and re-runs `gate` before `final` is considered. The fixture replays that case with `final` set.

## 4. FR-2 — RETIRED (2026-12-04)

**Drive-only prove fixes skip the gate.** Whose call: recon, this session. The 2026-11-06 harvest described it on binary 0.13.0. On this tree the prove worker runs after the gate is green, and a short record does not re-enter `gate_once` (§1). Building a path-based skip would skip a re-run the driver no longer does.

The research stays in §1 and §8. It does not go back to `docs/ideas/`. The graduated idea was the final tier, not this skip.

## 5. Decisions log

No open decisions.

- ~~OPEN-1 — subtract `final` from the `gate` string when it appears as a substring?~~ Settled 2026-12-04: no. `composer verify` does not contain the mutation command, so subtraction would not help the repo the idea was measured on. `final` is its own command.
- ~~OPEN-2 — a fix that only touches a `verify-*` skill skips the gate?~~ Settled 2026-12-04: retired. FR-2.

## 6. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: the checkpoint driver and `factory docs gate`. Nothing a person sees in an app.
**Harness**: gate-only. Fixture checkpoints and a `factory docs gate` invocation. No `/harness` slice.
**Seed state**: a fixture `docs/project.toml` with and without `final`. The checkpoint fixtures in `tests/checkpoints.rs`.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | `run` the fixture cases in §3 Acceptance, including the three-red-`final` cap, the fix pack's command line, `--final` without `set`, and the polish skill line | gates rows' `cmd`, `FixSpawned`, the block text, `CheckpointDone` absent while `final` is red, and the stdout of `factory docs gate`, `--full`, and `--inner` | no |
| FR-2 | none — retired, nothing to prove | — | no |

## 7. Slices

One slice, `slice-01-final-at-last-checkpoint`. It lands the `final` key, the last-checkpoint run, the per-command red streak, and the polish `--full` line together: the skill edit is what forces the `0.21.2` → `0.21.3` bump, and the checkpoint is the only behavior the bump exists to ship. `checkpoint_every` is 2, so the one checkpoint falls after this slice, which is the last checkpoint the feature is about. The mid-checkpoint case (a slice still pending) is an acceptance of this slice, not a second slice. One branch, one PR, one commit for the slice, Prove at that checkpoint.

No `qa-guide.md`. No QA row is Human.

Ship after PRD-036. Both edit `src/checkpoint.rs`. *(Corrected 2026-12-04, adversarial pass.)* An earlier draft said no slices. `factory docs preflight` refuses an unsliced feature that is not resuming (`src/docs/preflight.rs:285-287`).

## 8. Non-goals

- **Not handled: a drive-only skip.** Retired as FR-2. Revisit if a `gate_once` log on 0.21.2 or later shows the gate starting again after a prove worker whose diff is only a `verify-*` skill. A resume or an answered block re-running the gate is not that signal.
- **Not handled: the driver running `final` for a feature with no slices.** Accepted 2026-12-04. Closeout never starts (`src/scheduler.rs:461`). Revisit if a slice-less feature ships a bug the mutation tier would have caught and polish was not run by hand.
- **Not handled: editing another repo's `composer.json`, or teaching factory to split `composer verify`.** Prokey Cloud keeps calling `@mutation` until that repo sets `final` and takes the tier out of `gate`.
- **Not handled: `final` on the inner loop.** Slice Verify stays the fast command.
- **Not handled: a warning for every unknown `[docs]` key.** Accepted 2026-12-04. `docs check` currently treats an unknown key as valid (`src/docs/check.rs:375`). Revisit if a misspelled `final` is what a retro blames for a slow run.
- **Not handled: docs-only or test-only fix commits skipping the gate.** The retired skip was already the wider version of this. A red gate re-runs the gate.
- Draft caps, splitting `checkpoint.rs`, and the learn loop are not this feature.

## 9. Verification notes

Checked against `main` on 2026-12-04. **Re-verify at slice entry.**

- `src/checkpoint.rs:108-242` — one `gate` string, loop until green, fix worker only on red.
- `src/checkpoint.rs:246` — the prove worker's loop starts after the gate loop.
- `src/checkpoint.rs:434-461` — a short prove record continues the worker loop.
- `src/checkpoint.rs:1058-1059` — a finished fix worker returns `Fixed::Gate`.
- `src/checkpoint.rs:32` — `RED_CAP` is 3. `reds_in_a_row` (`:576-609`) resets on any green `GateRun` or `GateCached` for that checkpoint, and those events carry no command (`src/events.rs:132-152`). `GateStarted` does (`:140-144`).
- `src/checkpoint.rs:107` — a resume reruns the gate. `:199` — an answered red-cap block says the gate runs again.
- `src/checkpoint.rs:629-630` — the cache lookup. `:663` — the cached say-line does not print the command.
- `src/pack.rs:408-419` — the fix pack's `Gate command:` line is `docs.gate()`.
- `src/scheduler.rs:461` — closeout runs when every slice is done and nothing is unverified.
- `src/docs/preflight.rs:285-287` — an unsliced feature is refused.
- `src/docs/board.rs:350` — `all_done` requires a non-empty slice list, every slice `done`.
- `src/docs/board.rs:374` — checkpoint due when unverified slices remain and the cadence or `all_done` says so.
- `src/docs/project.rs:10-21`, `:80-101`, `:157-163` — known keys, load, and `set`'s rejection.
- `src/docs/check.rs:324-375` — unknown `[docs]` keys pass the type match.
- `src/docs/gate.rs:445-457` — `set --inner`. `--final` belongs beside it.
- `src/docs/gate.rs:476-487` — `--inner` prints `inner` or falls back to `gate`.
- `src/docs/gate.rs:521` — no flag prints the declared gate command.
- `src/gatecache.rs:81-83` — the cache key includes the command string.
- `skills/polish/SKILL.md:144-150` — polish runs `factory docs gate`.
- `src/skills.rs:217-245` — a skill hash change at a tagged version is refused.
- `Cargo.toml` `version = "0.21.2"`.
- Prokey Cloud `docs/project.toml` `gate = "composer verify"`. That script's `ci:check` includes `@mutation`. `verify:checkpoint` is unused by this binary.
- Idea file `docs/ideas/2026-11-20-gate-allow-a-tier-that-runs-only-at-the-last-check.md` was deleted by `factory docs new --from-idea` and that deletion landed with PRD-036. Do not delete it again.
