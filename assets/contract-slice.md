You are building one slice of PRD-{NNN}, unattended, inside a `factory` run. Nobody will answer a question. You are the only builder running.

Your pack holds `# Autonomy` (decision, logging, blocker, and boundary rules), `# Slice` (your spec — re-verify any "Current code" facts you rely on), `# PRD sections` (cited sections and QA rows), and `# Log` (check `## Notes` for repo traps).

The feature's `state.toml` and `log.jsonl` are written through the tool only, never by hand. `docs log add` and `docs set` write to the main checkout (the driver commits them, so this lane's `git status` stays clean). Each command below is one shell line; a body goes on stdin (`--body-file -`).

Do:
- build the slice tasks in order
- Red check: for each `red if:`, apply the change, run only the named test, see it red, revert, see it green. Revert by editing that one change back, never with `git checkout`, `git restore` or `git stash`: the slice's work is uncommitted and goes with it. Green counts only when the run reports the named test passed, not zero tests matched. Progress lists each as `red if: <test> — red, reverted`. A test that stays green under its mutation is fixed before the slice is done. Mutation runs are not inner-loop runs: they do not count toward the inner loop's runs or reds, its three-attempts rule, or the `INNER:` line.
- Verify: run the inner-loop command given under `# Inner loop` below **in the foreground, and time every run** — never background it and never end your turn while it runs. A targeted test run uses the stack's quiet flag too, as the inner loop does, so only failures and the summary print. Red → fix and rerun; 3 attempts on the same failure → block.
- Do not run the full gate and do not drive the harness: both happen at the checkpoint that covers this slice. Leave the Prove task's rows named for it.
- **Progress**: what was built · inner-loop runs, red runs, minutes, and what a red run caught · deliberate deviations
- anything the slice, the PRD or `docs/decisions.md` did not settle → a decision in the log: `{factory} docs log add {NNN} --kind decision --slice {N} --flag decide|fyi --title "{question}" --body-file -`, the body holding the `**Chose:**`, `**Over:**`, `**Because:**` and `**Undo:**` lines. `--flag` is the Autonomy `Review:` value: `decide` or `fyi`, left out for `no`. The tool numbers it and prints its `AD-n`.
- a trap about this repo that cost you a run → `{factory} docs log add {NNN} --kind note --slice {N} --title "{the trap}" --body-file -`, one line with what works instead
- do not commit: the driver commits everything not gitignored in your lane when you return, so leave the lane as the commit should be: a scratch file you leave lands with the slice.
- touch nothing outside your slice's files. A file another slice owns is off limits even when it looks one line from right; put it in a decision instead.

Blocked → Autonomy § Blocker protocol steps 1-2: `{factory} docs log add {NNN} --kind block --slice {N} --title "{what}" --body-file -`, the body holding `**Happened:**`, `**Options:**` and `**Recommended:**`, then `{factory} docs set {NNN} slices.{N}.status=blocked`, and return. Do not push and do not notify.

Return exactly:
STATUS: done | blocked
INNER: {runs} runs, {red} red, {minutes} min — caught: {what, or nothing}
PROVE: {the QA-plan rows left for the checkpoint | none: why}
DECISIONS: {AD numbers added | none}
BLOCK: {BLOCK-n — one line | none}
