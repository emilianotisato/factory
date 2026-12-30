---
number: 043
slug: polish-review-at-scale
title: "Polish review at scale: second-opinion passes and triage on big diffs"
# type: feature | bugfix | enhancement | refactor
type: enhancement
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Agreed pending the final read; every OPEN is settled. Makes a big diff's review cost what it yields: at most 8 fallback agents grouped by layer, test passes at 3 × `pass_lines` and no lockfile pass, a same-vendor row rendered for the reader that runs the local review, a security brief that lists the reviewed range's files on their own lines, one triage per repeated claim, and no dead "collect still running" clauses in polish §1.
  OPEN-4 to OPEN-8 were left out (§12).
from_idea: "2026-11-20-polish-scale-the-second-opinion-fallback-instead-o"
closes: [37, 46, 48, 50]
authorized_tests: ["tests/skills_bundle.rs::polish_waits_for_ux_in_one_foreground_batch", "mods/cockpit/tests/cockpit.test.tsx"]
---

# PRD-043 — Polish review at scale: second-opinion passes and triage on big diffs

## From idea 2026-11-20-polish-scale-the-second-opinion-fallback-instead-o

**What happened.** When `factory review collect` reports `fallback owed`, `/polish` §1 asks for one fresh agent per pass of about 600 changed lines, the same passes the vendor would have run. On large feature branches that meant 13 to 30 agents. Several passes held only docs, a lockfile or test files. In six features in a row, the polish worker had to guess: it grouped passes (7 or 9 agents of about 1,100 to 2,600 lines each) and skipped docs, lockfile and test-only passes. Those grouped agents still found most of the medium defects.

**What it should do.**
- Cap the fallback (for example, at most N agents, N in the plan line) and group passes up to the cap.
- Say which passes may go without a fallback agent: lockfiles always; test-only passes when the local review covered them.
- Keep a pass for prose a user will read (a guide sent to a customer). One run found a guide promising a behaviour the code did not have.
- State the choice in the plan line, so the PR body can say what had no second reader.

**Minimal shape.** A 15,000-line diff splits into 30 passes: 9 code, 6 frontend, 10 tests, 4 docs, 1 lockfile. The fallback becomes "8 agents over code and frontend, 1 over user-facing docs; tests and lockfile left to the local review".

*(Corrected 2026-12-30, adversarial pass and owner.)* That shape is 9 agents, and it skips tests. Under the settled FR-1 the same diff gets **8 agents in total**: 1 over the user-facing docs and 7 over backend, frontend and tests in layer order, about 1,800 lines each (12,500 lines / 7). The lockfile never reaches the plan (FR-2). Tests are a layer like the others, and there is no test-only skip.

## From idea 2026-12-29-flag-a-same-vendor-second-opinion-in-the-collect-p

**Seen in 5 retros (PRD-038 to PRD-042).** `[review]` resolved to `claude:opus` while the builders and the local review ran on Claude. `/polish` §1–§2 weigh "independent agreement" up because the second opinion is cross-vendor (`skills/_shared/models.md:26`). Every polish worker had to notice by hand that the premise was false. Some still counted 4-of-5 agreement as signal.

*(Corrected 2026-12-30, adversarial pass.)* Five runs were same-vendor, but only four retros flag it: PRD-038 (`:36`), PRD-040 (`:27`, `:41`), PRD-041 (`:26`, `:39`) and PRD-042 (`:38`). PRD-039 also ran its second opinion on `claude:opus` (`docs/archive/039-honest-polish-gate/retro.md:17`), and its retro counts an "agreed independently" defect without noticing. So not every worker noticed.

**Want.** `factory review collect` compares the second-opinion provider with the worker provider. When they share a vendor, the plan's `second opinion:` line says `same vendor as the builder`. Polish §2 then says that agreement on such a pass is not weighted up.

## From idea 2026-12-29-polish-wait-mechanism-for-a-background-collect-dea

Three things the PRD-042 polish review raised that its settled FRs did not cover. Each is a genuine choice, not a forced fix.

1. **Waiting on a background collect, headless.** `skills/polish/SKILL.md` §1 now starts the review batch only when the plan is known, which on the attended or `collect failed` path is the background collect's exit. The skill forbids polling and sleeping, and background work gets at most a 10-minute grace after a turn ends. It never says how a headless worker waits for that collect. Today the collect writes `collect.md` in one go at the end (`src/collect.rs:469`), so no partial plan exists to start from. Options: a foreground Bash call with a 600 s timeout, a Monitor until-loop, or a collect that writes the `## Plan` part first so the batch can start before the second-opinion passes finish.
2. **A dead clause.** Because of (1), FR-2's "when a collect that is still running ends up owing them, they run as a second foreground batch" can never fire. The same goes for "the background collect" in §1's list of things running beside `/ux`. Option 3 of (1) would bring both back to life. Otherwise drop them in a PRD that amends FR-2.
3. **Wider drive hazards.** FR-1 names two hazards: a database write, and an edit to sources the build reads. A test run that rebuilds the served bundle or binary (`vite build`, `cargo test` rebuilding a CLI the harness drives), or one that flushes a shared Redis, cache or queue, is not named in either. FR-1 settled the wording (OPEN-1), so widening it is the owner's call. Also open: a cap on the post-fix UX re-drive. Each re-fix "inside the same Fix item" owes another re-drive, and nothing says when to stop.

## 1. Why now

