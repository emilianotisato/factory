# Slice 01 — Polish and ux skill text for the UX pass

**Source**: [`prd.md`](prd.md) → §3 FR-1, §4 FR-2, §5 FR-3, §6 FR-4, §7 FR-5, §9 QA plan, §12 Verification notes. **Depends on**: — (the only slice; every FR edits `skills/polish/SKILL.md` or `skills/ux/SKILL.md`, and all of them edit `tests/skills_bundle.rs`, so they are one slice)
**Created**: 2026-12-28

**Progress**: Updated `skills/polish/SKILL.md` (§1 two hazards during `/ux` drive, one-message foreground batch with `/ux` inside an Agent subagent, 10-minute grace reason, second-batch rule for late fallbacks, fallback brief forbidding test runs; §5 post-fix UX re-drive before the gate) and `skills/ux/SKILL.md` (§3 checkpoint-file stand-in rule, always-live checks, `$FACTORY_EVIDENCE` presence and `git log` staleness checks). Updated `polish_starts_ux_first_and_holds_tests` and added five passage tests in `tests/skills_bundle.rs`; bumped version to 0.22.3 across `Cargo.toml`, `Cargo.lock` (`factory` package only), and `mods/cockpit` files, and relocked `skills/bundle.lock`. Red checks: `red if: polish_names_the_two_hazards_while_ux_drives — red, reverted`; `red if: polish_waits_for_ux_in_one_foreground_batch — red, reverted`; `red if: ux_cites_checkpoint_files_only_for_checks_they_answer — red, reverted`; `red if: polish_redrives_flagged_states_before_the_gate — red, reverted`; `red if: polish_fallback_brief_forbids_test_runs — red, reverted`; `red if: the_mod_carries_the_crates_version — red, reverted`. Inner loop: 1 run, 0 red, 4 min — caught: nothing. No deviations. Prove rows left for checkpoint: FR-1, FR-2, FR-3, FR-4, FR-5.

- Checkpoint 1 evidence FR-1: `cp-1/FR-1/transcript.txt`, `cp-1/FR-1/gate-transcript.txt`
- Checkpoint 1 evidence FR-2: `cp-1/FR-2/transcript.txt`, `cp-1/FR-2/gate-transcript.txt`
- Checkpoint 1 evidence FR-3: `cp-1/FR-3/transcript.txt`, `cp-1/FR-3/gate-transcript.txt`
- Checkpoint 1 evidence FR-4: `cp-1/FR-4/transcript.txt`, `cp-1/FR-4/gate-transcript.txt`
- Checkpoint 1 evidence FR-5: `cp-1/FR-5/transcript.txt`, `cp-1/FR-5/gate-transcript.txt`

**Slice**: Today `/polish` §1 bans every test and fix while `/ux` drives, and gives a reason that no longer matches the risk. It never says how an unattended worker waits, and its fallback brief lets a reviewer run tests. `/ux` also re-captures states a checkpoint already captured, and nothing re-checks a screen after its fix. After this slice, all five rules are stated in the skill text, each pinned by an exactly-once passage test, and the version is bumped to 0.22.3 so the bundle relocks. No code under `src/` changes.

## Current code / environment

