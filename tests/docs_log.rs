#[path = "harness/mod.rs"]
mod harness;

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Output, Stdio};

use factory::db::{Db, GateInsert, ToolCallInsert};
use factory::docs::Status;
use factory::docs::log::Entry;
use harness::{FEATURE_DIR, Fixture, fixture_src};
use rusqlite::params;
use serde_json::Value;

fn docs_stdin(fx: &Fixture, args: &[&str], stdin: &str) -> Output {
    let mut child = fx
        .command(env!("CARGO_BIN_EXE_factory"))
        .arg("docs")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn factory docs");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().expect("wait factory docs")
}

fn status(fx: &Fixture) -> Status {
    serde_json::from_value(fx.docs_json("status")).unwrap()
}

fn log_lines(fx: &Fixture) -> Vec<String> {
    fx.read(&format!("{FEATURE_DIR}/log.jsonl"))
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn two_processes_append_fifty_each_without_a_gap_or_a_duplicate() {
    let fx = Fixture::new("log-concurrent");
    let args = [
        "log",
        "add",
        "001",
        "--kind",
        "decision",
        "--title",
        "t",
        "--body-file",
        "-",
    ];
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..2)
            .map(|w| {
                let fx = &fx;
                s.spawn(move || {
                    for i in 0..50 {
                        let o = docs_stdin(fx, &args, &format!("worker {w} entry {i}\n"));
                        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
                    }
                })
            })
            .collect();
        for w in workers {
            w.join().unwrap();
        }
    });
    let lines = log_lines(&fx);
    assert_eq!(lines.len(), 100);
    let ids: BTreeSet<String> = lines
        .iter()
        .map(|l| serde_json::from_str::<Entry>(l).unwrap().id.unwrap())
        .collect();
    let want: BTreeSet<String> = (1..=100).map(|n| format!("AD-{n}")).collect();
    assert_eq!(ids, want);
    assert_eq!(
        fx.git(&["status", "--porcelain"]),
        format!("?? {FEATURE_DIR}/log.jsonl\n"),
        "docs.lock stays ignored"
    );
}

#[test]
fn a_body_with_a_title_and_preamble_round_trips() {
    let fx = Fixture::new("log-body");
    let body = "# A title\n\nprose before any heading\n\n## A heading\n\ntext";
    let o = docs_stdin(
        &fx,
        &[
            "log",
            "add",
            "001",
            "--kind",
            "decision",
            "--title",
            "t",
            "--body-file",
            "-",
        ],
        body,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "AD-1\n");

    let json: Vec<Entry> =
        serde_json::from_str(&fx.docs(&["log", "show", "001", "--json"])).unwrap();
    assert_eq!(json[0].body, body);
    let shown = fx.docs(&["log", "show", "001"]);
    let entry = shown
        .split("### AD-1 — t · ")
        .nth(1)
        .expect("AD-1 in log show");
    assert!(entry.contains(body), "body verbatim in:\n{shown}");
}

#[test]
fn the_board_reads_its_log_fields_from_log_jsonl() {
    let fx = Fixture::new("log-board");
    fx.docs(&["set", "001", "slices.1.status=done", "slices.2.status=done"]);
    let s = status(&fx);
    assert_eq!(s.unverified, [1, 2]);
    assert!(s.checkpoint_due);
    assert_eq!(s.spawnable, 0);

    assert_eq!(
        fx.docs(&[
            "log",
            "add",
            "001",
            "--kind",
            "checkpoint",
            "--slice",
            "2",
            "--covers",
            "1,2",
            "--title",
            "after 2"
        ]),
        "CP-1\n"
    );
    let s = status(&fx);
    assert_eq!(
        s.checkpoints
            .iter()
            .map(|c| (c.n, c.after))
            .collect::<Vec<_>>(),
        [(1, Some(2))]
    );
    assert!(s.unverified.is_empty());
    assert!(!s.checkpoint_due);

    let add = |args: &[&str]| {
        let mut a = vec!["log", "add", "001"];
        a.extend_from_slice(args);
        fx.docs(&a)
    };
    assert_eq!(
        add(&["--kind", "block", "--phase", "checkpoint", "--title", "red"]),
        "BLOCK-1\n"
    );
    let s = status(&fx);
    assert_eq!(s.open_blocks.len(), 1);
    assert_eq!(s.open_blocks[0].n, 1);
    assert_eq!(s.open_blocks[0].phase.as_deref(), Some("checkpoint"));
    assert_eq!(s.open_blocks[0].title.as_deref(), Some("red"));
    assert_eq!(
        add(&["--kind", "answer", "--ref", "BLOCK-1", "--title", "a"]),
        ""
    );
    assert!(status(&fx).open_blocks.is_empty());

    add(&["--kind", "decision", "--flag", "decide", "--title", "d"]);
    add(&["--kind", "decision", "--title", "plain"]);
    add(&["--kind", "ask", "--phase", "preflight", "--title", "q"]);
    let summary = |s: Status| (s.log.decisions, s.log.flagged, s.log.decide, s.log.blocks);
    assert_eq!(summary(status(&fx)), (3, vec![1], vec![1], 1));
    add(&[
        "--kind",
        "review",
        "--ref",
        "AD-1",
        "--verdict",
        "kept",
        "--title",
        "r",
    ]);
    assert_eq!(
        summary(status(&fx)),
        (3, vec![1], vec![1], 1),
        "a review leaves decide alone"
    );
    assert!(
        fx.docs(&["log", "show", "001", "--decide"])
            .contains("_(none)_"),
        "but log show --decide drops the reviewed one"
    );
}

