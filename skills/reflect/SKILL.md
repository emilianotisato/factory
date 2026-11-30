---
name: reflect
description: Cross-run empirical reflection — settle due learn proposals, challenge brittle subsystems from scars in factory.db, enforce the four-tier fix hierarchy, and record only owner-approved fixes. Attended only. Use when the user says "reflect", "learn loop", "what should we improve", or "challenge the codebase".
argument-hint: [--all-repos]
---

# Reflect — learn from runs, subtract fatigue before adding rules

`factory learn` records what repeated runs proved: gate scars, overdue proposals, unharvested shipped batches. This skill reads that truth with the owner, settles due proposals first, surfaces at most three grounded challenges, routes fixes through the strict tier order, and records what lands. It never archives features, never pushes, and never edits rules, gates, or skills without the owner at the keyboard.

**Attended only.** Reflection is judgment — which scar matters, which tier fits, whether a prose rule is worth its kill switch. No `factory` run or worker ever calls `/reflect`.

## 0. Preflight

**The bar.** Scoping scars, picking fix tiers, and writing standing principles are judgment work. Do that on a top-tier reasoning model. **Under the bar → one line, then continue**; at or above it, say nothing. See [_shared/models.md](../_shared/models.md).

```
factory docs doctor
```

Apply [_shared/stale-tooling.md](../_shared/stale-tooling.md) from its `skills` line first; fix drift before you read learn output.

## 1. Read empirical truth

```
factory learn --json
```

With `--all-repos` on the skill invocation, use `factory learn --all-repos --json` instead so scars span every repo in `factory.db`.

If `due_proposals` and `scars` are both empty → report zero proposals and **stop**. No invented work.

When `unharvested_shipped` is nonzero, one line only: those batches still need `/harvest` — this skill does not archive them.

## 2. Settle due proposals first (subtraction before addition)

Walk every `fail_now`, `pass_due`, and `prose_review_due` proposal before you add new ones. **Structured choices**, recommendation first:

- **Verify & close** — the fix held; close as `verified`
- **Delete/revert stale prose rule** — the prose tier outlived its window; revert the rule, then close as `pruned`
- **Mark failed & close** — the proposal did not pan out; close as `failed`
- **Leave active for next /reflect** — still collecting evidence; **writes nothing** (no close, no window extension command)

Dismiss noise as `dismissed` when the owner agrees it was a false alarm. Every close that is not "leave active" records through:

```
factory learn close <id> --status verified|pruned|failed|dismissed
```

## 3. Challenge from empirical scars only

Present **up to three** scars, grouped by scope. Every challenge **must** cite exact `evidence_refs` from the learn JSON. Ungrounded generic architectural advice is forbidden — if the data does not point at it, do not say it.

- **Scope A (`project`)** — this repo's code, architecture, gate, harness, CI
- **Scope B (`conventions`)** — this repo's `docs/decisions.md` standing principles and review bar
- **Scope C (`factory`)** — cross-repo patterns in the `factory` binary, bundled skills, or packs

## 4. Enforce the four-tier fix hierarchy

For each accepted challenge, **structured choices**, recommendation first. Try tiers in order; do not skip to prose when a guardrail can carry the rule.

1. **Deterministic guardrail** — `/gate`, `factory leaks`, `/harness`, driver code, or (when repeated scars come from multi-actor races, crash windows, tax/pricing math, or tenant visibility) a targeted formal check per [_shared/formal.md](../_shared/formal.md) that fails on violation
2. **Config / structural knob** — `docs/project.toml`, lane or CI config
3. **Architectural refactor challenge** — `factory docs idea add` targeting a scar-backed hotspot (project scope) or a focused PRD later
4. **Prose rule (dead last)** — only when tiers 1–3 cannot enforce it; **always** pair with a tracked kill switch, e.g. `factory learn propose --scope project --tier prose --title "…" --invariant prose_rule:{name} --window 5` (use the scar's `suggested_invariant` when it is prose-tier)

**Conventions scars** promote recurring standing principles into `docs/decisions.md` in heading-anchor format: `## {Short name}`, then **Chose**, **Over**, **Because**, **Applies when**. No numbered headings in new entries. Old numbered anchors stay as `<a id="…"></a>` lines when migrating — never introduce a numbered prefix in headings.

**Factory scars** — in the factory source checkout (skills live under `skills/` here), file upstream intent with:

```
factory docs idea add --title "…" --origin "reflect {date}" --body-file -
```

where `{date}` is the UTC date, `date -u +%F`. In client repos, draft in scratchpad, `factory upstream check <draft>`, show the owner the clean draft and its `hash:`, then on yes only:

```
factory upstream post <draft> --hash <hash>
```

## 5. Apply and record

Apply **only owner-approved diffs**. Never edit rules, gates, skills, or `docs/project.toml` unattended. **Never push.**

Each accepted fix that should be tracked gets a proposal with the right `--tier` and scope flags for what landed. Prose-tier accepts still require the `--window` from tier 4 when the fix was prose.

## Report

- due proposals settled: id, choice, close status
- up to three scar challenges by scope, each with evidence refs cited
- fixes by tier; prose proposals with their kill-switch window
- upstream or idea ids filed for Scope C
- explicit **stop** when learn reported nothing due