Big branches make polish's review cost far more than it returns, and the skill makes the worker guess at every step that scales.

**Bugs hit:**

- **The second opinion claimed to be cross-vendor when it was not, in 5 runs in a row** (PRD-038 to PRD-042). `[review]` resolved to `claude:opus` while polish and its local review ran on Claude. Four retros found this by hand: PRD-038 (`:36`), PRD-040 (`:27`, `:41`), PRD-041 (`:26`, `:39`) and PRD-042 (`:38`). PRD-039's did not, and counted an "agreed independently" defect (`docs/archive/039-honest-polish-gate/retro.md:17`). PRD-042's worker counted four of five claims as "agreed independently" with a same-model local review. Nothing in the collect file says so. → FR-3.
- **The security subagent missed most of a big diff.** #46 (2026-12-04, upstream): on a ~100-file branch it read about 28 files and missed handler-level defects in the rest. → FR-4.
- **Review subagents failed to launch on an ambiguous brief.** #48 (2026-12-04, upstream): a base-branch label with trailing text on the same line read as the branch name, on a detached HEAD. → FR-4.
- **A clause in polish §1 can never fire.** The PRD-042 polish found it (`docs/archive/042-polish-ux-pass-rules/retro.md:23`) and had to reason around it. → FR-6.

**Improvements, each with recurring evidence:**

- **The fallback spawns one agent per 600-line pass.** In six features in a row, an upstream worker overrode the rule by hand: it grouped passes and skipped docs, lockfile and test-only ones (idea 2026-11-20). The same ask came in #37 (2026-11-30). → FR-1.
- **Test-file passes are slow and return weak claims.** #59 (bullet: "Second-opinion pass size"): 20 passes on ~6,800 added lines, and test files took 10–20 minutes each, yielding mostly assertion-strength claims. #50 (2026-12-04): repeated "test only asserts row 0" claims across 38–101 passes. → FR-2.
- **Repeated claims are triaged one by one.** #50 (90+ claims) and #46 (~50 raw claims) both say that dedupe and triage took most of the worker's turns. → FR-5.

**Left alone:** the reviewer set and the order PRD-042 settled (`docs/archive/042-polish-ux-pass-rules/prd.md` §11), the collect's probe, and what goes into the polish pack (OPEN-4, OPEN-5).

## 2. Blast radius

- **Every polish worker and attended `/polish`.** Every FR edits `skills/polish/SKILL.md`: FR-1 the fallback (`:80`) and the Report (`:230`), FR-2 the last resort's description (`:78`), FR-3 §2 (`:101`) and the Report, FR-4 the security paragraph (`:65`), FR-5 §2, FR-6 `:48` and `:57`. *(Corrected 2026-12-30, adversarial pass: an earlier draft listed FR-1, FR-4, FR-5 and FR-6 only.)* A skill edit takes a version bump and a relock, which moves the cockpit pins (`CLAUDE.md:3`). So `mods/cockpit/tests/cockpit.test.tsx` is in `authorized_tests`.
- **The collect file's shape.** FR-2 adds a `lockfile` reason to the `skipped:` block and puts test files in passes of their own. Three readers depend on the shape: `pack::collected` (`src/pack.rs:204-241`, which copies `## Plan` verbatim), `collect::reusable` (`src/collect.rs:278-284`, which matches `\nsecond opinion: fallback owed`) and `collect::passes_and_log` (`src/collect.rs:292-305`). FR-2 changes none of the lines they match. FR-3 writes nothing into the driver's `collect.md`: it renders its row into `# Collected` each time the pack is built, so a reused file needs no new field.
- **`factory review second` too.** It calls the same `review::skip` and `review::plan` (`src/cli/review.rs:172-183`), so FR-2 changes its passes as well: lockfiles skipped, test files grouped apart at the test cap. *(Corrected 2026-12-30, adversarial pass: an earlier draft named only `skip` for this command.)*
- **Upstream repos that set `[review] pass_lines`.** Test passes scale from it (3 ×). Code passes keep the value as set.
- **One new worker environment variable.** FR-3 has `Worker::spawn` set `FACTORY_RUNNING_AS=<provider>:<model>` for every worker. No API, URL or config key changes.

## 3. FR-1 — A capped, grouped fallback that names what had no second reader

**Today.** When the collect says `fallback owed`, `skills/polish/SKILL.md:80` asks for "a fresh local subagent … **one per pass of about 600 changed lines** (`[review] pass_lines`), the same passes the command would have run: one agent over a whole feature diff skims". On a 15,000-line diff that is 25+ agents. There is no cap and no skip rule, and the Report (`:230`) does not ask which files went without a second reader. `assets/pr-body.md:36`'s Reviewers line has no place to say it either.

*(Corrected 2026-12-30.)* The idea asks for the choice "in the plan line". The plan is written by `factory review collect` (`src/collect.rs:454-472`) before any fallback exists, and the worker never edits `collect.md`. So the choice goes in the report and in the PR body's Reviewers line instead.

**Decision (2026-12-30, OPEN-1).** The fallback paragraph at `:80` becomes:

