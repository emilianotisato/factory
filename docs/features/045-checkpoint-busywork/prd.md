---
number: 045
slug: checkpoint-busywork
title: "Checkpoints without busywork: test renames, gate-passed rows, the lane binary"
# type: feature | bugfix | enhancement | refactor
type: enhancement
created: 2026-12-30
author: Emiliano Tisato
summary: |
  DRAFT, not agreed. Three small fixes: testguard follows a renamed authorized test, the driver itself cites Prove rows the green gate already passed, and workers get a rule for skill text that is newer than the binary.
  OPEN-1 (auto-cite: which runners), OPEN-2 (dry-run command), OPEN-3 (lane binary: rule vs branch build) and OPEN-4 (fix worker on a red `final`) hold it.
from_idea: "2026-12-29-authorized-tests-allow-a-rename-and-say-update-vs"
---

# PRD-045 — Checkpoints without busywork: test renames, gate-passed rows, the lane binary

## From idea 2026-12-29-authorized-tests-allow-a-rename-and-say-update-vs

**Seen in 3 retros (PRD-038, 039, 042).**
- `path::test_name` authorizes edits inside one function. Renaming its `fn` line moves the hunk outside, so testguard flags it. Tests ship with names that state the opposite of what they assert: `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` (038) and `polish_starts_ux_first_and_holds_tests` (042).
- The list cannot say whether prune may delete a listed test (039).
- No dry run tells a polish worker which test edits will be flagged, so workers add a new test instead of strengthening one (039).

**Want.**
- `authorized_tests` accepts `path::old -> new`.
- An entry can be marked deletable.
- `factory docs testguard --check` previews what landing will flag.

## From idea 2026-12-29-auto-cite-prove-rows-the-green-gate-already-passed

**Seen in 3 retros (PRD-038, 040, 042).** On gate-only PRDs, every Prove row is `run cargo test <name>`. The checkpoint's green gate had already run each one. The worker then hand-writes a citation file per row (`assets/contract-checkpoint.md:9`), which adds time and no signal.

**Want.** When step 1 left the tree unchanged and a handed `run` row names a test the green gate log shows passing, the driver writes that row's citation file itself. The worker only drives the rows that are left. Mutation probes (`red if:`) stay the builder's job.

## From idea 2026-12-05-let-fix-workers-verify-a-red-final-tier-and-classi

## Problem

When a checkpoint's `[docs] final` command fails (e.g. a mutation-testing tier), the fix pack sets `Gate command:` to `final` while `Inner command:` remains `docs.gate_inner()` (`src/pack.rs:421-434`). Because `assets/contract-fix.md:12-13` instructs fix workers to verify only with the inner command and forbids running the full gate, a fix worker fixing a red `final` tier whose inner loop is already green cannot check whether its edit actually fixed the `final` failure (such as killing an escaped mutant). It returns `done` blind, the driver re-runs `gate` + `final`, and after two blind fix attempts the third red `final` triggers `RED_CAP`.

Additionally, `GateCmds` (`src/metrics.rs:122`, `src/run.rs:242`, `src/scheduler.rs:132`) stores only `gate` and `inner`, not `final`. If a fix worker (or any worker) runs `final` standalone and `final` does not contain `gate` as a substring, `metrics::bash_kind` classifies it as `Kind::Run` instead of `Kind::RunGate`.

## Options to explore

1. Allow a fix worker whose failing `Gate command` is `final` (or differs from `gate`) to run a targeted check from `final` (e.g. a single mutated file/filter) or allow running `Gate command` once when the inner loop is already green.
2. Keep `assets/contract-fix.md` unchanged if `final` is too slow for worker-side reruns, and adjust the red-cap block wording when `failed_cmd == final`.
3. Add `final_cmd: Option<String>` to `GateCmds` so `metrics::bash_kind` recognizes standalone `final` invocations.

## Recon

- `assets/contract-fix.md:12-13` — inner-only verification rule and "Do not run the full gate".
- `src/pack.rs:411-440` — `Pack::for_fix_env` emits `Gate command:` (`failed_cmd`) and `Inner command:` (`docs.gate_inner()`).
- `src/checkpoint.rs:162-215` — red-cap block wording and `fix_once` call.
- `src/metrics.rs:122`, `src/run.rs:242`, `src/scheduler.rs:132` — `GateCmds` struct and `bash_kind` classifier.

## From idea 2026-12-29-lanes-run-an-installed-binary-older-than-the-skill

