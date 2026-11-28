# Slice 05 — Tracked proposals table, binary invariants and prose kill switch

**Source**: [`prd.md`](prd.md) → §2, §7, §10, §12, §13. **Depends on**: Slice 04 *(extends `src/learn/mod.rs`, `src/cli/learn.rs`, and `tests/learn.rs`, and populates `due_proposals` in default `factory learn`)*
**Created**: 2026-11-28

**Progress**: _(written as it lands — what was built, the gate numbers, what a review caught)_
- cp-3/FR-1/cursor-normalizer.txt
- cp-3/FR-1/learn-sync-repair.txt
- cp-3/FR-2/fr-2-tests.txt
- cp-3/FR-3/fr-3-tests.txt
- cp-3/FR-4.1/fr-4-tests.txt
- cp-3/FR-5/fr-5-tests.txt
- cp-3/FR-5/mutation.txt
- cp-3/FR-5/mutation-red.txt
- cp-3/FR-5/mutation-restored.txt
- cp-3/FR-6/skills-and-init.txt
- cp-3/FR-6/cockpit-mod.txt

**Slice**: Implements the tracked `proposals` lifecycle (`src/learn/proposals.rs`) — `propose`, `proposals`, `check`, `close` — with exact SQL evaluation for all 7 binary pass/fail invariant kinds (`gate_red_class`, `block_class`, `finding_class`, `overturn_class`, `retro_tune_step`, `pack_section_over`, `custom`), baseline snapshotting, immediate `fail_now` falsification, `prose_review_due` kill switch, and surfacing due proposals at the top of default `factory learn`.

## Current code / environment

- **`src/db.rs`**: `proposals` table and CRUD helpers (`insert_proposal`, `proposals`, `proposal`, `close_proposal`) were landed in Slice 01.
- **`src/learn/mod.rs` & `src/cli/learn.rs`**: Default `factory learn` from Slice 04 already emits `due_proposals` (currently empty) in JSON and text output.
- **Exact join rules (`prd.md` §7)**:
  - `overturn_class:<substring-or-*>`: queries `log_entries r` (`r.kind = 'review' AND r.verdict = 'changed' AND r.ts > created_at`, scoped to `proposal.repo` when set) left-joined to `log_entries d ON (d.repo = r.repo AND d.feature = r.feature AND d.entry_id = r.ref_id)`, matching `<substring>` case-insensitively against `coalesce(d.title, '') || ' ' || coalesce(d.phase, '')` (or any when `*`).
  - `retro_tune_step:<step>`: queries `retro_steps rs` (`rs.step = <step> AND rs.verdict IN ('tune','cut')`) joined to `runs ON (runs.repo = rs.repo AND runs.feature = rs.feature)` matching `S(runs)` and `runs.started_at > created_at`.
  - Baseline snapshot uses `<= created_at`; post-proposal window uses `> created_at`.
- **Leaks rule (`prd.md` §2)**: `src/learn/proposals.rs` and `tests/learn.rs` are NOT in `main`'s `[leaks] allow`; keep them 100% free of plan-id string literals.
- **Deliberate non-changes (`prd.md` §12)**: Proposals never auto-close or auto-revert code; no `extend` subcommand.

## Tasks

### 1. Implement `src/learn/proposals.rs` with binary invariant evaluator and kill switch — high — blocked by: —
**Source**: §7 FR-5: "Exact SQL evaluation for every `invariant_kind`… Baseline snapshot at `propose`… Evaluation states `fail_now`, `prose_review_due`, `pass_due`, `tracking`… `propose`, `proposals`, `check`, `close`".

