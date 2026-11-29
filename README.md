# factory

A feature goes in as a conversation. A reviewed, green pull request comes out. The binary runs the loop in between, and the model is spent only where judgment is needed.

`factory` is a Rust CLI that drives unattended feature delivery with coding-agent workers. You write the PRD with the agent, in an interview. The binary slices it, spawns one worker per slice, runs the gate, commits, runs checkpoints, polishes, watches CI and opens a draft PR. You come back to a short list of decisions it made alone, answer them from your phone, and merge.

This README describes where the project is going, not only where it stands today. Where it stands is at the bottom.

## Why

The first version of this workflow was a family of Claude Code skills and a 2,000-line Node script. It worked, and it shipped real features in a dozen repos, but it paid for itself three times over:

- **Token hungry.** The orchestrator was a model session that re-read the board, the skill and the log on every turn. One feature cost 42M, 73M and then 135M cache-read tokens. A quarter of every run went to orchestration, not to code.
- **Slow.** Every gate run, every `git` call, every log merge cost a model turn to decide and another to read the result. Builds were serial: one feature took 254 build minutes for its first 12 slices.
- **Messy.** Twelve projects carried copies of the same skills. The rules lived in prose a model had to re-derive every run.

The inversion is the whole idea. **The binary orchestrates; the model only builds, reviews and decides.** Running a gate, committing a lane, merging a log, watching CI, opening a PR, pausing on quota: none of these need intelligence, so none of them cost tokens. The savings are fixed per run, and the builders get a clean, small context instead of a 170k-token session at the compaction ceiling.

## The loop

1. **Idea.** One file under `docs/ideas/`. Ideas have a state, an origin and a re-trigger ("look again when X happens"). A cross-repo scanner shows the open ideas of every project you own.
2. **PRD.** `/prd` interviews you, checks every claim against the real code, and writes `docs/features/NNN-slug/prd.md`: why now, blast radius, one section per functional requirement with the decisions taken and the alternatives rejected, a QA plan, what is not handled. An adversarial pass from a second vendor hunts for holes before you agree to it. Agreeing ends in one question, and **Build it now** goes straight to the run in the same session.
3. **Slices.** The PRD is cut into vertical slices, each one buildable and provable on its own, with a dependency graph so independent slices build in parallel. A run started on an unsliced PRD cuts them itself; `/slice` typed by hand still asks before it writes.
4. **`factory run NNN`.** Preflight refusals the cockpit can fix alone, such as the feature's own uncommitted docs, it fixes and retries; the rest become questions. Then a detached driver takes the feature. For each ready slice it builds a context pack (the slice, the PRD sections it cites, a code outline, the contract) and spawns a worker on whichever provider you configured for that role (`claude`, `codex`, `cursor`, `agy`, or `opencode`). Workers run in lanes: isolated working copies with their own database, ports and env, so parallel builds never collide. Every slice ends with a commit the driver makes.
5. **Checkpoints.** Every N slices the driver runs the full gate on what HEAD actually holds (plus branch-immutable guards against unlisted test edits), spawns a fix worker on red, and a checkpoint worker that proves the requirements covered so far against the real app.
6. **Blocks.** A worker that hits a real fork stops and asks. The lane parks, the other lanes keep going, and the question reaches you as a notification. `factory answer BLOCK-n "..."` resumes it. No work is lost when the session that started the run dies: the driver is a process, not a chat.
7. **Polish.** A local code review, a security pass, a UX pass over the changed screens, a second opinion from a different vendor, then test cleanup. Findings are triaged into fix, ask or park, recorded structurally, and the fixes are made.
8. **Ship.** Closeout writes the retro, opens a draft PR, and either watches remote CI and fixes red rounds or skips remote CI in `local` mode when the local gate is the source of truth. It never merges.
9. **Review.** The run kept a log of every decision it made alone, each flagged `decide`, `fyi` or `no`. The cockpit walks you through the `decide` ones, four at a time, with the alternative and the cost of undoing. A changed answer becomes a commit on the branch. Then you merge.
10. **Harvest & learn.** `/harvest` walks through shipped retros and ideas, routes lessons, and archives the batch. Every run writes numbers to a local SQLite store: tokens per role, per worker, per subagent; pack section sizes; classified gate reds, CI reds, structured polish findings, decisions and blocks. `factory learn` syncs logs and retros across repos, surfaces up to three ranked empirical scars (staying silent when clean), and tracks proposals against binary invariants (with a timed kill switch on any prose rule). `/reflect` runs the attended reflection interview over those scars — enforcing guardrails and config before prose — and never edits a rule unattended.