**Seen in 2 retros (PRD-037 `--full`, PRD-039 `--run`), in this repo.** A PRD that adds a CLI flag also ships skill text that tells polish to use it. The lane runs the installed `factory`, which rejects the flag ("unexpected argument"). The worker improvises a fallback.

**Want.** The pack names the command the running binary accepts. A dogfooding run (repo == factory checkout) could also put the lane's own `target/` build first on the worker PATH. Either way, no worker should hit an unknown flag from skill text on its own branch.

## 1. Why now

Every gate-only PRD pays the same checkpoint busywork, and testguard still gets the one common test edit wrong.

**Bugs hit:**

- **A renamed authorized test is pinned on the wrong test.** In PRD-038 (retro, "testguard forces a test name to lie") the worker kept `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` after FR-3 made it prove the opposite, because renaming the `fn` line got flagged. PRD-038 ran before v0.21.4, when any unlisted edit parked the run. Recon 2026-12-30 shows the bug is still there today, just quieter: the rename hunk is pinned on the test *above* the renamed one (§3). It lands as a `Review: decide` AD naming a test nobody touched. PRD-042's retro kept `polish_starts_ux_first_and_holds_tests` for the same reason, even though that test no longer holds tests.
- **Skill text on the branch names a flag the lane binary lacks.** PRD-037 polish (`factory docs gate --full`, installed 0.21.2) and PRD-039 polish (`--run`, installed 0.21.4) both got "unexpected argument". Both workers improvised a fallback that happened to be right. Their retros say every run that changes a gate verb will hit this until the release.

**Improvements:**

- **Prove rows re-cite the gate.** In PRD-038, 040 and 042 (retro table, "Prove, at checkpoints" row) every handed row was a `run cargo test <name>` that the green gate had already run. The worker wrote one citation file per row by hand: 4, 7 and 5 rows. PRD-039's retro saw the same four cited rows and said "keep". The CP-1 record of PRD-042 (`docs/archive/042-polish-ux-pass-rules/log.jsonl:1`) lists five `gate-transcript.txt` citations and nothing else.

**Left alone deliberately:** the `authorized_tests` format (no `->` syntax, no deletable flag), the fix worker's inner-only rule, and metrics classification. See §7 and OPEN-4.

## 2. Blast radius

- **Consumer runs on every stack.** FR-1 changes which test a hunk is pinned on. That decides authorized vs unlisted, so a hunk that today becomes a misattributed `decide` AD will pass silently when it sits inside an authorized test. Deletes and skips keep their detection paths (`src/testguard.rs:172-269`), and the FR-1 regression corpus proves it.
- **Checkpoint evidence.** FR-2 writes files into `$FACTORY_EVIDENCE/cp-{n}/<key>/` before the worker spawns. `unproven_rows` (`src/checkpoint.rs:1635-1681`) checks the same directories, so a wrong auto-citation would satisfy the driver. The safety is FR-2's rule: an unrecognised or failing line never cites.
- **Files other draft PRDs touch.** `src/checkpoint.rs` (046 driver resume/crash edges: the same `run` loop FR-2 edits, `:240-370`). `src/pack.rs` (047 pack caps: `for_checkpoint_env`, `:606-700`). `src/worker.rs` (044 worker hook guard, only if OPEN-3 picks option b). `src/metrics.rs` (047, only if OPEN-4 picks the `GateCmds` half). `assets/autonomy.md` and `assets/contract-checkpoint.md` are shared contract text; 048 edits `contract-build`, not these. Sequence after 046 or rebase on it.
- **No skill edit** unless OPEN-3 picks the skill-text route. Then `mods/cockpit/tests/cockpit.test.tsx` joins `authorized_tests` for the version bump (CLAUDE.md line 3).

## 3. FR-1 — testguard pins a hunk that starts on a test's own `fn` line to that test

**Today.** `enclosing_test_name` (`src/testguard.rs:879-905`) first tries the hunk header's function context (`:886-888`) and only then walks the base file back from `old_start`. With `-U0`, git's hunk header names the closest line *before* the hunk. A hunk that starts on `fn sample() {` (a rename, or a signature change) therefore gets the previous function as its context. Scratch reproduction 2026-12-30: renaming `fn sample` to `fn renamed` under `#[test]` yields `@@ -7,2 +7,7 @@ fn prev_test() {`. testguard pins the hunk on `prev_test`. `tests/a.rs::sample` in `authorized_tests` does not cover it, so it becomes `Kind::Modified` for `tests/a.rs::prev_test` (`:271-286`). It does not block (`:31-33`, since 22343ce, v0.21.4, 2026-12-09). It lands as an `unlisted pre-existing test edits` AD flagged `decide` (`:952-1000`, from `src/closeout.rs:1293`), naming the wrong test.