- **The blanket ban**: `skills/polish/SKILL.md:48`. "**Start `/ux` first, before anything that runs tests**, when the diff earns it. The app it drives and the test suite can share one database, as they do in a lane, so a test run mid-drive changes what it sees. **Run no test and no fix in that checkout until the UX pass returns.** The local review, the security pass and the second opinion are read-only, so they run meanwhile, in the order below."
- **The wait rule with no mechanism**: `skills/polish/SKILL.md:52`. "**Wait for every reviewer you started — including `/ux`, the security subagent and any fixer — before triage.** In a headless run, ending your turn ends the session, so never end a turn on "waiting on …"."
- **Local review**: `:54`, "**Local review first**, always. Invoke the `code-review` skill." `:36` keeps second-opinion findings unread until step 2. Both stay; the batch must keep that reading order.
- **Collect**: `:34` runs `factory review collect` in the background when the pack has no `# Collected` section or it says `collect failed`. The batch starts only after the plan is known (prd §4).
- **The `/ux` paragraph**: `:62`. The skip rules are at `:64`.
- **The fallback brief template**: `:77-83`, with `Read-only: no git switch, checkout or stash.` at `:80`.
- **§5 Fix**: `:135-147`. "**Fixes start after the UX pass returns**" at `:137` stays. The gate run `factory docs gate --run --full` is at `:141-145`. The FR-4 re-drive goes before it.
- **Single triage**: `:108` "Triage the merged set **once**" and `skills/ux/SKILL.md:84` "one triage, one round of questions, one set of fixes". FR-4's re-drive checks a Fix item and is not a second collector, so neither line changes.
- **`/ux` §3**: `skills/ux/SKILL.md:44-52` "Drive every state, not every screen". The skill has no `context: fork` frontmatter, so a Skill call runs it inline. That is why FR-2 runs it inside an Agent subagent.
- **Checks a picture cannot answer**: `skills/ux/references/inspection.md:43` (contrast from computed colours) and `:52` (colour-only state needs the accessibility snapshot).
- **Evidence location**: `assets/contract-checkpoint.md:9-10`. Evidence lives in `$FACTORY_EVIDENCE/cp-{n}/<key>/`, and Progress names `cp-{n}/<key>/<file>`. `src/worker.rs:830-831` sets `run_dir/evidence`, and `:950-952` gives every worker the variable. The checkpoint commit subject is `docs(NNN): checkpoint n`.
- **Platform facts**: prd §4 (checked 2026-12-28, Claude Code 2.1.337). A `claude -p` run waits at most 10 minutes for background subagents after a turn ends. Foreground subagents block. `tests/fixture/recordings/claude-stream-polish-skill-2.1.316.jsonl:53-54` shows `code-review` forking a foreground subagent.
- **Tests that pin today's text**:
  - `tests/skills_bundle.rs:404-417` `polish_starts_ux_first_and_holds_tests` asserts the ban sentence exactly once. It is in the PRD's `authorized_tests`. Replace that assertion. Keep its other two: "Start `/ux` first" before "Local review first", and §5's "Fixes start after the UX pass returns".
  - `:750-754` `polish_skill_waits_for_every_reviewer_and_notes_headless_turn` asserts "ending your turn ends the session" and "Wait for every reviewer you started". Keep both phrases verbatim and leave that test untouched.
- **Helpers**: `section(rel, heading, next)` (`tests/skills_bundle.rs:380`) and `assert_unique_passage` (`tests/common/passage.rs:5`).
- **The bundle lock**: `tests/skills_bundle.rs:237-261`. Any skill edit needs `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle`, and it refuses to relock at a tagged version. 0.22.2 is tagged, so bump to **0.22.3** in:
  - `Cargo.toml`;
  - `Cargo.lock` (the `factory` package only);
  - `mods/cockpit/.claude-plugin/plugin.json`;
  - `mods/cockpit/hooks/register.tsx` (`MOD_VERSION`);
  - `mods/cockpit/tests/cockpit.test.tsx` (`VERSION`).

  Then relock. `tests/cockpit_mod.rs` pins the mod to the crate version.
- **Non-changes**:
  - prd §11: "The reviewer set, the triage and the second-opinion machinery" stay. "What `/ux` checks (`skills/ux/references/inspection.md`)" stays.
  - prd §11 Not handled: "lifting the 10-minute background-wait cap". No env var, no `src/worker.rs` change.
  - prd §11 Not handled: "a project-declared list of 'safe' test commands". No config key.
  - `assets/contract-polish.md:10` already says never end a turn waiting (prd §12). Leave it.

## Tasks

### 1. Name the two hazards while `/ux` drives — high — blocked by: —
**Source**: §3 FR-1. While `/ux` drives, nothing that runs beside it in that checkout (a reviewer subagent, the background collect):
1. writes the database the driven app reads (a test run that uses it, a migration, a seeder), or
2. edits a file the running build or the harness's freshness check reads (the frontend sources a bundle is built from).

"A briefed reviewer (the local review, the security pass) may confirm a claim with a test run that touches no database the drive uses." "When that is unclear, the safe reading is that it does."

`skills/polish/SKILL.md:48`. Keep the "**Start `/ux` first, before anything that runs tests**" lead. Replace the shared-database sentence and the ban sentence with the two hazards, the briefed-reviewer allowance and the unclear-means-it-does rule. Replace "in the order below" (prd §4: "becomes 'in the same batch'").

