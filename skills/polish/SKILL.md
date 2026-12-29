---
name: polish
description: The closing ritual for a finished feature, before the merge — local code review, a security pass on sensitive code, a UX pass over the changed screens and a cross-vendor second opinion, deduped and triaged into fix / ask / park, then test cleanup, then doc closeout. Use when a feature's slices are all done and each Prove task has its evidence, or as the polish worker of a `factory` run, or when the user says "polish", "pre-merge", "wrap this up", "ready to merge", "finish this feature", "review before merging".
argument-hint: [base-branch]
---

# Polish — the pre-merge ritual

The work is built and QA'd. This is everything between "it works" and "merge it".

**The order is deliberate and load-bearing.** Do not reorder it to be efficient.

**Inside a `factory` run, the contract in your pack wins.** It says what you decide alone, what you log, when you block, that you never commit, and what you return. Wherever this skill asks the user, commits, or closes out, the contract's rule replaces it; this file carries no second copy of those rules, because every copy drifted.

## 0. Preflight

- **The bar.** Triage is the judgment half of this ritual: deciding which findings are real, which contradict a settled decision, and which need the owner. It does its best version on a top-tier reasoning model. **Under the bar → one line, then continue.** Silent otherwise. See [_shared/models.md](../_shared/models.md).
- **Is there a diff?** `git status` and `git diff --stat` against the base branch (default: the repo's default branch, or `$ARGUMENTS`). Nothing to review → say so and stop.
- **Framework project?** `factory docs status`. If `docs/` exists, this is a feature closeout and everything below applies. If not, you still do collect → triage → fix → cleanup; skip the framework-specific steps and say which you skipped.
- **Load the arbiters, before reading a single finding.** This is what makes triage sharp instead of noisy:
  - the feature's `prd.md` — especially its **Decisions log** (`OPEN-n`), **Non-goals**, and **§QA plan** (the proof each FR promised — a `done` slice whose Prove task has no evidence in Progress is a finding, not a formality)
  - `docs/decisions.md` — the project's standing engineering decisions, one named entry each, if it exists
  - `docs/ux-rubric.md` — what "finished" looks like on screen here, if the diff touches UI
  - `specs/README.md` — if `specs/` exists and the diff touches files a formal spec covers, verify the spec and its trace/vector check stayed in sync and ran green; never ask for a brand-new spec at polish time (park an idea for `/harvest` or `/reflect` per [_shared/formal.md](../_shared/formal.md))
  - `CLAUDE.md` / `AGENTS.md` / `.ai/guidelines/` — the project's own rules. The gate itself comes from `factory docs gate`.
- **Are the slices done?** If any slice is still `pending`/`building`, say so and ask whether to continue — polishing half a feature usually means the review runs twice.

Create a working file in your scratchpad directory (`findings.md`). **Everything goes there as you go.** This ritual is long enough to hit a context compaction, and losing the triage means paying for every review again.

## 1. Collect — scale the reviewers to the diff

**Every reviewer on a one-line bugfix is theatre, and a ritual that always costs an hour gets skipped entirely.** The mechanical part (the plan, the leaks scan and the second opinion) comes from one collected file. The model reviewers come from the table below: pick the set from the diff and its blast radius, say which set you picked and why, then run only those.

**Start from the collected file.** Inside a `factory` run, the pack's `# Collected` section names it and holds its plan, its leaks verdict and each second-opinion pass's status line. With no `# Collected` section, attended, or when it says `collect failed`, run `factory review collect --base <base-branch> --out <scratchpad>/collect.md` **in the background**, since it can outlast a Bash call, and read the file when it exits; the review batch below starts then. On a feature's branch add `--feature <NNN>`, so every pass prompt carries what is settled. When the feature's `state.toml` has `reviewed` set, add `--since <commit>` too: when `state.toml` sets `reviewed_head`, pass that sha as `--since`; otherwise fall back to the commit from `git log -1 --format=%H -G '^reviewed' -- docs/features/<NNN>-*/state.toml`. A later round then reviews only what changed since the last one. No such commit, or the owner asks for the whole branch → leave `--since` out and the full diff is reviewed. A collect that leaves no file (an error, or a binary without the verb) → say so out loud and take the last resort at the end of this section.

**Read only the plan, the leaks verdict and each pass's status line now.** The findings text under `## Second opinion` waits for step 2, so the local review runs first and unanchored.

| Diff | Reviewers |
|---|---|
| A few lines, or one slice, with no user-visible surface | **local review only** |
| A feature: several slices, or anything user-visible | local + UX |
| Migrations, auth, money, an external contract, a public API | local + security, + UX if anything is user-visible, and say so — blast radius, not diff size, decides this row |

**The plan's `size:` row decides the second opinion, never the table.** One file under 50 changed lines is `local review only`; anything larger adds the second opinion. A small change on the table's last row gets none from the collect: run `factory review second --diff <base-branch>` yourself when its blast radius earns one, and say so.

Two rules override the table. **Anything security-sensitive gets the security pass**, however small — a one-line change to a permission check is the whole attack. **Anything user-visible gets the UX pass**, however small — a one-line CSS change is exactly where a state breaks — except a change whose only user surface is an API, which the skip rule under `/ux` below covers.

**Start `/ux` first, before anything that runs tests**, when the diff earns it. While `/ux` drives, nothing that runs beside it in that checkout (a reviewer subagent, the background collect):

1. writes the database the driven app reads (a test run that uses it, a migration, a seeder), or
2. edits a file the running build or the harness's freshness check reads (the frontend sources a bundle is built from).

A briefed reviewer (the local review, the security pass) may confirm a claim with a test run that touches no database the drive uses. When that is unclear, the safe reading is that it does. Put both hazards in the local review's and the security pass's prompts, beside the read-only rule below. The local review, the security pass and the second opinion stay clear of both, so they run meanwhile, in the same batch.

**Every reviewer is read-only on the checkout: no `git switch`, no `checkout`, no `stash`, ever.** Reviewers run side by side, and one that moves HEAD to compare against the base branch pulls the tree out from under the others mid-read — it happened. A reviewer that needs the base tree gets a worktree (`git worktree add`), never the shared checkout. Say this in every reviewer's prompt.

**Wait for every reviewer you started — including `/ux`, the security subagent and any fixer — before triage.** In a headless run, ending your turn ends the session — background work gets at most a 10-minute grace, then it is stopped — so never end a turn on "waiting on …". In one message, start each reviewer that applies as a foreground call: an Agent subagent whose task is to run `/ux`, the security subagent, and the local review (`code-review`). They run side by side, and the turn resumes when the last one returns; nothing polls, sleeps or reads a subagent transcript. The batch starts after the plan is known (the pack's `# Collected` section, or the background collect's exit on the attended or collect-failed path). When the plan says `fallback owed`, those fallback subagents join the batch; when a collect that is still running ends up owing them, they run as a second foreground batch after the first one returns.

**Local review first**, in reading order, always. Invoke the `code-review` skill in the batch above. It has full repository context and its findings are the higher-signal set; reading its findings before the second opinion's (left unread until step 2) stops their noise from anchoring the local pass.

Its prompt carries a reader's questions, because a rule table cannot ask them. One per surviving added comment, security claims first: does it still match the code beside it, does it sit on the item it describes, does it name only what the tree defines, and would a reader miss it? One per added name: does it point at the plan without a number, like `weights_match_the_prd_formula` or cody's `seedPre025Workspaces`?

**Then the leaks verdict, on every polish, whatever the diff size.** The `## Leaks` part checked the branch's added lines and paths against one rule table and prints each hit under its rule's fix line. **Read its `verdict:` line.** `clean` is clean. `n fix hit(s)` is hits. `did not run` means the check did not run: say so out loud, and never report it as *no hits*. Its hits are findings like any reviewer's: step 2 verifies them and they land in the **Fix** bucket, with no question to the owner. Each hit's fix line is its instruction.

**Then `security-review`, when the diff touches security-sensitive code** — authentication or authorization, a permission or tenancy check, parsing or validating outside input, raw queries, file paths or shell commands built from input, a read, write or delete through a path the repo itself controls (a symlink in a cloned repo can redirect it outside), deserialization, crypto, secrets or config, CORS, headers or cookies, or logging that could carry user data. The general review does not look through that lens. Skip it only when none of that changed, and say so. Its findings join the same triage. **Run it as its own subagent**: its contract ends the turn on a report, which is right for a standalone review and wrong for a collector in the middle of a ritual. **Brief it with the range yourself: `git diff <base>...HEAD`**, `<base>` being the polish base branch, with the lens above. Tell it not to take its range from the built-in skill's own git commands: they diff `origin/HEAD...`, which is not the polish base and fails outright in a repo with no `origin/HEAD`. Its report names the range it reviewed. A subagent that reviewed nothing says so, and you report the security pass as not run, never as *no findings*. Tell the subagent to never invoke third-party CLIs or lazy shims not under review.

**`/ux`, started in the foreground batch as above, when the diff touches anything a user sees** — pages, components, templates, styles, or the server code deciding what a page renders. Run it inside an Agent subagent rather than via a Skill call, because a Skill call runs `/ux` inline on the main thread instead of beside the other reviewers. It drives the app through the verify skill, captures every state (empty, loading, error, focus, narrow, long content) and checks them against `docs/ux-rubric.md`. It is a **collector like the others**: its findings join the same triage, not a separate ritual.

Skip it when nothing user-visible changed, and say so. When the only user surface is an API (an API-docs renderer, a curl-only harness), skip `/ux` too, say so, and point at the QA plan's Human row if there is one. No harness (`.claude/skills/verify-*` missing) → say that instead, and that the UI went unreviewed; do not substitute reading the source. A Claude Code mod is the exception: `claude plugin validate` and `claude plugin test` are its harness, so run them and report what they cannot show (how the band, pane or status line look in a live session) for the owner's QA row.

**Then the second opinion, a reviewer that did not write the code.** It is the `second opinion` role in [_shared/models.md](../_shared/models.md) — the cross-vendor provider configured in `[review]` (`factory setup review`). Do not probe for any other vendor's CLI or plugin and do not branch on one being installed; presence says nothing about whether its subscription is live. Cross-vendor is the entire point: models from one vendor share blind spots, so a second agent from the same vendor agreeing with the first is weak evidence.

**Read the plan's `second opinion:` line.** `skipped by size` means the size row asked for none. `skipped (disabled in config)` means the owner opted out in `[review]`: say the second opinion was disabled, and no fallback is owed. `skipped (proceed for this run)` means the owner answered `proceed` for this run only while `config.toml` is unset or still names a reviewer: no fallback is owed either. `reviewed, n of m passes counted` means each `### Pass` heading below holds claims to verify in step 2. `fallback owed` means nothing counted (the auth is gone, the model is missing, or no pass returned text), so the fallback below starts now, said out loud. A pass marked `unreviewed`, or `timed out … partial`, is never *no findings*: name the files it did not finish.

**The last resort, when the collect left no file:** today's two commands, by hand.

- **`factory leaks --base <base-branch>`.** **Read its exit code.** `0` is clean. `1` is hits. Anything else means the check did not run: say so out loud, and never report it as *no hits*. Its hits land in the **Fix** bucket, as above.
- **`factory review second --diff <base-branch>`**, with `--feature <NNN>` on a feature's branch, unless the diff is one file under 50 changed lines. It checks the configured provider before it spends anything, splits the diff into passes of about 600 changed lines, runs each pass read-only under a timeout, and prints one section per pass with the log path last. Scope it with `-- <paths>` when the diff mixes risky and trivial files. When the local review or the security pass found high-severity defects, write their one-line summaries to a file and add `--others <file>`: the reviewer is then asked what fixing those would still miss, which is how a cross-vendor reviewer found three escalation paths two same-vendor reviewers had missed. The provider and the model are `[review]` in `~/.config/factory/config.toml`, never this file. **Read its exit code.** `0` is findings: claims to verify in step 2. `2` with `disabled:` means the owner opted out: say so, and no fallback is owed. `2` with `unreviewed:` (the auth is gone, the model is missing, or no pass returned text) means the fallback below starts now, said out loud. `1` is a usage error: fix the command and run it again. A pass marked `unreviewed`, or `timed out … partial`, is never *no findings*: name the files it did not finish.

The file says `fallback owed`, or the last resort's run prints `unreviewed:` → a fresh local subagent on the judgment model with **no inherited context**, never a `fork`, **one per pass of about 600 changed lines** (`[review] pass_lines`), the same passes the command would have run: one agent over a whole feature diff skims. Brief each one from this template:

```
Review these files: <the pass's files>
Range: git diff <base>...HEAD -- <the pass's files>   (<since>..HEAD on a later round)
Read-only: no git switch, checkout, stash, or test runs (a UX drive may own the database).
Settled (the feature's ADs, the PRD's Decisions log and Non-goals):
<the settled block — run `factory review settled <NNN>` when you do not already have it>
A finding that contradicts an entry names it and says why the entry is wrong.
```

Either way its findings are claims to verify in step 2, and you say which reviewer produced them.

## 2. Verify and dedup — one pass over every set

A leaks verdict with hits → read the `## Leaks` part too: each hit sits under its fix line.

**Now read the second opinion's findings**: start dedupe from `### Claims index` when present in `collect.md`, verifying each row against its `### Pass` section and the code; otherwise read the `### Pass` sections under the collected file's `## Second opinion`, or the last resort's output.

**The second opinion does not have the context you do.** It has not read the PRD, does not know what was deliberately decided, and cannot see the reasoning behind a design. Treat its findings as claims to check, not instructions.

**Where the second opinion and a Claude reviewer agree independently, weight it up.** That is the reason the second opinion is cross-vendor: different vendors have different blind spots, so agreement across vendors is real signal, while two Claude reviewers agreeing is mostly correlation.

**The converse matters more: disagreement escalates, it never cancels.** When one reviewer raises a finding another explicitly dismissed, verify it at `file:line` as if nobody had dismissed it. In one run the two most valuable findings were exactly that: the cross-vendor reviewer raising what the security pass had called "already tenant-visible".

**A collector's notes are findings too.** `security-review` holds back anything under its confidence bar and lists it as notes. One run parked a real privilege escalation there at 3/10. Triage every note like a finding.

For every external finding:

- **Verify it against the actual code**, at `file:line`. A finding that misreads the code gets a **one-line rebuttal recorded in the report, not silently dropped** — the user must be able to disagree with your pushback.
- **Check it against what is settled: five sources.** A settled `OPEN-n` in the PRD's Decisions log, a decision in `docs/decisions.md`, the slice task text that ordered the code, an earlier AD in the feature's log (unless a later one supersedes it), and the PRD's Non-goals. A finding that contradicts any of them is not a bug — it is re-litigating a decision. Flag it as such, with the citation. This is the single most common false-positive class from a context-less reviewer.
- **Dedup against the local findings.** The two reviewers overlap. Merge duplicates into one entry keeping the better explanation, so nothing gets considered — or fixed — twice.

Triage the merged set **once**, not each batch separately.

## 3. Triage into three buckets

**The test: does the finding determine its fix?**

| Bucket | When | Example |
|---|---|---|
| **Fix** | The finding names the problem *and* the repair is forced | off-by-one, missing guard, wrong status code, unhandled rejection, missing test |
| **Ask** | The finding is real but the remedy is a genuine choice, or it contradicts a settled decision | "this couples X to Y", "should this be cached or fixed at the query level", "this behaviour is wrong" with no forced answer |
| **Park** | Real, but not this PR's job — it would touch files outside the feature or is a slice's worth of work | a refactor the finding merely brushes against |

**Do not ask permission to fix the Fix bucket.** That gate always gets the same answer; it is friction, not safety. State what you are fixing and fix it.

## 4. Ask — one batched round

Ask the owner with **structured choices**, one round covering every Ask-bucket item. Per item: the finding, 2-4 concrete options, and what each costs.

**Consult `docs/decisions.md` first:**

Look an entry up by the question it answers and its **Applies when**, never by its heading's shape: an older file may still number its entries.

- **An exact match** → do not ask at all. Apply the prior decision, cite it as `docs/decisions.md#{slug}`, and list it under what you fixed. The user already answered this.
- **A near match** → still ask, but put the prior decision first as the recommended option, labelled *"(Recommended — consistent with decisions.md#cache-at-the-query-level)"*.

Follow-up questions only if an answer opens a genuinely new fork.

## 5. Fix

**Fixes start after the UX pass returns**, never while it drives the app. Apply the Fix bucket plus the user's answers. **Write regression tests freely** — do not economise on them here. That is what step 7 is for.

Fix directly when the list fits comfortably in context. If you delegate a long Fix list to subagents, run them one at a time because they share one checkout and test database, have each log its own decisions with `factory docs log add <NNN> --kind decision --phase polish --flag decide|fyi --title "{question}" --body-file -` (never fragment files), and run the full gate once after they return.

**Re-drive any state `/ux` flagged after its fix lands, before running the gate.** When a fix lands for a state `/ux` flagged, start a fresh foreground Agent subagent that runs `/ux` on exactly those states. Its brief carries the first pass's findings for those states, their capture paths, and the fix's diff. The result checks that Fix item; it does not open a new collector. If a flagged state is still broken, or the fix broke it a new way, fix it again inside the same Fix item; any other finding is parked (§6). When no UX fix lands, there is no re-drive.

Run the gate:

```
factory docs gate --run --full
```

Its exit code is the verdict. Anything but 0 is red, and red is yours to fix. Without the tool, or when it says `no gate declared`, use what `CLAUDE.md` / `AGENTS.md` / `.ai/guidelines/` names — and if nothing names one, say so rather than inventing one. That is a `/gate` job, not a polish job.

## 6. Park

Each Park item becomes either an idea, `factory docs idea add --title "…" --origin "PRD-NNN polish" --body-file -`, its body carrying enough recon that a future PRD does not have to rediscover it, or a new slice if it is genuinely this feature's remaining work. Without this step, parked findings are simply lost.

## 7. Test cleanup — last, and this is why

Invoke the `prune` skill in **`pr` mode** (only tests added or changed on this branch, not the whole suite).

**It runs last on purpose.** Step 5 should be free to add regression tests without a pruning pass breathing down its neck; rationalising them is a separate job that happens once, after all the fixes exist. **Do not move this earlier** to save a pass — the ordering is the point.

## 8. Distil — three destinations, then the scratchpad dies

- **Fixed** → a `**Code-review fixes ({date}).**` section at the end of the slice file, one bullet each: what was wrong, why it mattered, what it is now. Each fix goes to the slice that owns the code it changes, so one review can write to several slices. Feature-wide fixes go in the last slice touched, or the PRD's Status prose if they belong to no single slice. Every date you fill, here and in `reviewed=<date>` below, is the UTC date, `date -u +%F`, the clock the `factory` binary stamps with.
- **Decided** → candidate entries in `docs/decisions.md` (see below).
- **Parked** → already handled in step 6.
- **Rebutted** → keep the one-line rebuttals in your report to the user. They do not need a permanent home, but the user must see them.

Then set `factory docs set <NNN> reviewed=<date>`. Its commit is where the next round's `--since` starts.

### The correction loop — one question, every time

**Whenever the owner fixes something none of the reviewers caught, ask what would have caught it.** That answer has a home:

- a design rule the review missed → a line in `docs/ux-rubric.md`
- a rule a machine could enforce → a lint rule, an arch test, or a gate tier via `/gate`, and then it does *not* go in the rubric
- a recurring engineering fork → an entry in `docs/decisions.md`, under the three tests below

Without this, the same correction arrives by hand on every feature. It is the cheapest step in the ritual and the one most often skipped.

### Which decisions earn an entry — recommend, do not assume

**Most do not.** A bloated decisions log defeats its own purpose: it exists to be searched three PRs later, and noise makes it unsearchable.

Propose an entry only when all three hold:

1. **It could recur.** The question is about a *class* of problem in this codebase, not one file that is about to change anyway.
2. **It was not obvious.** If the answer follows from an existing convention, the convention already covers it.
3. **You can write a real "Applies when" line.** If the trigger is "in `AgentController::edit()`", it is not a decision, it is a fix. **This is the sharpest filter — use it.**

**Recommend, with your reasoning, and let the user choose.** Default is not to log. Say something like: *"Two of these five are worth logging in `docs/decisions.md` — the caching one and the status-enum one, because both will come up again the moment we touch another aggregate. The other three are local."*

Entry shape:

```markdown
## {Short name}

**Chose:** {what}
**Over:** {the alternative, and why it lost}
**Because:** {the reason that will still make sense in six months}
**Applies when:** {the trigger a future agent will recognise}
```

No number, date or origin: the heading is the name, and its link is the heading's own anchor, the slug GitHub makes from it (`## Cache at the query level` → `docs/decisions.md#cache-at-the-query-level`). Cite an entry by that link. Renaming an entry keeps its old slug as an `<a id="old-slug"></a>` line above the heading, so every link to it still resolves. A reversed decision folds into the winner's **Over**, with the reason it lost, and its anchors move above the winner's heading.

## 9. Close out

In a factory run, skip to Report.

**Commit as you go — do not leave any of this staged-but-uncommitted for the user to finish.** Fixes commit separately from the `/prune` pass, so the diff for each stays readable.

The closeout is one final commit:

- the prose **Status** line in `prd.md` — what actually landed
- the PRD's `summary` frontmatter, kept current: what landed and what remains. No PR number goes in it
- any new `docs/decisions.md` entries the user approved
- then `factory docs ship <NNN>`. Archiving is `/harvest`'s, once the owner has routed the feature's lessons
- `factory docs check` clean **before** committing — never commit docs that fail it

Pushing still asks. Everything up to the push is yours to do.

## Report

Inside a `factory` run these are the sections of the PR body, in the shape the pack gives, and the `FINDINGS` line the contract asks for; otherwise a chat report.

- what each reviewer found, **named** — local, security, UX, the second opinion and which model or vendor produced it — and how many findings were duplicates across them. Say plainly if the security pass, the UX pass or the second opinion was skipped, and why
- **what you fixed**, grouped, one line each
- **what you rebutted and why** — the user may disagree
- what you parked, and where it went
- which decisions you recommend logging in `docs/decisions.md`, and which you deliberately did not
- what `/prune` removed or consolidated
- gate output, and the closeout state