For names `test_decl_names` recognises (`#[test]` above in the same hunk, a `test_` prefix, Go `TestX`, Python `test_x`, PHP `testX`, JS `it('…')`, `:804-850`), a rename reads as a deleted test. It passes when the old name is authorized (`:233-237`), so the rename already works for those. The fix only has to cover the common Rust shape: `#[test]` untouched above an unprefixed `fn`.

**Corrections 2026-12-30.**
- The idea says the hunk moves "outside" the function and testguard "flags" it as if that halts the run. Since v0.21.4 it does not halt. It lands on the wrong test as a `decide` AD.
- `path::old -> new` is not needed. testguard always diffs `base...HEAD` and resolves names against the base tree (`:143-162`, `:893-904`). Once the hunk is pinned right, the old name keeps authorizing the renamed test for the rest of the run.

**Change (proposed 2026-12-30).**
- When a hunk's first removed line declares a function (`name_in_line`, `:917-924`), that function encloses the hunk, ahead of the header context.
- One new line in `assets/autonomy.md`, next to the authorized-tests line (`:62`, left verbatim because `tests/authorized_tests_guard.rs:14` pins it): a test `authorized_tests` names may be renamed to state what it now asserts, and an edit that strengthens an unlisted pre-existing test never halts the run (it lands as a `Review: decide` AD).

**Accepted cost.** A hunk that starts on a `fn` line and also edits the tail of the function above is pinned on the lower function only. That is the same one-name-per-hunk limit testguard already has. The alternative, a `->` syntax, lost because it needs the PRD author to foresee every rename, and the base-tree lookup makes it redundant.

**Acceptance.**
- The scratch case (`#[test]` + `fn sample` renamed, body edited, `tests/a.rs::sample` authorized) yields no violation.
- Without the authorization, it yields one `Modified` violation for `tests/a.rs::sample`, not `prev_test`.
- The existing corpus (`testguard_regression_corpus_keeps_unlisted_edits_and_non_allow_answers_denied`, `ordinary_test_edit_is_non_blocking_while_deletes_and_skips_block`, `skip_and_delete_detection_covers_js_php_go_python_and_ignores_strings`) stays green unchanged.

## 4. FR-2 — the driver cites the Prove rows its green gate already passed

**Today.** The checkpoint driver runs the gate (`src/checkpoint.rs:120-241`), scans leaks (`:242-247`), runs testguard (`:248-292`), then spawns one worker with every handed row (`:364-397`). The contract lets the worker cite a passing test from the full gate log by writing a citation file, but only "when step 1 left the tree unchanged" (`assets/contract-checkpoint.md:9`). After the worker exits, `unproven_rows` (`:1635-1681`) only checks that each row's directory is non-empty. The driver already has the green log path (`green_log`, `:240`), the rows (`pack.rows`, `QaRow` at `src/pack.rs:137-142`) and the evidence dir (`crate::worker::evidence_dir`, `:414`). It just never uses them to cite.

**Change (proposed 2026-12-30).** Before it builds the checkpoint pack, the driver cites a handed row itself when all of these hold:
- The leaks report has no `fix` hit, so step 1 has nothing to change.
- The row is a `run` row (`is_run_proof`, `:1711-1718`), not `Human? = yes`, and has no `widths:`.
- Every test name in the row's inline code appears on a recognised **pass line** of the full green log, and on no fail or ignored line.
- At least one name matched.

For a cited row, the driver writes `cp-{n}/<key>/gate-transcript.txt` holding the log path and the matching lines. The row stays under `# QA rows`, marked `cited by the driver: cp-{n}/<key>/gate-transcript.txt`, so the worker lists it in its `**Prove:**` record and drives only the rest. One added sentence in `assets/contract-checkpoint.md` says so. The existing citation sentence stays verbatim: `tests/delivery_hardening.rs:304` and `tests/skills_bundle.rs:606` pin it, and the worker still cites rows the driver could not read. A row whose names match no pass line goes to the worker exactly as today.

The worker still spawns when every row is cited: it writes the CP record. Skipping it is OPEN-1's second half.

