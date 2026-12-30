# Retro — PRD-047

Written by `/deliver` in the closeout commit, from the agent's side of the run.

**The point is cost next to catch.** An agent asked only about friction votes to cut every check, because every check costs it time. A verdict with an empty Caught column is a preference, not evidence.

## Cost vs catch

| Step | Cost | Caught | Verdict |
|---|---|---|---|
| Inner loop, per slice | 3 runs, about 10 min (3.2, 3.3, 3.5), plus 1 polish run | nothing: every run green first time. Each slice's `red if:` checks did the catching, and those are targeted test runs, not inner-loop runs | keep |
| Checkpoints (full gate) | 1 run, 3.2 min | nothing red. The leaks scan at the checkpoint caught a `file:line` literal duplicated in a test, now dropped | keep |
| Prove, at checkpoints | 6 rows, all driven fresh, including the Human row on the owner's reachable store | nothing new: each row's expected value came from the PRD's Acceptance and matched | keep |
| Polish — local review | one `code-review` pass, high effort | 7 findings. 2 forced fixes (`worker_ms` end-before-start, `resets_in_secs` stopping at spaces); 2 medium, agreed with the second opinion, parked; 3 rebutted as settled by the PRD | keep |
| Polish — security pass | skipped | nothing to catch: no auth, path, shell, secret or deserialization change; the diff parses the tool's own worker streams | keep the skip rule |
| Polish — UX pass | skipped | CLI text only, no `verify-*` harness; every surface has a named test | keep the skip rule |
| Polish — second opinion (claude:opus) | 2 passes, 233 s | 4 claims. The 2 mediums matched the local review independently. 2 lows were real and the local review missed both: the exact `resetsAt` losing to the message guess, and `500ms` read as 500 minutes | keep |
| prune | 9 branch tests classified, 0 pruned | nothing. The checkpoint had already dropped the one duplicated assertion | keep |

## Where I guessed

- **FR-4 step 3 gives the `Resets in` grammar as "`XhYmZs`, any part optional"** (`prd.md` §7). Spaces between parts, days and `ms` are outside that grammar. I took them anyway (the parser is local, and a partial read pauses for the wrong length). `ms` rounds up to one second so a reset is never in the past.
- **FR-4 says "a `resets_at` field on the event still wins"** (`prd.md` §7, step 3), and is silent on an exact reset from an *earlier* event in the same stream. The agy arms already preferred that reset over none. I ranked it above the message guess, since it is exact and the guess is not.
- **`refresh_numbers` with no stored row** (`prd.md` §8): the FR says to carry the stored `shipped_at` and does not cover a missing row. Slice 03 falls back to today. I kept it, because `push` only runs after `ship`, which wrote the row.

## What I wished existed

- A way to tell a reset guessed from a message from an exact one in `RateLimit`. Both parked ideas want it, along with any rule about which reset outranks which.
- An exit timestamp on `workers` separate from the settle time. Both reviewers found that wall-clock minutes trust a settle stamp, and the PRD's verification note (§13) had assumed they were the same thing.

## Project friction → `/gate audit`

None this run. The full gate took 3.2 min at the checkpoint and about 3 min at polish, both green. No tier cost more than it caught, and none caught anything, which is what a gate on a well-sliced bugfix should look like.

## Framework friction → factory

- **The polish worker's `factory docs idea add --body-file -` heredoc tripped the no-`git push`/`gh` hook.** The hook read prose about pushes inside a heredoc body as a command. The fix was writing the bodies to files and passing paths. Skill: `polish` § 6 Park and the contract's "a body goes on stdin" line: the hook's match is too wide for idea bodies that discuss pushing.
- **The PRD's §13 verification notes named `ended_at` "the driver's clock at exit"** (`prd.md` §13), and FR-1 was built on that. Two reviewers, from different passes, found that it is the settle time. `/prd`'s adversarial pass checked where each figure is read, but not where `ended_at` is stamped. Skill: `prd`, the adversarial verification section. A field an FR newly reads should get its writers traced, not only its readers.

Leaks check: clean on this branch. No comment or name it should have caught.

## Score

4. Five FRs landed as written, and every Prove row was driven fresh. Polish fixed three real parser and fallback defects and parked two design gaps that both reviewers found independently. It lost a point because the PRD rested FR-1 on an unverified `ended_at` claim.
