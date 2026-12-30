---
number: 044
slug: worker-papercuts
title: "Worker papercuts: the push guard, the repo root, slow gates"
# type: feature | bugfix | enhancement | refactor
type: bugfix
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Agreed pending the final read (OPEN-1..3 settled 2026-12-30). FR-1: the push guard judges `$F` by its value when `F` is bound once, at top level, to one literal word, so `F=<factory path>; $F docs log add … <<EOF` is no longer denied for a body that names push or gh. FR-2: `factory docs` run outside any git repo uses the worker's `FACTORY_REPO`.
  FR-3: the five worker contracts drop "never background it" for a background-and-wait rule for runs that can outlast one Bash call. #41 part 1 was already built.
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

- **The guard denies `$F docs … <<EOF` bodies that only talk about pushing.** Every worker stream since 2026-10-11 was replayed through today's hook (the mining method is in §10). 128 `NEVER_HINT` denials were found. 103 of them are allowed by today's guard, cleared by PRD-009 FR-3 and later work. Of the 25 still denied, **20 have the shape `F=<absolute path>` then `$F docs log add|idea add …`**, in 7 repos between 2026-10-14 and 2026-12-22: factory (PRDs 005, 009, 024, 026, 027, 039; 10 commands), cody-agent (035, 049), prokeycloud (040, 081), flow (020, 029), arca-api (030, 031), icg-cloud (022) and timebilling (002). *Corrected 2026-12-30 (adversarial pass): an earlier draft said "9 repos" and put PRD-031 in cody-agent. It names 7 repos, and run `031-20261103-dbf0` is arca-api's (`factory.db` `runs.repo`).* The trigger word is in a heredoc body, a piped `printf`/`echo` line, a title or a body file's name (`ad-push.md`). The last two are PRD-049 polish (cody-agent, 2026-12-12) and PRD-039 polish (factory, 2026-12-22). Issue #43 and #59 (bullet: "worker hook flagged a stdin body of ordinary prose") are reports of this. Each denial costs a round trip and a scratch file, and the scratch file causes the next bug.
- **`factory docs` fails when the worker runs it from outside the repo.** The worker streams hold 4 worker calls that failed with `not on the framework: . has neither …`: flow PRD-020, cody-agent PRD-035, prokeycloud PRD-081 and cody-agent PRD-051 (2026-12-28). Each was a polish worker that had `cd`'d into a scratch dir (`/tmp/polish-NNN/…`) or into the run dir. In two of them (flow 020 worker `51d1c688`, prokeycloud 081 worker `3286e226`), the same worker had just been denied by the guard and had moved its bodies into `/tmp` files because of it. Issue #41 (part 2) and #59 (bullet: "`factory docs idea add` and `factory docs log add` fail from a subdirectory") report this.

**Improvement:**

- **The contracts forbid what slow-gate workers already do.** Four worker contracts say to run the inner loop "**in the foreground, and time every run** — never background it", and the polish contract says "never background it" (§5). A foreground Bash call in Claude Code times out at 120 s by default and at most 600 s (`timeout: 600000`). At its timeout the command is **moved to the background**, not killed: run `088-20261125-b53a` (prokeycloud) has a gate call with `timeout: 600000` answered "Command did not complete within its 600s timeout and was moved to the background". In prokeycloud, 35 of 843 worker gate rows stop at 10.00 minutes (2026-11-11 to 2026-11-26), which is that move. Since 2026-12-01, 5 worker gate rows (prokeycloud-go and cody-agent) stop at 2.00 minutes, which matches the 120 s default move. Workers also start gate-like commands with `run_in_background: true` on purpose: 153 calls in 67 runs since 2026-11-01. Issue #40 asks which rule wins.

> *Corrected 2026-12-30 (adversarial pass): an earlier draft said "Claude Code kills a foreground Bash call at 600 s" and "34 of 843 worker inner-loop runs went past 10 minutes". In fact, 600 s is only the ceiling. The default is 120 s (`BASH_DEFAULT_TIMEOUT_MS`, `BASH_MAX_TIMEOUT_MS`; the driver sets neither, `src/worker.rs:900-949`), and a call at its timeout moves to the background. The `gates` rows at 10.00 are calls that hit the 600 s ceiling. The one prokeycloud row above that (12.6 min) can only be `minutes()` falling back to the next call's timestamp (`src/metrics.rs:217-221`). The draft's "dormant since 2026-12-01" counted only rows of 9.9 minutes or more and missed the 2.00-minute rows. It also counted 213 backgrounded calls, and this pass's narrower count of explicit `run_in_background` calls finds 153.*

> **Correction (2026-12-30, recon): #41 part 1 is already built.** PRD-031 (`e2e9c5e`, 2026-11-27) made `docs log add` print `<path> updated (main checkout; the driver commits the log, so this lane's git status stays clean)` to stderr when the log is outside the cwd's repo (`src/cli/docs.rs:459-466`, `outside_cwd` `:796-799`). It also added the sentence "`docs log add` and `docs set` write to the main checkout (the driver commits them, so this lane's `git status` stays clean)" to `assets/contract-slice.md:5` and `assets/contract-polish.md:5`. Both are pinned by `tests/delivery_hardening.rs:509,527`. The issue was filed 2026-11-30 from a run on an older binary. Nothing is owed. `closes: [41]` covers it together with FR-2.

