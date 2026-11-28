#[path = "harness/mod.rs"]
mod harness;

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use factory::db::{Db, FindingInsert, GateInsert, LogEntryRow, RetroStepRow};
use harness::Fixture;
use rusqlite::params;
use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_factory");

fn data_dir(fx: &Fixture) -> PathBuf {
    PathBuf::from(&fx.env()["FACTORY_DATA_DIR"])
}

fn learn(fx: &Fixture, args: &[&str]) -> Output {
    fx.command(BIN).arg("learn").args(args).output().unwrap()
}

fn seed_run(db: &Db, id: &str, repo: &str) {
    db.conn()
        .execute(
            "INSERT INTO runs (id, repo, feature, branch, started_at, finished_at, phase, budget_weighted_tokens)
             VALUES (?1, ?2, '001', NULL, '2026-11-28T00:00:00Z', '2026-11-28T01:00:00Z', 'finished', 1000000)",
            params![id, repo],
        )
        .unwrap();
}

fn block_event(question: &str, block_id: &str) -> String {
    serde_json::json!({
        "kind": "checkpoint_blocked",
        "n": 1,
        "block_id": block_id,
        "question": question,
    })
    .to_string()
}

fn answer_event(id: &str, text: &str) -> String {
    serde_json::json!({
        "kind": "block_answered",
        "id": id,
        "text": text,
    })
    .to_string()
}