#[test]
fn refusals_exit_2_and_log_merge_points_at_log_add() {
    let fx = Fixture::new("log-refuse");
    let o = fx.docs_output(&[
        "log", "add", "001", "--kind", "answer", "--ref", "BLOCK-9", "--title", "a",
    ]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("BLOCK-9"));
    let o = fx.docs_output(&["log", "merge", "001"]);
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("removed in v3"), "{err}");
    assert!(err.contains("factory docs log add"), "{err}");
}

fn write_state(fx: &Fixture, all: u32, done: &[u32]) {
    let mut toml = String::from("status = \"ready\"\n");
    for n in 1..=all {
        let status = if done.contains(&n) { "done" } else { "pending" };
        toml.push_str(&format!(
            "\n[slices.{n}]\nstatus = \"{status}\"\ndepends_on = []\n"
        ));
    }
    fs::write(fx.path().join(FEATURE_DIR).join("state.toml"), toml).unwrap();
}

#[test]
fn a_checkpoint_records_the_slices_it_covers() {
    let fx = Fixture::new("log-covers");
    let cp = |extra: &[&str]| {
        let mut a = vec![
            "log",
            "add",
            "001",
            "--kind",
            "checkpoint",
            "--slice",
            "5",
            "--title",
            "t",
        ];
        a.extend_from_slice(extra);
        fx.docs(&a);
        let line: serde_json::Value = serde_json::from_str(log_lines(&fx).last().unwrap()).unwrap();
        line
    };
    assert_eq!(
        cp(&["--covers", "1,2,4,5"])["covers"],
        serde_json::json!([1, 2, 4, 5])
    );

    let before = log_lines(&fx);
    let o = fx.docs_output(&[
        "log", "add", "001", "--kind", "note", "--covers", "1", "--title", "n",
    ]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("--covers"));
    assert_eq!(log_lines(&fx), before);
}