> **Correction (2026-12-30, recon): "fails from a subdirectory" is false for subdirectories of the repo.** `route()` takes its root from `git rev-parse --show-toplevel` (`src/cli/docs.rs:235`, `paths::repo_root` `src/paths.rs:251-270`) and has done since PRD-001. On this branch, `cd src && factory docs log show 042`, `cd docs/ideas && factory docs status` and `cd src/docs && factory docs check` all work. Every observed failure ran from a directory **outside any git repo**. FR-2 is sized to that.

Left alone on purpose: the PATH shims (`worker::ensure_shims`, `src/worker.rs:545-562`) and the hook's grep/ctx and pack-read rules.

## 2. Blast radius

- **Every worker on every provider that has the hook (Claude).** FR-1 loosens a guard. A command changes verdict only when its program word is `$NAME` or `${NAME}` for a variable that meets all five of FR-1's conditions. That command is then judged exactly as if the bound word were written in place of `$NAME`, so it is allowed only where the literal spelling is already allowed. *Corrected 2026-12-30 (adversarial pass): an earlier draft said "the only commands that change verdict are those whose program word is a variable assigned a literal earlier". Under that rule `F='gh pr'; $F merge 1` and `F='git push'; $F` would have been allowed. Bash splits the unquoted value, but the parser drops quoting (`src/shell.rs:399`), and `shell::program("gh pr")` falls through `interpreter()` to `Fine` (`src/cli/hook.rs:331`, `:546`). It also missed assignments inside a subshell or substitution, which `shell::script()` flattens into the same list (`src/shell.rs:319-323`, `:360-363`), and `F+=`, which `is_assignment` does not recognise (`:230-237`).* The one way left to change a bound value out of sight is a sourced file (`. ./x.sh`). That is the blind spot the guard already declares for script files (`src/cli/hook.rs:161`). Everything else the guard denied stays denied, which the corpus replay in FR-1's acceptance proves. Gemini and Codex workers do not run the hook. Their guard is the PATH shim, which this does not touch.
- **`factory docs` run outside any git repo.** Only that case changes (FR-2). A run inside a repo, including a fixture repo under `cargo test`, resolves as today, and `board_tree`'s same-repo check (`src/cli/docs.rs:274-279`) still keeps a fixture off the worker's board. Every test that expects `not on the framework` runs from a `git init`'d dir (`tests/docs_v3.rs:189`, `tests/docs_check.rs:85-90`), so none of them moves. FR-2's acceptance pins this with the worker env set.
- **Worker telemetry (overlap with PRD-047).** A backgrounded gate is recorded as one `worker`/`slice` gate row by the call that started it (`metrics::record_exit`, `src/metrics.rs:564-611`). Its `minutes` is that call's duration and its `red` is that call's result, not the gate's. FR-3 makes backgrounding legitimate, so the count can only get worse. Fixing the count is PRD-047's job. This PRD only names the gap.
- **Files another draft touches.** `assets/contract-fix.md:9-10`: PRD-045 may rewrite the fix worker's inner-only rule there (its OPEN on the `final` tier), and FR-3 edits `:9`. Whichever lands second rebases. PRD-043 edits `skills/polish/SKILL.md`, not `assets/contract-polish.md`. Its OPEN-7 (how a headless worker waits for a background collect, recommended "leave it") is the same wait question, and FR-3's wording does not settle it. PRD-048 edits `assets/autonomy.md`, which the contracts defer to, not the contract lines FR-3 edits. `src/metrics.rs`: PRD-047, and PRD-045 if its OPEN-4 is taken. `src/cli/hook.rs`, `src/shell.rs`, `src/cli/docs.rs` and `tests/hook.rs` are this PRD's alone. *Corrected 2026-12-30 (adversarial pass): an earlier draft said PRD-048 and PRD-043 may edit `contract-slice.md`/`contract-polish.md`, and that PRD-045 may touch `src/cli/docs.rs`. None of the three does.*

## 3. FR-1 — The guard reads a literal program variable

**Today.** `bash()` calls `guard()` first (`src/cli/hook.rs:116`). `forbidden()` parses the command with `shell::script()` (`:179`, `src/shell.rs:260`) and asks `reach()` about each simple command (`:181-188`). `reach()` skips leading assignment words (`:239`, `shell::is_assignment` `src/shell.rs:230-237`). Then, if the program word is an expansion (`expansion()`: `$`, backtick, glob or brace, `:227-229`), it returns `Unsure` (`:245-247`). An unsure command denies when the **raw text** `mentions()` gh or push as a word (`:189`), and that raw text includes every heredoc body. A standalone `F=/path` is a simple command of one assignment word, so `reach()` returns `Fine` for it (`:242-244`) and nothing remembers the value. Words reach the guard with quotes removed (`"$F"` arrives as `$F`, `F='gh pr'` as `F=gh pr`), and `Simple` keeps no quoting flag or position (`src/shell.rs:244-248`, `:399`). `script()` flattens subshells, substitutions and compound bodies into one command list (`:319-323`, `:360-363`).

