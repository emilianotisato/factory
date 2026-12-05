---
title: "Let fix workers verify a red final tier (and classify final in bash_kind)"
state: "open"
added: "2026-12-05"
origin: "PRD-037 polish"
---

## Problem

When a checkpoint's `[docs] final` command fails (e.g. a mutation-testing tier), the fix pack sets `Gate command:` to `final` while `Inner command:` remains `docs.gate_inner()` (`src/pack.rs:421-434`). Because `assets/contract-fix.md:12-13` instructs fix workers to verify only with the inner command and forbids running the full gate, a fix worker fixing a red `final` tier whose inner loop is already green cannot check whether its edit actually fixed the `final` failure (such as killing an escaped mutant). It returns `done` blind, the driver re-runs `gate` + `final`, and after two blind fix attempts the third red `final` triggers `RED_CAP`.

Additionally, `GateCmds` (`src/metrics.rs:122`, `src/run.rs:242`, `src/scheduler.rs:132`) stores only `gate` and `inner`, not `final`. If a fix worker (or any worker) runs `final` standalone and `final` does not contain `gate` as a substring, `metrics::bash_kind` classifies it as `Kind::Run` instead of `Kind::RunGate`.

## Options to explore

1. Allow a fix worker whose failing `Gate command` is `final` (or differs from `gate`) to run a targeted check from `final` (e.g. a single mutated file/filter) or allow running `Gate command` once when the inner loop is already green.
2. Keep `assets/contract-fix.md` unchanged if `final` is too slow for worker-side reruns, and adjust the red-cap block wording when `failed_cmd == final`.
3. Add `final_cmd: Option<String>` to `GateCmds` so `metrics::bash_kind` recognizes standalone `final` invocations.

## Recon

- `assets/contract-fix.md:12-13` — inner-only verification rule and "Do not run the full gate".
- `src/pack.rs:411-440` — `Pack::for_fix_env` emits `Gate command:` (`failed_cmd`) and `Inner command:` (`docs.gate_inner()`).
- `src/checkpoint.rs:162-215` — red-cap block wording and `fix_once` call.
- `src/metrics.rs:122`, `src/run.rs:242`, `src/scheduler.rs:132` — `GateCmds` struct and `bash_kind` classifier.
