---
number: 043
slug: polish-review-at-scale
title: "Polish review at scale: second-opinion passes and triage on big diffs"
# type: feature | bugfix | enhancement | refactor
type: enhancement
created: 2026-12-30
author: Emiliano Tisato
summary: |
  Draft, not agreed. Makes a big diff's review cost what it yields: a capped, grouped fallback, coarser test passes and no lockfile pass, a plan row that flags a same-vendor second opinion, a security brief that names every changed file, one triage per repeated claim, and no dead "collect still running" clause in polish §1.
  OPEN-1 (fallback cap), OPEN-2 (test pass size) and OPEN-3 (how vendors are told apart) hold FR-1 to FR-3. OPEN-4 to OPEN-8 are extras recommended out.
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

## From idea 2026-12-29-flag-a-same-vendor-second-opinion-in-the-collect-p

**Seen in 5 retros (PRD-038 to PRD-042).** `[review]` resolved to `claude:opus` while the builders and the local review ran on Claude. `/polish` §1–§2 weigh "independent agreement" up because the second opinion is cross-vendor (`skills/_shared/models.md:26`). Every polish worker had to notice by hand that the premise was false. Some still counted 4-of-5 agreement as signal.

**Want.** `factory review collect` compares the second-opinion provider with the worker provider. When they share a vendor, the plan's `second opinion:` line says `same vendor as the builder`. Polish §2 then says that agreement on such a pass is not weighted up.

## From idea 2026-12-29-polish-wait-mechanism-for-a-background-collect-dea

Three things the PRD-042 polish review raised that its settled FRs did not cover. Each is a genuine choice, not a forced fix.

1. **Waiting on a background collect, headless.** `skills/polish/SKILL.md` §1 now starts the review batch only when the plan is known, which on the attended or `collect failed` path is the background collect's exit. The skill forbids polling and sleeping, and background work gets at most a 10-minute grace after a turn ends. It never says how a headless worker waits for that collect. Today the collect writes `collect.md` in one go at the end (`src/collect.rs:469`), so no partial plan exists to start from. Options: a foreground Bash call with a 600 s timeout, a Monitor until-loop, or a collect that writes the `## Plan` part first so the batch can start before the second-opinion passes finish.
2. **A dead clause.** Because of (1), FR-2's "when a collect that is still running ends up owing them, they run as a second foreground batch" can never fire. The same goes for "the background collect" in §1's list of things running beside `/ux`. Option 3 of (1) would bring both back to life. Otherwise drop them in a PRD that amends FR-2.
3. **Wider drive hazards.** FR-1 names two hazards: a database write, and an edit to sources the build reads. A test run that rebuilds the served bundle or binary (`vite build`, `cargo test` rebuilding a CLI the harness drives), or one that flushes a shared Redis, cache or queue, is not named in either. FR-1 settled the wording (OPEN-1), so widening it is the owner's call. Also open: a cap on the post-fix UX re-drive. Each re-fix "inside the same Fix item" owes another re-drive, and nothing says when to stop.

## 1. Why now

Big branches make polish's review cost far more than it returns, and the skill makes the worker guess at every step that scales.

**Bugs hit:**

- **The second opinion claimed to be cross-vendor when it was not, in 5 runs in a row.** `[review]` resolved to `claude:opus` while polish and its local review ran on Claude. The retros of PRD-038 (`:36`), PRD-040 (`:27`, `:41`), PRD-041 (`:26`, `:39`) and PRD-042 (`:38`) each found this by hand. PRD-042's worker counted four of five claims as "agreed independently" with a same-model local review. Nothing in the collect file says so. → FR-3.
- **The security subagent missed most of a big diff.** #46 (2026-12-04, upstream): on a ~100-file branch it read about 28 files and missed handler-level defects in the rest. → FR-4.
- **Review subagents failed to launch on an ambiguous brief.** #48 (2026-12-04, upstream): a base-branch label with trailing text on the same line read as the branch name, on a detached HEAD. → FR-4.
- **A clause in polish §1 can never fire.** The PRD-042 polish found it (`docs/archive/042-polish-ux-pass-rules/retro.md:23`) and had to reason around it. → FR-6.

**Improvements, each with recurring evidence:**