## The pieces

**The docs framework.** `docs/project.toml` holds the project's knobs: the gate, the inner loop, lane count, model and effort per role, a per-run token budget. Each feature folder has `prd.md`, its slices, a `state.toml` written only by the binary under a lock, an append-only `log.jsonl` of decisions, blocks and notes, and a `retro.md`. `factory docs check` validates the board and runs as a pre-commit hook. `factory docs migrate` moves a repo from the previous format in one reviewable diff.

**The skills.** The judgment calls live in thin, portable skills shipped from this repo and installed by `factory` into each project: `/prd`, `/slice`, `/deliver` (the cockpit), `/polish`, `/gate`, `/harness`, `/harvest`, `/reflect`, `/prune`, `/ux`, and `/lanes`. They live in `skills/` and ship inside the binary. `factory init` writes byte-identical copies into each repo's `.claude/skills/` (linked into `.agents/skills/` for non-Claude CLIs), with a manifest of their hashes, so `factory docs doctor` says when a repo's copy is behind, ahead or hand-edited, and `factory skills update` brings it current. The skills do that themselves: when `doctor` reports them behind, `/prd`, `/slice`, `/deliver`, `/reflect` and `/lanes` update them and commit the change on the current branch. Only a hand-edited copy gets a question.

**The gate.** `/gate` interviews a project into one command that proves a change is done: tiered checks for lint, types, coverage floors, complexity, mutation, size budgets and architecture rules, measured against reality and proven to fail before they are declared. Every slice's Verify task, every checkpoint and the polish pass run that one command. A fast subset is the inner loop.

**The app harness.** `/harness` writes a project-local skill that drives the real application the way a user does, in a browser, a CLI or an API, and captures proof. Checkpoint workers use it, so "done" means "seen working", not "tests pass".

**Leaks.** The plan lives in `docs/`, and the code reads as if it never existed: no requirement or slice ids in comments, names, paths or strings, no "added for step 3" history, and a comment only for what the code cannot show. A prompt alone does not hold that, so `factory leaks` runs one rule table over the lines and paths a branch adds and prints each hit under its rule's fix line. Every worker's pack carries the rule, every checkpoint and every polish pass runs the check, and `factory docs doctor` reports old leaks already in the tree.

**Lanes.** A lane is a git worktree with its own copy of ignored state (a copy-on-write clone where the filesystem allows it) and a per-lane setup: database, ports, queue prefix, env. `/lanes` interviews a project into those setups and proves two lanes' suites run at once without colliding. The driver assigns a lane per worker, lands each slice on the feature tip, and spawns a merge worker on a conflict.

**`factory ctx`.** Code lookups for workers: definitions, references and outlines over ripgrep and tree-sitter, no language server. Lookups were 56 to 74% of a worker's tool calls and 92% of the bytes it read; a precomputed outline in the pack and a cheap `def` cut both.

**The cockpit.** `factory wait`, `status`, `live`, `answer`, `stop`, plus `factory cockpit` to install the live status-line and board plugin into Claude Code. Any supported CLI (`claude`, `codex`, `cursor`, `agy`, `opencode`) can drive `/deliver NNN` with phone-sized output, relay blocks, and run the closing review — in the session that wrote the PRD or a fresh one after `/clear`. It wakes on an event or every 55 minutes, and if it dies, `factory wait` replays what it missed.

**The observatory & learn loop.** SQLite in the user data dir (`factory.db`). `factory report` per run and per worker, `factory retro` writes the numbers into the feature's retro, `factory upstream` checks and files framework-friction drafts back to this repo, and `factory learn` (`sync`, `propose`, `proposals`, `check`, `close`) surfaces cross-repo empirical scars and evaluates tracked proposals. Experiments are knob changes in `project.toml`, one variable per feature, with a stated hypothesis, measured here.

**Multi-provider & stacks.** The core is provider- and stack-blind. Five providers (`claude`, `codex`, `cursor`, `agy`, `opencode`) work as workers, adversarial reviewers, and cockpits, with per-role mixing configured in `factory setup` (`build`, `fix`, `checkpoint`, `polish`, `review`) and universal PATH shims enforcing git/GitHub boundaries on all of them. Laravel/Vue, Go and Rust are the dogfood stacks.

## What it never does