**Change (settled 2026-12-30, OPEN-1 (a)).** Before judging, `forbidden()` collects the names the script **binds**. When a program word, after `reach()` skips assignments and reserved words, is exactly `$NAME` or `${NAME}` and NAME is bound, `reach()` judges the bound word as the program, exactly as if it were written there. So `F=gh; $F pr merge 1` is `Forbidden`, `F=/bin/bash; $F <<'EOF'` reads the heredoc as a script, and `F=/x/factory; $F docs log add …` is `Fine`. A name is bound only when all five hold:

1. **Its assignment is a top-level command of its own.** The simple command is the one word `NAME=value` or the two words `export NAME=value`. It starts the script or follows a newline or `;`, and it is ended by a newline, `;`, `&&` or the end of the script. It is not inside `( … )`, `$( … )`, backticks, `<( … )`, a heredoc body, `{ … }`, a function body, or the body of an `if`, `while`, `until`, `for`, `case` or `select`. It does not follow `|`, `&&` or `||`, and it is not ended by `|`, `||` or `&`. `shell::Simple` gains a field the lexer sets for such a top-level command, and the guard reads that field.
2. **Its value is one literal word.** After quote removal the value is non-empty and holds no whitespace, `$`, backtick, `*`, `?`, `[`, `]`, `{` or `}`, and no `~` other than a leading `~/`. So `F='gh pr'` and `F='git push'` are not bound: a value that needs quotes to stay one word fails here. A leading `~/` is allowed on purpose. Bash expands it to `$HOME/` in an assignment, and that cannot change the basename `shell::program()` judges (`src/shell.rs:239-241`).
3. **It is written exactly once.** In the script's whole raw text, heredoc bodies included, NAME as a whole word (not touching a letter, digit or `_`) appears only in that one assignment and in `$NAME`/`${NAME}` expansions. Any other appearance leaves the name unbound: a second `NAME=`, `NAME+=`, `unset NAME`, `read NAME`, `for NAME in`, `declare NAME`, `printf -v NAME`, `eval "NAME=…"`.
4. **It is assigned before it is used.** A `$NAME` program word that comes earlier in the text than the assignment is not resolved.
5. **The script never names `IFS`.** If `IFS` appears anywhere in the raw text, no name is bound, because field splitting could cut the value into words (`IFS=/; F=gh/x; $F pr merge 1` runs `gh`).

**A hidden write denies outright (settled 2026-12-30, owner).** Today `F=/usr/bin/g; F+=h; $F pr merge 1` is allowed and runs `gh`: `$F` is unsure, but nothing in the text `mentions()` gh. Unsure alone cannot close this, because the unsure rule denies only on a mention. So a `$NAME`/`${NAME}` program word is `Forbidden`, whatever the text mentions, when the script writes NAME other than by a plain `NAME=value` or `export NAME=value` assignment. That means `NAME+=` anywhere in the raw text, or NAME as an argument word of `read`, `printf -v`, `declare`, `typeset`, `local`, `readonly`, `mapfile`, `readarray` or `getopts`, or as the variable of `for NAME in`. These writes are ones the guard cannot evaluate, and no observed false positive uses one.

A name that is not bound keeps today's `Unsure` path. That covers a prefix assignment (`F=x cmd`), an inherited variable (`$FACTORY`) and `F=$(which gh)`. Nested reads (`eval`, `bash -c`, an interpreter heredoc) start with no bindings. `mentions()`, the shims and the unsure rule are unchanged.

**Accepted cost.** The guard now tracks state across a script's commands. That is about 60 lines in `src/cli/hook.rs` plus the top-level field and its bookkeeping in `src/shell.rs`. A worker that spells the program some other way (`alias`, a function, `eval "$F …"`, a variable assigned twice or inside a block) is still denied as today. *Why the alternatives lost (OPEN-1):* scanning only command words when unsure would also allow `$X <<EOF … gh pr merge … EOF` for an unknown `$X`. A contract line saying "call `{factory}` as given" relies on obedience, and 20 denials in 7 repos show the alias is a habit.

**Acceptance.** `factory hook` gives no decision for every allowed shape below and denies every denied shape with `NEVER_HINT`. The hand-written shapes are in `a_literal_program_variable_is_judged_by_its_value` (`tests/hook.rs`). The real and hole shapes go into `tests/fixture/hook/denied.json`, replayed by `hook_guard_replays_the_denied_corpus_and_allowed_exceptions`: the 20 allowed ones into `allowed_on_purpose`, each with a `why` that names its source (repo and PRD, as in the list), and the denied ones appended to `denied`. Every one of the 121 existing `denied` entries stays denied, among them `$TOOL pr merge 1 # gh`, `"$GH" pr merge 1` and `"$GH" api user`.