- **The fallback spawns one agent per 600-line pass.** In six features in a row, an upstream worker overrode the rule by hand: it grouped passes and skipped docs, lockfile and test-only ones (idea 2026-11-20). The same ask came in #37 (2026-11-30). → FR-1.
- **Test-file passes are slow and return weak claims.** #59 (bullet: "Second-opinion pass size"): 20 passes on ~6,800 added lines, and test files took 10–20 minutes each, yielding mostly assertion-strength claims. #50 (2026-12-04): repeated "test only asserts row 0" claims across 38–101 passes. → FR-2.
- **Repeated claims are triaged one by one.** #50 (90+ claims) and #46 (~50 raw claims) both say that dedupe and triage took most of the worker's turns. → FR-5.

**Left alone:** the reviewer set and the order PRD-042 settled (`docs/archive/042-polish-ux-pass-rules/prd.md` §11), the collect's probe, and what goes into the polish pack (OPEN-4, OPEN-5).

## 2. Blast radius

- **Every polish worker and attended `/polish`.** FR-1, FR-4, FR-5 and FR-6 change `skills/polish/SKILL.md` §1, §2 and Report. A skill edit takes a version bump and a relock, which moves the cockpit pins (`CLAUDE.md:3`). So `mods/cockpit/tests/cockpit.test.tsx` is in `authorized_tests`.
- **The collect file's shape.** FR-2 adds a `lockfile` reason to the `skipped:` block and changes how passes are grouped. FR-3 adds one plan row. Three readers depend on that shape: `pack::collected` (`src/pack.rs:204-241`, which copies `## Plan` verbatim), `collect::reusable` (`src/collect.rs:279-284`, which matches `\nsecond opinion: fallback owed`) and `collect::passes_and_log` (`src/collect.rs:292-305`). FR-3 adds a separate row and leaves the `second opinion:` states alone, so all three keep working. An old `collect.md` in a run dir has no new row and is still reused at its HEAD.
- **Upstream repos that set `[review] pass_lines`.** FR-2 scales the test-file cap from it (OPEN-2). Code passes keep the value as set.
- **No external contract.** No API, URL or config key changes unless OPEN-2 picks a new knob.

## 3. FR-1 — A capped, grouped fallback that names what had no second reader

**Today.** When the collect says `fallback owed`, `skills/polish/SKILL.md:80` asks for "a fresh local subagent … **one per pass of about 600 changed lines** (`[review] pass_lines`), the same passes the command would have run: one agent over a whole feature diff skims". On a 15,000-line diff that is 25+ agents. There is no cap and no skip rule, and the Report (`:230`) does not ask which files went without a second reader. `assets/pr-body.md:36`'s Reviewers line has no place to say it either.

*(Corrected 2026-12-30.)* The idea asks for the choice "in the plan line". The plan is written by `factory review collect` (`src/collect.rs:454-472`) before any fallback exists, and the worker never edits `collect.md`. So the choice goes in the report and in the PR body's Reviewers line instead.

**Decision (2026-12-30, proposed).** The fallback paragraph at `:80` becomes:

- **At most N agents** (OPEN-1, recommended 8). The worker groups the plan's files by layer (backend, frontend, data and migrations, config, docs) into groups of up to `N` × the pass size, splitting a layer that is too big. The brief template at `:82-89` stays as it is, one per group.
- **No agent for:**
  - a test-only group the local review read;
  - docs no user reads (internal notes, a changelog).
  Lockfiles never reach the plan after FR-2.
- **One agent for user-facing prose** when the diff has any: a guide, a README section, help text, an email template. One run found a guide that promised behaviour the code did not have.
- **The report says what had no second reader.** The Report bullet at `:230` and the PR body's Reviewers line (`assets/pr-body.md:36`) gain `fallback: {n} agents · no second reader: {files or groups}`.

**Accepted cost.** A grouped agent reads up to about 2,500 lines and skims more than a 600-line one. Six upstream features ran this way and the grouped agents still found most medium defects (idea 2026-11-20). Test-only groups get only the local review. The other option, keeping one agent per pass, lost because workers already broke that rule every time it mattered.

**Acceptance.** Polish §1 states the cap, the layer grouping, the two no-agent cases and the user-prose agent, each exactly once. "one per pass of about 600 changed lines" is gone. The Report and `assets/pr-body.md` each name `no second reader` exactly once.

## 4. FR-2 — Coarser test passes and no lockfile pass in the collect