- Merge, force-push, push to the default branch, delete a branch, or close a PR. Those are yours. Hooks and PATH shims enforce it, not prose.
- Edit a rule, a skill or a gate unattended. The learn loop and `/reflect` propose; you decide.
- Pretend. A slice with no proof is not done. A checkpoint that cannot name the requirements it proved does not close. A finding that was parked says so in the PR.

## Where it stands

In daily use across more than a hundred runs in a dozen-plus repos (this repo, production Laravel/Vue apps, Go services, and Rust tools). The driver, isolated lanes, multi-provider workers and reviewers (`claude`, `codex`, `cursor`, `agy`, `opencode`) with per-role mixing, local CI mode, branch-immutable guards, leaks checks, live status and the Claude Code cockpit plugin, the docs board, the portable skill installer, `/harvest`, and the empirical learn loop (`factory learn` + `/reflect`) are all built and merged. Stack plugins and a bug inbox fed by production errors are still ideas with a shape, not code.

Teams already share repos cleanly: `docs/project.toml`, per-feature folders, and `.claude/skills/` live in git, while each developer keeps their own provider/model config (`~/.config/factory/config.toml`), isolated lanes, and local `factory.db`. What remains per-machine is live driver control and raw worker/gate telemetry (though `factory learn sync` indexes everyone's committed `log.jsonl` and `retro.md`), plus concurrent PRD numbering if two developers run `factory docs new` before either merges.

## Trying it

You need `gh` authenticated and at least one supported coding-agent CLI logged in (`claude`, `codex`, `cursor-agent`, `agy`, or `opencode`). On Linux or macOS:

```
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/emilianotisato/factory/releases/latest/download/factory-installer.sh | sh
```

or, from a checkout, with Rust:

```
cargo install --path .
```

`factory upgrade` updates an installed binary to the latest tagged release; `factory upgrade --edge` picks up the rolling prerelease built on each `main` push.

```
factory --help
factory setup            # pick cockpit, per-role worker models, second-opinion reviewer, and CI mode
factory init             # in a project: the docs layout, skills in .claude/skills/ + .agents/skills/, convention block
factory cockpit          # optional: install the live status-line and board plugin into Claude Code
```

Then, in your cockpit CLI, run the setups a run relies on. Each is an interview, never unattended:

1. `/gate` builds the one command that proves a change is done.
2. `/lanes` sets up each lane's database, ports and env, and proves they run side by side.
3. `/harness`, when the app has a UI or an API to drive, writes the skill that drives it, so checkpoints can see it working.

Then `/prd` to write the first feature. When you agree it, **Build it now** slices it and starts the run in the same session. `/slice` and `/deliver NNN` still work by hand. `factory docs preflight NNN` says what a run would refuse before it starts. After shipping features, `/harvest` routes retro lessons and archives batches, and `/reflect` challenges recurring scars from `factory learn`.

To move an existing repo instead, from older skills or from no board at all, point a session at [docs/reference/adopt-a-repo.md](docs/reference/adopt-a-repo.md). It migrates the docs, installs the skills, runs the setups and stops for you at every judgment call.

The gate for this repo is `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && claude plugin validate mods/cockpit && claude plugin test mods/cockpit`. The test harness is a fixture repo plus provider worker stubs that replay recorded streams, so the whole loop runs in `cargo test` with no tokens.

## Releasing

A release is a tag. `.github/workflows/release.yml` (cargo-dist) builds the Linux and macOS binaries and the installer for every `v*` tag.

1. Bump `version` in `Cargo.toml` (and `mods/cockpit/.claude-plugin/plugin.json` to keep cockpit parity) in the PR. A skill edit forces it: the `bundle.lock` gate test goes red and says `FACTORY_BUNDLE_WRITE=1 cargo test`, which rewrites `skills/bundle.lock`. A binary-only change bumps the same way.
2. Merge to `main` (stripping any `[skip ci]` lines from a squash-merge message).
3. `scripts/release.sh` on a clean, current `main`. It tags `v<version>`, pushes the tag and prints the workflow URL. It refuses a wrong branch, a dirty tree, a stale lock or a tag that already exists.

Install from the release script (`releases/latest/download/factory-installer.sh`) or `cargo install --path .`, then stay current with `factory upgrade`. Use `factory upgrade --edge` when you want the latest `main` without waiting for a tag. Developers with `[source]` in config keep using `cargo install --path . --locked` for local trees.