#[test]
fn log_add_checkpoint_refuses_a_missing_covers() {
    let fx = Fixture::new("log-covers-required");
    let add = |extra: &[&str]| {
        let mut a = vec![
            "log",
            "add",
            "001",
            "--kind",
            "checkpoint",
            "--slice",
            "3",
            "--title",
            "x",
        ];
        a.extend_from_slice(extra);
        fx.docs_output(&a)
    };
    fx.docs(&["log", "add", "001", "--kind", "note", "--title", "seed"]);
    let before = fx.read(&format!("{FEATURE_DIR}/log.jsonl"));
    for missing in [&[][..], &["--covers", ""]] {
        let o = add(missing);
        assert!(!o.status.success(), "{missing:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("--covers"), "{err}");
        assert_eq!(fx.read(&format!("{FEATURE_DIR}/log.jsonl")), before);
    }

    let o = add(&["--covers", "1,2"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "CP-1\n");
    let line: serde_json::Value = serde_json::from_str(log_lines(&fx).last().unwrap()).unwrap();
    assert_eq!(line["covers"], serde_json::json!([1, 2]));
}

#[test]
fn a_slice_done_after_a_higher_checkpoint_stays_unverified() {
    let fx = Fixture::with_index("log-covers-board", &[("checkpoint_every", "2")]);
    write_state(&fx, 5, &[1, 2, 4, 5]);
    fx.docs(&[
        "log",
        "add",
        "001",
        "--kind",
        "checkpoint",
        "--slice",
        "5",
        "--covers",
        "1,2,4,5",
        "--title",
        "after 5",
    ]);
    assert!(status(&fx).unverified.is_empty());

    fx.docs(&["set", "001", "slices.3.status=done"]);
    let s = status(&fx);
    assert_eq!(s.unverified, [3]);
    assert!(s.checkpoint_due);
    assert_eq!(s.checkpoints[0].covers, [1, 2, 4, 5]);
}

#[test]
fn a_log_without_covers_keeps_the_high_water_rule() {
    let fx = Fixture::new("log-without-covers");
    write_state(&fx, 7, &[1, 2, 3, 4, 5, 6, 7]);
    fs::copy(
        fixture_src().join("log-without-covers/log.jsonl"),
        fx.path().join(FEATURE_DIR).join("log.jsonl"),
    )
    .unwrap();
    let s = status(&fx);
    assert!(s.unverified.is_empty(), "{:?}", s.unverified);
    assert!(!s.checkpoint_due);
    assert_eq!(
        s.checkpoints
            .iter()
            .map(|c| (c.n, c.after, c.covers.is_empty()))
            .collect::<Vec<_>>(),
        [(1, Some(5), true), (2, Some(7), true)]
    );
}

const BIN: &str = env!("CARGO_BIN_EXE_factory");

fn data_dir(fx: &Fixture) -> PathBuf {
    PathBuf::from(&fx.env()["FACTORY_DATA_DIR"])
}

fn learn(fx: &Fixture, args: &[&str]) -> Output {
    fx.command(BIN).arg("learn").args(args).output().unwrap()
}

fn count_rows(db: &Db, table: &str) -> i64 {
    db.conn()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn seed_finished_run(db: &Db, id: &str, repo: &str, feature: &str) {
    db.conn()
        .execute(
            "INSERT INTO runs (id, repo, feature, branch, started_at, finished_at, phase, budget_weighted_tokens)
             VALUES (?1, ?2, ?3, NULL, '2026-11-28T00:00:00Z', '2026-11-28T01:00:00Z', 'finished', 1000000)",
            params![id, repo, feature],
        )
        .unwrap();
}

#[test]
fn learn_sync_is_idempotent_backfills_log_retro_gates_and_live_hooks_never_fail() {
    let fx = Fixture::new("learn-sync-idempotent");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();
    let arch = repo.join("docs/archive/002-archived-sample");
    fs::create_dir_all(&arch).unwrap();
    for (dir, decisions) in [(repo.join(FEATURE_DIR), 2_u32), (arch.clone(), 1_u32)] {
        fs::write(
            dir.join("log.jsonl"),
            r#"{"id":"AD-1","kind":"decision","title":"d","body":"b","flag":"decide","ts":"2026-11-28T00:00:00Z"}
{"kind":"review","ref":"AD-1","verdict":"kept","title":"k","body":"","ts":"2026-11-28T00:00:00Z"}
{"kind":"review","ref":"AD-2","verdict":"changed","title":"c","body":"","ts":"2026-11-28T00:00:00Z"}
{"kind":"block","title":"blk","body":"","ts":"2026-11-28T00:00:00Z"}
"#,
        )
        .unwrap();
        fs::write(
            dir.join("retro.md"),
            "## Cost vs catch\n\n| Step | Cost | Caught | Verdict |\n|---|---|---|---|\n\
| Inner loop, per slice | 2 × 1 min | nothing | keep |\n\
| prune | 0 | nothing | cut |\n",
        )
        .unwrap();
        let _ = decisions;
    }
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();
    let run_id = "001-20261128-learn";
    seed_finished_run(&db, run_id, &repo_s, "001");
    fs::create_dir_all(data_dir(&fx).join("runs").join(run_id).join("gates")).unwrap();
    fs::write(
        data_dir(&fx)
            .join("runs")
            .join(run_id)
            .join("gates/1-1.log"),
        "FAIL tests/foo.rs: assertion failed\n",
    )
    .unwrap();
    db.insert_gate(&GateInsert {
        run_id,
        source: "driver",
        kind: "checkpoint",
        cmd: "./gate.sh",
        red: true,
        minutes: 1.0,
        at: "2026-11-28T00:00:00Z",
        worker_id: None,
        cached: false,
        checkpoint: Some(1),
        attempt: Some(1),
        failure_class: None,
        failure_sig: None,
    })
    .unwrap();

    let repo_arg = repo.to_str().unwrap();
    let o = learn(&fx, &["sync", "--repo", repo_arg, "--json"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(v["log_entries"].as_u64().unwrap() >= 8);
    assert!(v["retro_steps"].as_u64().unwrap() >= 4);
    assert_eq!(v["gates_classified"], 1);
    let logs_after = count_rows(&db, "log_entries");
    let steps_after = count_rows(&db, "retro_steps");

    let o2 = learn(&fx, &["sync", "--repo", repo_arg, "--json"]);
    assert!(o2.status.success());
    assert_eq!(count_rows(&db, "log_entries"), logs_after);
    assert_eq!(count_rows(&db, "retro_steps"), steps_after);

    fx.docs(&[
        "log",
        "add",
        "001",
        "--kind",
        "review",
        "--verdict",
        "changed",
        "--ref",
        "AD-1",
        "--title",
        "override",
    ]);
    let rows: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM log_entries WHERE repo = ?1 AND title = 'override'",
            params![repo_s],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(rows, 1);

    let bad_db = data_dir(&fx).join("not-a-dir");
    fs::write(&bad_db, "x").unwrap();
    let o3 = fx
        .command(BIN)
        .env("FACTORY_DATA_DIR", &bad_db)
        .args([
            "docs", "log", "add", "001", "--kind", "note", "--title", "live",
        ])
        .output()
        .unwrap();
    assert!(
        o3.status.success(),
        "{}",
        String::from_utf8_lossy(&o3.stderr)
    );
    let err = String::from_utf8_lossy(&o3.stderr);
    assert!(err.contains("learn sync:"), "{err}");
}

#[test]
fn learn_sync_repairs_historical_cursor_completed_at_ms_rows() {
    let fx = Fixture::new("learn-sync-cursor");
    let repo = fx.path().canonicalize().unwrap();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();
    let cursor_stream = [
        r#"{"type":"tool_call","subtype":"completed","call_id":"c1","tool_call":{"completedAtMs":1,"shellToolCall":{"args":{"command":"cargo test"},"result":{"success":{"stdout":"ok","exitCode":0}}}}}"#,
        r#"{"type":"tool_call","subtype":"completed","call_id":"c2","tool_call":{"readToolCall":{"args":{"path":"/a.rs"},"result":{"success":{}}}}}"#,
        r#"{"type":"tool_call","subtype":"completed","call_id":"c3","tool_call":{"editToolCall":{"args":{"path":"/b.rs"},"result":{"success":{}}}}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"ok"}]},"model_call_id":"mc-1"}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":10,"usage":{"inputTokens":1,"outputTokens":1}}"#,
    ]
    .join("\n");

    let run_mix = "001-20261128-mix";
    let run_skip = "001-20261128-skip";
    let repo_s = repo.to_string_lossy().to_string();
    for id in [run_mix, run_skip] {
        seed_finished_run(&db, id, &repo_s, "001");
    }

    let claude = db
        .insert_worker(
            run_mix,
            "build",
            Some(1),
            None,
            "claude-sess",
            "opus",
            "high",
            "2026-11-28T00:00:00Z",
        )
        .unwrap();
    db.set_worker_provider(claude, "claude").unwrap();
    db.conn()
        .execute(
            "UPDATE workers SET ended_at = '2026-11-28T01:00:00Z', sub_output = 999 WHERE id = ?1",
            [claude],
        )
        .unwrap();
    db.insert_tool_calls(&[ToolCallInsert {
        run_id: run_mix,
        worker_id: claude,
        seq: 1,
        tool: "Read",
        kind: "read",
        result_chars: Some(10),
        target_hash: "h-claude",
        repeat_in_worker: false,
        repeat_in_run: false,
        ts: None,
        label_followup: None,
        label_expanded: None,
        pack_doc: false,
        in_subagent: false,
    }])
    .unwrap();

    let cursor = db
        .insert_worker(
            run_mix,
            "build",
            Some(1),
            None,
            "cursor-sess",
            "composer",
            "high",
            "2026-11-28T00:00:00Z",
        )
        .unwrap();
    db.set_worker_provider(cursor, "cursor").unwrap();
    db.conn()
        .execute(
            "UPDATE workers SET ended_at = '2026-11-28T01:00:00Z' WHERE id = ?1",
            [cursor],
        )
        .unwrap();
    db.insert_tool_calls(&[ToolCallInsert {
        run_id: run_mix,
        worker_id: cursor,
        seq: 1,
        tool: "CompletedAtMs",
        kind: "other",
        result_chars: None,
        target_hash: "bad",
        repeat_in_worker: false,
        repeat_in_run: false,
        ts: None,
        label_followup: None,
        label_expanded: None,
        pack_doc: false,
        in_subagent: false,
    }])
    .unwrap();
    let workers_dir = data_dir(&fx).join("runs").join(run_mix).join("workers");
    fs::create_dir_all(&workers_dir).unwrap();
    fs::write(workers_dir.join("cursor-sess.jsonl"), &cursor_stream).unwrap();

    let cursor2 = db
        .insert_worker(
            run_skip,
            "build",
            Some(1),
            None,
            "cursor-missing",
            "composer",
            "high",
            "2026-11-28T00:00:00Z",
        )
        .unwrap();
    db.set_worker_provider(cursor2, "cursor").unwrap();
    db.conn()
        .execute(
            "UPDATE workers SET ended_at = '2026-11-28T01:00:00Z' WHERE id = ?1",
            [cursor2],
        )
        .unwrap();
    db.insert_tool_calls(&[ToolCallInsert {
        run_id: run_skip,
        worker_id: cursor2,
        seq: 1,
        tool: "CompletedAtMs",
        kind: "other",
        result_chars: None,
        target_hash: "bad2",
        repeat_in_worker: false,
        repeat_in_run: false,
        ts: None,
        label_followup: None,
        label_expanded: None,
        pack_doc: false,
        in_subagent: false,
    }])
    .unwrap();

    let o = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["cursor_repaired"], 1);
    assert_eq!(v["cursor_skipped"], 1);

    let mix_tools: Vec<String> = db
        .tool_calls(run_mix)
        .unwrap()
        .into_iter()
        .filter(|t| t.worker_id == cursor)
        .map(|t| t.tool)
        .collect();
    assert_eq!(mix_tools, ["Bash", "Read", "Edit"]);
    let cursor_row = db
        .workers(run_mix)
        .unwrap()
        .into_iter()
        .find(|w| w.id == cursor)
        .unwrap();
    assert!(cursor_row.num_turns.unwrap_or(0) > 0);

    let claude_row = db
        .workers(run_mix)
        .unwrap()
        .into_iter()
        .find(|w| w.id == claude)
        .unwrap();
    assert_eq!(claude_row.sub_output, Some(999));

    let skip_tools = db.tool_calls(run_skip).unwrap();
    assert_eq!(skip_tools.len(), 1);
    assert_eq!(skip_tools[0].tool, "CompletedAtMs");
}

#[test]
fn cursor_repair_failure_keeps_the_original_rows() {
    let fx = Fixture::new("learn-sync-cursor-tx");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();

    let cursor_stream = [
        r#"{"type":"tool_call","subtype":"completed","call_id":"c1","tool_call":{"completedAtMs":1,"shellToolCall":{"args":{"command":"cargo test"},"result":{"success":{"stdout":"ok","exitCode":0}}}}}"#,
        r#"{"type":"tool_call","subtype":"completed","call_id":"c2","tool_call":{"readToolCall":{"args":{"path":"/a.rs"},"result":{"success":{}}}}}"#,
        r#"{"type":"tool_call","subtype":"completed","call_id":"c3","tool_call":{"editToolCall":{"args":{"path":"/b.rs"},"result":{"success":{}}}}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"ok"}]},"model_call_id":"mc-1"}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":10,"usage":{"inputTokens":1,"outputTokens":1}}"#,
    ]
    .join("\n");

    let run_id = "001-20261130-cursor-tx";
    seed_finished_run(&db, run_id, &repo_s, "001");

    let workers_dir = data_dir(&fx).join("runs").join(run_id).join("workers");
    fs::create_dir_all(&workers_dir).unwrap();

    let mut worker_ids = Vec::new();
    for (idx, (sid, ended_at, hash)) in [
        ("cursor-w1", "2026-11-28T01:00:00Z", "bad-w1"),
        ("cursor-w2", "2026-11-28T02:00:00Z", "bad-w2"),
    ]
    .iter()
    .enumerate()
    {
        let wid = db
            .insert_worker(
                run_id,
                "build",
                Some(idx as u32 + 1),
                None,
                sid,
                "composer",
                "high",
                "2026-11-28T00:00:00Z",
            )
            .unwrap();
        db.set_worker_provider(wid, "cursor").unwrap();
        db.conn()
            .execute(
                "UPDATE workers SET ended_at = ?2 WHERE id = ?1",
                params![wid, ended_at],
            )
            .unwrap();
        db.insert_tool_calls(&[ToolCallInsert {
            run_id,
            worker_id: wid,
            seq: 1,
            tool: "CompletedAtMs",
            kind: "other",
            result_chars: None,
            target_hash: hash,
            repeat_in_worker: false,
            repeat_in_run: false,
            ts: None,
            label_followup: None,
            label_expanded: None,
            pack_doc: false,
            in_subagent: false,
        }])
        .unwrap();
        fs::write(workers_dir.join(format!("{sid}.jsonl")), &cursor_stream).unwrap();
        worker_ids.push(wid);
    }
    let (w1, w2) = (worker_ids[0], worker_ids[1]);

    let snapshot = |db: &Db| {
        db.tool_calls(run_id)
            .unwrap()
            .into_iter()
            .map(|t| {
                (
                    t.id,
                    t.worker_id,
                    t.seq,
                    t.tool,
                    t.kind,
                    t.result_chars,
                    t.target_hash,
                )
            })
            .collect::<Vec<_>>()
    };
    let before = snapshot(&db);
    assert_eq!(before.len(), 2);

    db.conn()
        .execute_batch(&format!(
            "CREATE TRIGGER fail_second_cursor_worker
             BEFORE INSERT ON tool_calls
             WHEN NEW.worker_id = {w2}
             BEGIN
                 SELECT RAISE(ABORT, 'injected');
             END;"
        ))
        .unwrap();

    let failed = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(
        failed.status.success(),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&failed.stderr)
    );
    let fv: Value = serde_json::from_slice(&failed.stdout).unwrap();
    assert_eq!(fv["cursor_repaired"], 0);
    assert_eq!(fv["cursor_skipped"], 1);
    let errors = fv["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "expected 1 cursor error, got: {fv}");
    assert_eq!(errors[0]["repo"].as_str(), Some(repo_s.as_str()));
    assert_eq!(errors[0]["feature"].as_str(), Some("001"));
    assert_eq!(errors[0]["step"].as_str(), Some("cursor"));
    assert!(
        errors[0]["message"]
            .as_str()
            .unwrap_or("")
            .contains("run 001-20261130-cursor-tx:")
            && errors[0]["message"]
                .as_str()
                .unwrap_or("")
                .contains("injected"),
        "unexpected error message: {}",
        errors[0]["message"]
    );

    let failed_stderr = String::from_utf8_lossy(&failed.stderr);
    let err_lines: Vec<&str> = failed_stderr
        .lines()
        .filter(|l| l.starts_with("learn sync: "))
        .collect();
    assert_eq!(err_lines.len(), 1, "stderr: {failed_stderr}");
    assert!(
        err_lines[0].contains(" 001 cursor: ") && err_lines[0].contains("injected"),
        "unexpected stderr line: {}",
        err_lines[0]
    );

    assert_eq!(snapshot(&db), before);
    for wid in [w1, w2] {
        let w = db
            .workers(run_id)
            .unwrap()
            .into_iter()
            .find(|w| w.id == wid)
            .unwrap();
        assert_eq!(w.num_turns, None);
    }

    db.conn()
        .execute_batch("DROP TRIGGER fail_second_cursor_worker;")
        .unwrap();

    let recovered = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(
        recovered.status.success(),
        "{}",
        String::from_utf8_lossy(&recovered.stderr)
    );
    let rv: Value = serde_json::from_slice(&recovered.stdout).unwrap();
    assert_eq!(rv["cursor_repaired"], 1);
    assert_eq!(rv["cursor_skipped"], 0);
    assert_eq!(rv["errors"], serde_json::json!([]));
    assert!(
        String::from_utf8_lossy(&recovered.stderr).trim().is_empty(),
        "expected empty stderr after recovery, got: {}",
        String::from_utf8_lossy(&recovered.stderr)
    );

    let after_calls = db.tool_calls(run_id).unwrap();
    assert!(after_calls.iter().all(|t| t.tool != "CompletedAtMs"));
    for wid in [w1, w2] {
        let tools: Vec<String> = after_calls
            .iter()
            .filter(|t| t.worker_id == wid)
            .map(|t| t.tool.clone())
            .collect();
        assert_eq!(tools, ["Bash", "Read", "Edit"]);
        let w = db
            .workers(run_id)
            .unwrap()
            .into_iter()
            .find(|w| w.id == wid)
            .unwrap();
        assert!(w.num_turns.unwrap_or(0) > 0);
    }
}