#[test]
fn learn_detects_scoped_scars_enforces_cap_and_is_silent_when_clean() {
    let fx = Fixture::new("learn-detect");
    let repo_a = fx.path().canonicalize().unwrap();
    let repo_a_s = repo_a.to_string_lossy().to_string();
    let tmp_b = tempfile::TempDir::new().unwrap();
    let repo_b = tmp_b.path().canonicalize().unwrap();
    fs::create_dir_all(repo_b.join("docs/features/001-other")).unwrap();
    let repo_b_s = repo_b.to_string_lossy().to_string();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();

    seed_run(&db, "run-clean-a", &repo_a_s);
    seed_run(&db, "run-clean-b", &repo_b_s);
    let clean = learn(&fx, &["--no-sync"]);
    assert!(clean.status.success());
    assert_eq!(
        String::from_utf8_lossy(&clean.stdout).trim(),
        "no signals above threshold"
    );

    for (i, (repo, prefix)) in [(&repo_a_s, "run-a"), (&repo_b_s, "run-b")]
        .iter()
        .enumerate()
    {
        for j in 0..3 {
            let run = format!("{prefix}-blk-{j}");
            seed_run(&db, &run, repo);
            db.insert_event(
                &run,
                i as u64 * 10 + j as u64,
                "2026-11-28T00:00:00Z",
                "checkpoint_blocked",
                &block_event("unauthorized test change", &format!("blk-{i}-{j}")),
            )
            .unwrap();
        }
    }
    for i in 0..5 {
        let run = if i < 3 {
            format!("run-a-blk-{i}")
        } else {
            format!("run-b-blk-{}", i - 3)
        };
        let blk = if i < 3 {
            format!("blk-0-{i}")
        } else {
            format!("blk-1-{}", i - 3)
        };
        db.insert_event(
            &run,
            100 + i as u64,
            "2026-11-28T00:00:00Z",
            "block_answered",
            &answer_event(&blk, "allow"),
        )
        .unwrap();
    }
    for (n, run) in [1, 2, 3]
        .iter()
        .zip(["run-repeat-1", "run-repeat-2", "run-repeat-3"])
    {
        seed_run(&db, run, &repo_a_s);
        db.insert_event(
            run,
            1,
            "2026-11-28T00:00:00Z",
            "checkpoint_blocked",
            &block_event(
                &format!("gate red three times at checkpoint {n}: err"),
                &format!("rpt-{n}"),
            ),
        )
        .unwrap();
    }

    let blocked = learn(&fx, &["--no-sync", "--json"]);
    assert!(blocked.status.success());
    let v: Value = serde_json::from_slice(&blocked.stdout).unwrap();
    let scars = v["scars"].as_array().unwrap();
    let rubber = scars
        .iter()
        .find(|s| s["detector"] == "rubber_stamp_guard" && s["scope"] == "factory")
        .expect("factory rubber_stamp_guard");
    assert!(rubber["repos"].as_array().unwrap().len() >= 2);
    let stamp_refs: Vec<&str> = rubber["evidence_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(stamp_refs.iter().any(|r| r.contains("run-a")));
    assert!(stamp_refs.iter().any(|r| r.contains("run-b")));
    let repeat = scars
        .iter()
        .find(|s| s["detector"] == "block_repeat")
        .expect("block_repeat");
    assert!(
        repeat["title"]
            .as_str()
            .unwrap()
            .to_ascii_lowercase()
            .contains("gate red three times")
            || repeat["detail"].as_str().unwrap().contains("3")
    );

    for i in 0..5 {
        let run = format!("run-gate-{i}");
        seed_run(&db, &run, &repo_a_s);
        db.insert_gate(&GateInsert {
            run_id: &run,
            source: "driver",
            kind: "checkpoint",
            cmd: "gate",
            red: true,
            minutes: 1.0,
            at: "2026-11-28T00:00:00Z",
            worker_id: None,
            cached: false,
            checkpoint: Some(1),
            attempt: Some(1),
            failure_class: Some("test"),
            failure_sig: None,
        })
        .unwrap();
    }
    let gated = learn(
        &fx,
        &["--repo", repo_a.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(gated.status.success());
    let gv: Value = serde_json::from_slice(&gated.stdout).unwrap();
    let rate = gv["scars"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["detector"] == "gate_red_rate" && s["scope"] == "project")
        .expect("project gate_red_rate");
    assert!(rate["repos"].as_array().unwrap().iter().any(|r| {
        r.as_str()
            .unwrap()
            .contains(repo_a.file_name().unwrap().to_str().unwrap())
            || repo_eq_paths(r.as_str().unwrap(), &repo_a_s)
    }));

    let fx2 = Fixture::new("learn-cap");
    let ra = fx2.path().canonicalize().unwrap();
    let ra_s = ra.to_string_lossy().to_string();
    let tmp_rb = tempfile::TempDir::new().unwrap();
    let rb = tmp_rb.path().canonicalize().unwrap();
    fs::create_dir_all(rb.join("docs/features/002-x")).unwrap();
    let rb_s = rb.to_string_lossy().to_string();
    let db2 = Db::open(&data_dir(&fx2).join("factory.db")).unwrap();

    for i in 0..5 {
        let run = format!("cap-gate-{i}");
        seed_run(&db2, &run, &ra_s);
        db2.insert_gate(&GateInsert {
            run_id: &run,
            source: "driver",
            kind: "checkpoint",
            cmd: "gate",
            red: true,
            minutes: 1.0,
            at: "2026-11-28T00:00:00Z",
            worker_id: None,
            cached: false,
            checkpoint: Some(1),
            attempt: Some(1),
            failure_class: Some("test"),
            failure_sig: None,
        })
        .unwrap();
    }

    for j in 0..5_u64 {
        let run = format!("cap-rubber-a-{j}");
        seed_run(&db2, &run, &ra_s);
        db2.insert_event(
            &run,
            j,
            "2026-11-28T00:00:00Z",
            "checkpoint_blocked",
            &block_event("unauthorized test change", &format!("cr-a-{j}")),
        )
        .unwrap();
        db2.insert_event(
            &run,
            10 + j,
            "2026-11-28T00:00:00Z",
            "block_answered",
            &answer_event(&format!("cr-a-{j}"), "allow"),
        )
        .unwrap();
    }
    seed_run(&db2, "cap-rubber-b-0", &rb_s);
    db2.insert_event(
        "cap-rubber-b-0",
        1,
        "2026-11-28T00:00:00Z",
        "checkpoint_blocked",
        &block_event("unauthorized test change", "cr-b-0"),
    )
    .unwrap();

    let run_f = "cap-find";
    seed_run(&db2, run_f, &ra_s);
    db2.replace_run_findings(
        run_f,
        &(0..3)
            .map(|i| FindingInsert {
                repo: ra_s.clone(),
                feature: "001".into(),
                severity: "high".into(),
                source: "review".into(),
                category: "logic".into(),
                file: Some(format!("src/a{i}.rs")),
                disposition: "open".into(),
                summary: format!("finding {i}"),
            })
            .collect::<Vec<_>>(),
    )
    .unwrap();

    let entries: Vec<LogEntryRow> = (0..3)
        .map(|i| LogEntryRow {
            repo: ra_s.clone(),
            feature: "001".into(),
            entry_id: format!("e{i}"),
            kind: "review".into(),
            ts: "2026-11-28T00:00:00Z".into(),
            slice: None,
            phase: None,
            flag: None,
            ref_id: Some(format!("r{i}")),
            verdict: Some("changed".into()),
            title: format!("overturn {i}"),
            body: String::new(),
        })
        .collect();
    db2.replace_feature_log_entries(&ra_s, "001", &entries)
        .unwrap();

    for feat in ["001", "002", "003"] {
        db2.replace_feature_retro_steps(
            &ra_s,
            feat,
            &[RetroStepRow {
                repo: ra_s.clone(),
                feature: feat.into(),
                step: "Inner loop".into(),
                verdict: "tune".into(),
                cost: "1".into(),
                caught: "x".into(),
            }],
        )
        .unwrap();
    }

    let big_parts = serde_json::json!([
        {"section": "Slice", "chars": 60_000},
        {"section": "Slice", "chars": 60_000},
        {"section": "Slice", "chars": 60_000},
    ])
    .to_string();
    for i in 0..3 {
        let run = format!("cap-pack-{i}");
        seed_run(&db2, &run, &ra_s);
        let wid = db2
            .insert_worker(
                &run,
                "build",
                Some(1),
                None,
                &format!("s{i}"),
                "m",
                "high",
                "2026-11-28T00:00:00Z",
            )
            .unwrap();
        db2.conn()
            .execute(
                "UPDATE workers SET pack_parts = ?2 WHERE id = ?1",
                params![wid, big_parts],
            )
            .unwrap();
    }

    let capped = learn(
        &fx2,
        &["--repo", ra.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(capped.status.success());
    let cv: Value = serde_json::from_slice(&capped.stdout).unwrap();
    let list = cv["scars"].as_array().unwrap();
    assert_eq!(list.len(), 3);
    let detectors: Vec<&str> = list
        .iter()
        .map(|s| s["detector"].as_str().unwrap())
        .collect();
    assert_eq!(
        detectors,
        [
            "rubber_stamp_guard",
            "gate_red_rate",
            "pack_or_telemetry_anomaly"
        ]
    );
    let all = learn(
        &fx2,
        &[
            "--repo",
            ra.to_str().unwrap(),
            "--no-sync",
            "--json",
            "--all",
        ],
    );
    assert!(all.status.success());
    let av: Value = serde_json::from_slice(&all.stdout).unwrap();
    let all_scars = av["scars"].as_array().unwrap();
    let kinds: std::collections::BTreeSet<&str> = all_scars
        .iter()
        .map(|s| s["detector"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.len(), 6);
    for want in [
        "gate_red_rate",
        "rubber_stamp_guard",
        "finding_blind_spot",
        "review_signal",
        "retro_tune_cluster",
        "pack_or_telemetry_anomaly",
    ] {
        assert!(kinds.contains(want), "missing {want}");
    }
}

fn repo_eq_paths(a: &str, b: &str) -> bool {
    let pa = std::path::absolute(a).ok();
    let pb = std::path::absolute(b).ok();
    match (pa, pb) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}
