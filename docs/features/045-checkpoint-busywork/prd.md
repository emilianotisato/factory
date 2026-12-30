---
number: 045
slug: checkpoint-busywork
title: "Checkpoints without busywork: test renames, gate-passed rows, the lane binary"
# type: feature | bugfix | enhancement | refactor
type: enhancement
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Agreed pending the final read. testguard pins a renamed test's hunk on that test; the checkpoint driver writes the citation file itself for each `run` row whose selected test names all pass in the green gate log (cargo, Go, pytest, Pest, PHPUnit testdox, Jest/Vitest), re-citing after a send-back; and an autonomy rule plus a `driver:` pack-header line tell a worker what to do when the `factory` on PATH rejects a flag from skill text.
  Every OPEN is settled. Left out: the testguard dry run, fix workers on a red `final`, and running the branch's own build.
from_idea: "2026-12-29-authorized-tests-allow-a-rename-and-say-update-vs"
authorized_tests: ["tests/closeout.rs::a_finished_board_polishes_ships_pushes_and_opens_the_draft_pr"]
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

- **A renamed authorized test is pinned on the wrong test.** In PRD-038 (retro, "testguard forces a test name to lie") the worker kept `upstream_pull_lists_and_triages_issues_to_idea_fold_and_drop` after FR-3 made it prove the opposite, because renaming the `fn` line got flagged. PRD-038 ran before v0.21.4, when any unlisted edit parked the run. Recon 2026-12-30 shows the bug is still there today, just quieter: the rename hunk is pinned on the test *above* the renamed one (§3). It lands as a `Review: decide` AD naming a test nobody touched. PRD-042's retro also kept a name that no longer fits, `polish_starts_ux_first_and_holds_tests`.
  - *Corrected 2026-12-30 (adversarial pass): an earlier draft said PRD-042 kept that name "for the same reason" (testguard). In fact its retro says "The slice ordered keeping it and the PRD's `authorized_tests` names it, so I kept the name" (`docs/archive/042-polish-ux-pass-rules/retro.md:25`). The autonomy line in FR-1 covers that reading too: an authorized test may be renamed.*
- **Skill text on the branch names a flag the lane binary lacks.** PRD-039 polish (`--run`) got "unexpected argument" from the `factory` on its PATH (`docs/archive/039-honest-polish-gate/retro.md:29`). PRD-037 polish found that the installed 0.21.2 "rejected `--full`" (`docs/archive/037-checkpoint-final-tier/retro.md:25`). Both workers improvised a fallback that happened to be right, and 039's retro says every run that changes a gate verb will hit this until the release.
  - *Corrected 2026-12-30 (adversarial pass): an earlier draft quoted "unexpected argument" for both runs. Only 039's retro quotes it; 037's says "rejected".*

**Improvements:**

- **Prove rows re-cite the gate.** In PRD-038, 040 and 042 (retro table, "Prove, at checkpoints" row) the worker wrote one citation file per row by hand: 4, 7 and 5 rows. PRD-039's retro saw the same four cited rows and said "keep".
  - *Corrected 2026-12-30 (adversarial pass): an earlier draft, and the idea above, said every handed row was a `run cargo test <name>`. In fact 3 of PRD-040's 7 rows name only a test binary (`run skills_bundle` twice, `run asset_text`; `docs/archive/040-proofs-that-prove/prd.md:124-126`), and FR-2 never cites those. The draft also said PRD-042's CP-1 record "lists five `gate-transcript.txt` citations and nothing else". In fact it lists `cp-1/FR-n/transcript.txt` for every row, "each also has cp-1/<key>/gate-transcript.txt" (`docs/archive/042-polish-ux-pass-rules/log.jsonl:1`): that worker ran each test again and also wrote a citation. So the saving FR-2 buys is the citation writing and, where a worker re-runs a test it could cite, that run.*

**Left alone deliberately:** the `authorized_tests` format (no `->` syntax, no deletable flag), the fix worker's inner-only rule, metrics classification and a testguard dry run. See §9 and the Decisions log (§6).

## 2. Blast radius