`tests/skills_bundle.rs` `polish_starts_ux_first_and_holds_tests`: drop the ban-sentence assertion and keep the other two. Add a new test, `polish_names_the_two_hazards_while_ux_drives`. Using `assert_unique_passage` on the §1 section, it asserts:
- each hazard's key phrase exactly once;
- the safe-reading phrase exactly once;
- that §1 no longer contains "Run no test and no fix in that checkout until the UX pass returns";
- that §1 no longer contains "in the order below".

**Acceptance:** `polish_names_the_two_hazards_while_ux_drives` passes, and `polish_starts_ux_first_and_holds_tests` still passes.

red if: deleting the hazard-2 sentence (built sources and freshness check) from §1.

### 2. One foreground batch, `/ux` inside an Agent subagent — high — blocked by: 1
**Source**: §4 FR-2. "In one message, polish starts each of these as a foreground call: an Agent subagent whose task is to run `/ux`; the security subagent, when it applies; the local review (`code-review`)."

The batch rules, from §4:
- "The batch starts after the plan is known."
- "When a collect that is still running ends up owing them, they run as a second foreground batch after the first one returns."
- "The local review's findings are read before the second opinion's."
- "'ending your turn ends the session' stays, followed by the reason: background work gets at most a 10-minute grace, then it is stopped."

`skills/polish/SKILL.md` §1, at `:52` and next to it. Keep the two pinned phrases verbatim. After "ending your turn ends the session", add the 10-minute grace reason. State the batch, and that nothing polls, sleeps or reads a subagent transcript. State when the batch starts, and the second-batch rule for late fallbacks. At `:54`, make "Local review first" mean the reading order, since the call now sits in the batch. At `:62`, say `/ux` runs inside an Agent subagent, because a Skill call runs it inline.

New test `polish_waits_for_ux_in_one_foreground_batch`. It asserts each of these exactly once on §1:
- the one-message foreground batch;
- the Agent-subagent `/ux`;
- the second-batch rule;
- the 10-minute grace phrase.

**Acceptance:** `polish_waits_for_ux_in_one_foreground_batch` passes, and `polish_skill_waits_for_every_reviewer_and_notes_headless_turn` passes unedited.

red if: deleting the sentence that puts `/ux`, security and local review in one message as foreground calls.

### 3. `/ux` cites checkpoint files only for the checks they answer — high — blocked by: —
**Source**: §5 FR-3. Before it drives, `/ux` reads the checkpoint files the slices' Progress lines name. Such a file stands in for a fresh capture of a state only for the checks its content answers:
- a screenshot answers layout, overflow and whether the state exists;
- an ARIA snapshot answers accessible names and colour-only state.

"Every other check on that state runs live: contrast from computed colours, measured widths, tab order, focus." A checkpoint file counts only when:
1. "It exists under `$FACTORY_EVIDENCE`" (otherwise `/ux` drives everything);
2. "It is not stale": `git log` shows no commit after that checkpoint's `docs(NNN): checkpoint n` commit that touches the files rendering the surface.

`skills/ux/SKILL.md` §3 (`:44-52`). Add one paragraph after the "Drive every state" opening paragraph. Leave `references/inspection.md` alone (prd §11).

New test `ux_cites_checkpoint_files_only_for_checks_they_answer`. It asserts each of these exactly once on the `### 3.`→`### 4.` section of `ux/SKILL.md`:
- the stand-in rule;
- the always-live check list;
- the not-on-disk case;
- the `git log` staleness test naming the checkpoint commit.

**Acceptance:** `ux_cites_checkpoint_files_only_for_checks_they_answer` passes.

red if: deleting the always-live check list from §3.

### 4. Re-drive flagged states before the gate — high — blocked by: 2
**Source**: §6 FR-4. "When a fix lands for a state `/ux` flagged, polish starts a fresh foreground Agent subagent before §5's gate run. That subagent runs `/ux` on exactly those states." Its brief carries three things: "the first pass's findings for those states, their capture paths, and the fix's diff." "The result checks that Fix item; it does not open a new collector." A flagged state that is still broken, or broken a new way, is fixed again "inside the same Fix item. Any other finding is parked (§6). When no UX fix lands, there is no re-drive."