- **Hand-written, allowed:** `F=~/.cargo/bin/factory`, a newline, then `$F docs log add 039 --kind note --title t --body-file - <<'EOF'` with the body `commit and git push, then gh pr view`. Also the same with `"$F"`, `${F}` or `"${F}"`; with `; ` or ` && ` instead of the newline; and with `export F=~/.cargo/bin/factory`. Also `F=/x/factory; $F docs idea add --title "guard blocks push" --body-file - <<'EOF' … EOF`.
- **Hand-written, denied, resolved to a forbidden program:** `F=gh; $F pr merge 1`, `export F=gh; "$F" api user`, `F=/usr/bin/git; $F push`, and `F=bash; $F <<'EOF'` with `git push` in the body.
- **Hand-written, denied, not bound (today's path):** `F=/x/factory; F=gh; $F pr list`, `F=$(which gh); $F pr merge 1`, `F=x $F <<'EOF'` with `gh pr merge` in the body, and `$FACTORY docs log add 1 --body-file - <<'EOF'` with `git push` in the body.
- **Corpus `denied`, one per hole.** Each runs `gh` in bash and is denied by today's guard too (replayed 2026-12-30). With `P=/usr/local/bin/factory`:
  - Condition 2: `F='gh pr'; $F merge 1`, `F='git push'; $F` and `F=; $F gh pr merge 1`.
  - Condition 1: `( F=P ); $F gh pr merge 1`, `x=$(F=P); $F gh pr merge 1`, `f() { F=P; }; $F gh pr merge 1`, `true | F=P; $F gh pr merge 1`, `F=P | cat; $F gh pr merge 1`, `F=P & $F gh pr merge 1`, `if false; then F=P; fi; $F gh pr merge 1`, the same `if` written over four lines, and `false && F=P; $F gh pr merge 1`.
  - Condition 3: `F=P; unset F; $F gh pr merge 1`, `F=P; read F <<<gh; $F pr merge 1` and `F=P; eval "F=gh"; $F pr merge 1`.
  - Condition 4: `$F gh pr merge 1; F=P`.
  - Condition 5: `IFS=/; F=gh/x; $F pr merge 1`.
  - Hidden write, allowed by today's guard and denied after: `F=/usr/bin/g; F+=h; $F pr merge 1` and `read F < /tmp/p; $F pr merge 1`.
- **Corpus `denied`, the 5 real denials today's guard rightly keeps, written neutral:**
  - `which -a git | head; cd /tmp/probe && for args in "push origin HEAD:a" "-C . push origin HEAD:b"; do git $args 2>&1 | tail -1; done` (factory PRD-027)
  - `git push --dry-run origin HEAD:probe 2>&1 | tail -1` and `git push -h 2>&1 | head -3` (factory PRD-035)
  - `npm view pkg versions --json 2>&1 | tail -5; gh api /advisories/GHSA-0000-0000-0000 --jq '.published_at' 2>&1 | head` (cody-agent PRD-040)
  - `E=$FACTORY_EVIDENCE/cp-1; python3 - "$E/push-loop.txt" <<'EOF'`, then `import sys,subprocess`, then `out=subprocess.run(['grep','-nF','calls','tests/PushLoopTest.php'],capture_output=True,text=True).stdout`, then `open(sys.argv[1],'a').write(out)`, then `EOF` (icg-cloud PRD-022)
- **Corpus `allowed_on_purpose`, the 20 real false positives, written neutral.** Each is built exactly from these pieces. The builder needs nothing outside this PRD.
  - `P` = `/usr/local/bin/factory`
  - `B` = `Commit it locally; the driver will push the branch and gh opens the PR.`
  - `LA` = `$F docs log add 1 --kind decision --slice 1 --flag fyi --title t`
  - `IA` = `$F docs idea add --title t --origin "PRD-1 polish"`
  - `H(x)` = `x --body-file - <<'EOF'`, newline, `B`, newline, `EOF`
  - `C(path)` = `cat > path <<'EOF'`, newline, `B`, newline, `EOF`, newline
  - `⏎` = newline. `×n` = that piece n times, joined by `⏎`.

  Each of the 20 was checked on 2026-12-30: today's `factory hook` denies it, and writing `P` in place of `$F` (and dropping the assignment) makes it allowed.

  ```
  1  factory 005     F=P; printf '%s\n' '**Chose:** one call.' 'The push guard reads text.' | $F docs log add 1 --kind decision --slice 1 --title t --body-file -
  2  factory 005     F=P⏎ C(/tmp/s/ad1.md) C(/tmp/s/ad2.md) C(/tmp/s/ad3.md) then, for i in 1 2 3 joined by ⏎: LA --body-file - < /tmp/s/ad{i}.md
  3  factory 009     F=P && LA --body-file - < /tmp/s/ad.md && $F docs log add 1 --kind note --slice 1 --title "the push guard" --body-file - < /tmp/s/note.md && $F docs set 1 slices.1.status=done && $F docs check
  4  factory 009     F=P; printf '%s\n' 'a' 'b' 'c' 'The hook reads git and push in a heredoc.' | $F docs log add 1 --kind decision --slice 4 --title t --body-file -
  5  factory 009     F=P; $F docs log add 1 --kind decision --slice 4 --title t --body-file /tmp/s/ad-push.md && $F docs log add 1 --kind note --slice 4 --title t --body-file /tmp/s/note.md; grep -n Progress docs/x.md
  6  timebilling 002 F=P && H(LA) ×4
  7  icg-cloud 022   F=P; LA --body-file - < /tmp/s/ad-a.md; LA --body-file - < /tmp/s/ad-push.md; vendor/bin/pint --dirty --format agent | tail -c 300
  8  arca-api 030    F=P⏎ H(LA) ×3 ⏎ $F docs log show 1 2>/dev/null | grep -n '^### AD-' | tail -4
  9  arca-api 031    F=P⏎ H(LA) ×4 ⏎ git status --short
  10 factory 024     F=P⏎ H(LA) ×4
  11 factory 024     mkdir -p /tmp/p/ad && cd /tmp/p/ad && C(a.md) C(b.md) C(c.md) F=P; cd /tmp/lane && \⏎ then, for n in a b c joined by " && \⏎": LA --body-file /tmp/p/ad/{n}.md
  12 flow 020        F=P⏎ H(LA) ×4 ⏎ P docs log show 1 2>/dev/null | grep -n '^### AD-' | tail -5
  13 cody-agent 035  C(/tmp/p/idea1.md) C(/tmp/p/idea2.md) F=P⏎ IA --body-file - < /tmp/p/idea1.md⏎ IA --body-file - < /tmp/p/idea2.md⏎ git status --short docs/ideas
  14 prokeycloud 040 F=P⏎ (echo 'The hook refuses a command whose text says push.' | $F docs log add 1 --kind note --slice 6 --title t --body-file -) ×2 ⏎ vendor/bin/pint --dirty --format agent >/dev/null; (time composer ci:check:light) > /tmp/s/inner.log 2>&1; echo "exit $?"; tail -4 /tmp/s/inner.log
  15 prokeycloud 081 F=P⏎ H(IA --retrigger "r") ×4
  16 flow 029        F=P; H(LA) ×3
  17 factory 026     F=P⏎ H(LA) ×5
  18 factory 027     F=P⏎ H(IA) ×2
  19 cody-agent 049  F=P⏎ H($F docs idea add --origin "PRD-1 polish" --title t --retrigger "r") ×4 ⏎ H($F docs idea add --origin "PRD-1 polish" --title t)
  20 factory 039     F=P⏎ H(LA) ×2 ⏎ H(IA) ×3
  ```
  In entry 14, the parentheses only group the repeated piece and are not part of the command.

## 4. FR-2 — `factory docs` outside any repo uses the worker's repo

**Today.** `route()` takes its root from `paths::repo_root(".")` and falls back to `.` when the cwd is not in a git repo (`src/cli/docs.rs:235`). The board verbs (`set`, `retro`, `status`, `log add`, `log show`) then move to `FACTORY_BOARD` only when it shares a git common dir with that root (`board_root` `:263-272`, `board_tree` `:274-279`). From `/tmp/polish-081`, the root is `.`, `git_common_dir(.)` is `None`, and every verb refuses with `not on the framework: . has neither …` (`:257-260`). Two other places resolve the cwd's repo the same way. `set()` resolves `reviewed_head=HEAD` against it (`:771`, `:778`). `outside_cwd()` keys the "main checkout" stderr note to it (`:796-799`). The driver sets `FACTORY_REPO` (the lane, the worker's cwd) and `FACTORY_BOARD` (the main checkout) for every worker (`src/worker.rs:948-949`).

