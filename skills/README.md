# Skills

Agent skills that ship with `factory`. `factory init` in a repo writes these into `.claude/skills/`, byte for byte, with a link per skill (and one for `_shared/`) in `.agents/skills/` for the other harnesses and a manifest that says which release they came from.

In this repo `.claude/skills/<name>` are links to these folders instead, so a session here reads `skills/` live and an edit takes effect without a release.

| skill | what it does |
|---|---|
| [`prd`](prd/SKILL.md) | interview a feature or bugfix into a PRD verified against the real code, registered on the board |
| [`slice`](slice/SKILL.md) | slice a PRD into vertical, independently shippable slice files with recon, acceptance and dependencies |
| [`deliver`](deliver/SKILL.md) | the cockpit: start a run, wait on it, relay its questions, run the review interview |
| [`polish`](polish/SKILL.md) | the closing ritual before the merge: review, security, UX and a second opinion, triaged, then test cleanup and doc closeout |
| [`gate`](gate/SKILL.md) | interview a project into one verify gate of tiered checks, proven to fail, declared in `docs/project.toml`; `gate audit` reviews one |
| [`harness`](harness/SKILL.md) | build or maintain the project-local skill that drives the real app and captures proof |
| [`harvest`](harvest/SKILL.md) | route a batch of shipped features' lessons with the owner, compact `docs/decisions.md`, then archive the batch |
| [`reflect`](reflect/SKILL.md) | cross-run empirical reflection: settle due learn proposals, challenge scars by scope, enforce the four-tier fix hierarchy |
| [`lanes`](lanes/SKILL.md) | interview a repo into its lanes: the seed list and a lane file per lane with literal values, proven with `factory lanes up --prove` |
| [`prune`](prune/SKILL.md) | clean up, deduplicate and stabilize a test suite without losing coverage |
| [`ux`](ux/SKILL.md) | review changed UI against the project's design rules by driving the real app; builds `docs/ux-rubric.md` |

[`_shared/models.md`](_shared/models.md) is not a skill: it holds the model roles the skills share.
