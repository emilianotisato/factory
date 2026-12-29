---
number: 042
slug: polish-ux-pass-rules
title: "Polish's UX pass: the real rule while it drives"
type: enhancement
created: 2026-12-28
author: Emiliano Tisato
summary: |
  `/polish` §1 bans every test and every fix while `/ux` drives, gives a reason that no longer matches the risk, and never says how an unattended worker waits. Workers in many runs guessed. This names the two real hazards (a write to the database the drive reads, an edit to files the running build or its freshness check reads), makes the wait one foreground batch, has `/ux` reuse checkpoint captures and drive only the missing states, re-drives a flagged state after its fix with a fresh briefed UX subagent, and forbids test runs in the fallback reviewer's brief. Skill text only, one slice. Closes #38, #39, #47, #58. Agreed 2026-12-28.
closes: [38, 39, 47, 58]
authorized_tests: ["tests/skills_bundle.rs::polish_starts_ux_first_and_holds_tests"]
---
> **History.** The code, `docs/reference` and `docs/decisions.md` win over this document.

# PRD-042 — Polish's UX pass: the real rule while it drives

## 1. Why now

Four upstream issues, all filed from unattended `factory` runs in consumer repos, all about the same paragraph of `/polish` §1:

- **#38 (bug, happened).** A fallback second-opinion reviewer ran the test suite on a lane whose served app and tests share a database. It wiped the database twice while `/ux` was driving. The fallback brief (`skills/polish/SKILL.md:77-83`) forbids `git switch`, `checkout` and `stash`, but not test runs.
- **#39 (guessing, happened).** An unattended worker finished the read-only reviews long before `/ux` returned and had to guess how to wait (poll, `sleep`, read the subagent transcript) and whether a doc or test-file edit was allowed meanwhile.
- **#47 (guessing, six runs in a row).** Checkpoints had already captured desktop and mobile Prove artifacts of the changed screens. Every polish worker guessed whether `/ux` must drive them again, and each skipped the fresh drive in its own way.
- **#58 (rule broken, three runs).** The blanket ban costs about 20 idle minutes on a large diff. Its stated reason (a shared database) is gone in repos with per-run scratch databases. The constraint that does bite is the harness's stale-build check, which a frontend edit trips and a backend test edit does not. Workers broke the rule three different ways because the reason did not match the risk. In one run, a re-drive after a fix caught a regression the fix itself introduced.

This leaves alone: the order of the reviewers, the triage, the second-opinion machinery, and what `/ux` checks.

## 2. Blast radius

