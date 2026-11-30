# Formal Specifications (`specs/`)

Lightweight formal models that verify `factory`'s multi-process crash-recovery protocols and bit-level guards.

## What is modeled

| Spec / Harness | Rust Code Covered | Method | What It Proves |
| :--- | :--- | :--- | :--- |
| [orchestrator.qnt](orchestrator.qnt) | `src/cli/run.rs`, `src/cli/stop.rs`, `src/cli/answer.rs`, `src/run.rs`, `src/scheduler.rs`, `src/events.rs` | **Quint** (`quint run`) + trace invariants in `tests/formal_traces.rs` | Single open run per feature, no live driver on a finished run, no events after a terminal event (`run_stopped`/`run_finished`), single terminal event kind. |
| `checkpoint::kani_proofs::verify_gate_group_alive` | `src/checkpoint.rs` (`gate_group_alive`) | **Kani** (`cargo kani`) | Never signals a dead process group or an OS-recycled PID; always reaps live leaders and orphaned child groups. |

## Commands

### 1. Quint protocol checks (fast — ~1–2s at 2,000 traces)

```bash
# Typecheck
quint typecheck specs/orchestrator.qnt

# Prove the spec goes red on today's unlocked code (reproduces live races)
quint run specs/orchestrator.qnt --main=orchestrator_current \
  --invariant=atMostOneOpenRun --max-samples=2000 --seed=0x1
quint run specs/orchestrator.qnt --main=orchestrator_current \
  --invariant=noEventsAfterTerminalEvent --max-samples=2000 --seed=0x2

# Verify the fixed protocol holds all invariants
quint run specs/orchestrator.qnt --main=orchestrator_fixed \
  --invariants atMostOneOpenRun noLiveDriverOnFinishedRun noEventsAfterTerminalEvent singleTerminalKind \
  --max-samples=5000 --seed=0x3

# Anti-vacuity reachability witnesses (prove the model actually makes progress)
quint run specs/orchestrator.qnt --main=orchestrator_fixed \
  --observation=reachedFinishedNormally --max-samples=2000 --seed=0x10
quint run specs/orchestrator.qnt --main=orchestrator_fixed \
  --observation=reachedStoppedCleanly --max-samples=2000 --seed=0x11
quint run specs/orchestrator.qnt --main=orchestrator_fixed \
  --observation=reachedCrashAndResume --max-samples=2000 --seed=0x12
```

### 2. Zero-drift trace validation against real `factory` runs

```bash
cargo test --test formal_traces
```

### 3. Kani code-level proof (Rust MIR model checking)

```bash
cargo kani --lib --harness verify_gate_group_alive
```