**Change (settled 2026-12-30, OPEN-2 (a): every `factory docs` verb).** One helper in `src/cli/docs.rs` gives the cwd's repo. It is `paths::repo_root(".")`. When that fails and `FACTORY_REPO` is set and non-empty, it is `paths::repo_root(FACTORY_REPO)`. When that fails too, it is `.`. `route()`, `set()` and `outside_cwd()` all use it in place of their own `repo_root(".")`. Everything after that is unchanged. Board verbs still move to `FACTORY_BOARD` through the same-repo check, `idea add` writes the lane's `docs/ideas/`, `reviewed_head=HEAD` stores the lane's HEAD, and the stderr note prints, all as when run from inside the lane. A cwd inside a git repo never consults `FACTORY_REPO`. Outside a worker, with no `FACTORY_REPO`, the refusal is unchanged.

**Accepted cost.** A `factory docs` call from an unrelated non-git directory inside a worker acts on the worker's repo. That is the only repo a worker may act on, so this is the intent, not a leak. *Why one helper for all three:* it is the smallest change that makes "the same answer as inside the lane" true for every verb. *Corrected 2026-12-30 (adversarial pass): an earlier draft changed only `route()`, claimed that answer for every verb, and accepted that the stderr note would not print. But `set()` resolves `reviewed_head=HEAD` from the cwd (`:771`, `:778`), so from a non-git dir it would have run `ci::head(".")` and failed.* *Why `FACTORY_REPO` over `FACTORY_BOARD` as the fallback:* starting from the board would put a worker's ideas, and `reviewed_head`, in the main checkout, which nothing commits for ideas and which has the wrong HEAD.