`skills/polish/SKILL.md` §5, between the "Fix directly…" paragraph (`:139`) and "Run the gate:" (`:141`). Do not edit `:108` or `skills/ux/SKILL.md:84`: the re-drive is not a second triage.

New test `polish_redrives_flagged_states_before_the_gate`. On §5 it asserts these exactly once:
- the fresh-foreground-subagent sentence;
- the three-part brief;
- the same-Fix-item / park sentence.

It also asserts that the re-drive passage comes before "factory docs gate --run --full" in §5.

**Acceptance:** `polish_redrives_flagged_states_before_the_gate` passes.

red if: moving the re-drive paragraph after the gate block (the order assertion fails), or deleting it.

### 5. The fallback brief forbids test runs — high — blocked by: —
**Source**: §7 FR-5: "That line becomes `Read-only: no git switch, checkout, stash, or test runs (a UX drive may own the database).`"

`skills/polish/SKILL.md:80`, inside the fenced template.

New test `polish_fallback_brief_forbids_test_runs`. It asserts the new line occurs exactly once in §1, and that "Read-only: no git switch, checkout or stash." occurs nowhere in §1.

**Acceptance:** `polish_fallback_brief_forbids_test_runs` passes.

red if: restoring the old line.

### 6. Bump to 0.22.3 and relock — high — blocked by: 1, 2, 3, 4, 5
**Source**: §2 Blast radius: "The skill edit forces a version bump (the bundle test refuses to relock at a tagged version), which also moves the cockpit pins." §12 lists the files.

Bump `0.22.2` → `0.22.3` in the five files under Current code. In `Cargo.lock`, change only the `factory` package entry; check `git diff Cargo.lock` for that. Then run `FACTORY_BUNDLE_WRITE=1 cargo test --test skills_bundle`.

**Acceptance:** `bundle_lock_matches` passes without `FACTORY_BUNDLE_WRITE`, and `tests/cockpit_mod.rs` `the_mod_carries_the_crates_version` passes.

red if: leaving `mods/cockpit/.claude-plugin/plugin.json` at 0.22.2 (`the_mod_carries_the_crates_version` fails).

### 7. Verify — medium — blocked by: 6
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 8. Prove — at the checkpoint — blocked by: 7
prd §9 QA plan rows, all `run` rows proven below the UI (the skill text is the surface), each with its transcript as evidence:
- FR-1: `cargo test --test skills_bundle polish_names_the_two_hazards_while_ux_drives`
- FR-2: `cargo test --test skills_bundle polish_waits_for_ux_in_one_foreground_batch`
- FR-3: `cargo test --test skills_bundle ux_cites_checkpoint_files_only_for_checks_they_answer`
- FR-4: `cargo test --test skills_bundle polish_redrives_flagged_states_before_the_gate`
- FR-5: `cargo test --test skills_bundle polish_fallback_brief_forbids_test_runs`

**Acceptance:** after the checkpoint, each of the five rows has a transcript under its `cp-1/<key>/` directory, named in this slice's Progress.

**Code-review fixes (2026-12-29).**

- **Collect timing.** Polish §1 said the local review "can run meanwhile" during a background collect, while the new batch rule starts it only once the plan is known. Workers would have guessed which rule applied, which is the problem #39 reported. §1 now says the review batch starts when the collect exits.
- **Briefed reviewers were never told about the hazards.** §1 let "a briefed reviewer" run a DB-free test, but no prompt carried the hazards, so a security subagent could still wipe the drive's database (#38). The local review and security prompts now carry both hazards. Those reviewers "stay clear of both" instead of being called "read-only" right after the test-run allowance.
- **Stale checkpoint captures counted as fresh (AD-1).** The `git log` test in ux §3 missed two cases: fixes the checkpoint commits along with its captures, and polish fixes that are not committed yet. Without them, the post-fix re-drive would have graded a fix against the screenshot taken before it. The checkpoint commit and `git status` now count, and so do shared styles and layouts.
- **Unpinned rules.** The tests now pin "States no file shows are driven and captured as usual", the read-before-drive line, the side-by-side and fallback-join sentences, the new hazard-brief and collect-timing lines, and the absence of "the local review can run meanwhile".