- **At most 8 fallback agents in total**, the user-facing-prose agent included.
- **One agent for user-facing prose** when the plan lists any: a guide, a README section, help text, an email template. One run found a guide that promised behaviour the code did not have.
- **The other agents split the rest by layer.** The worker sorts the plan's other files by layer: backend, frontend, data and migrations, config, tests. With `C` their changed lines and `p` = 1 when the prose agent runs (else 0), it starts `k = min(8 − p, ⌈C / pass_lines⌉)` agents. It cuts the sorted list, in order and never inside a file, into `k` groups of about `⌈C / k⌉` changed lines each, the last group taking the rest. `pass_lines` is 600 unless `[review] pass_lines` sets it.
- **No agent for docs no user reads** (internal notes, a changelog). Lockfiles never reach the plan after FR-2.
- The brief template at `:82-89` stays as it is, one per group.
- **The report says what had no second reader.** The Report bullet at `:230` and the PR body's Reviewers line (`assets/pr-body.md:36`) gain `fallback {n} agents · no second reader: {files or groups}`.

*(Corrected 2026-12-30, adversarial pass.)* An earlier draft had three rules that could not hold together:
- groups of up to 8 × the pass size (4,800 lines) against an Accepted cost of "about 2,500";
- "at most 8 agents" against "8 + 1" in the Minimal shape and OPEN-1;
- a skip for "a test-only group the local review read", when the fallback agents start in the same batch as the local review (`SKILL.md:57`), so its findings are not back yet. The layer list also had no test layer.

The group size is now derived from the diff, the prose agent counts toward the 8, and tests are a layer.

**Accepted cost.** With 8 agents at most, a group grows with the diff. Up to `8 × pass_lines` (4,800 lines) every agent reads at most a pass. Beyond that:
- a 20,000-line diff gives 2,500–2,900 lines per agent;
- #50's 23,000 to 60,000 lines give up to 7,500–8,600.

The upstream grouped agents read 1,100–2,600 lines and still found most medium defects (idea 2026-11-20). Nothing has measured an agent at 8,000 lines, and it will skim more. Tests now always get a fallback reader, which costs a share of the 8 that code used to get in the hand-grouped runs. Two other caps lost:
- 6 agents: over 3,000 lines per agent on a 20k diff;
- 12 agents: twice the spawns.

Keeping one agent per pass lost because workers broke that rule every time it mattered.

**Acceptance.** Polish §1 contains each of these exactly once:
- "at most 8 fallback agents in total";
- "the user-facing-prose agent included";
- the layer list "backend, frontend, data and migrations, config, tests";
- "`⌈C / k⌉`";
- the one no-agent case "docs no user reads".

"one per pass of about 600 changed lines" and "a test-only group" are absent. The Report and `assets/pr-body.md` each name `no second reader` exactly once.

## 4. FR-2 — Coarser test passes and no lockfile pass in the collect

**Today.** `review::skip` (`src/review.rs:298-336`) drops three kinds of file: tool-written state files, files `.gitattributes` marks vendored or generated, and feature docs when code changed too. Nothing drops a lockfile, and this repo has no `.gitattributes`, so `Cargo.lock` gets a reviewer pass. `review::plan` (`src/review.rs:92-118`) groups every kept file, in numstat order, at one cap (`[review] pass_lines`, default 600, `src/config.rs:261`). Test files are mixed into code passes and get the same 600-line budget. `testguard::is_test_path` (`src/testguard.rs:101-123`) already says which paths are tests. `factory review second --diff` runs the same two functions (`src/cli/review.rs:172-183`), and `SKILL.md:78` describes it as "splits the diff into passes of about 600 changed lines".

*(Corrected 2026-12-30.)* #59 says 20 passes took "about 5.5 hours of wall clock". Passes have run all at once since PRD-007 (`src/review.rs:1391`, 2026-10-14), and each one is killed at `timeout_secs` (default 1800 s, `src/config.rs:260`). So one collect lasts as long as its slowest pass, about 30 minutes at most. The 5.5 hours must be the passes' times added up, or several collects. The real cost is reviewer quota and the weak claims, not the wait. The pain stands, and the figure is reread.

**Decision (2026-12-30, OPEN-2).**

- **Lockfiles are skipped.** `skip` gains a `lockfile` reason for `Cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock`, `bun.lockb`, `composer.lock`, `Gemfile.lock`, `poetry.lock`, `uv.lock` and `go.sum`, matched by file name in any directory. They are listed in the plan's `skipped:` block like the other reasons.
- **Test files are grouped on their own at 3 × `pass_lines`**, with no new knob. `plan` groups the non-test files at `pass_lines` as today, then the test files after them at the test cap. A test file over twice that cap still splits at hunks, as an oversized file does today.
- **Both commands get it.** The collect and `factory review second --diff` share `skip` and `plan`, so neither needs its own change. `SKILL.md:78` becomes "splits the diff into passes of about `[review] pass_lines` changed lines (600 by default; test files in passes of their own at three times that), skipping lockfiles".

**Accepted cost.** A dependency swapped inside a lockfile gets no second reader beyond the local review's diff read. *(Corrected 2026-12-30, adversarial pass: an earlier draft said the security pass and `factory leaks` still covered it. Neither does. The security pass runs only on security-sensitive diffs (`SKILL.md:65`), and the leaks scan looks for plan ids, history and cites (`src/leaks.rs:1`), not for a swapped dependency.)* A test pass reads up to 1,800 lines in one go, so it may miss an assertion that a 600-line pass would catch. The evidence says those passes return mostly assertion-strength claims. The other options lost:
- a `[review] test_pass_lines` knob adds a config key, a `factory setup` prompt and docs for a ratio nobody has asked to tune;
- skipping test files entirely drops the "lost integration test" class PRD-039's second opinion caught (`docs/archive/039-honest-polish-gate/retro.md:17`).