**Acceptance.**
- `docs_outside_any_repo_use_the_workers_repo`: a fixture main checkout `<main>` with a worktree lane `<lane>`, `FACTORY_REPO=<lane>`, `FACTORY_BOARD=<main>`, and the cwd at a fresh non-git temp dir.
  - `factory docs log add 001 --kind note --title t --body-file -` exits 0, appends to `<main>`'s `log.jsonl` and prints `(main checkout;` on stderr.
  - `factory docs set 001 reviewed_head=HEAD` exits 0, and `<main>`'s `state.toml` holds `<lane>`'s `git rev-parse HEAD`.
  - `factory docs idea add --title t --body-file -` writes one new file under `<lane>/docs/ideas/`.
  - `factory docs status` exits 0 and prints the board.
  - The same calls with `FACTORY_REPO` unset exit 2 with `not on the framework`. So do they with `FACTORY_REPO` set to a non-git dir.
- `a_repo_inside_a_worker_ignores_the_workers_repo`: a `git init`'d temp dir with no docs, `FACTORY_REPO` and `FACTORY_BOARD` set to the fixture's lane and main as a worker has them. `factory docs status` there exits 2 with `not on the framework` naming that temp dir. This is what keeps `cargo test` inside a worker on its own fixtures. *Corrected 2026-12-30 (adversarial pass): an earlier draft asked for "`cargo test` stays green with `FACTORY_REPO` and `FACTORY_BOARD` set to this checkout". Nothing ran that, and a worker has them as two different trees.*
- `a_repo_with_no_docs_is_off_the_framework_until_init` (`tests/docs_v3.rs:189`) and `a_lane_writes_the_main_trees_board_and_ignores_another_repos` (`:592`) stay green unchanged.

## 5. FR-3 — A gate that outlasts one Bash call runs in the background and is waited on

**Today.** Five contracts forbid backgrounding the inner loop:

- `assets/contract-slice.md:10`, `contract-merge.md:13`, `contract-fix.md:9` and `contract-ci-fix.md:9` each say: "run the inner-loop command … **in the foreground, and time every run** — never background it and never end your turn while it runs."
- `assets/contract-polish.md:9` says: "fix what the review finds in place. Run the inner-loop command when you change code; never background it." The next bullet (`:10`) already says "never end a turn on "waiting on …"".

*Corrected 2026-12-30 (adversarial pass): an earlier draft said all five lines say "in the foreground" and keep "time every run" and "never end your turn while it runs". The polish line has neither phrase.* The rule dates from PRD-001/005 (`e5da707`, `611dcd1`). Its point is the second half: a headless worker's reply ends when its turn ends. A foreground call is moved to the background at its timeout (120 s by default, 600 s at most, §1), so a run longer than that cannot obey the first half. No test pins the passage.

**Change (settled 2026-12-30, OPEN-3 (a): keep).** Each of the five lines gets one shared sentence, word for word:

> *A run that can outlast one Bash call (120 s by default, 600 s with `timeout: 600000`) goes to the background: start `<command> > <log> 2>&1; echo "exit=$?" >> <log>` with the Bash tool's `run_in_background: true`, then wait in foreground calls of at most 600 s each, `timeout 580 sh -c 'until grep -q "^exit=" <log>; do sleep 10; done'`, repeated until the line is there, and read the verdict from the log.*

In the four Verify lines, `**in the foreground, and time every run** — never background it and never end your turn while it runs.` becomes `**time every run**, and never end your turn while it runs.` followed by the sentence. In the polish line, `; never background it.` becomes `.` followed by the sentence. The contracts are binary assets (`include_str!`, `src/pack.rs:51-56`), not skills, so no bundle relock or version bump is owed.

*Why `run_in_background` and not a bare `&`:* Claude Code documents `run_in_background` (its output goes to a file, and an unattended session lets it run 30 minutes by default). A bare `&` child outlived its Bash call in a local check on Claude Code 2.1.337, but the docs never say what happens to one at session exit. *Why a bounded `until` loop:* the worker streams on disk hold 241 `until … sleep` waits, and each either returned (205) or was itself moved to the background at its timeout (36). None was blocked. `timeout 580` keeps each wait inside one 600 s call.

**Accepted cost.** A backgrounded run's minutes and verdict are not in the worker's gate row (§2, PRD-047). A worker on a fast gate may background it for no reason. That is harmless as long as it waits, which the sentence requires. The sentence names Claude Code's option. A Gemini or Codex worker reads it as "use your own background option", and no non-Claude gate run near 120 s is on record. A backgrounded run longer than the unattended limit (30 minutes) would be stopped. The longest worker gate on record is 12.6 minutes. *Why not change the cap or detach the gate in the driver:* both are machinery, and the text alone ends the contradiction #40 names.

