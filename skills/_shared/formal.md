# Formal verification for this skill family

`/prd`, `/slice`, `/gate`, `/polish`, `/harvest` and `/reflect` share this file. It is **not** a top-level skill and is never proposed on a repo by default.

**Read this only when a trigger fires.** The common case — CRUD, UI, glue code, single-process scripts — stays untouched and pays zero cost.

## When formal verification earns its keep (the rubric)

Propose a formal check **only when BOTH conditions hold**:

1. **High, irreversible blast radius:** money/billing/payments, fiscal/legal compliance, multi-tenant isolation/authorization, data corruption (git/DB/sync), or multi-process crash recovery.
2. **A bug shape example tests structurally miss** — or **empirical scars** (`docs/decisions.md` or `factory.db` already has two or more fixes in the same state machine, lock order, or pricing/tax rule).

If either condition is missing, stop and use normal tests. A CRUD endpoint, a UI state, or a failure seen once a year does not earn a spec.

## Pick the cheapest method that kills the bug class

Never jump straight to TLA+. Climb only as high as the failure mode demands:

| Bug shape | Method (cheapest first) | Typical stack fit | Fast gate runtime |
| :--- | :--- | :--- | :--- |
| Stateful API / sync / double-entry math | **Stateful PBT** (`proptest-state-machine`, Go `rapid`, `fast-check`, `jqwik`, `CsCheck`, Pest PBT) | Any stack — universal baseline before external specs | 1–5s |
| Time-sensitive Go retry/grace workers | **Go `testing/synctest`** + `-race` + `rapid` | Go 1.25+ | < 1s |
| Pure Rust decision kernels, bit/PID guards, parsers, `unsafe`, atomics | **Kani** (`cargo kani`) / **Loom** (atomics) | Rust (`check-cfg = ['cfg(kani)']` in `Cargo.toml` keeps `clippy -D warnings` clean) | 0.1–2s per harness after compile |
| Tax brackets, validity periods, budget caps, rounding/cent conservation | **Z3 / SMT** (small Python `z3-solver` script or native binding) | Any stack (PHP/Laravel, Go, Kotlin, C#, TS, Rust). Pitfall: in Python Z3, constants are `RealVal(0)` / `IntVal(0)`, never `Real(0)`. | < 0.2s |
| Multi-tenant RBAC, visibility graphs, SQL-vs-app policy equivalence | **Alloy 6** + differential PBT in the repo's test runner | Any backend (especially PHP/Laravel, TS, C#) | 1–5s |
| ≥2 actors/processes/devices coordinating across crashes, timeouts, retries, or lock orders | **Quint** (`quint run` Rust evaluator; `quint verify` in CI) — default over classic TLA+. Use **TLA+ Trace Validation** when proving liveness/fairness or validating raw NDJSON logs directly. | Any stack; specs live in `specs/` with a short `specs/README.md` | ~1s for 2,000 traces (~2,500–5,500 traces/s) |

Skip deductive unbounded provers (Verus, Creusot, Lean, Coq) for application code unless the owner explicitly asks for kernel/crypto-grade proofs.

## Three non-negotiable rules

1. **Creating a new protocol or math spec is attended work.** Choosing abstractions and invariants is judgment work, like `/prd` and `/gate`. An unattended `/deliver` run never invents a brand-new spec; it runs existing proofs, updates trace/vector tests, and adds targeted Kani/PBT checks declared in the PRD.
2. **Prove it goes red — and prove it is not vacuous.** An AI-written spec can pass trivially because a guard typo made every transition unreachable. Every new spec must prove **both**:
   - **Counterexample (red):** A parameterized buggy instance (or temporarily broken guard / replayed scar from `docs/decisions.md`) fails the invariant and prints a concrete trace (`quint run --main=<buggy>` or `cargo kani -Z concrete-playback --concrete-playback=print`).
   - **Reachability witnesses (non-vacuous):** Positive `--observation` checks prove the fixed model reaches its real outcomes (normal finish, clean stop, crash-and-resume) — and **inspect the witness trace**, because a loose predicate can match the wrong run.
3. **Close the spec-vs-code drift loop.** A standalone spec rots in one quarter. Every spec under `specs/` must name its drift anchor in `specs/README.md`:
   - real-log **trace validation** inside the project's test suite (e.g., checking `events.jsonl` + `state.json` against the spec's invariants),
   - model-based test traces (`quint run --mbt` / ITF replay) or Z3-generated boundary vectors executed against production code, or
   - an explicit **pre-code spec-only** signoff (when the repo *is* a pre-implementation spec).

## Where it fits in the lifecycle

- **`/prd` (future features):** Highest ROI. When an FR trips the rubric, ask one Extras-Gate question (*"Leave it out / standard tests"* first unless evidence is strong). If accepted, record the proof in §QA plan and build the new spec attended before slicing (or schedule an attended gate before builders rely on it).
- **`/slice` (per-slice proof):** Wire fast invariant/trace checks into the slice's `Prove` task (`run …`) so checkpoints enforce them automatically.
- **`/gate` & `/gate audit` (old & present repos):** Tier 12 (`Formal / invariant checks`), default-off until earned. Keep the gate tier fast (seconds, e.g. Z3 `< 1s`, `quint run --max-samples=2000` `< 2s`, trace tests in the suite) with a `SKIP_FORMAL=1` escape hatch when heavy; push exhaustive `quint verify` / full Kani to CI. Never slow down `--inner` past instant syntax/type checks.
- **`/polish` (pre-merge):** Drift check only. If `specs/` covers files touched by the diff, verify the spec and trace/vector checks stayed in sync and ran green. Never ambush the owner to write a brand-new spec at polish time — park an idea for `/harvest` or `/reflect`.
- **`/harvest` (post-ship):** Route recurring state-machine/concurrency/math retro scars as an idea pointing here; promote any feature-local spec into `specs/` before `--done` drops it.
- **`/reflect` (empirical cross-repo):** When `factory learn` shows repeated scars in a high-blast-radius subsystem, propose a targeted formal check as a **Tier 1 deterministic guardrail** before adding another prose rule.