**Acceptance.**
- On a fixture branch with `Cargo.lock`, two source files and three `tests/*.rs` files, the collect's plan lists `Cargo.lock (lockfile)` under `skipped:`. No pass covers it, and the test files share passes with no source file, at the test cap.
- `factory review second --diff main --dry-run` on the same branch lists the same passes and the lockfile skip.
- `SKILL.md:78` no longer says "passes of about 600 changed lines", and names "three times that" and "skipping lockfiles" once each.
- The existing fixtures have no test or lockfile paths (`src/a.rs`, `testdata/a.xsd`, …), so they keep their pass counts.

## 5. FR-3 — `# Collected` flags a same-vendor second opinion

**Today.** `skills/polish/SKILL.md:71` says "Cross-vendor is the entire point", and `:101` says "Where the second opinion and a Claude reviewer agree independently, weight it up". Nothing in the collect compares vendors. `collect::collect` (`src/collect.rs:351-473`) knows only the reviewer (`ResolvedReview`). The plan rows are `changed:`, the file list, `skipped:`, `size:` and `second opinion:` (`:454-472`).

On the other side:
- **The polish worker.** The driver resolves it with `worker::effective_worker(run, cfg, "polish")` (`src/worker.rs:612`, called at `src/closeout.rs:287`). That call comes after `closeout::collected` (`:244`), which takes no worker today.
- **Attended.** The session is `[cockpit] provider` (`src/config.rs:59-61`), with no model.
- **A worker's environment** carries only `FACTORY_REPO`, `FACTORY_BOARD` and `FACTORY_EVIDENCE` of factory's own (`src/worker.rs:948-952`).

No code maps a provider to a vendor: no `vendor` function exists in `src/provider.rs`.

**Decision (2026-12-30, OPEN-3).**

- **`provider.rs` gains `vendor(provider, model) -> Option<Vendor>`**, spelled `anthropic`, `openai`, `google` or `xai`.
  - `claude` → `anthropic`.
  - `codex` → `openai`.
  - `agy`, `cursor` and `opencode` front several vendors, so their vendor comes from the model name, by prefix:
    - `claude`, `anthropic/` → `anthropic`;
    - `gpt`, `o3`, `o4`, `openai/` → `openai`;
    - `gemini`, `google/` → `google`;
    - `grok`, `xai/` → `xai`.
  - Anything else is unknown.

  *(Corrected 2026-12-30, adversarial pass: an earlier draft mapped `agy` → Google. agy also serves Claude models: its probe fixture lists `claude-sonnet-4-5` and the parser keeps it (`src/provider.rs:575-597`).)*
- **`collect::flag_same_vendor(text, local, review) -> String`** returns `text` with one row inserted after its `second opinion:` line: `vendor: same as the local review ({vendor}) — agreement is not independent`. `local` is the provider and model running the local review. It inserts the row only when all three hold:
  - the line reads `second opinion: reviewed, …`. So a second opinion that actually ran, not `skipped by size`, `skipped (…)` or `fallback owed`;
  - both vendors are known;
  - the vendors are equal.

  Otherwise it returns `text` unchanged.
- **It runs where the current local reviewer is known, never frozen into the driver's `collect.md`:**
  - **The driver.** `closeout::collected` takes the polish worker (the caller moves `effective_worker` above it). It returns `pack::collected(&flag_same_vendor(&text, polish, review), file)` on both the reuse and the fresh path. `pack::collected` copies `## Plan` verbatim, so `pack.rs` does not change. A reused file, or one written before a mid-run worker switch (`src/cli/answer.rs:495`), gets the row for the worker that will read it.
  - **`factory review collect`** (attended, or the `collect failed` path where the worker runs it itself, `SKILL.md:34`). It applies the function to the file it writes. `local` comes from `FACTORY_RUNNING_AS`, which `Worker::spawn` now sets to the worker's `<provider>:<model>` beside `FACTORY_EVIDENCE`, else from `[cockpit] provider` with no model, else nothing. That file is fresh by construction: the CLI never reuses one (`src/cli/review.rs:114-138`), and its reader is the worker that just ran it.
- **Polish §2 (`:101`) says what the row means:** with that row, agreement between the second opinion and the local review is not weighted up. The Report bullet (`:230`) and the PR body's Reviewers line say `same vendor` for such a second opinion: `second opinion {model} {✓ \| ✓ same vendor \| unreviewed — why}`.

*(Corrected 2026-12-30.)* The idea compares against "the builder". The agreement that §2 weights is between the second opinion and the local review, and the local review runs on the polish worker's model. In PRD-039 to PRD-042 the builders ran on `agy:gemini` and polish on `claude:opus` (`docs/archive/042-polish-ux-pass-rules/retro.md:58`). Comparing against the builder would have missed every one of those runs.

*(Corrected 2026-12-30, adversarial pass.)* An earlier draft wrote the row into `collect.md` from an `Options` field. A reused file (reuse checks only HEAD and the reviewer line, `src/collect.rs:278-289`) would then carry the old polish worker's row after a worker switch, or no row at all. The CLI on the `collect failed` path could only compare against `[cockpit] provider`, not the polish worker. Rendering at read time, with the worker's identity in its environment, is the smallest design that holds on every path. A rejected alternative was to have the skill tell the worker to compare the file's reviewer line with its own vendor: it needs no code, but it is the same by-hand noticing the retros show workers skip.

