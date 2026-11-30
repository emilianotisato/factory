#[path = "harness/mod.rs"]
mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

use factory::run::pid_alive;
use harness::Fixture;
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_factory");

fn run_factory(fx: &Fixture, args: &[&str]) -> Output {
    fx.command(BIN).args(args).output().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn data_dir(fx: &Fixture) -> PathBuf {
    PathBuf::from(&fx.env()["FACTORY_DATA_DIR"])
}

fn run_dirs(fx: &Fixture) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(data_dir(fx).join("runs")) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = rd.map(|e| e.unwrap().path()).collect();
    dirs.sort();
    dirs
}

fn load_state(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("state.json")).unwrap()).unwrap()
}

fn load_events(dir: &Path) -> Vec<Value> {
    fs::read_to_string(dir.join("events.jsonl"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect(l))
        .collect()
}

fn wait_until(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if cond() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("timed out waiting for {what}");
}

fn is_terminal_kind(kind: &str) -> bool {
    matches!(kind, "run_finished" | "run_stopped" | "run_failed")
}

/// Validates the safety invariants specified in `specs/orchestrator.qnt`
/// against a real run's `state.json` and `events.jsonl` trace.
fn check_trace_invariants(state: &Value, events: &[Value]) -> Result<(), String> {
    let kinds: Vec<&str> = events
        .iter()
        .map(|e| e["kind"].as_str().unwrap_or(""))
        .collect();

    // Project onto lifecycle events modeled in `specs/orchestrator.qnt`
    // (preflight `judge_noted` / `ask_opened` may precede `run_started`).
    let first_lifecycle = kinds.iter().copied().find(|k| {
        matches!(
            *k,
            "run_started" | "run_resumed" | "run_finished" | "run_stopped" | "run_failed"
        )
    });
    if first_lifecycle != Some("run_started") {
        return Err(format!(
            "first lifecycle event must be run_started, got {first_lifecycle:?} in {kinds:?}"
        ));
    }

    // Invariant: `noEventsAfterTerminalEvent`
    let mut terminal_seen: Option<&str> = None;
    for (idx, kind) in kinds.iter().enumerate() {
        if let Some(prev) = terminal_seen {
            return Err(format!(
                "event #{idx} ({kind}) emitted after terminal event {prev}: {kinds:?}"
            ));
        }
        if is_terminal_kind(kind) {
            terminal_seen = Some(kind);
        }
    }

    // Invariant: `singleTerminalKind` + `terminalStateMatchesEvents`
    let has_finished = kinds.contains(&"run_finished");
    let has_stopped = kinds.contains(&"run_stopped");
    let has_failed = kinds.contains(&"run_failed");
    let terminal_count =
        usize::from(has_finished) + usize::from(has_stopped) + usize::from(has_failed);
    if terminal_count > 1 {
        return Err(format!(
            "multiple terminal event kinds in one run: {kinds:?}"
        ));
    }

    let phase = state["phase"].as_str().unwrap_or("");
    let stopped = state["stopped"].as_bool().unwrap_or(false);
    match phase {
        "finished" if stopped => {
            if !has_stopped || has_finished {
                return Err(format!(
                    "state is finished(stopped=true) but events are {kinds:?}"
                ));
            }
        }
        "finished" => {
            if !has_finished || has_stopped {
                return Err(format!(
                    "state is finished(stopped=false) but events are {kinds:?}"
                ));
            }
        }
        "failed" => {
            if !has_failed {
                return Err(format!("state is failed but events are {kinds:?}"));
            }
        }
        _ => {
            if terminal_seen.is_some() {
                return Err(format!(
                    "non-terminal phase {phase:?} already emitted terminal event: {kinds:?}"
                ));
            }
        }
    }

    Ok(())
}

fn check_feature_single_open_run(fx: &Fixture) -> Result<(), String> {
    let open: Vec<String> = run_dirs(fx)
        .into_iter()
        .filter_map(|dir| {
            let st = load_state(&dir);
            let phase = st["phase"].as_str().unwrap_or("");
            if !matches!(phase, "finished" | "failed") {
                Some(format!("{} ({phase})", st["id"].as_str().unwrap_or("?")))
            } else {
                None
            }
        })
        .collect();
    if open.len() > 1 {
        return Err(format!("multiple open runs for feature: {open:?}"));
    }
    Ok(())
}

#[test]
fn trace_validator_rejects_quint_counterexample_traces() {
    // Replays the exact counterexample shape Quint found in `orchestrator_current`:
    // `run_resumed` emitted after `run_stopped`.
    let bad_after_terminal = vec![
        json!({"kind": "run_started"}),
        json!({"kind": "stop_requested"}),
        json!({"kind": "run_stopped"}),
        json!({"kind": "run_resumed"}),
    ];
    let st = json!({"phase": "finished", "stopped": true});
    assert!(check_trace_invariants(&st, &bad_after_terminal).is_err());

    // Replays the `mark_stopped` crash window: `run_stopped` logged while state is still open.
    let bad_split_brain = vec![
        json!({"kind": "run_started"}),
        json!({"kind": "stop_requested"}),
        json!({"kind": "run_stopped"}),
    ];
    let open_st = json!({"phase": "waiting-owner", "stopped": false});
    assert!(check_trace_invariants(&open_st, &bad_split_brain).is_err());
}

#[test]
fn real_run_traces_satisfy_orchestrator_spec_invariants() {
    // 1. Normal completion trace
    let fx = Fixture::with_index("formal-normal", &[("checkpoint_every", "10")]);
    fx.chain();
    fx.write_plan(&[
        json!({"outcome": "done"}),
        json!({"outcome": "done"}),
        json!({"outcome": "done"}),
        json!({"outcome": "checkpoint"}),
    ]);
    let out = run_factory(&fx, &["run", "001", "--foreground"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    check_feature_single_open_run(&fx).unwrap();
    let dir = run_dirs(&fx).pop().unwrap();
    check_trace_invariants(&load_state(&dir), &load_events(&dir)).unwrap();

    // 2. Driver SIGKILL crash + resume trace
    let fx2 = Fixture::with_index("formal-crash", &[("checkpoint_every", "10")]);
    fx2.chain();
    fx2.write_plan(&[
        json!({"outcome": "done", "linger_ms": 1500}),
        json!({"outcome": "done"}),
        json!({"outcome": "done"}),
        json!({"outcome": "checkpoint"}),
    ]);
    let out = run_factory(&fx2, &["run", "001"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    let dir2 = run_dirs(&fx2).pop().unwrap();
    wait_until("worker spawned", 20, || {
        load_state(&dir2)["workers"]
            .as_array()
            .is_some_and(|w| !w.is_empty())
    });
    let driver = load_state(&dir2)["pid"].as_u64().unwrap() as u32;
    let worker = load_state(&dir2)["workers"][0]["pid"].as_u64().unwrap() as u32;
    assert_eq!(unsafe { libc::kill(driver as i32, libc::SIGKILL) }, 0);
    wait_until("driver dead", 5, || !pid_alive(driver));
    wait_until("worker exited", 20, || !pid_alive(worker));

    let out = run_factory(&fx2, &["run", "001", "--foreground"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    check_feature_single_open_run(&fx2).unwrap();
    let evts2 = load_events(&dir2);
    check_trace_invariants(&load_state(&dir2), &evts2).unwrap();
    assert!(evts2.iter().any(|e| e["kind"] == "run_resumed"));
}