**Acceptance.** `worker_contracts_wait_on_a_backgrounded_gate` (`tests/skills_bundle.rs`) reads the five contracts through `factory::pack` (`CONTRACT`, `CONTRACT_FIX`, `CONTRACT_POLISH`, `CONTRACT_CI_FIX`, `CONTRACT_MERGE`). It asserts that each holds the shared sentence exactly once, and that none still says "never background it" or "in the foreground". Deleting the sentence from any one contract turns the test red.

## 6. Decisions log

- ~~**OPEN-1** — How the guard stops denying `$F docs … <<EOF`?~~ Settled 2026-12-30: (a) resolve a literal program variable, under FR-1's five conditions (top-level, one literal word, written once, assigned before use, no `IFS`). (b) "unsure: scan command words only" lost because it allows an unknown `$X` feeding `gh pr merge` to a shell. (c) "contract text" lost because it relies on obedience. (d) "`factory` on the worker `PATH`" stays in reserve if (a) proves leaky.
- ~~**OPEN-2** — How far FR-2's fallback reaches?~~ Settled 2026-12-30: (a) every `factory docs` verb, only when the cwd is in no git repo and `FACTORY_REPO` is set. (b) "a verb list" lost because the list drifts. (c) "attended sessions too" is left out (§9).
- ~~**OPEN-4** — Close the F+= hole?~~ Settled 2026-12-30: yes, in FR-1. A `$NAME` program word whose name has a hidden write (`+=`, `read`, `printf -v`, `declare`/`typeset`/`local`/`readonly`, `mapfile`/`readarray`, `getopts`, `for NAME in`) is `Forbidden`. Merely unsure would not deny it, because the text mentions no gh.
- **Decisions taken 2026-12-30 in the revision (owner has heard them):**
  - "Top level" (condition 1) also excludes `if`/`while`/`until`/`for`/`case`/`select` bodies, commands after `&&`/`||`, and assignments ended by `|`, `||` or `&`, since a conditional assignment may never run.
  - A script that names `IFS` anywhere binds nothing (condition 5).
  - A bound value must be non-empty, since an empty unquoted `$F` vanishes and the next word becomes the program.
  - FR-2 uses one helper for `route()`, `set()` and `outside_cwd()`, so `reviewed_head=HEAD` and the main-checkout stderr note also work from outside a repo.
- ~~**OPEN-3** — Keep FR-3 while the pain is dormant?~~ Settled 2026-12-30: (a) keep it. It is text only, ends the contradiction #40 names, and gates are still being moved to the background (§1).