**Accepted cost.** One new environment variable on every worker, of which only `factory review collect` reads. `closeout::collected` takes one more parameter. The vendor table is a hand-kept list that a new provider or model family must extend; a model it does not know writes no row, as today. Attended with `[cockpit] provider` set to `agy`, `cursor` or `opencode`, there is no model to look up, so no row. The other option was to refuse a same-vendor `[review]` in `factory setup`. It lost because a reviewer that shares the vendor still adds fresh eyes. After the agy quota ran out, the worker roles switched to `claude:opus` and `[review]` produced `claude:opus` too (`docs/archive/038-issues-handling/retro.md:36`). *(Corrected 2026-12-30, adversarial pass: an earlier draft said the owner chose `claude:opus` for the reviewer on purpose; the retro says only that `[review]` produced it.)*

**Acceptance.**
- **`vendor`.** It maps the following, and returns unknown for `cursor` + `auto`:
  - `claude` + any model → `anthropic`;
  - `codex` → `openai`;
  - `agy` + `gemini-4-neon-high` → `google`;
  - `agy` + `claude-sonnet-4-5` → `anthropic`;
  - `cursor` + `gpt-5.4` → `openai`;
  - `opencode` + `anthropic/claude-sonnet-4-5` → `anthropic`.
- **The driver's `# Collected`.** With a `claude` polish worker and a `claude` reviewer whose state is `reviewed, …`, it holds `vendor: same as the local review (anthropic)` exactly once, and the file on disk does not. It holds no row in each of these cases:
  - the same reused file read with a `codex` polish worker;
  - a `codex` reviewer;
  - a same-vendor file whose state is `skipped by size`;
  - a same-vendor file whose state is `fallback owed`.
- **The CLI.** `factory review collect` run with `FACTORY_RUNNING_AS` naming the reviewer's vendor writes the row once in `## Plan`. Run with no `FACTORY_RUNNING_AS` and no `[cockpit] provider`, it writes none.
- **The worker env.** A spawned worker's environment holds `FACTORY_RUNNING_AS=<provider>:<model>`.
- **The skill text.** Polish §2 names the `vendor:` row exactly once. The Report and `assets/pr-body.md`'s Reviewers line each name `same vendor` exactly once.

## 6. FR-4 — The security subagent gets a fenced brief that lists the reviewed range's files

**Today.** `skills/polish/SKILL.md:65` tells polish to "Brief it with the range yourself: `git diff <base>...HEAD`", in prose, with no template. The subagent then reads one diff of the whole branch. Only the fallback has a fenced brief (`:82-89`), and it alone names the later-round range (`<since>..HEAD`, `:84`). `:53` already requires both drive hazards in the local review's and the security pass's prompts (pinned by `tests/skills_bundle.rs::polish_names_the_two_hazards_while_ux_drives`, `:823`). Factory hands the security subagent no packaged diff: it runs `git diff` itself.

*(Corrected 2026-12-30.)*
- #46 blames "diff packaging" that "can truncate or shard the branch diff". No factory code packages a diff for the security subagent, and the range rule has been in the skill since PRD-017 (2026-11-12). The likely loss is one `git diff` of ~100 files being longer than one tool result returns, so the subagent reads the head of it and moves on. That limit is not checked against Claude Code's docs. The per-file read below helps whether or not it is the cause.
- #48 asks for `Base Branch: main` and `Diff: branch changes` lines. No file in this repo or in the installed skills parses either label (checked by search, 2026-12-30). The ambiguity it reports is real: a label with prose after it on the same line. Its literal labels are not a contract anything reads.

**Decision (2026-12-30).** The security paragraph gets a fenced brief like the fallback's, with every label on a line of its own and nothing after the value:

```
Base: <base-branch>
Range: git diff <base>...HEAD   (<since>..HEAD on a later round)
Files: <every file `git diff --name-only` prints for that range, security-sensitive first: handlers, middleware, validation, policy, auth, migrations, config; then the rest; tests, generated files and snapshots last>
Read each file's diff on its own: git diff <range> -- <file>. Never one diff of the whole branch.
Read-only: no git switch, checkout or stash. No test run that writes the database a UX drive uses, and no edit to a file the running build or the harness's freshness check reads.
Report the range you reviewed and every listed file you did not read.
```

- **The base** is the branch name the polish run was given, never `HEAD` or a detached-HEAD label.
- **`<since>`** is the commit polish passed as `--since` to the collect.
- **The file list comes from git, not the plan**, so it holds on a later round and on the last-resort path where no plan exists. It also names files the collect skipped (a lockfile), which the plan's file list leaves out (`src/collect.rs:461-467`).
- **The local review is unchanged.** Its `code-review` call already carries the hazards and the reader's questions (`:53`, `:61`).

*(Corrected 2026-12-30, adversarial pass.)* An earlier draft:
- said the `code-review` skill call "takes no brief" — `:53` and `:61` give it a prompt;
- listed "the plan's changed files" — they are only the kept files, and only those since the last review on a later round (`src/collect.rs:361-383`), and there is no plan on the last-resort path;
- had a Read-only line that named only the database hazard, against the pinned `:53` rule that the security pass's prompt carries both.

**Accepted cost.** The brief grows with the file list (100 paths is about 4 KB). The subagent makes one `git diff` call per file instead of one in total. The other option was to have the driver write the security diff to a file, as `diff_pass_prompt` does (`src/review.rs:1519-1544`). It lost because that is code, and the same tool-result limit hits a single big file read.