**Correction 2026-12-30.** The idea says "when step 1 left the tree unchanged". The driver cannot know that before the worker runs. "No `fix` hit under `# Leaks`" is the condition the driver can check.

**Accepted cost.**
- One pass-line recogniser per test runner. A runner not covered gets no auto-citation, which costs only today's worker time.
- A row naming only a test binary, such as PRD-040's "run `skills_bundle`", is never cited, because no pass line names a binary.

**Acceptance.**
- A fixture green log with `test polish_names_the_two_hazards_while_ux_drives ... ok`, and a row "run `cargo test --test skills_bundle polish_names_the_two_hazards_while_ux_drives`", gives that row a driver-written `gate-transcript.txt` holding that line. The pack marks the row cited.
- The same row is not cited when the log shows `... FAILED` or `... ignored` for the name, when leaks has a `fix` hit, when the row is `Human? = yes` or carries `widths:`, or when it names only `skills_bundle`.

## 5. FR-3 — a worker meets skill text newer than its binary with a rule, not a guess

**Today.** Pack contracts name the driver's own executable (`{factory}` → `paths::factory_command()`, `src/pack.rs:99-101`, `src/paths.rs:50-57`). Contract commands therefore always match the running binary. Skill text is different. It comes from the lane's checkout. In this repo `.claude/skills/*` are symlinks into the branch's `skills/`, and the text says bare `factory`, for example `factory docs gate --run --full` at `skills/polish/SKILL.md:151`. That resolves on `PATH` to the same installed binary. In a consumer repo, skills come from the installed binary (`factory init` / `factory skills update`), so the two match. Only a dogfood run of a PRD that adds a flag can read a skill newer than its binary, which is why both retros are from this repo. Nothing in `assets/autonomy.md` or the contracts tells a worker what to do then.

**Change (proposed 2026-12-30, OPEN-3 option a).** One rule in `assets/autonomy.md`. When `factory` rejects a flag or subcommand that skill text names ("unexpected argument", "unrecognized subcommand"), the skill text on this branch is ahead of the installed binary. Run `factory <subcommand> --help` and use the form it lists that does the same job, never block on it, and name the substitution in the retro's Framework friction. The pack header also states the running binary's version (`factory <version>`), so the worker can tell which side is older.