`src/learn/mod.rs`, `src/learn/proposals.rs`.
- Export `pub mod proposals;` in `src/learn/mod.rs`.
- Validate `scope` (`project | conventions | factory`), `tier` (`guardrail | config | refactor_idea | prose`), `status` (`verified | failed | pruned | dismissed` on `close`), `window >= 1`, and `--invariant <kind>:<target>` (parsing all 7 kinds: `gate_red_class`, `block_class`, `finding_class`, `overturn_class`, `retro_tune_step`, `pack_section_over` requiring `role:section:chars` with valid `u64` chars, and `custom`). Enforce `repo = Some(canonical_root)` for `project`/`conventions` (defaulting to current repo if `--repo` omitted, refusing if not in a repo) and `repo = None` for `factory`.
- Implement `count_hits(db, repo, invariant_kind, invariant_target, since_ts, is_baseline)` for all 7 invariant kinds using the exact SQL joins in `prd.md` §7.
- Implement `evaluate(db, proposal) -> ProposalStatus { proposal, elapsed_runs, hits_since, verdict }` (`Serialize`):
  - `fail_now` if `invariant_kind != "custom"` and `hits_since > 0`
  - `prose_review_due` if `tier == "prose"` and `hits_since == 0` and `elapsed_runs >= window_runs`
  - `pass_due` if `tier != "prose"` and `hits_since == 0` and `elapsed_runs >= window_runs`
  - `tracking` otherwise.
- Implement `propose`, `list_proposals(all)`, `check_due()`, and `close(id, status, note)` (refusing unknown ID, non-active proposal, or invalid close status with exit 1).

**The trap:** Use strict `>` for post-proposal timestamps (`started_at > created_at`, `ts > created_at`) and `<=` for baseline snapshots so a run logged at the exact same RFC3339 second as `propose` is never double-counted as a post-proposal failure!

**Acceptance:** Unit tests in `src/learn/proposals.rs` validate invariant parser errors (`pack_section_over` malformed target, invalid tier/scope, `window == 0`) and all 4 verdict transitions (fails if `fail_now` waits for `window_runs` or `prose` returns `pass_due`).

### 2. Wire `propose`/`proposals`/`check`/`close` and `due_proposals` in `src/cli/learn.rs` and test in `tests/learn.rs` — high — blocked by: 1
**Source**: §7 FR-5 & §6 FR-4: "CLI verbs `propose`, `proposals`, `check`, `close`… Default `factory learn` prints all `active` proposals whose verdict is `fail_now`, `pass_due`, or `prose_review_due` under `due_proposals`".

`src/cli/learn.rs`, `tests/learn.rs`.
- Add `LearnVerb::Propose`, `LearnVerb::Proposals`, `LearnVerb::Check`, and `LearnVerb::Close` matching the exact flags in `prd.md` §7.
- Wire `proposals::check_due(&db)?` into default `factory learn` so due proposals appear at the top of text output and inside `due_proposals` in `--json` (so `factory learn` does NOT print `no signals above threshold` when a proposal is due!).
- Append `learn_proposals_evaluate_binary_invariants_and_prose_kill_switch` to `tests/learn.rs` (zero literal plan-id strings!) proving all 4 criteria of FR-5 Acceptance: (1) `propose` snapshots `baseline_runs == 2` and `baseline_hits == 3`, prints `proposal #1`, and rejects invalid inputs with exit `1`; (2) 5 clean post-proposal runs produce `pass_due` for `guardrail` and `prose_review_due` for `prose`, while verifying `overturn_class` and `retro_tune_step` increment `hits_since` accurately; (3) 1 red matching run produces `fail_now` with `hits_since == 1` even when `elapsed_runs == 1 < 5`; (4) `close <id> --status pruned --note "removed rule"` transitions `status = 'pruned'` and removes it from `check` and default `factory learn`.

**Acceptance:** `learn_proposals_evaluate_binary_invariants_and_prose_kill_switch` passes (fails if baseline snapshot is zero, if `overturn_class`/`retro_tune_step` fail to count, or if closed proposals remain in `check`).

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
**Source**: §10 QA plan FR-5.
- `FR-5`: run `learn_proposals_evaluate_binary_invariants_and_prose_kill_switch`.

**Acceptance:** final checkpoint transcript shows all FR-1..FR-6 automated proof rows green under the full gate.

**Code-review fixes (2026-11-28).**
- `close_proposal` updates only `active` rows so concurrent closes cannot overwrite a settled proposal.
- `repo_for_scope` walks to the git toplevel before canonicalizing, matching `runs.repo` keys.