**Acceptance.**
- Polish §1 holds the fenced security brief exactly once. Its `Base:` and `Range:` lines each stand alone, its `Range:` line names `<since>..HEAD`, and its `Files:` line names `git diff --name-only`.
- It names the per-file read, both hazards in its `Read-only:` line, and the files the subagent did not read.
- The phrases `polish_security_pass_reviews_the_base_range` (`tests/skills_bundle.rs:388-402`) and `polish_names_the_two_hazards_while_ux_drives` pin stay unique in §1.

## 7. FR-5 — A claim repeated across passes is triaged once

**Today.** The `### Claims index` (`src/collect.rs:226-244`) has one row per claim with severity, `file:line`, pass and claim, sorted by severity, then location, then pass (`:586-588`). It was added in PRD-029 on 2026-11-27, before #46 and #50 asked for it. Polish §2 starts dedupe from it (`skills/polish/SKILL.md:97`). Dedupe means merging the second opinion with the local findings (`:111`). Nothing says what to do with one claim that many test files repeat, so a worker verifies and triages each row.

*(Corrected 2026-12-30.)*
- #46's "pre-verified Claims index with file:line and severity" already exists.
- #50's per-row triage tag (`fix-now | idea | rebut`) is judgment. The collect is mechanical, and the reviewer that wrote the claim has none of the PRD's context (`:99`). OPEN-6 weighed it.
- A machine dedupe would rarely fire. Passes split the files between them, so two passes rarely cite the same `file:line`.

**Decision (2026-12-30).** One paragraph in §2: when several index rows make the same claim about different files (the same assertion gap in ten test files), the worker treats them as one finding with many locations. It verifies two of them at `file:line`, triages that finding once, and lists every location under it. A row that turns out different on inspection leaves the group.

**Accepted cost.** Checking two locations instead of every one can miss the one location where the claim is false, or where it is worse. The finding's fix still touches every location, so a wrong one shows up when the fix is applied. The test proves the text only; no test can show that a worker checks two locations.

**Acceptance.** Polish §2 holds the repeated-claim rule exactly once, with "triage it once" and the two-location check.

## 8. FR-6 — Polish §1 loses its dead "collect still running" clauses

**Today.** `skills/polish/SKILL.md:57` says "The batch starts after the plan is known", then "when a collect that is still running ends up owing them, they run as a second foreground batch". `:48` counts "the background collect" among the things that run beside `/ux`. The collect writes its file once, at the end (`src/collect.rs:468-472`; `src/cli/review.rs:133-136`). The batch, and `/ux` with it, therefore starts only after the collect has exited. Neither clause can happen. PRD-042's own polish found this (`docs/archive/042-polish-ux-pass-rules/retro.md:23`).

**Decision (2026-12-30).** Delete the second-batch sentence from `:57`, and drop "the background collect" from `:48`'s list. OPEN-7, the only thing that would bring them back, was left out.

**Accepted cost.** `tests/skills_bundle.rs::polish_waits_for_ux_in_one_foreground_batch` pins the sentence (`:844`), so it is in `authorized_tests`. The test keeps its other pins.

**Acceptance.** Polish §1 no longer contains "a collect that is still running" or "the background collect)". "those fallback subagents join the batch" and "The batch starts after the plan is known" stay exactly once.

## 9. Decisions log

- ~~**OPEN-1** — The fallback cap (FR-1)?~~ Settled 2026-12-30: 8 agents in total, the user-facing-prose agent included, grouped by layer with tests as one of the layers; each group is about the diff's lines divided across the agents, rounded up (FR-1). 6 agents lost on lines per agent, 12 on spawns.
- ~~**OPEN-2** — The test-file pass size (FR-2)?~~ Settled 2026-12-30: 3 × `[review] pass_lines`, no new knob (FR-2). A `test_pass_lines` knob lost on config surface; skipping tests lost the "lost integration test" class.
- ~~**OPEN-3** — How vendors are told apart behind `cursor` and `opencode` (FR-3)?~~ Settled 2026-12-30: a model-name prefix table, applied to `agy` too, since agy serves Claude models (FR-3). Provider-level only lost because it is blind to a `cursor` + `claude-*` reviewer. A declared vendor in `[review]` lost as a knob for a fact the model name carries.
- ~~**OPEN-4** — #37.1: short-circuit doomed passes on an auth or quota error?~~ Settled 2026-12-30: left out (§12). *(Corrected 2026-12-30.)* The collect has probed the reviewer before any pass since PRD-026 (`src/collect.rs:538`). Claude and Codex answer only `--version` (`src/review.rs:811`), so their doomed passes start, but all at once, and the collect ends in seconds with a classified cause (`src/collect.rs:576-584`).
- ~~**OPEN-5** — #50.2 and #46.2: inline `factory review settled <NNN>` in the polish pack?~~ Settled 2026-12-30: left out (§12). Every second-opinion pass prompt already carries the settled block (`src/collect.rs:416`, the rule at `src/review.rs:1629`), and the pack carries `# Log` and names `prd.md`. *(Corrected 2026-12-30, adversarial pass: an earlier draft cited `SKILL.md:88`, which is the fallback brief's version of the rule.)*
- ~~**OPEN-6** — #50.1: a triage tag or severity floor on the claims index?~~ Settled 2026-12-30: left out (§12). The collect cannot triage, and the reviewer has no PRD context; FR-2 and FR-5 cut the volume instead.
- ~~**OPEN-7** — Wait idea item 1: how a headless worker waits for a background collect?~~ Settled 2026-12-30: left out (§12). No retro records a `collect failed` polish, and inside a run the driver collects before the worker spawns (`src/closeout.rs:244-251`).
- ~~**OPEN-8** — Wait idea item 3: name more drive hazards (a bundle rebuild, a cache or queue flush)?~~ Settled 2026-12-30: left out (§12). PRD-042 settled the two hazards, and no run since has broken a drive this way.

