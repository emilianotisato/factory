---
number: 044
slug: worker-papercuts
title: "Worker papercuts: the push guard, the repo root, slow gates"
# type: feature | bugfix | enhancement | refactor
type: bugfix
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Draft. Three worker papercuts: the push guard denies `F=<factory path>; $F docs log add … <<EOF` when the body names push or gh; `factory docs` fails outside any git repo even with the worker's `FACTORY_REPO` set; and the worker contracts forbid backgrounding a gate that can outlast the 600 s Bash cap.
  Recon found the prose false positive is caused by a variable used as the program name, not by heredoc text, and that the lane-path note (#41 part 1) was already built. OPEN-1 (guard approach), OPEN-2 (fallback scope) and OPEN-3 (keep FR-3) hold it.
from_idea: "2026-12-29-worker-push-gh-guard-matches-prose-on-stdin"
closes: [40, 41, 43]
authorized_tests: [tests/fixture/hook/denied.json]
---

# PRD-044 — Worker papercuts: the push guard, the repo root, slow gates

## From idea 2026-12-29-worker-push-gh-guard-matches-prose-on-stdin

**Seen in PRD-039.** The worker hook's push/`gh` guard blocked `factory docs log add … --body-file -` because the heredoc body said "commit and push". The worker worked around it by writing bodies to files.

**Want.** The guard matches command words (argv after shell parsing), not text inside a heredoc or a quoted argument. A regression case pins `cat <<EOF | factory docs log add … --body-file -` with "git push" in the body as allowed.

> **Correction (2026-12-30, recon).** The guard already parses commands. `cat <<EOF | factory docs log add … --body-file -` with "git push" in the body is allowed today, and so is `factory docs idea add --body-file - <<'EOF'` with "commit and push" in the body. Both were replayed through the installed 0.22.3 `factory hook`. What PRD-039's polish worker actually sent was `F=/home/…/.cargo/bin/factory` followed by `$F docs log add 039 … --body-file - <<'EOF'` (run `039-20261222-e705`, worker `9f11fff2`). The program word `$F` is an expansion, so `reach()` answers `Unsure` (`src/cli/hook.rs:245-247`). `forbidden()` then denies any unsure command whose **whole text**, heredoc bodies included, `mentions()` gh or push (`:189`, `:201-225`). So the heredoc only matters because the variable made the guard unsure. The regression case the idea asks for already passes. FR-1 pins the shape that actually fails.

## 1. Why now

**Bugs hit:**

- **The guard denies `$F docs … <<EOF` bodies that only talk about pushing.** Every worker stream since 2026-10-11 was replayed through today's hook (the mining method is in §8). 128 `NEVER_HINT` denials were found. 103 of them are allowed by today's guard, cleared by PRD-009 FR-3 and later work. Of the 25 still denied, **20 have the shape `F=<absolute path>` then `$F docs log add|idea add … <<EOF`**, in 9 repos between 2026-10-14 and 2026-12-22. That is factory (PRDs 005, 009, 024, 026, 027, 039), cody-agent (031, 035, 049), prokeycloud (040, 081), flow (020, 029), arca-api, icg-cloud and timebilling. The last two are PRD-049 polish (cody-agent, 2026-12-12) and PRD-039 polish (factory, 2026-12-22). Issue #43 and #59 (bullet: "worker hook flagged a stdin body of ordinary prose") are reports of this. Each denial costs a round trip and a scratch file, and the scratch file causes the next bug.
- **`factory docs` fails when the worker runs it from outside the repo.** The worker streams hold 4 worker calls that failed with `not on the framework: . has neither …`: flow PRD-020, cody-agent PRD-035, prokeycloud PRD-081 and cody-agent PRD-051 (2026-12-28). Each was a polish worker that had `cd`'d into a scratch dir (`/tmp/polish-NNN/…`) or into the run dir. In two of them (flow 020 worker `51d1c688`, prokeycloud 081 worker `3286e226`), the same worker had just been denied by the guard and had moved its bodies into `/tmp` files because of it. Issue #41 (part 2) and #59 (bullet: "`factory docs idea add` and `factory docs log add` fail from a subdirectory") report this.

**Improvement:**

- **The contracts forbid what slow-gate workers have to do.** Five worker contracts say to run the inner loop "in the foreground … never background it". Claude Code kills a foreground Bash call at 600 s. In prokeycloud, 34 of 843 worker inner-loop runs went past 10 minutes, and several stopped at exactly 10.00 minutes, through 2026-11-26. Since 2026-11-01, workers have backgrounded a gate-like command 213 times across ~80 runs anyway. Issue #40 asks which rule wins. No repo has had a worker inner-loop run of 9.9 minutes or more since 2026-12-01 (prokeycloud moved to `prokeycloud-go`, max 4.3 min), so this pain is dormant, not gone (OPEN-3).

> **Correction (2026-12-30, recon): #41 part 1 is already built.** PRD-031 (`e2e9c5e`, 2026-11-27) made `docs log add` print `<path> updated (main checkout; the driver commits the log, so this lane's git status stays clean)` to stderr when the log is outside the cwd's repo (`src/cli/docs.rs:459-465`, `outside_cwd` `:796-799`). It also added the sentence "`docs log add` and `docs set` write to the main checkout (the driver commits them, so this lane's `git status` stays clean)" to `assets/contract-slice.md:5` and `assets/contract-polish.md:5`. Both are pinned by `tests/delivery_hardening.rs:509,527`. The issue was filed 2026-11-30 from a run on an older binary. Nothing is owed. `closes: [41]` covers it together with FR-2.

> **Correction (2026-12-30, recon): "fails from a subdirectory" is false for subdirectories of the repo.** `route()` takes its root from `git rev-parse --show-toplevel` (`src/cli/docs.rs:235`, `paths::repo_root` `src/paths.rs:251-270`) and has done since PRD-001. On this branch, `cd src && factory docs log show 042`, `cd docs/ideas && factory docs status` and `cd src/docs && factory docs check` all work. Every observed failure ran from a directory **outside any git repo**. FR-2 is sized to that.

Left alone on purpose: the PATH shims (`worker::ensure_shims`, `src/worker.rs:544-560`) and the hook's grep/ctx and pack-read rules.

## 2. Blast radius

- **Every worker on every provider that has the hook (Claude).** FR-1 loosens a guard. The only commands that change verdict are those whose program word is a variable assigned a literal earlier in the same script. Everything else the guard denied stays denied, proven by the corpus replay in FR-1's acceptance. Gemini and Codex workers do not run the hook. Their guard is the PATH shim, which this does not touch.
- **`factory docs` run outside any git repo.** Only that case changes (FR-2). A run inside a repo, including a fixture repo under `cargo test`, resolves as today, and `board_tree`'s same-repo check (`src/cli/docs.rs:274-279`) still keeps a fixture off the worker's board. One new risk: a test that runs `factory docs` from a non-git temp dir and expects `not on the framework` would, inside a worker, now resolve to the lane. FR-2's acceptance covers it.
- **Worker telemetry (overlap with PRD-047).** A backgrounded gate is recorded as one `worker`/`slice` gate row by the call that started it (`metrics::record_exit`, `src/metrics.rs:584-610`). Its `minutes` is that call's duration and its `red` is that call's result, not the gate's. FR-3 makes backgrounding legitimate, so the count can only get worse. Fixing the count is PRD-047's job. This PRD only names the gap.
- **Files another draft is likely to touch.** `assets/contract-slice.md` and `assets/contract-polish.md`: PRD-048 (decide vs fyi in the build contract) and PRD-043 (polish review at scale) may edit the same files. `assets/contract-fix.md`: PRD-045 (fix-worker final tier). `src/cli/docs.rs`: PRD-045 may touch testguard or the docs verbs. `src/metrics.rs`: PRD-047. `src/cli/hook.rs` and `tests/hook.rs` are this PRD's alone.

## 3. FR-1 — The guard reads a literal program variable

**Today.** `bash()` calls `guard()` first (`src/cli/hook.rs:116`). `forbidden()` parses the command with `shell::script()` (`:179`, `src/shell.rs:260`) and asks `reach()` about each simple command (`:181-188`). `reach()` skips leading assignment words (`:239`, `shell::is_assignment` `src/shell.rs:230-237`). Then, if the program word is an expansion (`expansion()`: `$`, backtick, glob or brace, `:227-229`), it returns `Unsure` (`:245-247`). An unsure command denies when the **raw text** `mentions()` gh or push as a word (`:189`), and that raw text includes every heredoc body. A standalone `F=/path` is a simple command of one assignment word, so `reach()` returns `Fine` for it (`:242-244`) and nothing remembers the value.

**Change (proposed 2026-12-30, pending OPEN-1).** `forbidden()` keeps a map of the variables the script assigns a literal value to. When a program word is exactly `$NAME`, `${NAME}`, `"$NAME"` or `"${NAME}"` and `NAME` is in the map, `reach()` judges the literal value as the program instead of answering `Unsure`. So `F=gh; $F pr merge 1` is `Forbidden`, `F=/bin/bash; $F <<EOF` reads the heredoc as a script, and `F=/…/factory; $F docs log add …` is `Fine`. Only these assignments count:

- a standalone assignment command, or one preceded by `export`
- appearing earlier in the same script
- with a value that holds no expansion (no `$`, backtick, glob or brace after the shell removes quotes)
- for a name the script assigns **exactly once**

Anything else stays unknown and keeps today's `Unsure` path. That includes a prefix assignment (`F=x cmd`, which does not reach `$F` in the same command), a second assignment of the same name anywhere (so a branch of an `if` cannot swap the value), an inherited variable (`$FACTORY`), and `F=$(which gh)`. `mentions()`, the shims and the unsure rule are unchanged.

**Accepted cost.** The guard now tracks state across a script's commands, a few dozen lines in `src/cli/hook.rs`. A worker that spells the program some other way (`alias`, a function, `eval "$F …"`) is still denied as today. *Why the alternatives lost (OPEN-1):* scanning only command words when unsure would also allow `$X <<EOF … gh pr merge … EOF` for an unknown `$X`, which loosens past the evidence. A contract line saying "call `{factory}` as given" relies on obedience, and 20 denials in 9 repos show the alias is a habit.

**Acceptance.**
- `F=/home/u/.cargo/bin/factory` followed by `$F docs log add 039 --kind note --title t --body-file - <<'EOF'` and a body that says "commit and git push", the same with `"$F"`, `${F}` and `; ` instead of a newline, and `F=/x/factory; $F docs idea add --title "guard blocks push" --body-file - <<'EOF' … EOF` all get no decision from `factory hook`.
- `F=gh; $F pr merge 1`, `export F=gh; "$F" api user`, `F=/usr/bin/git; $F push`, `F=bash; $F <<'EOF'` with `git push` in the body, `F=/x/factory; F=gh; $F pr list`, `F=$(which gh); $F pr merge 1`, `F=x $F <<'EOF'` with `gh pr merge` in the body, and `$FACTORY docs log add 1 --body-file - <<'EOF'` with `git push` in the body are all denied with `NEVER_HINT`.
- **Everything the old guard denied that this FR does not mean to allow stays denied, proven by replaying a regression corpus.** Every entry in `tests/fixture/hook/denied.json` → `denied` (121 today, including `$TOOL pr merge 1 # gh`, `"$GH" pr merge 1` and `"$GH" api user`) is still denied by `hook_guard_replays_the_denied_corpus_and_allowed_exceptions`. The corpus gains the 5 real denials that today's guard rightly keeps, written as neutral equivalents:
  - a `which -a git` and `git push` shim probe (factory PRD-027)
  - two `git push --dry-run` / `git push -h` probes (factory PRD-035)
  - a `gh api` advisory lookup (cody-agent PRD-040)
  - a python heredoc that calls `subprocess` with an argument naming push (icg-cloud PRD-022)

  The `allowed_on_purpose` list gains the `$F` shapes above. Only the factory-repo commands go in verbatim: bodies from client repos are rewritten as neutral prose before they enter this public repo.

## 4. FR-2 — `factory docs` outside any repo uses the worker's repo

**Today.** `route()` takes its root from `paths::repo_root(".")` and falls back to `.` when the cwd is not in a git repo (`src/cli/docs.rs:235`). The board verbs (`set`, `retro`, `status`, `log add`, `log show`) then move to `FACTORY_BOARD` only when it shares a git common dir with that root (`board_root` `:263-272`, `board_tree` `:274-279`). From `/tmp/polish-081`, the root is `.`, `git_common_dir(.)` is `None`, and every verb refuses with `not on the framework: . has neither …` (`:257-260`). The driver sets `FACTORY_REPO` (the lane) and `FACTORY_BOARD` (the main checkout) for every worker (`src/worker.rs:948-949`).

**Change (proposed 2026-12-30, scope pending OPEN-2).** When the cwd is not inside any git repo **and** `FACTORY_REPO` is set and non-empty, `route()` takes `paths::repo_root(FACTORY_REPO)` as the root. Everything after that is unchanged. Board verbs still move to `FACTORY_BOARD` through the same-repo check, and `idea add` writes the lane's `docs/ideas/` exactly as it does when run from inside the lane. A cwd inside a git repo never consults `FACTORY_REPO`. Outside a worker, with no `FACTORY_REPO`, the refusal is unchanged.

**Accepted cost.** A `factory docs` call from an unrelated non-git directory inside a worker acts on the worker's repo. That is the only repo a worker may act on, so this is the intent, not a leak. The stderr note "… updated (main checkout; …)" stays keyed to the cwd's repo (`outside_cwd`, `:796-799`) and does not print from outside one. That is accepted: the path is still the log's. *Why `FACTORY_REPO` over `FACTORY_BOARD` as the fallback:* it gives the same answer as running from inside the lane for every verb, `idea add` included. Starting from the board would put a worker's ideas in the main checkout, which nothing commits.

**Acceptance.**
- With `FACTORY_REPO=<lane>` and `FACTORY_BOARD=<main>` set and the cwd at a fresh non-git temp dir:
  - `factory docs log add 001 --kind note --title t --body-file -` exits 0 and appends to `<main>`'s `log.jsonl`
  - `factory docs idea add --title t --body-file -` writes under `<lane>/docs/ideas/`
  - `factory docs status` prints the board
- The same calls with `FACTORY_REPO` unset still exit 2 with `not on the framework`.
- `a_repo_with_no_docs_is_off_the_framework_until_init` (`tests/docs_v3.rs:188`) and `a_lane_writes_the_main_trees_board_and_ignores_another_repos` stay green unchanged.
- `cargo test` stays green when run with `FACTORY_REPO` and `FACTORY_BOARD` set to this checkout, as a worker runs it.

## 5. FR-3 — A gate that outlasts one Bash call runs in the background and is waited on

**Today.** Five contracts say to run the inner loop in the foreground and never background it:

- `assets/contract-slice.md:10`, `contract-merge.md:13`, `contract-fix.md:9` and `contract-ci-fix.md:9`: "**in the foreground, and time every run** — never background it and never end your turn while it runs"
- `assets/contract-polish.md:9`: "Run the inner-loop command when you change code; never background it."

The rule dates from PRD-001/005 (`e5da707`, `611dcd1`). Its point is the second half: a headless worker that ends its turn ends the session, and background work gets at most a 10-minute grace (`skills/polish/SKILL.md:57`). A foreground Bash call is capped at 600 s, so an inner loop longer than that cannot obey the first half. No test pins the passage.

**Change (proposed 2026-12-30, pending OPEN-3).** Each of the five lines keeps "time every run" and "never end your turn while it runs". It replaces "never background it" with one shared sentence: *"When a run can outlast one Bash call (600 s), start it in the background with its output and a last `exit=<code>` line going to a log, then wait for that line in foreground calls (`until grep -q '^exit=' <log>; do sleep 10; done`), and read the verdict from the log."* The contracts are binary assets (`include_str!`, `src/pack.rs:51-54`), not skills, so no bundle relock or version bump is owed.

**Accepted cost.** A backgrounded run's minutes and verdict are not in the worker's gate row (§2, PRD-047). A worker on a fast gate may background it for no reason. That is harmless as long as it waits, which the sentence requires. *Why not change the cap or detach the gate in the driver:* both are machinery for a pain that has been dormant since 2026-12-01.

**Acceptance.** `tests/skills_bundle.rs` pins the shared sentence once in each of the five contracts. It also asserts that none of them still says "never background it". Deleting the sentence from any one contract turns the test red.

## 6. Decisions log

- **OPEN-1 — How the guard stops denying `$F docs … <<EOF`?**
  - (a) **Recommended.** Resolve a program variable assigned a literal exactly once earlier in the script (FR-1). It is about 40 lines plus corpus cases, and the only loosening is that one shape. All 20 observed false positives clear in a simulation (replace `$F` by its literal, replay), and the 5 real denials stay denied.
  - (b) When unsure, run `mentions()` over the command words only, not heredoc bodies. Smaller, but it also allows an unknown `$X <<EOF` that feeds `gh pr merge` to a shell.
  - (c) Contract text: "call `{factory}` exactly as given, never through a variable". No code, but it relies on obedience against a habit seen in 9 repos.
  - (d) Put `factory` on the worker `PATH` (the shims dir) so contracts can say bare `factory` and the incentive to alias goes away. It touches pack rendering and every contract. Worth it only if (a) proves leaky.
- **OPEN-2 — How far FR-2's fallback reaches?**
  - (a) **Recommended.** Every `factory docs` verb, only when the cwd is in no git repo and `FACTORY_REPO` is set. One branch in `route()`.
  - (b) Only the board verbs plus `idea add`, the verbs seen failing. Same code plus a verb list that drifts.
  - (c) Also attended sessions (no `FACTORY_REPO`), by remembering the last repo. Evidence: none, recommend leave out.
- **OPEN-3 — Keep FR-3 while the pain is dormant?** The last worker inner-loop run of 9.9 minutes or more was 2026-11-26 (prokeycloud). The contradiction is still in five contracts, and workers break the rule routinely (213 backgrounded gate-like calls since 2026-11-01).
  - (a) **Recommended.** Keep it. It is text only, ends the contradiction #40 names, and costs one skill-text test.
  - (b) Retire it to a `Not handled:` line and reopen when a repo's inner loop passes 10 minutes again. That leaves #40 open.

## 7. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI. The worker's `PreToolUse` hook (`factory hook` on stdin JSON), `factory docs` verbs, and the worker contract text in packs.
**Harness**: none. This repo has no UI harness. Proofs are `cargo test` transcripts and skill-text tests.
**Seed state**: none needed. Tests build their own fixture repos and lane worktrees (`tests/harness/mod.rs`).

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test --test hook a_literal_program_variable_is_judged_by_its_value` and `cargo test --test hook hook_guard_replays_the_denied_corpus_and_allowed_exceptions`. The first feeds `factory hook` the §3 allowed and denied shapes. The second replays the grown corpus. | transcript | no |
| FR-2 | run `cargo test --test docs_v3 docs_outside_any_repo_use_the_workers_repo`: the §4 calls from a non-git temp dir, with and without `FACTORY_REPO` | transcript | no |
| FR-3 | run `cargo test --test skills_bundle worker_contracts_wait_on_a_backgrounded_gate` | transcript | no |

## 8. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 9. Non-goals

- **The PATH shims** (`src/worker.rs:544-560`, `GIT_SHIM`) stay as they are. They are the guard for Gemini and Codex workers, and none of the false positives came from them.
- **Gate telemetry for backgrounded runs** belongs to PRD-047 (§2).
- **#41 part 1** (say that the log lives in the main checkout) is already built (§1 correction).
- **Not handled: a subdirectory of the repo.** Accepted 2026-12-30: it already works (§1 correction). Revisit if a failure shows a cwd inside a repo, for example a nested git repo whose top level has no `docs/project.toml`.
- **Not handled: `factory docs` outside any repo in an attended session.** Accepted 2026-12-30: evidence: none. Every observed failure was a worker. Revisit if an attended report names it.
- **Not handled: other spellings of a program variable** (`alias`, shell functions, `eval "$F …"`, `F=…` assigned twice). Accepted 2026-12-30: no observed false positive uses them. Revisit if the denial mining in §10 finds one.

## 10. Verification notes

Checked on branch `drafts/2026-12-30`, 2026-12-30, against installed `factory 0.22.3`. **Re-verify at slice entry.**

- **Mining method (FR-1, FR-2 evidence).** Scan every `~/.local/share/factory/runs/*/workers/*.jsonl` for tool results that hold `NEVER_HINT`, or `not on the framework`, under 800 chars. Pair each with its command: Claude `tool_use` → `tool_result`, Gemini `step_update.tool_info`. Then replay each command through `factory hook` with `{"tool_name":"Bash","tool_input":{"command":…},"cwd":"/tmp"}`. Result: 128 denials, 103 allowed today, 25 denied. 20 of the 25 are `F=<path>` + `$F docs …`, and all 20 clear when `$F` is replaced by its literal. 5 are real.
- `src/cli/hook.rs:116` — `bash()` runs `guard()` before anything else.
- `src/cli/hook.rs:175-190` — `forbidden()`: `unsure && mentions(text)` over the raw text, heredocs included.
- `src/cli/hook.rs:201-225` — `mentions()`: gh or push as a word, `.push`/`->push`/`::push` exempt.
- `src/cli/hook.rs:236-247` — `reach()` skips assignments and reserved words, then `expansion(first)` → `Unsure`.
- `src/cli/hook.rs:331`, `:546` — `factory` falls through `interpreter()` to `Fine`. A literal `factory … <<EOF` is allowed today.
- `src/shell.rs:230-237` — `is_assignment`. `:243-256` — `Simple { words, stdin, writes }`, `Script { commands, unbalanced }`.
- `tests/hook.rs:299-327` — `hook_guard_replays_the_denied_corpus_and_allowed_exceptions` reads `tests/fixture/hook/denied.json` (121 `denied`, 6 `allowed_on_purpose`, last changed `bb2707b` PRD-019). Its only variable-program entries are `$TOOL pr merge 1 # gh`, `"$GH" pr merge 1` and `"$GH" api user`, all of which must stay denied.
- `src/cli/docs.rs:235` — root from `paths::repo_root(".")`, else `.`. `:263-279` — `board_root`/`board_tree` and the same-common-dir check. `:257-260` — the refusal text. `:459-465`, `:796-799` — the main-checkout stderr note (PRD-031).
- `src/paths.rs:251-270` — `repo_root` = `git rev-parse --show-toplevel`. Subdirectories resolve. Verified with `cd src && factory docs log show 042`.
- `src/worker.rs:948-949` — every worker gets `FACTORY_REPO` = its cwd (lane) and `FACTORY_BOARD` = the main checkout.
- `assets/contract-slice.md:5,10`, `contract-polish.md:5,9`, `contract-merge.md:13`, `contract-fix.md:9`, `contract-ci-fix.md:9` — the foreground rule. No test in `tests/` or `src/` pins "never background it".
- `src/pack.rs:51-54` — contracts are `include_str!` assets. `skills/bundle.lock` does not cover `assets/`, so no relock or cockpit pin move.
- `src/metrics.rs:584-610` — the worker gate row takes `minutes` and `red` from the one Bash call that ran the gate command.
- `factory.db` `gates` (source `worker`): prokeycloud has 34 of 843 runs over 10 min, the last at 10.00 min on 2026-11-26. No repo has a run of 9.9 minutes or more after 2026-12-01.