**Today.** `review::skip` (`src/review.rs:298-336`) drops three kinds of file: tool-written state files, files `.gitattributes` marks vendored or generated, and feature docs when code changed too. Nothing drops a lockfile, and this repo has no `.gitattributes`, so `Cargo.lock` gets a reviewer pass. `review::plan` (`src/review.rs:92-121`) groups every kept file, in numstat order, at one cap (`[review] pass_lines`, default 600, `src/config.rs:261`). Test files are mixed into code passes and get the same 600-line budget. `testguard::is_test_path` (`src/testguard.rs:101-123`) already says which paths are tests.

*(Corrected 2026-12-30.)* #59 says 20 passes took "about 5.5 hours of wall clock". Passes have run all at once since PRD-007 (`src/review.rs:1391`, 2026-10-14), and each one is killed at `timeout_secs` (default 1800 s, `src/config.rs:260`). So one collect lasts as long as its slowest pass, about 30 minutes at most. The 5.5 hours must be the passes' times added up, or several collects. The real cost is reviewer quota and the weak claims, not the wait. The pain stands, and the figure is reread.

**Decision (2026-12-30, proposed).**

- **Lockfiles are skipped.** `skip` gains a `lockfile` reason for `Cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock`, `bun.lockb`, `composer.lock`, `Gemfile.lock`, `poetry.lock`, `uv.lock` and `go.sum`, matched by file name in any directory. They are listed in the plan's `skipped:` block like the other reasons. `factory review second` uses the same `skip` (`tests/review.rs:789`), so it skips lockfiles too.
- **Test files are grouped on their own at a coarser cap.** `plan` groups the non-test files at `pass_lines` as today. It then groups the test files after them, at the test cap (OPEN-2, recommended 3 × `pass_lines`). A test file over twice that cap still splits at hunks, as an oversized file does today.

**Accepted cost.** A dependency swapped inside a lockfile gets no second opinion. The local review and the security pass still read it, and `factory leaks` still scans it, since `leaks_part` (`src/collect.rs:483`) does not use `skip`. A test pass reads up to 1,800 lines in one go, so it may miss an assertion that a 600-line pass would catch. The evidence says those passes return mostly assertion-strength claims.

**Acceptance.** On a fixture branch with `Cargo.lock`, two source files and three `tests/*.rs` files, the collect's plan lists `Cargo.lock (lockfile)` under `skipped:`. No pass covers it. The test files share passes with no source file, at the test cap. The existing fixtures, which have no test paths, keep their pass counts.

## 5. FR-3 — The plan flags a same-vendor second opinion

**Today.** `skills/polish/SKILL.md:71` says "Cross-vendor is the entire point", and `:101` says "Where the second opinion and a Claude reviewer agree independently, weight it up". Nothing in the collect compares vendors. `collect::collect` (`src/collect.rs:351-473`) knows only the reviewer (`ResolvedReview`). The plan rows are `changed:`, the file list, `skipped:`, `size:` and `second opinion:` (`:454-472`). The driver resolves each worker role (`ResolvedWorkers::for_role`, `src/config.rs:154-161`). Attended, the session is `[cockpit] provider` (`src/config.rs:59-61`). No code maps a provider to a vendor: no `vendor` function exists in `src/provider.rs`.

**Decision (2026-12-30, proposed).**

- **`collect::Options` gains the local reviewer** (provider and model).
  - The driver passes the polish role's worker (`src/closeout.rs:561-567`).
  - Attended, `factory review collect` passes `[cockpit] provider` when it is set (`src/cli/review.rs:127-131`).
  - With neither, nothing is compared.
- **`provider.rs` gains a vendor lookup:** `claude` → Anthropic, `codex` → OpenAI, `agy` → Google. `cursor` and `opencode` front several vendors, so their vendor comes from the model name (OPEN-3).
- **When both resolve to the same vendor, the plan gets one row after `second opinion:`.** It reads `vendor: same as the local review ({vendor}) — agreement is not independent`. No row when the vendors differ or either is unknown, so today's outputs and tests are unchanged. The `second opinion:` states are not touched, so `reusable` and `pack::collected` need no change.
- **Polish §2 (`:101`) says what the row means:** with that row, agreement between the second opinion and the local review is not weighted up. The report names the second opinion as same-vendor.