- **Every polish worker of every `factory` run**, in every consumer repo, reads this text after `factory skills update`. A wrong rule here wipes a lane database (#38) or ships an unreviewed screen, so each rule is pinned by a test.
- **No code, no contract.** No CLI verb, flag, file format or driver behaviour changes. The skill edit forces a version bump (the bundle test refuses to relock at a tagged version), which also moves the cockpit pins.

## 3. FR-1 — Name the two hazards while `/ux` drives

**Today.** `skills/polish/SKILL.md:48`: "**Start `/ux` first, before anything that runs tests** … The app it drives and the test suite can share one database, as they do in a lane, so a test run mid-drive changes what it sees. **Run no test and no fix in that checkout until the UX pass returns.** The local review, the security pass and the second opinion are read-only, so they run meanwhile, in the order below." `tests/skills_bundle.rs:404-417` (`polish_starts_ux_first_and_holds_tests`) pins the ban sentence.

**Decision (2026-12-28).** Replace the blanket ban with the two hazards it protects against. While `/ux` drives, nothing that runs beside it in that checkout (a reviewer subagent, the background collect):

1. writes the database the driven app reads (a test run that uses it, a migration, a seeder), or
2. edits a file the running build or the harness's freshness check reads (the frontend sources a bundle is built from).

A briefed reviewer (the local review, the security pass) may confirm a claim with a test run that touches no database the drive uses. The fallback reviewer runs none (FR-5), because it has no context to judge which test does. "Start `/ux` first" stays, and so does §5's "**Fixes start after the UX pass returns**" (`:137`): triage waits for every reviewer, and fixes come after triage.

*(Corrected 2026-12-28, after the adversarial pass: an earlier draft also allowed "edits to docs and to backend test files that are not run" during the drive. Nobody could make them. FR-2 blocks the main thread inside the batch, every reviewer is read-only (`:50`), and `assets/contract-polish.md:9` says to run the inner loop on any code change. The allowance is gone. So most of #58's 20 idle minutes stay (FR-2's accepted cost). What FR-1 still buys is a stated reason that matches the risk, so reviewers stop breaking the rule.)*

**Accepted cost.** A reviewer must judge whether a test run touches the drive's database. When that is unclear, the safe reading is that it does. Chosen over keeping the blanket ban, which three runs broke because its reason did not match the risk.

**Acceptance.** Polish §1 states each hazard exactly once and no longer holds "Run no test and no fix in that checkout until the UX pass returns". §5 still holds "Fixes start after the UX pass returns" exactly once.

## 4. FR-2 — Wait for `/ux` in one foreground batch

**Today.** `skills/polish/SKILL.md:52`: "**Wait for every reviewer you started** … In a headless run, ending your turn ends the session, so never end a turn on 'waiting on …'." It never says *how* to wait. `assets/contract-polish.md:10` repeats the "never end a turn" rule. `skills/ux/SKILL.md` has no `context: fork` frontmatter, so invoking `/ux` through the Skill tool runs it inline on the main thread. `code-review`, by contrast, forks a foreground subagent: the recorded stream `tests/fixture/recordings/claude-stream-polish-skill-2.1.316.jsonl:53-54` shows a Skill call, then a `general-purpose` subagent with `"is_backgrounded":false`.

**Platform fact (checked 2026-12-28 against `code.claude.com/docs/en/headless.md` § Background tasks at exit and `…/sub-agents.md`, Claude Code 2.1.337).** After a `claude -p` turn ends, the run keeps waiting for background subagents for up to 10 minutes by default (`CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS`), then stops them. A long UX pass outlasts that. A foreground subagent blocks the conversation until it completes. The Agent tool's own description says to launch several agents in one message to run them side by side. Whether a Skill call (how `code-review` runs) runs in parallel with Agent calls in the same message is undocumented.

**Decision (2026-12-28).** In one message, polish starts each of these as a foreground call:

- an Agent subagent whose task is to run `/ux`;
- the security subagent, when it applies;
- the local review (`code-review`).

They run side by side, and the turn resumes when the last one returns. Nothing polls, sleeps or reads a subagent transcript.

- **The batch starts after the plan is known.** That is the pack's `# Collected` section, or the background collect's exit on the attended or collect-failed path (`:34`).
- **Fallback subagents.** When the plan says `fallback owed`, they join the batch. When a collect that is still running ends up owing them, they run as a second foreground batch after the first one returns.
- **The order still holds where it matters.** The local review's findings are read before the second opinion's (`:36`, `:54`). The "in the order below" clause at `:48` becomes "in the same batch".
- **The pinned sentence gets its true cause.** "ending your turn ends the session" stays, followed by the reason: background work gets at most a 10-minute grace, then it is stopped.

*(Corrected 2026-12-28, after the adversarial pass: an earlier draft said "start `/ux` … as foreground calls". `/ux` is not a subagent, so that could not run side by side. It now runs inside an Agent subagent. The earlier draft also put fallbacks into a batch that may have started before the collect said they were owed, and it called same-message concurrency wholly undocumented.)*

**Accepted cost.** The main thread waits idle while the batch runs. A Skill call running concurrently with Agent calls is how Claude Code behaves, but the docs do not promise it. This was chosen over two alternatives. Lifting the cap by env var is a code change, and the driver's dead-worker check reads a turn end as a return. A marker file watched with Monitor has more moving parts, and Monitor's default cap is 5 minutes.

**Acceptance.** Polish §1 states the one-message foreground batch, with `/ux` run by an Agent subagent, exactly once. The second-batch rule for late fallbacks appears exactly once. "in the order below" is gone from `:48`. "ending your turn ends the session" and "Wait for every reviewer you started" stay exactly once (`tests/skills_bundle.rs:750-754`).

## 5. FR-3 — `/ux` cites checkpoint captures and drives the rest

**Today.** `skills/ux/SKILL.md:46`: "For each changed surface, reach the states in references/inspection.md's matrix … and capture each one." Nothing mentions captures a checkpoint already took. In a run, checkpoint evidence lives under `$FACTORY_EVIDENCE/cp-{n}/<key>/` (`assets/contract-checkpoint.md:9`). That is `run_dir/evidence` (`src/worker.rs:830-831`), and every worker gets the variable (`:950-952`). Each covered slice's Progress names the files as `cp-{n}/<key>/<file>` (`assets/contract-checkpoint.md:10`). The checkpoint's fixes are committed with it as `docs(NNN): checkpoint n`.

**Decision (2026-12-28).** `/ux` still drives. Before it does, it reads the checkpoint files the slices' Progress lines name. A checkpoint file stands in for a fresh capture of a state only for the checks its content answers. A screenshot answers layout, overflow and whether the state exists. An ARIA snapshot answers accessible names and colour-only state. Every other check on that state runs live: contrast from computed colours, measured widths, tab order, focus. States no file shows (often empty, error, long content) are driven and captured as today.

A checkpoint file counts only when both hold:

1. **It exists under `$FACTORY_EVIDENCE`.** It does not exist on an attended polish or in a later run, and then `/ux` drives everything.
2. **It is not stale.** `git log` shows no commit after that checkpoint's `docs(NNN): checkpoint n` commit touching the files that render the surface.

*(Corrected 2026-12-28, after the adversarial pass: an earlier draft said "rubric checks run on cited and fresh captures alike". A PNG cannot answer contrast, tab order or measured widths (`skills/ux/references/inspection.md:43,52`). It also anchored staleness on "no later commit touched that surface", with nothing to measure "later" from, and it assumed the captures are always on disk.)*

**Accepted cost.** The saving is smaller than "skip the state": a reused state still needs its live checks. The rule asks for one `git log` per surface. Chosen over skipping the drive when captures exist, because states the checkpoint never captured would go unreviewed. Also chosen over always driving everything, which costs the full time every run, and #47 shows workers skip it anyway.

**Acceptance.** `skills/ux/SKILL.md` §3 states the reuse rule exactly once. That includes the list of checks that always run live, the "not on disk → drive everything" case, and the `git log` staleness test against the checkpoint commit.

## 6. FR-4 — Re-drive a flagged state after its fix

**Today.** §5 runs the gate after fixes (`skills/polish/SKILL.md:141-145`). Nothing re-checks a screen `/ux` flagged once its fix lands.

**Decision (2026-12-28).** When a fix lands for a state `/ux` flagged, polish starts a fresh foreground Agent subagent before §5's gate run. That subagent runs `/ux` on exactly those states. Its brief carries the first pass's findings for those states, their capture paths, and the fix's diff. The result checks that Fix item; it does not open a new collector. If a flagged state is still broken, or the fix broke it a new way, polish fixes it again inside the same Fix item. Any other finding is parked (§6). When no UX fix lands, there is no re-drive.

*(Corrected 2026-12-28, after the adversarial pass and the owner's answer: an earlier draft said "resume the same UX agent". `/ux` ran inline, so there was no agent. A `SendMessage` resume also replies in a later turn, which is the wait problem of FR-2. And "its findings join the triage" contradicted "Triage the merged set once" (`skills/polish/SKILL.md:108`, `skills/ux/SKILL.md:84`).)*

**Accepted cost.** A few minutes per run that had UX fixes. The fresh subagent knows the app only through its brief. Chosen over relying on the gate alone, which let a fix break the screen it fixed (#58).

**Acceptance.** Polish §5 states the re-drive exactly once. That includes:

- a fresh foreground subagent for the flagged states only;
- the brief's three parts;
- before the gate;
- re-fix inside the same Fix item, park the rest.

## 7. FR-5 — The fallback reviewer's brief forbids test runs

**Today.** The fallback brief template (`skills/polish/SKILL.md:77-83`) reads `Read-only: no git switch, checkout or stash.`

**Decision (2026-12-28).** That line becomes `Read-only: no git switch, checkout, stash, or test runs (a UX drive may own the database).`, as #38 proposes.

**Accepted cost.** A fallback reviewer cannot confirm a claim by running a test. It names the test instead, and step 2 verifies it.

**Acceptance.** The template holds the new line exactly once and no longer holds the old one.

## 8. Decisions log

- ~~**OPEN-1** — The edit rule while `/ux` drives?~~ Settled 2026-12-28: name the two hazards (FR-1).
- ~~**OPEN-2** — Reuse checkpoint Prove captures?~~ Settled 2026-12-28: drive, but reuse captures and drive only the missing states (FR-3).
- ~~**OPEN-3** — Re-drive after a UX fix?~~ Settled 2026-12-28: yes, by the same agent; corrected the same day to a fresh briefed foreground subagent, since an in-turn resume is not possible (FR-4).
- ~~**OPEN-4** — How an unattended worker waits?~~ Settled 2026-12-28: one foreground batch (FR-2).

## 9. QA plan

**Gate**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit` *(declared in `docs/project.toml`)*
**Surface**: skill text read by every polish worker (`skills/polish/SKILL.md`, `skills/ux/SKILL.md`).
**Harness**: gate-only. The text is the product, and `tests/skills_bundle.rs` pins each passage with `assert_unique_passage`.
**Seed state**: none needed.

| FR | Proof on the real surface | Evidence | Human? |
|---|---|---|---|
| FR-1 | run `cargo test --test skills_bundle polish_names_the_two_hazards_while_ux_drives` | transcript | no |
| FR-2 | run `cargo test --test skills_bundle polish_waits_for_ux_in_one_foreground_batch` | transcript | no |
| FR-3 | run `cargo test --test skills_bundle ux_cites_checkpoint_files_only_for_checks_they_answer` | transcript | no |
| FR-4 | run `cargo test --test skills_bundle polish_redrives_flagged_states_before_the_gate` | transcript | no |
| FR-5 | run `cargo test --test skills_bundle polish_fallback_brief_forbids_test_runs` | transcript | no |

## 10. Slices

One slice, `slice-01-ux-pass-rules`, because a `factory` run builds it and every FR edits `skills/polish/SKILL.md` or `skills/ux/SKILL.md`, and all edit `tests/skills_bundle.rs`. It lands the five text rules, each pinned by its own exactly-once passage test, then bumps to 0.22.3 and relocks the bundle. One checkpoint at the end runs the full gate and the five `run` rows. One branch (`feat/polish-ux-pass-rules`), one PR, one commit per slice. No QA row is Human, so there is no `qa-guide.md`.

## 11. Non-goals

- **The reviewer set, the triage and the second-opinion machinery.** Unchanged. FR-2 turns the reviewers' sequence into one batch; which reviewers run, and that the local findings are read before the second opinion's, stays.
- **What `/ux` checks** (`skills/ux/references/inspection.md`). Unchanged; FR-3 changes only which states it must capture fresh.
- **Not handled: lifting the 10-minute background-wait cap.** Accepted 2026-12-28: the foreground batch needs no code. Revisit if a run shows a foreground batch serialising instead of running side by side.
- **Not handled: a project-declared list of "safe" test commands.** Accepted 2026-12-28: no run has asked for one, and FR-1's safe reading covers the unclear case. Revisit if workers still idle because they cannot tell a DB-free test run.

## 12. Verification notes

Checked against `main` at `bb9238d` 2026-12-28. **Re-verify at slice entry.**

- `skills/polish/SKILL.md:48`: the "Start `/ux` first" paragraph with the blanket ban and the shared-database reason.
- `skills/polish/SKILL.md:52`: "Wait for every reviewer you started … ending your turn ends the session". It gives no wait mechanism.
- `skills/polish/SKILL.md:54`: "Local review first, always. Invoke the `code-review` skill."
- `skills/polish/SKILL.md:77-83`: the fallback brief template, `Read-only: no git switch, checkout or stash.` at `:80`.
- `skills/polish/SKILL.md:137`: "Fixes start after the UX pass returns", kept.
- `skills/ux/SKILL.md:44-52`: §3 "Drive every state, not every screen". It holds no reuse rule. The skill has no `context: fork`, so a Skill call runs it inline.
- `skills/ux/references/inspection.md:43,52`: contrast needs computed colours, and colour-only state needs the accessibility snapshot.
- `skills/polish/SKILL.md:108` and `skills/ux/SKILL.md:84`: one triage, once.
- `assets/contract-polish.md:10`: "never end a turn on 'waiting on …'". Consistent with FR-2, no change required.
- `assets/contract-checkpoint.md:9-10`: evidence goes in `$FACTORY_EVIDENCE/cp-{n}/<key>/`, and Progress names `cp-{n}/<key>/<file>`.
- `src/worker.rs:950-952`: every worker, polish included, gets `FACTORY_EVIDENCE`.
- `tests/skills_bundle.rs:404-417`: `polish_starts_ux_first_and_holds_tests` pins the blanket-ban sentence, so it is in `authorized_tests`.
- `tests/skills_bundle.rs:750-754`: `polish_skill_waits_for_every_reviewer_and_notes_headless_turn`, kept as is.
- `tests/fixture/recordings/claude-stream-polish-skill-2.1.316.jsonl:54`: `code-review` runs as a foreground subagent (`"is_backgrounded":false`).
- `claude --version` 2.1.337. The 10-minute background-wait cap after a print-mode turn is documented at `code.claude.com/docs/en/headless.md` § Background tasks at exit.
- Version 0.22.2 is tagged, so the skill edit needs a bump to 0.22.3 (`Cargo.toml`, `Cargo.lock`, `skills/bundle.lock`, `mods/cockpit/.claude-plugin/plugin.json`, `mods/cockpit/hooks/register.tsx`, `mods/cockpit/tests/cockpit.test.tsx`).