## 10. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI (`factory review collect`, `factory review second`, the driver's collect and its `# Collected` section) and the `/polish` skill text a worker reads.
**Harness**: gate-only. The CLI is driven by `tests/review.rs` against the stub reviewer (`tests/stubs/cursor-review.jsonl`), the driver's `# Collected` by the `closeout` unit tests, and the skill text by `tests/skills_bundle.rs` and `tests/asset_text.rs`.
**Seed state**: none needed. The tests build their own fixture branches (`branch(...)` in `tests/review.rs`).

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test polish_fallback_caps_eight_agents_by_layer_and_names_what_had_no_second_reader`: §1 holds the cap, the prose agent counted in it, the layer list with tests, `⌈C / k⌉` and the one no-agent case once each, and neither old rule; the Report and the PR body name `no second reader` once | test transcript | no |
| FR-2 | run `cargo test collect_skips_lockfiles_and_groups_tests_apart`: `Cargo.lock (lockfile)` under `skipped:`, test-only passes at the test cap. Run `cargo test review_second_dry_run_skips_lockfiles_and_groups_tests_apart` for the same branch through `factory review second`, and `cargo test polish_last_resort_describes_test_passes_and_the_lockfile_skip` for `SKILL.md:78` | test transcript | no |
| FR-3 | run `cargo test vendor_comes_from_the_provider_or_the_model_name`, `cargo test polish_collected_flags_a_same_vendor_second_opinion` (row once; none after a worker switch on a reused file, cross-vendor, `skipped by size` or `fallback owed`; the file on disk unchanged), `cargo test review_collect_flags_same_vendor_from_the_running_worker`, `cargo test workers_get_their_own_provider_and_model_in_the_env`, and `cargo test polish_does_not_weight_same_vendor_agreement` (§2, Report and PR body) | test transcript | no |
| FR-4 | run `cargo test polish_security_brief_lists_the_range_files_on_their_own_lines`: the fenced brief's `Base:` and `Range:` lines stand alone, the later-round range, `git diff --name-only`, the per-file read, both hazards and the unread-files report | test transcript | no |
| FR-5 | run `cargo test polish_triages_a_repeated_claim_once` | test transcript | no |
| FR-6 | run `cargo test polish_waits_for_ux_in_one_foreground_batch`: the batch rule stays and neither dead clause is present | test transcript | no |

## 11. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 12. Non-goals

- **The reviewer set, its order and the one-message batch.** These were settled by PRD-042 (`docs/archive/042-polish-ux-pass-rules/prd.md` §4 FR-2, §11). This PRD changes how many fallback agents join that batch, not when it starts.
- **`_shared/models.md`'s second-opinion rules.** Unchanged. FR-3 flags a same-vendor case. It does not redefine the role. PRD-048 also edits that file.
- **The leaks scan.** Unchanged. It never used `skip`, and it still scans lockfiles and tests.
- **Not handled: a same-vendor flag on `factory review second`'s own output** (the last resort). Accepted 2026-12-30: it runs only when the collect left no file, and no retro reached it. Revisit if a last-resort run misweights agreement.
- **Not handled: short-circuiting doomed passes on an auth or quota error** (#37.1, OPEN-4). Accepted 2026-12-30: the probe already catches Cursor, agy and OpenCode, and a Claude or Codex collect with lost auth still ends in seconds with its cause named. Running pass 1 alone first would add a whole pass to every healthy collect, and a token-spending probe would cost on every collect. Revisit if a collect with lost auth or quota runs for minutes.
- **Not handled: inlining `factory review settled <NNN>` in the polish pack** (#50.2, #46.2, OPEN-5). Accepted 2026-12-30: the worker already has the log and the PRD, and the block would add up to 32 KiB (`src/settled.rs:12`) whose only gain is dropping superseded ADs. Revisit if a polish worker acts on a superseded AD.
- **Not handled: a triage tag or severity floor on the claims index** (#50.1, OPEN-6). Accepted 2026-12-30: triage is judgment the collect and a context-less reviewer cannot make, and a floor drops cheap forced fixes. Revisit if an index after FR-2 and FR-5 still takes most of a polish's turns.
- **Not handled: how a headless worker waits for a background collect** (wait idea item 1, OPEN-7). Accepted 2026-12-30: no retro records a `collect failed` polish. Revisit on the first one that stalls or ends its turn waiting.
- **Not handled: more drive hazards, such as a bundle rebuild or a cache or queue flush** (wait idea item 3, OPEN-8). Accepted 2026-12-30: PRD-042 settled two, and no run has broken a drive another way. Revisit when one does.
- **Not handled: a cap on the post-fix `/ux` re-drive** (wait idea item 3). Accepted 2026-12-30: no run re-fixed a UX state more than once. Revisit if a polish loops on one state.
- **Not handled: a machine dedupe of the claims index.** Accepted 2026-12-30: passes split the files between them, so same-location duplicates are rare (FR-5). Revisit if an index shows the same `file:line` from several passes.
- **Not handled: a non-test "harness script" class at the coarser cap** (#59 bullet: test files and harness scripts). Accepted 2026-12-30: `is_test_path` has no rule for harness scripts, and they differ by stack. Revisit if harness-script passes are named as slow again.

## 13. Verification notes

Checked on branch `drafts/2026-12-30` (tip `53e614f`), 2026-12-30; rechecked at `dececcc` the same day for the adversarial pass. **Re-verify at slice entry.**

- `skills/polish/SKILL.md:80`: the fallback is "one per pass of about 600 changed lines". No test pins that phrase (searched `tests/*.rs`).
- `skills/polish/SKILL.md:57` and `:48`: the dead clauses. `tests/skills_bundle.rs:844` pins the `:57` sentence, which is why it is in `authorized_tests`.
- `skills/polish/SKILL.md:53`: both hazards go in the local review's and the security pass's prompts, pinned at `tests/skills_bundle.rs:823`. `:61`: the local review's prompt carries a reader's questions.
- `skills/polish/SKILL.md:65`: the security brief is prose only. `tests/skills_bundle.rs:388-402` pins four phrases in that paragraph, and FR-4 keeps them.
- `skills/polish/SKILL.md:78`: the last resort "splits the diff into passes of about 600 changed lines". No test pins it.
- `skills/polish/SKILL.md:101`: the "weight it up" rule. No test pins it.
- `src/collect.rs:538`: the collect probes before any pass. `src/review.rs:811`: Claude and Codex probe with `--version` only.
- `src/review.rs:1391-1458`: every pass starts at once. `src/config.rs:260-261`: the defaults are `timeout_secs` 1800 and `pass_lines` 600.
- `src/review.rs:298-336`: `skip` has no lockfile rule. `src/review.rs:92-118`: `plan` uses one cap for every file. `src/cli/review.rs:172-183`: `review second --diff` calls both.
- `src/testguard.rs:101-123`: `is_test_path`, which FR-2 calls read-only. `testdata/` is not a test path.
- `src/collect.rs:361-383`: with `--since` the plan lists only files changed since that commit. `:461-467`: the plan lists kept files; skipped ones go under `skipped:`.
- `src/collect.rs:278-289`: reuse checks the head line, the reviewer line and three failure markers, nothing about the worker. `src/cli/answer.rs:495`: the workers can switch mid-run.
- `src/collect.rs:226-244`, `:586-591`: the claims index exists and is sorted by severity. It dates from PRD-029 (commit `00287c4`, 2026-11-27).
- `src/collect.rs:416` and `src/closeout.rs:561-567`: the settled block is in every driver pass prompt (PRD-017, commit `37f88b3`). `src/review.rs:1629`: the pass prompt's rule for contradicting it.
- `src/pack.rs:204-241`: `pack::collected` copies `## Plan` verbatim, so a row inserted into the text before the call reaches the worker with no pack change.
- `src/closeout.rs:244` calls `collected` before `:287` resolves the polish worker. `src/closeout.rs:525-621`: both the reuse and the fresh path end in `pack::collected`; a failed collect returns `collect failed:` (`:618`).
- `src/worker.rs:948-952`: the factory env a worker gets. `src/worker.rs:612`: `effective_worker`. `src/config.rs:354`: `FACTORY_WORKER_PROVIDER` is taken (a config override), hence the different name `FACTORY_RUNNING_AS`.
- `src/provider.rs:32-38`: there are five providers and no vendor concept. `src/provider.rs:575-597`: agy lists `claude-sonnet-4-5`.
- `tests/review.rs`: the fixtures use paths like `src/a.rs` and `testdata/a.xsd`, with no test or lockfile paths. That is why FR-2 changes no existing assertion. *(Corrected 2026-12-30, adversarial pass: an earlier draft named them "a, b and big".)*

**Sequencing and collisions with the drafts written in parallel:**
- `skills/polish/SKILL.md`: no other draft edits it. PRD-048 says it leaves the file alone (`docs/features/048-skill-text-bars/prd.md:54`). *(Corrected 2026-12-30, adversarial pass: an earlier draft said PRD-048 edits it.)* All six of 043-048 edit `skills/`, so each takes a bump, and the bump files and cockpit pins collide on every merge: whichever lands second rebumps.
- `src/closeout.rs`: PRD-046 (driver resume and crash edges) and PRD-047 (`refresh_numbers`). FR-3 touches only `collected()` (`:525-621`) and its call at `:244`.
- `src/worker.rs`: PRD-044 (worker hook guard) works on the shims and the hook (`:544-560`, `:739`). FR-3 adds one `cmd.env` beside `:952`.
- `src/pack.rs`: PRD-047 (caps). This PRD does not change it.
- `src/testguard.rs`: PRD-045. FR-2 only calls `is_test_path` and does not edit the file.
- `assets/pr-body.md`: no other draft names it. *(Corrected 2026-12-30, adversarial pass: an earlier draft said PRD-047 may change its Gate line. PRD-047 mentions the PR body only as a reader of inner-loop counts, at `:35`.)* FR-1 and FR-3 touch only the Reviewers line (`:36`).
- `skills/_shared/models.md`: PRD-048. This PRD does not touch it.