- **Consumer runs on every stack.** FR-1 changes which test a hunk is pinned on. That decides authorized vs unlisted, so a hunk that today becomes a misattributed `decide` AD will pass silently when it sits inside an authorized test. Deletes and skips keep their detection paths (`src/testguard.rs:172-269`), and the FR-1 regression corpus proves it.
- **Checkpoint evidence.** FR-2 writes files into `$FACTORY_EVIDENCE/cp-{n}/<key>/` before each checkpoint worker spawns. `unproven_rows` (`src/checkpoint.rs:1635-1681`) checks the same directories, so a wrong auto-citation would satisfy the driver. The safety is FR-2's rule: a row cites only when every name its command selects has a recognised pass line and no fail or skip line.
- **Pack header.** FR-3 adds a second header line to polish and checkpoint packs. The hook reads only the first line (`src/cli/hook.rs:46-51`), and the stub's `run dir:` match is multiline (`tests/stubs/claude:389`). One test pins the polish header byte for byte (`tests/closeout.rs:427`, in `a_finished_board_polishes_ships_pushes_and_opens_the_draft_pr`), so it is in `authorized_tests`.
- **Files other draft PRDs touch.**
  - `assets/autonomy.md`: PRD-048 edits lines 29, 50 and 63 and names 045 as a likely co-editor (048 `prd.md:54`). FR-1's line goes next to `:62`, directly above 048's `:63` edit, so whichever lands second rebases that hunk. FR-3's paragraph goes in `## Context hygiene` (`:83-86`), which 048 does not touch.
  - `src/pack.rs`: PRD-043 edits the polish pack (`src/pack.rs:103-115`, `:788`, `:809-817`). FR-3's polish header line is at `:828-832`, next to 043's lines. FR-2 and FR-3 also edit `for_checkpoint_env` (`:606-700`), which no other draft touches.
  - `src/checkpoint.rs`: no other draft edits it. PRD-046 names it as 045's (046 `prd.md:95`).
  - `src/testguard.rs`: 045 only. PRD-043 calls `is_test_path` and does not edit it (043 `prd.md:278`).
  - *Corrected 2026-12-30 (adversarial pass): an earlier draft said 048 edits `contract-build`, not these files. No `assets/contract-build.md` exists (048 `prd.md:45`), and 048 edits `assets/autonomy.md`. It also said 047 edits the pack caps in `for_checkpoint_env`. 047 found PRD-033 already built them, "Nothing to build" (047 `prd.md:80`). And it said 046 edits the checkpoint `run` loop. 046's only FR touches `src/docs/preflight.rs` (046 `prd.md:95`). No sequencing constraint is left.*
- **No skill edit.** FR-1 to FR-3 edit `assets/` and `src/` only, so no version bump or bundle relock is required.

## 3. FR-1 — testguard pins a hunk that starts on a test's own `fn` line to that test

**Today.** `enclosing_test_name` (`src/testguard.rs:879-905`) first tries the hunk header's function context (`:886-888`) and only then walks the base file back from `old_start`. With `-U0`, git's hunk header names the closest line *before* the hunk. A hunk that starts on `fn sample() {` (a rename, or a signature change) therefore gets the previous function as its context. Scratch reproduction 2026-12-30: renaming `fn sample` to `fn renamed` under `#[test]` yields `@@ -7,2 +7,7 @@ fn prev_test() {`. testguard pins the hunk on `prev_test`. `tests/a.rs::sample` in `authorized_tests` does not cover it, so it becomes `Kind::Modified` for `tests/a.rs::prev_test` (`:271-286`). It does not block (`:31-33`, since 22343ce, v0.21.4, 2026-12-09). It lands as an `unlisted pre-existing test edits` AD flagged `decide` (`:952-1000`, from `src/closeout.rs:1293`), naming the wrong test.

For names `test_decl_names` recognises (`#[test]` above in the same hunk, a `test_` prefix, Go `TestX`, Python `test_x`, PHP `testX`, JS `it('…')`, `:804-850`), a rename reads as a deleted test. It passes when the old name is authorized (`:233-237`), so the rename already works for those. The fix only has to cover the common Rust shape: `#[test]` untouched above an unprefixed `fn`.

**Corrections 2026-12-30.**
- The idea says the hunk moves "outside" the function and testguard "flags" it as if that halts the run. Since v0.21.4 it does not halt. It lands on the wrong test as a `decide` AD.
- `path::old -> new` is not needed. testguard always diffs `base...HEAD` and resolves names against the base tree (`:143-162`, `:893-904`). Once the hunk is pinned right, the old name keeps authorizing the renamed test for the rest of the run.

**Change (decided 2026-12-30).**
- When a hunk's first removed line declares a function (`name_in_line`, `:917-924`), that function encloses the hunk, ahead of the header context.
- One new line in `assets/autonomy.md`, next to the authorized-tests line (`:62`, left verbatim because `tests/authorized_tests_guard.rs:14` pins it): a test `authorized_tests` names may be renamed to state what it now asserts, and an edit that strengthens an unlisted pre-existing test never halts the run (it lands as a `Review: decide` AD).

**Accepted cost.** A hunk that starts on a `fn` line and runs on down into the next function is pinned on the first function only. That is the same one-name-per-hunk limit testguard already has. The alternative, a `->` syntax, lost because it needs the PRD author to foresee every rename, and the base-tree lookup makes it redundant.
- *Corrected 2026-12-30 (adversarial pass): an earlier draft said such a hunk could "also edit the tail of the function above". With `-U0` a hunk whose first removed line is the `fn` line holds only that line and lines below it.*