*(Corrected 2026-12-30.)* The idea compares against "the builder". The agreement that §2 weights is between the second opinion and the local review, and the local review runs on the polish worker's model. In PRD-040 to PRD-042 the builders ran on `agy:gemini` and polish on `claude:opus` (`docs/archive/042-polish-ux-pass-rules/retro.md:58`). Comparing against the builder would have missed every one of those runs.

**Accepted cost.** Options grows one field and the driver resolves one more role at collect time. The vendor table is a hand-kept list that a new provider must extend. The other option was to refuse a same-vendor `[review]` in `factory setup`. It lost because the owner chose `claude:opus` on purpose after the agy quota ran out (`docs/archive/038-issues-handling/retro.md:36`), and a reviewer that shares the vendor still adds fresh eyes.

**Acceptance.** A run whose polish worker and `[review]` are both `claude` writes the `vendor: same as the local review (anthropic)` row exactly once in `## Plan`, and the polish pack's `# Collected` carries it. A `claude` polish worker with a `codex` reviewer writes no such row. Polish §2 names the row exactly once.

## 6. FR-4 — The security subagent gets a fenced brief that lists every changed file

**Today.** `skills/polish/SKILL.md:65` tells polish to "Brief it with the range yourself: `git diff <base>...HEAD`", in prose, with no template. The subagent then reads one diff of the whole branch. Only the fallback has a fenced brief (`:82-89`). Factory hands the security subagent no packaged diff: it runs `git diff` itself.

*(Corrected 2026-12-30.)*
- #46 blames "diff packaging" that "can truncate or shard the branch diff". No factory code packages a diff for the security subagent, and the range rule has been in the skill since PRD-017 (2026-11-12). The loss comes from one `git diff` of ~100 files being longer than one tool result returns. The subagent reads the head of it and moves on.
- #48 asks for `Base Branch: main` and `Diff: branch changes` lines. No file in this repo or in the installed skills parses either label (checked by search, 2026-12-30). The ambiguity it reports is real: a label with prose after it on the same line. Its literal labels are not a contract anything reads.

**Decision (2026-12-30, proposed).** The security paragraph gets a fenced brief like the fallback's, with every label on a line of its own and nothing after the value:

```
Base: <base-branch>
Range: git diff <base>...HEAD
Files: <the plan's changed files, security-sensitive first: handlers, middleware, validation, policy, auth, migrations, config; then the rest; tests, generated files and snapshots last>
Read each file's diff on its own: git diff <base>...HEAD -- <file>. Never one diff of the whole branch.
Read-only: no git switch, checkout, stash, or test runs that touch a database the drive uses.
Report the range you reviewed and every listed file you did not read.
```

The base is the branch name the polish run was given, never `HEAD` or a detached-HEAD label. The local review keeps the `code-review` skill call, which takes no brief.

**Accepted cost.** The brief grows with the file list (100 paths is about 4 KB). The subagent makes one `git diff` call per file instead of one in total. The other option was to have the driver write the security diff to a file, as `diff_pass_prompt` does (`src/review.rs:1519-1544`). It lost because that is code, and the same tool-result limit hits a single big file read.

**Acceptance.** Polish §1 holds the fenced security brief exactly once. Its `Base:` and `Range:` lines each stand alone. It names the per-file read, and it asks for the files the subagent did not read. The phrases `polish_security_pass_reviews_the_base_range` pins (`tests/skills_bundle.rs:388-402`) stay in the security paragraph.

## 7. FR-5 — A claim repeated across passes is triaged once

**Today.** The `### Claims index` (`src/collect.rs:226-244`) has one row per claim with severity, `file:line`, pass and claim, sorted by severity, then location, then pass (`:586-588`). It was added in PRD-029 on 2026-11-27, before #46 and #50 asked for it. Polish §2 starts dedupe from it (`skills/polish/SKILL.md:97`). Dedupe means merging the second opinion with the local findings (`:111`). Nothing says what to do with one claim that many test files repeat, so a worker verifies and triages each row.

*(Corrected 2026-12-30.)*
- #46's "pre-verified Claims index with file:line and severity" already exists.
- #50's per-row triage tag (`fix-now | idea | rebut`) is judgment. The collect is mechanical, and the reviewer that wrote the claim has none of the PRD's context (`:99`). OPEN-6 weighs it.
- A machine dedupe would rarely fire. Passes split the files between them, so two passes rarely cite the same `file:line`.