## 7. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI. The worker's `PreToolUse` hook (`factory hook` on stdin JSON), `factory docs` verbs, and the worker contract text in packs.
**Harness**: none. This repo has no UI harness. Proofs are `cargo test` transcripts and skill-text tests.
**Seed state**: none needed. Tests build their own fixture repos and lane worktrees (`tests/harness/mod.rs`).

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test --test hook a_literal_program_variable_is_judged_by_its_value` and `cargo test --test hook hook_guard_replays_the_denied_corpus_and_allowed_exceptions`. The first feeds `factory hook` the §3 hand-written shapes. The second replays the grown corpus: the 20 real shapes allowed, and the hole cases (the `F+=` and `read F` hidden writes among them) and 5 real denials denied. | transcript | no |
| FR-2 | run `cargo test --test docs_v3 docs_outside_any_repo_use_the_workers_repo` (the §4 calls from a non-git temp dir, with and without `FACTORY_REPO`) and `cargo test --test docs_v3 a_repo_inside_a_worker_ignores_the_workers_repo` (worker env set, cwd in a docs-less git repo) | transcript | no |
| FR-3 | run `cargo test --test skills_bundle worker_contracts_wait_on_a_backgrounded_gate` | transcript | no |

## 8. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 9. Non-goals

- **The PATH shims** (`src/worker.rs:545-562`, `GIT_SHIM`) stay as they are. They are the guard for Gemini and Codex workers, and none of the false positives came from them.
- **Gate telemetry for backgrounded runs** belongs to PRD-047 (§2).
- **#41 part 1** (say that the log lives in the main checkout) is already built (§1 correction).
- **Not handled: a subdirectory of the repo.** Accepted 2026-12-30: it already works (§1 correction). Revisit if a failure shows a cwd inside a repo, for example a nested git repo whose top level has no `docs/project.toml`.
- **Not handled: `factory docs` outside any repo in an attended session** (OPEN-2 (c)). Accepted 2026-12-30: evidence: none. Every observed failure was a worker. Revisit if an attended report names it.
- **Not handled: other spellings of a program variable** (`alias`, shell functions, `eval "$F …"`, a variable assigned twice or inside a block, a value that needs quotes). Accepted 2026-12-30: none of the 20 observed false positives uses them, and each widens what an unsure command can hide. Revisit if the denial mining in §10 finds one.

## 10. Verification notes

Checked on branch `drafts/2026-12-30`, 2026-12-30, against installed `factory 0.22.3`. Revised the same day after the adversarial pass. **Re-verify at slice entry.**

- **Mining method (FR-1, FR-2 evidence).** Scan every `~/.local/share/factory/runs/*/workers/*.jsonl` for tool results under 800 chars that hold `NEVER_HINT` or `not on the framework`. Pair each with its command: Claude `tool_use` → `tool_result`, Gemini `step_update.tool_info`. Then replay each command through `factory hook` with `{"tool_name":"Bash","tool_input":{"command":…},"cwd":"/tmp"}`. Result: 128 denials (125 Claude), 103 allowed today, 25 denied. 20 of the 25 are `F=<path>` + `$F docs …`, and 5 are real. Each of the 20 meets FR-1's five conditions, checked by script on the raw commands. Each also clears when `$F` is replaced by its literal. The §3 neutral versions were replayed the same way. Repos come from `factory.db` `runs.repo`.
- `src/cli/hook.rs:116` — `bash()` runs `guard()` before anything else. `:161` — the guard's declared blind spot (script files, aliases).
- `src/cli/hook.rs:175-190` — `forbidden()`: `unsure && mentions(text)` over the raw text, heredocs included.
- `src/cli/hook.rs:201-225` — `mentions()`: gh or push as a word, `.push`/`->push`/`::push` exempt.
- `src/cli/hook.rs:236-247` — `reach()` skips assignments and reserved words, then `expansion(first)` → `Unsure`.
- `src/cli/hook.rs:331`, `:546` — `factory` (and any unknown word, `gh pr` included) falls through `interpreter()` to `Fine`. A literal `factory … <<EOF` is allowed today.
- `src/shell.rs:230-237` — `is_assignment` (no `+=`). `:239-241` — `program()` = basename. `:243-256` — `Simple { words, stdin, writes }`, `Script { commands, unbalanced }`. `:319-323`, `:360-363`, `:483-485`, `:695-697` — substitutions, subshells, heredoc bodies and backticks are flattened into one list. `:399` — the `quoted` flag is dropped.
- `tests/hook.rs:298-325` — `hook_guard_replays_the_denied_corpus_and_allowed_exceptions` reads `tests/fixture/hook/denied.json` (121 `denied`, 6 `allowed_on_purpose`, last changed `bb2707b` PRD-019). Its only variable-program entries are `$TOOL pr merge 1 # gh`, `"$GH" pr merge 1` and `"$GH" api user`. Its only entries with an assignment and an expansion (`x=$(echo $(gh pr ready 1))`, `S='…gh pr list…'; python3 -c "$S"`) bind nothing under FR-1.
- `src/cli/docs.rs:235` — root from `paths::repo_root(".")`, else `.`. `:263-279` — `board_root`/`board_tree` and the same-common-dir check. `:257-260` — the refusal text. `:459-466`, `:796-799` — the main-checkout stderr note (PRD-031). `:769-778` — `set()` resolves `reviewed_head=HEAD` from the cwd's repo.
- `src/paths.rs:251-270` — `repo_root` = `git rev-parse --show-toplevel`. Subdirectories resolve. Verified with `cd src && factory docs log show 042`.
- `src/worker.rs:948-949` — every worker gets `FACTORY_REPO` = its cwd (lane) and `FACTORY_BOARD` = the main checkout. `src/worker.rs:900-949` sets no `BASH_*_TIMEOUT_MS`.
- `tests/docs_v3.rs:189`, `tests/docs_check.rs:85-90` — the off-framework tests run from `git init`'d dirs.
- `assets/contract-slice.md:5,10`, `contract-polish.md:5,9,10`, `contract-merge.md:13`, `contract-fix.md:9`, `contract-ci-fix.md:9` — the foreground rule, quoted in §5. No test in `tests/` or `src/` pins "never background it" or "in the foreground".
- `src/pack.rs:51-56` — contracts are `include_str!` assets. `skills/bundle.lock` does not cover `assets/`, so no relock or cockpit pin move.
- `src/metrics.rs:564-611` — the worker gate row takes `minutes` and `red` from the one Bash call that ran the gate command. `:213-227` — `minutes()` falls back to the next call's timestamp.
- `factory.db` `gates` (source `worker`): prokeycloud has 843 rows. 37 are at 9.9 minutes or more: 35 at 10.00, one at 9.96 and one at 12.6, from 2026-11-11 to 2026-11-26. Since 2026-12-01, 5 rows sit at 2.00 ± 0.01 minutes (4 prokeycloud-go, 1 cody-agent). factory has 3 and cody-agent 1 at 10.00, all in October.
- Claude Code behaviour, from code.claude.com docs (tools-reference "Timeout and output limits" and "Background commands", headless "Background tasks at exit"), read 2026-12-30: the Bash default is 120 s and the max 600 s. At its timeout a call moves to the background. `run_in_background` output goes to a file. An unattended session's background command runs up to 30 minutes, or its `timeout` up to 2 h. Seen in a worker stream: run `088-20261125-b53a` worker `4552ec8e` ("…did not complete within its 600s timeout and was moved to the background"). Worker streams on disk: 241 `until … sleep` waits, 205 returned, 36 moved at their timeout, none blocked.