**Acceptance.**
- The scratch case (`#[test]` + `fn sample` renamed, body edited, `tests/a.rs::sample` authorized) yields no violation.
- Without the authorization, it yields one `Modified` violation for `tests/a.rs::sample`, not `prev_test`.
- The existing corpus (`testguard_regression_corpus_keeps_unlisted_edits_and_non_allow_answers_denied`, `ordinary_test_edit_is_non_blocking_while_deletes_and_skips_block`, `skip_and_delete_detection_covers_js_php_go_python_and_ignores_strings`) stays green unchanged.
- The rename/strengthen line occurs once in `assets/autonomy.md`, and the `:62` line is still the one `tests/authorized_tests_guard.rs:14` pins.

## 4. FR-2 — the driver cites the Prove rows its green gate already passed

**Today.** The checkpoint driver runs the gate (`src/checkpoint.rs:120-241`), scans leaks (`:242-247`), runs testguard (`:248-292`), then enters the worker loop (`:294`). Each pass of that loop builds the pack (`Pack::for_checkpoint_env`, `:367`), spawns one worker with every handed row, waits, and checks the evidence with `unproven_rows` (`:1635-1681`: each row's directory is a real, non-empty directory, and a `widths:` row has a file per width). The contract lets the worker cite a passing test from the full gate log by writing a citation file, but only "when step 1 left the tree unchanged" (`assets/contract-checkpoint.md:9`). A send-back renames all of `cp-{n}/` to `cp-{n}.sent-back-{k}/` (`:541`, `src/evidence.rs:10-28`) and loops to a fresh pack. The driver already has the green log path (`green_log`, `:240`), the leaks report and the evidence dir (`crate::worker::evidence_dir`, `:414`). The handed rows come from `crate::pack::handed_qa` (`src/pack.rs:1053`), which the pack builder calls at `:667`. The driver never uses any of these to cite.

**Change (decided 2026-12-30).**

*Where it runs.* In the worker loop, immediately before each `Pack::for_checkpoint_env` call, the driver computes the handed rows itself with `handed_qa` (the same call the pack makes) and cites. Because this runs on every pass, a send-back's rotation of `cp-{n}/` is followed by a fresh citation into the new `cp-{n}/` before the respawned worker's pack is built. The cited keys go to `for_checkpoint_env` as a new parameter; `Pack::for_checkpoint` (the test wrapper, `src/pack.rs:591`) passes none.

*When a row is cited.* All of these hold:
- The leaks scan ran and its report has no `fix` hit (`Report::fix_hits() == 0`, `src/leaks.rs:559`), so step 1 has nothing to change. A scan that did not run cites nothing.
- The row is a `run` row (`is_run_proof`, `src/checkpoint.rs:1711-1718`), not `Human? = yes`, and has no `widths:`.
- Its command spans select at least one name, and every selected name has a pass line in the **full** green log file (not the pack's tail) and no fail or skip line, by the rules below.

*Command spans.* Only the inline-code spans of the row's Proof cell that come before its first `:` outside a code span count (the whole cell when it has none). A span that is exactly `run` is dropped. Each remaining span is one of:
- a **runner command**, recognised by its leading words (below). It contributes its selection arguments as names. A runner command that selects no name (only a binary or a file, like `cargo test --test skills_bundle`) makes the row uncited.
- a **bare name**: one token with no whitespace, such as PRD-041's "run `a_stale_live_mod_is_updated_and_verified`". It matches an identifier runner's pass line (cargo, Go, pytest) by that runner's exact rule. PRD-040's "run `skills_bundle`" is a bare name that no pass line carries, so it is never cited.
- anything else (whitespace and no recognised runner). The row is uncited.

*Per runner.* The rules below live in a new module, `src/cite.rs`, as one pure function from (log text, Proof cell) to the matching pass lines, or none. The log is read line by line, ANSI colour codes stripped and leading whitespace trimmed. Regex metacharacters in a name (other than those a rule below allows) make the row uncited.

| Runner | Command words | Selected names | Pass line | Fail / skip line | Match |
|---|---|---|---|---|---|
| cargo libtest | `cargo test` | the positional tokens after `cargo test`: drop every token that starts with `-`, and the value after `--test`, `--bin`, `--example`, `--bench`, `-p`/`--package`, `-F`/`--features`, `--manifest-path`, `--target`, `--target-dir`, `-j`/`--jobs`, `--profile`, `--color`, `--message-format`, `--skip` | `test <path> ... ok` | `test <path> ... FAILED`, `... ignored` (with or without `, <reason>`) | exact: `<path>` equals the name or ends with `::<name>`. The `test` word of the line is never a name. |
| Go `-v` | `go test` | the `-run` value (`-run X` or `-run=X`): strip one leading `^` and trailing `$`, split on `\|`; each alternative must be `[A-Za-z0-9_/]+` | `--- PASS: <name> (<t>)` | `--- FAIL: <name>`, `--- SKIP: <name>` | exact |
| pytest `-v` | `pytest`, `python -m pytest`, `python3 -m pytest`, `uv run pytest`, `poetry run pytest` | the `-k` value when it is one identifier (any `and`/`or`/`not`/parenthesis: uncited); a positional node id holding `::`. A positional path without `::` selects a file: no name | `<nodeid> PASSED` | `<nodeid> FAILED`, `ERROR`, `SKIPPED`, `XFAIL`, `XPASS` | node id: equal, ignoring a trailing `[…]`. `-k` name: the last `::` segment, `[…]` stripped, equals it. |
| Pest | `pest`, `vendor/bin/pest`, `./vendor/bin/pest`, `php artisan test` | the `--filter` value (`--filter X`, `--filter=X`, quotes removed) | `✓ <text>` (U+2713, Collision's pass icon) or `✔ <text>` (U+2714) | `⨯` (U+2A2F), `✘` (U+2718), `-`, `…`, `↓`, `!`, `↩`, `∅`, `⚠` followed by text holding the name | free text: the name is a substring of `<text>` |
| PHPUnit testdox | `phpunit`, `vendor/bin/phpunit`, `./vendor/bin/phpunit` | the `--filter` value; for `Class::method` the part after the last `::` | `✔ <text>` (U+2714) or `✓ <text>` | as Pest | free text: the name, or its testdox form (a leading `test` dropped, camelCase and `_` split into words, compared case-insensitively), is a substring of `<text>` |
| Jest / Vitest | `jest`, `vitest`, `vitest run`, each optionally after `npx`, `pnpm`, `pnpm exec`, `yarn`, `bunx` | the `-t` / `--testNamePattern` value, quotes removed. Positional paths select files: no name | `✓ <text>` (U+2713) or `√ <text>` (Jest on Windows) | `✕` (U+2715), `×` (U+00D7), `○` (U+25CB), `✎`, `↓` followed by text holding the name | free text: the name is a substring of `<text>` |

Symbols checked 2026-12-30 against the sources: PHPUnit's TestDox `ResultPrinter` (✔ pass, ✘ fail/error, ↩ skipped, ∅ incomplete, ⚠ risky), Collision's `TestResult::makeIcon` used by Pest and `php artisan test` (✓, ⨯, `-`, `…`, `!`, `↓`), jest-util `specialChars.ts` (`✓`/`√`, `✕`/`×`, `○`, `✎`) and Vitest's reporter figures (`✓`, `×`, `↓`). Jest prints per-test lines only with `--verbose` (or a single test file) and Vitest only with `--reporter=verbose`; a gate that prints none gets no citation.

*What the driver writes.* For a cited row, `cp-{n}/<key>/gate-transcript.txt`: first line `gate log: <full log path>`, then each matching pass line verbatim. In the pack the row keeps its place under `# QA rows`, its key line marked `cited by the driver: cp-{n}/<key>/gate-transcript.txt`. One added sentence in `assets/contract-checkpoint.md` says a row so marked already holds its evidence: list it under `**Prove:**` with that file and drive only the other rows, unless you edited a file, in which case run it fresh. The existing citation sentence stays verbatim: `tests/delivery_hardening.rs:304` and `tests/skills_bundle.rs:606` pin it, and the worker still cites rows the driver could not read. A row that is not cited goes to the worker exactly as today.

*All rows cited.* The worker still spawns (OPEN-1, settled): it writes the CP record and the leaks list.

**Correction 2026-12-30.** The idea says "when step 1 left the tree unchanged". The driver cannot know that before the worker runs. "The leaks scan ran with no `fix` hit" is the condition the driver can check.

*Corrected 2026-12-30 (adversarial pass): an earlier draft said the name rule was "every test name in the row's inline code" and, in §10, "identifiers in the row's inline code". That cannot work: `cargo`, the binary `skills_bundle` and the libtest `test` word are identifiers too, and Pest names are free text. The rule is now the selection arguments of each command span, per runner, above. The draft also said the driver already has `pack.rows`; those exist only after `for_checkpoint_env` returns, so citing now calls `handed_qa` itself, before the pack.*

**Accepted cost.**
- One recogniser per runner, six in all. A runner not covered (nextest, RSpec, `go test` without `-v`, Jest without `--verbose`) gets no auto-citation, which costs only today's worker time.
- A row naming only a test binary or file, such as PRD-040's "run `skills_bundle`", is never cited, nor is a row whose span is a command factory does not recognise.
- Exact matching for cargo, Go and pytest is stricter than those runners' own substring filters: `cargo test foo` cites only a test whose path is `foo` or ends in `::foo`. Rows that rely on a substring filter go to the worker.
- The worker spawns even when it has nothing left to drive. Skipping it lost: it saves a spawn but makes the driver a second CP-record writer.

**Acceptance.**
- For each runner, a fixture log under `tests/fixture/gate-logs/` (`libtest.log`, `go-v.log`, `pytest-v.log`, `pest.log`, `phpunit-testdox.log`, `jest-vitest-verbose.log`) and a row naming one passing test cites that row with the matching line; the same row naming a test the log shows failed or skipped, a row naming two tests of which one passes, and a row that selects no name cite nothing.
- Cargo specifically: "run `cargo test --test skills_bundle polish_names_the_two_hazards_while_ux_drives`" against `test polish_names_the_two_hazards_while_ux_drives ... ok` is cited; "run `cargo test --test skills_bundle`" and "run `skills_bundle`" are not; "run `a_stale_live_mod_is_updated_and_verified`: …`other_span`…" is cited on its first span alone.
- In a fixture checkpoint whose green gate prints a libtest pass line, `cp-1/<key>/gate-transcript.txt` holds `gate log: ` and that line, the pack's key line is marked `cited by the driver:`, the stub worker still spawns and writes the CP record, and the checkpoint lands without a send-back.
- The same checkpoint does not cite when leaks has a `fix` hit, for a `Human? = yes` row, or for a `widths:` row; those rows reach the worker unmarked.
- After a send-back, the respawned worker's pack marks the row cited again and the new `cp-1/<key>/gate-transcript.txt` exists; the checkpoint lands on the second attempt.
- `Pack::for_checkpoint`'s existing callers in `src/pack.rs` tests compile and pass unchanged.

## 5. FR-3 — a worker meets skill text newer than its binary with a rule, not a guess

**Today.** Pack contracts name the driver's own executable (`{factory}` → `paths::factory_command()`, `src/pack.rs:99-101`, `src/paths.rs:50-57`), so contract commands always match the driver. Skill text is different. In this repo `.claude/skills/*` are symlinks into the branch's `skills/`, and the text says bare `factory`, for example `factory docs gate --run --full` at `skills/polish/SKILL.md:151`. Bare `factory` resolves on the worker's `PATH`, which can be a different binary from the driver's. In a consumer repo, skills come from the installed binary (`factory init` / `factory skills update`), so text and binary match unless the owner upgrades mid-run. Nothing in `assets/autonomy.md` or the contracts tells a worker what to do when a flag is rejected.

*Corrected 2026-12-30 (adversarial pass): an earlier draft said bare `factory` "resolves on PATH to the same installed binary" and that a header version would show "which side is older". PRD-039 shows otherwise: its Knobs line records the driver as `factory 0.21.3` (`docs/archive/039-honest-polish-gate/retro.md:58`) while its polish worker reports "the installed 0.21.4" rejecting `--run` (`:29`); the owner probably upgraded mid-run. A header carrying the driver's version cannot name the binary that rejected the flag, and skill text carries no version to compare with. So the rule now has the worker ask the PATH binary for its own version.*

**Change (decided 2026-12-30, OPEN-3 option a).**
- One paragraph at the end of `## Context hygiene` in `assets/autonomy.md` (`:83-86`, outside every builder cut, so every worker reads it): when `factory` rejects a flag or subcommand that skill text names ("unexpected argument", "unrecognized subcommand"), the skill text is ahead of the binary on your `PATH`. Run `factory --version` (the PATH binary) and compare it with the pack header's `driver:` line (the binary running this run; they may differ). Run `factory <subcommand> --help` and use the form it documents for the same job. Never block on it. Log an `AD` with `Review: fyi` naming the rejected form, the form used, and both versions.
- Polish and checkpoint packs, the two roles that run skill text, gain a second header line after the `factory-pack files:` line (and, in polish, after `run dir:`): `<!-- driver: factory <CARGO_PKG_VERSION> (this run's binary; the factory on PATH may differ) -->`. The literal `driver: factory ` is one constant in `src/pack.rs`, used by the header and quoted by the autonomy paragraph.

**Accepted cost.** The worker still substitutes, now by a stated rule, and each substitution is one `fyi` AD in the PR body. A flag with no older equivalent still cannot run; neither retro hit that case. Builder, fix and CI-fix packs get no header line: their headers are pinned by tests (`tests/loop.rs:244`, `:357`, `tests/closeout.rs:1044`) and their workers run contract commands, not skill text. Option b (put the branch's own build on PATH) lost: the build may be stale or another branch's, two binaries would write one docs store, and it needs a "this is the factory crate" detector (§9).

**Acceptance.**
- `assets/autonomy.md` holds the paragraph once, outside the builder cut (it is in `pack::builder_autonomy()` too), and it names `factory --version`, `--help`, `Review: fyi` and the `driver: factory ` literal.
- A built polish pack and a built checkpoint pack each carry `<!-- driver: factory <CARGO_PKG_VERSION>` on their second header line (polish: third, after `run dir:`), and the autonomy text in the same pack contains the same `driver: factory ` constant, so the line the rule points at is the line the pack carries.
- `tests/closeout.rs::a_finished_board_polishes_ships_pushes_and_opens_the_draft_pr` is updated for the new polish header line and passes.

## 6. Decisions log

- ~~**OPEN-1** — FR-2: which runners get a pass-line recogniser, and does an all-cited checkpoint still spawn a worker?~~ Settled 2026-12-30: the most commonly used runners, not only the dogfood three: cargo libtest, Go `-v`, pytest `-v`, Pest, PHPUnit testdox and Jest/Vitest, one recogniser and one fixture each (§4 table; PHPUnit's ✔ U+2714 and Collision's ✓ U+2713 both counted). An all-cited checkpoint still spawns its worker. Lost: cargo only (consumer runs gain nothing); the driver writing `CP-n` itself and skipping the worker (a second record writer, `orphan_record_holds` / `accepted_only` at `src/checkpoint.rs:2023-2183` to re-check).
- ~~**OPEN-2** — a testguard dry run (`factory docs testguard --check`)?~~ Settled 2026-12-30: left out (§9). Evidence was one retro (PRD-039, `docs/archive/039-honest-polish-gate/retro.md:30`): the worker added a new test rather than strengthen `proceed_to_the_dead_polish_block_ships_without_a_third_worker` "to avoid an unauthorized-edit block".
  - *Corrected 2026-12-30 (adversarial pass): an earlier draft said that run used 0.21.4, where the edit would not have blocked. In fact its driver was `factory 0.21.3` (`retro.md:58`), which did block plain edits: the run's `BLOCK-3` lists `tests/checkpoints.rs::a_final_command_runs_only_when_every_slice_is_done` with "revert the unlisted test edits" (`docs/archive/039-honest-polish-gate/log.jsonl:10`; also `:6`). The fear was justified then. It is gone now: today's binary blocks only deletes and skips (`src/testguard.rs:31-33`, block text "deletions/skips" at `:926-937`), and FR-1's autonomy line says so to the worker.*
- ~~**OPEN-3** — FR-3: the autonomy rule plus a version in the pack header, the lane's own build on the worker PATH, or a skill-text fallback rule?~~ Settled 2026-12-30: (a), the autonomy rule plus the driver's version in the pack header, reworked by the adversarial pass so the worker compares it with `factory --version` (§5). Lost: (b) the lane's own build, stale or another branch's, two binaries on one docs store, a crate detector, and a collision with 044 in `src/worker.rs`; (c) a `/prd`/`/slice` rule that a flag-adding PRD ship a fallback line, a skills edit that relies on the author remembering.
- ~~**OPEN-4** — the fix worker on a red `final` tier (idea 2026-12-05) and `GateCmds` without `final`?~~ Settled 2026-12-30: left out (§9). Evidence none: a PRD-037 second-opinion finding, parked (`docs/archive/037-checkpoint-final-tier/retro.md:17`); this repo declares no `final`; no archived log holds a "gate red three times" block on a `final` tier (only 001 and 005 have one). The idea's refs have drifted: the inner-only rule is `assets/contract-fix.md:9-10`, the pack `src/pack.rs:410-440`, `GateCmds` `src/run.rs:244-247`. `bash_kind` (`src/metrics.rs:109-130`) misses a standalone `final`, but only a worker breaking the fix contract would run one.

## 7. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml; `factory docs gate` prints it)*
**Surface**: CLI: the `factory run` driver (testguard, checkpoint pack, evidence directories) and the worker contracts.
**Harness**: gate-only. This repo has no UI harness. Driver behaviour is proven by fixture tests in `src/testguard.rs`, `src/cite.rs` (new), `src/pack.rs` and `tests/checkpoints.rs`, and contract text by `tests/asset_text.rs`.
**Seed state**: none needed. Each test builds its own temp git repo or fixture run. The checkpoint fixture gate `tests/fixture/gate.sh` prints nothing when green, so FR-2's fixture runs copy a new `tests/fixture/gate-passes.sh` into place the way `a_red_gate_block_names_the_failure` copies `gate-pest.sh` (`tests/checkpoints.rs:1323-1330`): it behaves like `gate.sh` and, when green, prints `scenario/passes` if present.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test a_renamed_authorized_test_is_pinned_on_itself`: base `#[test] fn prev_test` + `#[test] fn sample`; HEAD renames `sample` and edits its body; with `tests/a.rs::sample` authorized → no violation; without it → one `Modified` for `tests/a.rs::sample`, not `prev_test` | test transcript | no |
| FR-1 | run `cargo test testguard_regression_corpus_keeps_unlisted_edits_and_non_allow_answers_denied`, `ordinary_test_edit_is_non_blocking_while_deletes_and_skips_block` and `skip_and_delete_detection_covers_js_php_go_python_and_ignores_strings`: deletes and skips still detected after the attribution change | test transcript | no |
| FR-1 | run `cargo test --test asset_text autonomy_lets_an_authorized_test_be_renamed`: the rename/strengthen line occurs once in `assets/autonomy.md`, and `cargo test --test authorized_tests_guard` stays green | test transcript | no |
| FR-2 | run `cargo test cargo_pass_lines_cite_only_selected_names`, `go_pass_lines_cite_run_names`, `pytest_pass_lines_cite_k_names_and_node_ids`, `pest_pass_lines_cite_filter_text`, `phpunit_testdox_pass_lines_cite_filter_names` and `jest_and_vitest_pass_lines_cite_t_text`: per fixture log, a passing name cites with its line; a failed or skipped name, one of two names passing, and a name-less command cite nothing | test transcript | no |
| FR-2 | run `cargo test only_command_spans_before_the_first_colon_select_names`: `cargo test --test skills_bundle`, bare `skills_bundle` and a whitespace span that is no runner cite nothing; a bare name before `:` cites and spans after it are ignored | test transcript | no |
| FR-2 | run `cargo test --test checkpoints the_driver_cites_a_row_the_green_gate_passed`: one-row fixture, gate prints `test <name> ... ok`; the stub writes nothing for that row but still spawns and writes `CP-1`; `cp-1/<key>/gate-transcript.txt` holds `gate log: ` and the line, the pack line says `cited by the driver:`, the checkpoint lands without a send-back | test transcript + the citation file's content | no |
| FR-2 | run `cargo test --test checkpoints the_driver_leaves_unprovable_rows_to_the_worker`: with a leaks `fix` hit, a `Human? = yes` row and a `widths:` row, nothing is cited and the stub's empty dirs are sent back as today | test transcript | no |
| FR-2 | run `cargo test --test checkpoints a_sent_back_checkpoint_re_cites_its_driver_rows`: a cited row plus a row the stub leaves empty on attempt 1; after the send-back the respawn's pack marks the first row cited again, `cp-1/<key>/gate-transcript.txt` exists beside `cp-1.sent-back-1/`, and the checkpoint lands on attempt 2 | test transcript | no |
| FR-3 | run `cargo test --test asset_text autonomy_says_how_to_meet_a_newer_skill_flag`, `cargo test polish_and_checkpoint_pack_headers_name_the_driver_version` and `cargo test --test closeout a_finished_board_polishes_ships_pushes_and_opens_the_draft_pr` | test transcript | no |

## 8. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 9. Non-goals

- **#59 (bullet: "Test authorization by function, not file").** Correction 2026-12-30: the bullet's failure no longer happens. A slice's new test added to a file holding an authorized test never trips testguard, because a pure addition hunk is skipped (`src/testguard.rs:226-228`, pinned by `additive_and_new_test_files_do_not_violate`, `:1155`). Since v0.21.4 (22343ce, 2026-12-09) even an unlisted *edit* only lands as a `decide` AD; just deletes and skips park the run (`:31-33`). The issue (filed 2026-12-21 from a batch of retros, checked with `gh issue view 59`) describes a run older than that binary, or a hunk that also deleted lines. The proposal, "/slice authorizes the file", would widen the grant: a bare-path entry lets the whole file be deleted and every test in it skipped (`:175`, `:189`). Not built. #59 stays open for its other bullets.
- **Not handled: a deletable mark on an `authorized_tests` entry.** Accepted 2026-12-30: the list already means "may update, skip or delete". The autonomy line says "skip, delete or weaken … unless … `authorized_tests` … names it" (`assets/autonomy.md:62`), and testguard lets an authorized `path::name` be deleted (`src/testguard.rs:233-237`). PRD-039's worker read it that way and deleted two tests. Revisit if an owner wants a listed test kept that a run deleted.
- **Not handled: `path::old -> new` syntax.** Accepted 2026-12-30: FR-1 makes the old name keep authorizing the renamed test (§3). Revisit if a rename across files is ever needed.
- **Not handled: an unlisted rename of a prefixed test (`test_x`, `TestX`, `it('…')`) parks the run as a deleted test** (`src/testguard.rs:230-247`). Accepted 2026-12-30: no run has hit it, and a listed one already passes. Revisit on the first such block.
- **Not handled: a testguard dry run (`factory docs testguard --check`).** Left out 2026-12-30 (OPEN-2): its one piece of evidence came from a 0.21.3 driver that blocked plain edits; today's binary does not, and FR-1's autonomy line tells the worker so. Revisit if a retro on a binary from v0.21.4 on says a worker avoided strengthening a test for fear of a block.
- **Not handled: fix workers verifying a red `final` tier, and `final` in `GateCmds`/`bash_kind`.** Left out 2026-12-30 (OPEN-4): evidence none. Revisit on the first `RED_CAP` block whose failed command is `final`.
- **Not handled: running the lane's own build in dogfood runs** (OPEN-3 option b). Revisit if a branch-only flag has no older equivalent and a worker cannot substitute.
- **Not handled: skipping the checkpoint worker when every row is cited** (OPEN-1). Revisit if checkpoint retros show all-cited workers doing nothing but the record.
- **Not handled: runners beyond the six** (nextest, RSpec, Mocha, `go test` without `-v`). Revisit when a consumer stack's retro shows hand-written citations for one.
- Mutation probes (`red if:`) stay the builder's red check (`assets/contract-slice.md:9`). FR-2 never cites a builder task.

## 10. Verification notes

Checked on branch `drafts/2026-12-30` (tip dececcc), 2026-12-30; revised the same day after the adversarial pass. **Re-verify at slice entry.** 043 and 048 are drafted in parallel and may move `src/pack.rs` and `assets/autonomy.md` lines.

- `src/testguard.rs:31-33`: only `DeletedFile`/`DeletedTest`/`SkippedTest` block; `Modified` flows to polish and review (since 22343ce, in tags from v0.21.4, 2026-12-09). `:926-937` `format_block_body` now says "deletions/skips"; PRD-039's 0.21.3 blocks said "revert the unlisted test edits".
- `src/testguard.rs:226-228`: a hunk with no removed lines is skipped, so new tests never violate.
- `src/testguard.rs:886-888`: hunk-header context wins over the base-file walk. Scratch repo 2026-12-30: a rename hunk's header names the previous `fn`.
- `src/testguard.rs:233-237`, `:175`, `:189`: an authorized `path::name` may be deleted; a bare path authorizes whole-file deletion and every hunk in the file.
- `src/testguard.rs:952-1000` with `src/closeout.rs:1293`: unlisted edits become one `decide` AD per new token.
- `assets/autonomy.md:62` is pinned verbatim by `tests/authorized_tests_guard.rs:14`. Add new lines, do not edit that one. `:83-86` `## Context hygiene` sits outside every `<!-- builder: cut -->` block (`:31-45`, `:92-97`, `:103-106`, `:109-122`).
- `assets/contract-checkpoint.md:9`: the citation sentence is pinned by `tests/delivery_hardening.rs:304` and `tests/skills_bundle.rs:606`. FR-2 adds a sentence and keeps that one.
- `src/checkpoint.rs:240-241`: `green_log`/`green_cached`. A cached green's log is the earlier run's transcript of the same tree (`src/gatecache.rs:19`). `:367` `Pack::for_checkpoint_env` inside the worker loop; `:541` the send-back rotation, then `continue`.
- `src/pack.rs:1053` `handed_qa` is `pub` and needs only repo, board, covers and the PRD text; `:667` is where the pack calls it. `src/leaks.rs:559` `Report::fix_hits`.
- `src/checkpoint.rs:1779-1822` `proof_test_tokens` only recognises `test_*`, `*Test`, `TestX`, `it_*` or quoted 4+ word names, so it sees none of this repo's unprefixed test names. FR-2's selection rule (§4) is separate; `missing_named_tests` keeps using `proof_test_tokens`.
- `tests/fixture/gate.sh` prints nothing when green; `tests/fixture/gate-logs/zero-failed.log` is read only by `src/excerpt.rs:423`. *Corrected 2026-12-30 (adversarial pass): an earlier note said that fixture keeps FR-2 from satisfying rows in existing checkpoint tests. The real reason is that the checkpoint fixture gate prints no pass line, which is also why FR-2's fixture runs need `gate-passes.sh`.*
- `src/pack.rs:99-101` + `src/paths.rs:50-57`: `{factory}` is the driver's own exe. `src/worker.rs:739`: the hook command is an absolute exe path. `src/pack.rs:704` checkpoint and `:828-832` polish headers; `src/cli/hook.rs:46-51` parses the first line only.
- `.claude/skills/*` are symlinks into `skills/` (this repo only); `skills/polish/SKILL.md:151` says bare `factory docs gate --run --full`. `factory --version` prints `factory <version>`.
- `docs/project.toml` `[docs]` declares no `final`. `GateCmds` is `src/run.rs:244-247` (gate, inner).
- `authorized_tests` holds the one test FR-3 changes. No existing test asserts the misattribution or the worker-only citation.