**Decision (2026-12-30, proposed).** One paragraph in §2: when several index rows make the same claim about different files (the same assertion gap in ten test files), the worker treats them as one finding with many locations. It verifies two of them at `file:line`, triages that finding once, and lists every location under it. A row that turns out different on inspection leaves the group.

**Accepted cost.** Checking two locations instead of every one can miss the one location where the claim is false, or where it is worse. The finding's fix still touches every location, so a wrong one shows up when the fix is applied.

**Acceptance.** Polish §2 holds the repeated-claim rule exactly once, with "triage it once" and the two-location check.

## 8. FR-6 — Polish §1 loses its dead "collect still running" clauses

**Today.** `skills/polish/SKILL.md:57` says "The batch starts after the plan is known", then "when a collect that is still running ends up owing them, they run as a second foreground batch". `:48` counts "the background collect" among the things that run beside `/ux`. The collect writes its file once, at the end (`src/collect.rs:468-472`; `src/cli/review.rs:133-136`). The batch, and `/ux` with it, therefore starts only after the collect has exited. Neither clause can happen. PRD-042's own polish found this (`docs/archive/042-polish-ux-pass-rules/retro.md:23`).

**Decision (2026-12-30, proposed).** Delete the second-batch sentence from `:57`, and drop "the background collect" from `:48`'s list. If OPEN-7 is taken (a collect that writes its plan first), both come back in that FR instead.

**Accepted cost.** `tests/skills_bundle.rs::polish_waits_for_ux_in_one_foreground_batch` pins the sentence (`:844`), so it is in `authorized_tests`. The test keeps its other pins.

**Acceptance.** Polish §1 no longer contains "a collect that is still running" or "the background collect)". "those fallback subagents join the batch" and "The batch starts after the plan is known" stay exactly once.

## 9. Decisions log

- **OPEN-1 — The fallback cap (FR-1)?**
  - **Recommended: 8 agents, grouped by layer.** The idea's example came out at 8 + 1, upstream workers grouped into 7 or 9, and #37 put the line at "> 8 passes".
  - 6 agents: fewer tokens, but over 3,000 lines per agent on a 20k diff.
  - 12 agents: closer to today's coverage, but twice the spawns.
  - Unblocks: a number. The skill text names it once.
- **OPEN-2 — The test-file pass size (FR-2)?**
  - **Recommended: 3 × `[review] pass_lines`, no new knob.** It scales with the owner's setting and adds no config.
  - A `[review] test_pass_lines` knob: tunable, but a new key in `config.rs`, in `factory setup` and in the docs.
  - Skip test files from the second opinion entirely: the cheapest, but it drops the "lost integration test" class of finding that PRD-039's second opinion caught (`docs/archive/039-honest-polish-gate/retro.md:17`).
- **OPEN-3 — How vendors are told apart behind `cursor` and `opencode` (FR-3)?**
  - **Recommended: a model-name prefix table** (`claude`, `anthropic/` → Anthropic; `gpt`, `o3`, `o4`, `openai/` → OpenAI; `gemini`, `google/` → Google; `grok`, `xai/` → xAI). Anything else is unknown and writes no row.
  - Provider-level only: `cursor` and `opencode` are always unknown. Simpler, but blind to a `cursor` + `claude-*` reviewer beside a Claude worker.
  - Ask the owner to declare the vendor in `[review]`: exact, but a new knob for a fact the model name already carries.