**Accepted cost.** The worker still substitutes, now by a stated rule. A flag with no older equivalent still cannot run. Neither retro hit that case. Option b (run the branch's own build) is weighed in OPEN-3.

**Acceptance.**
- The rule occurs once in `assets/autonomy.md` (asset-text test).
- A built polish or checkpoint pack's header carries the running binary's version.

## 6. Decisions log

- **OPEN-1** — FR-2: which runners get a pass-line recogniser, and does an all-cited checkpoint still spawn a worker?
  - *Runners.* (a) **Recommended:** cargo libtest (`test <path>::<name> ... ok`), Go `-v` (`--- PASS: Name`) and Pest/PHPUnit testdox (`✓ name`), the three dogfood stacks. (b) cargo only: smallest, but consumer runs gain nothing. (c) add Jest/Vitest and pytest `-v` now, with no evidence they are used. Each runner costs one regex and one fixture.
  - *Worker.* (a) **Recommended:** it still spawns: one code path for the CP record and the leaks list, and the saving is the per-row writing the retros named. (b) when every row is cited and leaks has no hits, the driver writes `CP-n` itself and skips the worker. That saves a whole spawn (minutes per checkpoint), but it is a second record writer, and `orphan_record_holds` / `accepted_only` (`src/checkpoint.rs:2023-2183`) need re-checking against it, in 046's territory.
- **OPEN-2** — a testguard dry run (`factory docs testguard --check`)? Evidence: one retro (PRD-039, `docs/archive/039-honest-polish-gate/retro.md:30`). That worker added a new test rather than strengthen `proceed_to_the_dead_polish_block_ships_without_a_third_worker` "to avoid an unauthorized-edit block". But it ran on 0.21.4, where that edit would not have blocked (`src/testguard.rs:31-33`, `:271-286`): it would have been a `decide` AD. **Recommended: leave the command out.** FR-1's autonomy line says an unlisted strengthening never halts, which removes the fear that caused it. Cost of the command: a CLI subcommand that has to rebuild the run's authorized list outside a run (the PRD list plus allow answers, `:1058-1086`).
- **OPEN-3** — FR-3: (a) **Recommended:** the autonomy rule plus the version in the pack header. Small and works for every stack, but the worker still substitutes. (b) In a factory checkout, put the lane's own build (`$CARGO_TARGET_DIR/debug`) first on the worker `PATH` (`src/worker.rs:940-946`). Bare `factory` in skill text would then run the branch code, while `{factory}` and the hook stay the installed driver (`hook_command(exe)`, `src/worker.rs:739`). Costs: the build may be stale or another feature's, because lanes share no target dir and polish may land in a lane whose last gate built another branch; two binaries write one docs store; it needs a "this is the factory crate" detector; and it collides with 044 in `src/worker.rs`. (c) Skill-text rule in `/prd`/`/slice`: a PRD that adds a flag its skill text uses ships a fallback line. That is a skills edit (version bump, cockpit pin) and relies on the author remembering.
- **OPEN-4** — the fix worker on a red `final` tier (idea 2026-12-05) and `GateCmds` without `final`? Evidence: none.
  - It was a PRD-037 second-opinion finding, parked (`docs/archive/037-checkpoint-final-tier/retro.md:17`). This repo declares no `final` (`docs/project.toml` `[docs]`), and no archived log holds a "gate red three times" block on a `final` tier (only 001 and 005 have one).
  - The idea's line refs have drifted: the inner-only rule is now `assets/contract-fix.md:9-10`, the pack is `src/pack.rs:410-440`, and `GateCmds` is `src/run.rs:244-247`.
  - `bash_kind` (`src/metrics.rs:109-130`) does miss a standalone `final`, but the fix contract forbids running it, so the miscount needs a worker breaking its contract.
  - **Recommended: leave both out** (§7). Cost if kept: a contract carve-out that lets a fix worker run a slow tier, and a `GateCmds` field in 047's file.

## 7. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml; `factory docs gate` prints it)*
**Surface**: CLI: the `factory run` driver (testguard, checkpoint pack, evidence directories) and the worker contracts.
**Harness**: gate-only. This repo has no UI harness. Driver behaviour is proven by fixture tests in `src/testguard.rs`, `src/checkpoint.rs` and `tests/`, and contract text by `tests/asset_text.rs` / `tests/skills_bundle.rs`.
**Seed state**: none needed. Each test builds its own temp git repo or fixture run.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test a_renamed_authorized_test_is_pinned_on_itself`: base `#[test] fn prev_test` + `#[test] fn sample`; HEAD renames `sample` and edits its body; with `tests/a.rs::sample` authorized → no violation; without it → one `Modified` for `tests/a.rs::sample`, not `prev_test` | test transcript | no |
| FR-1 | run `cargo test testguard_regression_corpus_keeps_unlisted_edits_and_non_allow_answers_denied` and `skip_and_delete_detection_covers_js_php_go_python_and_ignores_strings`: deletes and skips still detected after the attribution change | test transcript | no |
| FR-1 | run `cargo test --test asset_text autonomy_lets_an_authorized_test_be_renamed`: the rename/strengthen line occurs once in `assets/autonomy.md` | test transcript | no |
| FR-2 | run `cargo test the_driver_cites_a_row_the_green_gate_passed`: fixture checkpoint whose green log has `test <name> ... ok`; the stub worker writes nothing for that row; `cp-1/<key>/gate-transcript.txt` exists holding the pass line, and the checkpoint lands without a send-back | test transcript + the citation file's content | no |
| FR-2 | run `cargo test the_driver_leaves_unprovable_rows_to_the_worker`: the same row is not cited when the log shows `FAILED`/`ignored`, when leaks has a `fix` hit, for a `Human? = yes` row, a `widths:` row, and a row naming only a test binary; the stub's empty dir is sent back as today | test transcript | no |
| FR-3 | run `cargo test --test asset_text autonomy_says_how_to_meet_a_newer_skill_flag`, and `cargo test a_pack_header_names_the_running_binary_version` | test transcript | no |

## 8. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 9. Non-goals

- **#59 (bullet: "Test authorization by function, not file").** Correction 2026-12-30: the bullet's failure no longer happens. A slice's new test added to a file holding an authorized test never trips testguard, because a pure addition hunk is skipped (`src/testguard.rs:226-228`, pinned by `additive_and_new_test_files_do_not_violate`, `:1155`). Since v0.21.4 (22343ce, 2026-12-09) even an unlisted *edit* only lands as a `decide` AD; just deletes and skips park the run (`:31-33`). The issue (filed 2026-12-21 from a batch of retros) describes a run older than that binary, or a hunk that also deleted lines. The proposal, "/slice authorizes the file", would widen the grant: a bare-path entry lets the whole file be deleted and every test in it skipped (`:175`, `:189`). Not built. #59 stays open for its other bullets.
- **Not handled: a deletable mark on an `authorized_tests` entry.** Accepted 2026-12-30: the list already means "may update, skip or delete". The autonomy line says "skip, delete or weaken … unless … `authorized_tests` … names it" (`assets/autonomy.md:62`), and testguard lets an authorized `path::name` be deleted (`src/testguard.rs:233-237`). PRD-039's worker read it that way and deleted two tests. Revisit if an owner wants a listed test kept that a run deleted.
- **Not handled: `path::old -> new` syntax.** Accepted 2026-12-30: FR-1 makes the old name keep authorizing the renamed test (§3). Revisit if a rename across files is ever needed.
- **Not handled: an unlisted rename of a prefixed test (`test_x`, `TestX`, `it('…')`) parks the run as a deleted test** (`src/testguard.rs:230-247`). Accepted 2026-12-30: no run has hit it, and a listed one already passes. Revisit on the first such block.
- **Not handled: fix workers verifying a red `final` tier, and `final` in `GateCmds`/`bash_kind`.** Accepted 2026-12-30: evidence none (OPEN-4). Revisit on the first `RED_CAP` block whose failed command is `final`.
- **Not handled: running the lane's own build in dogfood runs** (OPEN-3 option b). Revisit if a branch-only flag has no older equivalent and a worker cannot substitute.
- Mutation probes (`red if:`) stay the builder's red check (`assets/contract-slice.md:9`). FR-2 never cites a builder task.

## 10. Verification notes

Checked on branch `drafts/2026-12-30` (tip 53e614f), 2026-12-30. **Re-verify at slice entry.** 046 and 047 are drafted in parallel and may move `src/checkpoint.rs` and `src/pack.rs` lines.

- `src/testguard.rs:31-33`: only `DeletedFile`/`DeletedTest`/`SkippedTest` block; `Modified` flows to polish and review (since 22343ce, in tags from v0.21.4, 2026-12-09).
- `src/testguard.rs:226-228`: a hunk with no removed lines is skipped, so new tests never violate.
- `src/testguard.rs:886-888`: hunk-header context wins over the base-file walk. Scratch repo 2026-12-30: a rename hunk's header names the previous `fn`.
- `src/testguard.rs:233-237`, `:175`, `:189`: an authorized `path::name` may be deleted; a bare path authorizes whole-file deletion and every hunk in the file.
- `src/testguard.rs:952-1000` with `src/closeout.rs:1293`: unlisted edits become one `decide` AD per new token.
- `assets/autonomy.md:62` is pinned verbatim by `tests/authorized_tests_guard.rs:14`. Add new lines, do not edit that one.
- `assets/contract-checkpoint.md:9`: the citation sentence is pinned by `tests/delivery_hardening.rs:304` and `tests/skills_bundle.rs:606`. FR-2 adds a sentence and keeps that one.
- `src/checkpoint.rs:240-241`: `green_log`/`green_cached`. A cached green's log is the earlier run's transcript of the same tree (`src/gatecache.rs:19`).
- `src/checkpoint.rs:1779-1822` `proof_test_tokens` only recognises `test_*`, `*Test`, `TestX`, `it_*` or quoted 4+ word names, so it sees none of this repo's unprefixed test names. FR-2 needs its own name rule (identifiers in the row's inline code matched against pass lines), not this one.
- `src/pack.rs:99-101` + `src/paths.rs:50-57`: `{factory}` is the driver's own exe. `src/worker.rs:739`: the hook command is an absolute exe path, so a `PATH` change would not swap the hook.
- `.claude/skills/*` are symlinks into `skills/` (this repo only); `skills/polish/SKILL.md:151` says bare `factory docs gate --run --full`.
- `docs/project.toml` `[docs]` declares no `final`. `GateCmds` is `src/run.rs:244-247` (gate, inner).
- `tests/fixture/gate-logs/zero-failed.log` is the only fixture holding `... ok` lines, so FR-2's recogniser cannot silently satisfy rows in existing checkpoint fixture tests. Re-check at slice entry.
- No existing test asserts the misattribution or the worker-only citation, so `authorized_tests` is empty.