- **OPEN-4 — #37.1: short-circuit doomed passes on an auth or quota error?**
  - Evidence of cost: none, so the recommendation is to leave it out.
  - *(Corrected 2026-12-30.)* The collect has probed the reviewer before any pass since PRD-026 (`src/collect.rs:538`, 2026-11-25, before #37). For Cursor it catches a lost login and a usage limit with no pass run (`src/review.rs:846-866`; `tests/review.rs:620-638`). Agy and OpenCode must list the model. Claude and Codex answer only `--version` (`src/review.rs:811`), which cannot see auth or quota, so their passes do start. They all start at once and each fails in seconds, so the collect still ends in seconds with a classified cause (`src/collect.rs:576-584`).
  - Options:
    - (a) Leave it.
    - (b) Run pass 1 alone first. This adds a whole pass (100–600 s) to every healthy collect.
    - (c) A probe that spends tokens (`claude -p ok`). This costs tokens on every collect.
- **OPEN-5 — #50.2 and #46.2: inline `factory review settled <NNN>` in the polish pack?**
  - Evidence: the two issues' "re-read the full log/PRD". Recommend leaving it out.
  - *(Corrected 2026-12-30.)* Most of this is already there:
    - Every second-opinion pass prompt has carried the settled block since PRD-017 (`src/collect.rs:416`, with the driver passing `feature` at `src/closeout.rs:563`). The reviewer is told to name an entry its finding contradicts (`skills/polish/SKILL.md:88`).
    - The polish pack carries the whole `# Log` (`src/pack.rs:103-115`, `:817`).
    - The pack names `prd.md` as its file (`src/pack.rs:788`), and §0 reads its Decisions log and Non-goals.
  - Inlining the block would add up to 32 KiB (`src/settled.rs:12`) of text the worker already has. The only thing it adds is that superseded ADs are dropped.
  - Options:
    - (a) Leave it.
    - (b) Replace `# Log` with the settled block. This touches `src/pack.rs`, which PRD-047 is also editing.
- **OPEN-6 — #50.1: a triage tag or severity floor on the claims index?**
  - Evidence: #50. Recommend leaving it out.
  - The collect cannot triage. The reviewer could add a column, but it has no PRD context, and §2:99 already says its findings are claims, not instructions.
  - A severity floor (unattended polish parks every low claim into one idea) drops cheap forced fixes. FR-2 and FR-5 cut the volume at the source and at triage instead.
  - Options:
    - (a) Leave it.
    - (b) A reviewer-written `scope` column.
    - (c) A low-severity floor in the contract.
- **OPEN-7 — Wait idea item 1: how a headless worker waits for a background collect?**
  - Evidence: none, so the recommendation is to leave it out. No retro records a `collect failed` polish (searched `docs/archive/*/retro.md`, 2026-12-30). Inside a run the driver collects before the worker spawns (`src/closeout.rs:244-251`).
  - Options:
    - (a) Leave it.
    - (b) Treat `collect failed` in a run as `fallback owed`, plus a foreground `factory leaks`. This is one skill sentence and has no wait at all.
    - (c) A collect that writes `## Plan` first. That is code, and it brings FR-6's clauses back.
- **OPEN-8 — Wait idea item 3: name more drive hazards (a bundle rebuild, a cache or queue flush)?**
  - Evidence: none, so the recommendation is to leave it out. The idea came from PRD-042's review, not from a run, and PRD-042 settled the two hazards (its OPEN-1). No run since has broken a drive this way.

## 10. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in project.toml)*
**Surface**: CLI (`factory review collect`, `factory review second`, the driver's collect) and the `/polish` skill text a worker reads.
**Harness**: gate-only. The CLI is driven by `tests/review.rs` against the stub reviewer (`tests/stubs/cursor-review.jsonl`), and the skill text by `tests/skills_bundle.rs`.
**Seed state**: none needed. The tests build their own fixture branches (`branch(...)` in `tests/review.rs`).

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test polish_fallback_is_capped_and_names_what_had_no_second_reader`: §1 holds the cap, the layer grouping, the no-agent cases and the user-prose agent once each; the PR body shape names `no second reader` | test transcript | no |
| FR-2 | run `cargo test collect_skips_lockfiles_and_groups_tests_apart`: a fixture branch with `Cargo.lock`, two sources and three `tests/*.rs` yields `Cargo.lock (lockfile)` under `skipped:`, and test-only passes at the test cap | test transcript | no |
| FR-3 | run `cargo test collect_flags_a_same_vendor_second_opinion`: same vendor writes the `vendor:` row once and the polish `# Collected` carries it; a cross-vendor pair writes none. Run `cargo test polish_does_not_weight_same_vendor_agreement` for §2 | test transcript | no |
| FR-4 | run `cargo test polish_security_brief_lists_every_file_on_its_own_lines`: the fenced brief's `Base:` and `Range:` lines stand alone, with the per-file read and the unread-files report | test transcript | no |
| FR-5 | run `cargo test polish_triages_a_repeated_claim_once` | test transcript | no |
| FR-6 | run `cargo test polish_waits_for_ux_in_one_foreground_batch`: the batch rule stays and neither dead clause is present | test transcript | no |

## 11. Slices

_(Not sliced yet. Run `/slice`, or write "No slices — build straight from this document" if it is small.)_

## 12. Non-goals

- **The reviewer set, its order and the one-message batch.** These were settled by PRD-042 (`docs/archive/042-polish-ux-pass-rules/prd.md` §4 FR-2, §11). This PRD changes how many fallback agents join that batch, not when it starts.
- **`_shared/models.md`'s second-opinion rules.** Unchanged. FR-3 flags a same-vendor case. It does not redefine the role. PRD-048 also edits that file.
- **The leaks scan.** Unchanged. It never used `skip`, and it still scans lockfiles and tests.
- **Not handled: a same-vendor flag on `factory review second`'s own output** (the last resort). Accepted 2026-12-30: it runs only when the collect left no file, and no retro reached it. Revisit if a last-resort run misweights agreement.
- **Not handled: a cap on the post-fix `/ux` re-drive** (wait idea item 3). Accepted 2026-12-30: no run re-fixed a UX state more than once. Revisit if a polish loops on one state.
- **Not handled: a machine dedupe of the claims index.** Accepted 2026-12-30: passes split the files between them, so same-location duplicates are rare (FR-5). Revisit if an index shows the same `file:line` from several passes.
- **Not handled: a non-test "harness script" class at the coarser cap** (#59 bullet: test files and harness scripts). Accepted 2026-12-30: `is_test_path` has no rule for harness scripts, and they differ by stack. Revisit if harness-script passes are named as slow again.

## 13. Verification notes

Checked on branch `drafts/2026-12-30` (tip `53e614f`), 2026-12-30. **Re-verify at slice entry.**

- `skills/polish/SKILL.md:80`: the fallback is "one per pass of about 600 changed lines". No test pins that phrase (searched `tests/*.rs`).
- `skills/polish/SKILL.md:57` and `:48`: the dead clauses. `tests/skills_bundle.rs:844` pins the `:57` sentence, which is why it is in `authorized_tests`.
- `skills/polish/SKILL.md:65`: the security brief is prose only. `tests/skills_bundle.rs:388-402` pins four phrases in that paragraph, and FR-4 keeps them.
- `skills/polish/SKILL.md:101`: the "weight it up" rule. No test pins it.
- `src/collect.rs:538`: the collect probes before any pass. `src/review.rs:811`: Claude and Codex probe with `--version` only.
- `src/review.rs:1391-1458`: every pass starts at once. `src/config.rs:260-261`: the defaults are `timeout_secs` 1800 and `pass_lines` 600.
- `src/review.rs:298-336`: `skip` has no lockfile rule. `src/review.rs:92-121`: `plan` uses one cap for every file.
- `src/testguard.rs:101-123`: `is_test_path`, which FR-2 calls read-only.
- `src/collect.rs:226-244`, `:586-591`: the claims index exists and is sorted by severity. It dates from PRD-029 (commit `00287c4`, 2026-11-27).
- `src/collect.rs:416` and `src/closeout.rs:561-567`: the settled block is in every driver pass prompt (PRD-017, commit `37f88b3`).
- `src/pack.rs:204-241`: `pack::collected` copies `## Plan` verbatim, so FR-3's row reaches the worker with no pack change.
- `src/pack.rs:809-817`: the polish pack carries `# Collected` and `# Log`. `factory review settled` is not inlined (OPEN-5).
- `src/provider.rs:32-38`: there are five providers and no vendor concept.
- `tests/review.rs`: the fixtures use the names `a`, `b` and `big`, with no test or lockfile paths. That is why FR-2 changes no existing assertion.

**Sequencing and collisions with the drafts written in parallel:**
- `skills/polish/SKILL.md`: PRD-048 (the polish workflow-file rule). Land one, then rebase the other. The two edit different paragraphs.
- `src/closeout.rs`: PRD-046 (driver resume and crash edges). FR-3 touches only `collected()` at `:561-567`.
- `src/pack.rs`: PRD-047 (caps). This PRD does not change it unless OPEN-5 (b) is chosen.
- `src/testguard.rs`: PRD-045. FR-2 only calls `is_test_path` and does not edit the file.
- `assets/pr-body.md`: PRD-047 may change its Gate line. FR-1 touches only the Reviewers line (`:36`).
- `skills/_shared/models.md`: PRD-048. This PRD does not touch it.
