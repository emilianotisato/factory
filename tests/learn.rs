#[path = "harness/mod.rs"]
mod harness;

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use factory::db::{Db, FindingInsert, GateInsert, LogEntryRow, RetroStepRow};
use factory::docs::log::{self as docs_log, Entry, Kind};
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
    seed_run_at(db, id, repo, "2026-11-28T00:00:00Z");
}

fn seed_run_at(db: &Db, id: &str, repo: &str, started_at: &str) {
    seed_run_for(db, id, repo, "001", started_at);
}

fn seed_run_for(db: &Db, id: &str, repo: &str, feature: &str, started_at: &str) {
    db.conn()
        .execute(
            "INSERT INTO runs (id, repo, feature, branch, started_at, finished_at, phase, budget_weighted_tokens)
             VALUES (?1, ?2, ?3, NULL, ?4, '2026-11-28T01:00:00Z', 'finished', 1000000)",
            params![id, repo, feature, started_at],
        )
        .unwrap();
}

fn ts_after(created: &str, secs: u64) -> String {
    let base = factory::clock::from_rfc3339(created).expect("proposal created_at");
    factory::clock::rfc3339(base + secs)
}

fn red_gate(db: &Db, run_id: &str, class: &str) {
    db.insert_gate(&GateInsert {
        run_id,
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
        failure_class: Some(class),
        failure_sig: None,
    })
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
        "no signals above threshold in each repo's last 10 features"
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

#[test]
fn learn_proposals_evaluate_binary_invariants_and_prose_kill_switch() {
    let fx = Fixture::new("learn-proposals");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();

    seed_run_at(&db, "pre-1", &repo_s, "2026-11-28T00:00:00Z");
    seed_run_at(&db, "pre-2", &repo_s, "2026-11-28T00:00:01Z");
    red_gate(&db, "pre-1", "test");
    red_gate(&db, "pre-1", "test");
    red_gate(&db, "pre-2", "test");

    let bad = learn(
        &fx,
        &[
            "propose",
            "--scope",
            "nope",
            "--tier",
            "guardrail",
            "--title",
            "x",
            "--invariant",
            "gate_red_class:test",
            "--repo",
            repo.to_str().unwrap(),
        ],
    );
    assert_eq!(bad.status.code(), Some(1));

    let bad_inv = learn(
        &fx,
        &[
            "propose",
            "--scope",
            "project",
            "--tier",
            "guardrail",
            "--title",
            "x",
            "--invariant",
            "nope:bad",
            "--repo",
            repo.to_str().unwrap(),
        ],
    );
    assert_eq!(bad_inv.status.code(), Some(1));

    let propose = learn(
        &fx,
        &[
            "propose",
            "--scope",
            "project",
            "--tier",
            "guardrail",
            "--title",
            "fix test",
            "--invariant",
            "gate_red_class:test",
            "--repo",
            repo.to_str().unwrap(),
        ],
    );
    assert!(propose.status.success());
    assert_eq!(
        String::from_utf8_lossy(&propose.stdout).trim(),
        "proposal #1"
    );
    let row = db.proposal(1).unwrap().unwrap();
    assert_eq!(row.baseline_runs, 2);
    assert_eq!(row.baseline_hits, 3);

    let prose = learn(
        &fx,
        &[
            "propose",
            "--scope",
            "project",
            "--tier",
            "prose",
            "--title",
            "styling note",
            "--invariant",
            "custom:rule-a",
            "--repo",
            repo.to_str().unwrap(),
        ],
    );
    assert!(prose.status.success());

    assert!(
        learn(
            &fx,
            &[
                "propose",
                "--scope",
                "project",
                "--tier",
                "guardrail",
                "--title",
                "overturn track",
                "--invariant",
                "overturn_class:overturn",
                "--repo",
                repo.to_str().unwrap(),
            ],
        )
        .status
        .success()
    );

    assert!(
        learn(
            &fx,
            &[
                "propose",
                "--scope",
                "project",
                "--tier",
                "guardrail",
                "--title",
                "retro track",
                "--invariant",
                "retro_tune_step:Inner loop",
                "--repo",
                repo.to_str().unwrap(),
            ],
        )
        .status
        .success()
    );

    let fail_prop = learn(
        &fx,
        &[
            "propose",
            "--scope",
            "project",
            "--tier",
            "guardrail",
            "--title",
            "fail track",
            "--invariant",
            "gate_red_class:failonly",
            "--repo",
            repo.to_str().unwrap(),
        ],
    );
    assert!(fail_prop.status.success());
    let fail_id = db
        .proposals(Some("active"))
        .unwrap()
        .into_iter()
        .find(|p| p.title == "fail track")
        .unwrap()
        .id;
    let fail_created = db.proposal(fail_id).unwrap().unwrap().created_at.clone();
    seed_run_at(&db, "fail-only", &repo_s, &ts_after(&fail_created, 1));
    db.insert_gate(&GateInsert {
        run_id: "fail-only",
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
        failure_class: Some("failonly"),
        failure_sig: None,
    })
    .unwrap();
    let fail_early = learn(&fx, &["check", "--json"]);
    let fail_vec: Vec<Value> = serde_json::from_slice(&fail_early.stdout).unwrap();
    let early = fail_vec
        .iter()
        .find(|p| p["title"] == "fail track")
        .expect("fail proposal");
    assert_eq!(early["verdict"], "fail_now");
    assert_eq!(early["hits_since"], 1);
    assert_eq!(early["elapsed_runs"], 1);

    let created = db.proposal(1).unwrap().unwrap().created_at.clone();
    for i in 0..5 {
        seed_run_at(
            &db,
            &format!("clean-{i}"),
            &repo_s,
            &ts_after(&created, i as u64 + 1),
        );
    }

    let overturn_created = db.proposal(3).unwrap().unwrap().created_at.clone();
    let review_ts = ts_after(&overturn_created, 2);
    db.replace_feature_log_entries(
        &repo_s,
        "001",
        &[
            LogEntryRow {
                repo: repo_s.clone(),
                feature: "001".into(),
                entry_id: "overturn-anchor".into(),
                kind: "decision".into(),
                ts: overturn_created.clone(),
                slice: None,
                phase: Some("ship".into()),
                flag: None,
                ref_id: None,
                verdict: None,
                title: "overturn anchor".into(),
                body: String::new(),
            },
            LogEntryRow {
                repo: repo_s.clone(),
                feature: "001".into(),
                entry_id: "rev-post".into(),
                kind: "review".into(),
                ts: review_ts,
                slice: None,
                phase: None,
                flag: None,
                ref_id: Some("overturn-anchor".into()),
                verdict: Some("changed".into()),
                title: "review note".into(),
                body: String::new(),
            },
        ],
    )
    .unwrap();

    db.replace_feature_retro_steps(
        &repo_s,
        "001",
        &[RetroStepRow {
            repo: repo_s.clone(),
            feature: "001".into(),
            step: "Inner loop".into(),
            verdict: "tune".into(),
            cost: "1".into(),
            caught: "x".into(),
        }],
    )
    .unwrap();

    let check = learn(&fx, &["check", "--json"]);
    assert!(check.status.success());
    let due: Vec<Value> = serde_json::from_slice(&check.stdout).unwrap();
    let guard = due
        .iter()
        .find(|p| p["id"] == 1)
        .expect("guardrail proposal");
    assert_eq!(guard["verdict"], "pass_due");
    assert_eq!(guard["hits_since"], 0);
    let prose_row = due
        .iter()
        .find(|p| p["tier"] == "prose")
        .expect("prose proposal");
    assert_eq!(prose_row["verdict"], "prose_review_due");

    let overturn = due.iter().find(|p| p["title"] == "overturn track").unwrap();
    assert!(overturn["hits_since"].as_i64().unwrap() >= 1);

    let retro = due.iter().find(|p| p["title"] == "retro track").unwrap();
    assert!(retro["hits_since"].as_i64().unwrap() >= 1);

    let close = learn(
        &fx,
        &["close", "2", "--status", "pruned", "--note", "removed rule"],
    );
    assert!(close.status.success());
    assert_eq!(db.proposal(2).unwrap().unwrap().status, "pruned");

    let after_check = learn(&fx, &["check", "--json"]);
    let after: Vec<Value> = serde_json::from_slice(&after_check.stdout).unwrap();
    assert!(after.iter().all(|p| p["id"] != 2));

    let default = learn(&fx, &["--no-sync", "--json"]);
    let dv: Value = serde_json::from_slice(&default.stdout).unwrap();
    let dp = dv["due_proposals"].as_array().unwrap();
    assert!(dp.iter().all(|p| p["id"].as_i64() != Some(2)));
    assert!(!dp.is_empty());
}

#[test]
fn learn_plain_text_renders_scar_details_refs_and_unharvested_footer() {
    let fx = Fixture::new("learn-plain");
    let repo_a = fx.path().canonicalize().unwrap();
    let repo_a_s = repo_a.to_string_lossy().to_string();
    let repo_a_name = repo_a.file_name().unwrap().to_string_lossy().to_string();
    let tmp_b = tempfile::TempDir::new().unwrap();
    let repo_b = tmp_b.path().canonicalize().unwrap();
    let repo_b_s = repo_b.to_string_lossy().to_string();
    let repo_b_name = repo_b.file_name().unwrap().to_string_lossy().to_string();

    let shipped_a = repo_a.join("docs/features/001-shipped-a");
    fs::create_dir_all(&shipped_a).unwrap();
    fs::write(shipped_a.join("state.toml"), "status = \"shipped\"\n").unwrap();

    for slug in ["001-shipped-b1", "002-shipped-b2"] {
        let dir = repo_b.join("docs/features").join(slug);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.toml"), "status = \"shipped\"\n").unwrap();
    }

    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();
    seed_run(&db, "plain-clean-a", &repo_a_s);

    let clean = learn(&fx, &["--repo", repo_a.to_str().unwrap(), "--no-sync"]);
    assert!(clean.status.success());
    assert_eq!(
        String::from_utf8_lossy(&clean.stdout).trim(),
        "no signals above threshold in each repo's last 10 features"
    );

    for i in 0..5 {
        let run = format!("plain-gate-{i}");
        seed_run(&db, &run, &repo_a_s);
        red_gate(&db, &run, "test");
    }

    let scoped_plain = learn(&fx, &["--repo", repo_a.to_str().unwrap(), "--no-sync"]);
    assert!(scoped_plain.status.success());
    let plain_out = String::from_utf8_lossy(&scoped_plain.stdout);
    let plain_lines: Vec<&str> = plain_out.lines().collect();

    let scoped_json = learn(
        &fx,
        &["--repo", repo_a.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(scoped_json.status.success());
    let jv: Value = serde_json::from_slice(&scoped_json.stdout).unwrap();
    assert_eq!(jv["window_features"].as_u64(), Some(10));
    assert!(jv.get("sync").is_some());
    assert!(jv.get("due_proposals").is_some());
    assert!(jv.get("scars").is_some());
    assert!(jv.get("unharvested_shipped").is_some());

    let scars = jv["scars"].as_array().unwrap();
    assert_eq!(scars.len(), 1);
    let scar = &scars[0];
    assert!(scar.get("id").is_some());
    assert!(scar.get("suggested_invariant").is_some());
    assert_eq!(scar["evidence_count"].as_u64(), Some(5));
    let expected_header = "scars from each repo's last 10 features";
    let expected_primary = format!(
        "{} [{}] ({}) {} — {} (tier: {}, score: {})",
        scar["detector"].as_str().unwrap(),
        scar["scope"].as_str().unwrap(),
        repo_a_name,
        scar["title"].as_str().unwrap(),
        scar["detail"].as_str().unwrap(),
        scar["recommended_tier"].as_str().unwrap(),
        scar["score"].as_u64().unwrap(),
    );
    let refs: Vec<&str> = scar["evidence_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(refs.len(), 5);
    let expected_refs = format!("  refs: {}, {}, {} (+2 more)", refs[0], refs[1], refs[2]);
    let expected_footer = format!("unharvested shipped: 1 across 1 repo(s) — {repo_a_name} (1)");
    assert_eq!(
        plain_lines
            .iter()
            .filter(|l| **l == expected_header)
            .count(),
        1
    );
    assert_eq!(
        plain_lines,
        vec![
            expected_header.to_string(),
            expected_primary,
            expected_refs,
            expected_footer,
        ]
    );

    for (i, (repo, prefix)) in [(&repo_a_s, "multi-a"), (&repo_b_s, "multi-b")]
        .iter()
        .enumerate()
    {
        for j in 0..3 {
            let run = format!("{prefix}-blk-{j}");
            seed_run(&db, &run, repo);
            let blk = format!("mblk-{i}-{j}");
            db.insert_event(
                &run,
                i as u64 * 10 + j as u64,
                "2026-11-28T00:00:00Z",
                "checkpoint_blocked",
                &block_event("unauthorized test change", &blk),
            )
            .unwrap();
            db.insert_event(
                &run,
                100 + i as u64 * 10 + j as u64,
                "2026-11-28T00:00:00Z",
                "block_answered",
                &answer_event(&blk, "allow"),
            )
            .unwrap();
        }
    }

    let all_plain = learn(&fx, &["--all-repos", "--no-sync"]);
    assert!(all_plain.status.success());
    let all_out = String::from_utf8_lossy(&all_plain.stdout);
    let all_lines: Vec<&str> = all_out.lines().collect();
    assert_eq!(
        all_lines.iter().filter(|l| **l == expected_header).count(),
        1,
        "expected header once in:\n{all_out}"
    );
    assert_eq!(all_lines[0], expected_header);
    assert!(
        all_lines[1].starts_with("rubber_stamp_guard [factory] (2 repos) "),
        "expected multi-repo label directly after header in:\n{all_out}"
    );
    let footer = all_out
        .lines()
        .find(|l| l.starts_with("unharvested shipped:"))
        .expect("unharvested footer");
    assert!(footer.contains("unharvested shipped: 3 across 2 repo(s)"));
    let items = footer.split(" — ").nth(1).expect("footer items");
    let first = items.split(", ").next().expect("first repo entry");
    assert!(
        first.contains("(2)"),
        "expected highest unharvested count first, got first entry {first:?} in:\n{all_out}"
    );
    assert!(
        footer.contains(&format!("{repo_b_name} (2), {repo_a_name} (1)")),
        "expected count-descending repo order in:\n{all_out}"
    );
}

#[test]
fn learn_scars_count_only_each_repos_last_ten_features() {
    let fx = Fixture::new("learn-window");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();

    for i in 1..=12_u32 {
        let feat = format!("{i:03}");
        let run = format!("win-run-{i:03}");
        let ts = format!("2026-11-{i:02}T00:00:00Z");
        seed_run_for(&db, &run, &repo_s, &feat, &ts);
    }
    for _ in 0..3 {
        red_gate(&db, "win-run-001", "test");
    }
    for _ in 0..2 {
        red_gate(&db, "win-run-002", "test");
    }

    let old_only = learn(
        &fx,
        &["--repo", repo.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(old_only.status.success());
    let v: Value = serde_json::from_slice(&old_only.stdout).unwrap();
    assert_eq!(v["window_features"].as_u64(), Some(10));
    assert!(
        v["scars"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["detector"] != "gate_red_rate"),
        "expected no gate_red_rate scar from features outside window, got: {v}"
    );

    db.conn()
        .execute("UPDATE gates SET run_id = 'win-run-012'", [])
        .unwrap();

    let moved = learn(
        &fx,
        &["--repo", repo.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(moved.status.success());
    let mv: Value = serde_json::from_slice(&moved.stdout).unwrap();
    assert!(
        mv["scars"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["detector"] == "gate_red_rate"),
        "expected gate_red_rate scar after moving reds into recent feature, got: {mv}"
    );

    let fx2 = Fixture::new("learn-window-activity-order");
    let repo2 = fx2.path().canonicalize().unwrap();
    let repo2_s = repo2.to_string_lossy().to_string();
    let db2 = Db::open(&data_dir(&fx2).join("factory.db")).unwrap();

    seed_run_for(&db2, "ord-050", &repo2_s, "050", "2026-11-01T00:00:00Z");
    let middle = [
        "001", "002", "003", "004", "006", "007", "008", "009", "010", "011",
    ];
    for (idx, feat) in middle.iter().enumerate() {
        let day = idx + 2;
        seed_run_for(
            &db2,
            &format!("ord-{feat}"),
            &repo2_s,
            feat,
            &format!("2026-11-{day:02}T00:00:00Z"),
        );
    }
    seed_run_for(&db2, "ord-005", &repo2_s, "005", "2026-11-20T00:00:00Z");

    for _ in 0..5 {
        red_gate(&db2, "ord-050", "test");
    }
    let high_old = learn(
        &fx2,
        &["--repo", repo2.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(high_old.status.success());
    let hv: Value = serde_json::from_slice(&high_old.stdout).unwrap();
    assert!(
        hv["scars"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["detector"] != "gate_red_rate"),
        "expected high-numbered oldest feature 050 to be excluded, got: {hv}"
    );

    db2.conn()
        .execute("UPDATE gates SET run_id = 'ord-005'", [])
        .unwrap();
    let low_new = learn(
        &fx2,
        &["--repo", repo2.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(low_new.status.success());
    let lv: Value = serde_json::from_slice(&low_new.stdout).unwrap();
    let scar = lv["scars"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["detector"] == "gate_red_rate")
        .expect("expected gate_red_rate scar for newest low-numbered feature 005");
    let refs: Vec<&str> = scar["evidence_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(refs.iter().all(|r| *r == "ord-005"));
}

#[test]
fn learn_scar_window_is_per_repo_not_global_across_repos() {
    let fx = Fixture::new("learn-window-two-repos");
    let data = data_dir(&fx);
    let db = Db::open(&data.join("factory.db")).unwrap();
    let busy_dir = tempfile::TempDir::new().unwrap();
    let quiet_dir = tempfile::TempDir::new().unwrap();
    let ra = busy_dir.path().canonicalize().unwrap();
    let rb = quiet_dir.path().canonicalize().unwrap();
    fs::create_dir_all(ra.join("docs/features/001-x")).unwrap();
    fs::create_dir_all(rb.join("docs/features/001-x")).unwrap();
    let ra_s = ra.to_string_lossy().to_string();
    let rb_s = rb.to_string_lossy().to_string();
    let _keep = (busy_dir, quiet_dir);

    for i in 1..=12_u32 {
        let feat = format!("{i:03}");
        seed_run_for(
            &db,
            &format!("busy-{feat}"),
            &ra_s,
            &feat,
            &format!("2026-11-{i:02}T00:00:00Z"),
        );
    }
    for i in 1..=5_u32 {
        let feat = format!("{i:03}");
        seed_run_for(
            &db,
            &format!("quiet-{feat}"),
            &rb_s,
            &feat,
            &format!("2026-01-{i:02}T00:00:00Z"),
        );
    }
    for _ in 0..5 {
        red_gate(&db, "quiet-005", "test");
    }

    let quiet = learn(
        &fx,
        &["--repo", rb.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(quiet.status.success());
    let qv: Value = serde_json::from_slice(&quiet.stdout).unwrap();
    assert!(
        qv["scars"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["detector"] == "gate_red_rate"),
        "quiet repo should still see its own recent-feature reds, got: {qv}"
    );

    let busy = learn(
        &fx,
        &["--repo", ra.to_str().unwrap(), "--no-sync", "--json"],
    );
    assert!(busy.status.success());
    let bv: Value = serde_json::from_slice(&busy.stdout).unwrap();
    assert!(
        bv["scars"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["detector"] != "gate_red_rate"),
        "busy repo has no reds in this fixture, got: {bv}"
    );
}

#[test]
fn rubber_stamp_scar_ignores_fyi_reviews() {
    let fx = Fixture::new("learn-decide-only");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();

    seed_run_for(&db, "dec-run-1", &repo_s, "001", "2026-11-28T00:00:00Z");

    let build_entries = |fyi_count: usize, decide_count: usize| -> Vec<LogEntryRow> {
        let mut entries = Vec::new();
        for i in 1..=fyi_count {
            let dec_id = format!("AD-fyi-{i}");
            entries.push(LogEntryRow {
                repo: repo_s.clone(),
                feature: "001".into(),
                entry_id: dec_id.clone(),
                kind: "decision".into(),
                ts: "2026-11-28T00:00:00Z".into(),
                slice: None,
                phase: None,
                flag: Some("fyi".into()),
                ref_id: None,
                verdict: None,
                title: format!("fyi decision {i}"),
                body: String::new(),
            });
            entries.push(LogEntryRow {
                repo: repo_s.clone(),
                feature: "001".into(),
                entry_id: format!("REV-fyi-{i}"),
                kind: "review".into(),
                ts: "2026-11-28T00:01:00Z".into(),
                slice: None,
                phase: None,
                flag: None,
                ref_id: Some(dec_id),
                verdict: Some("kept".into()),
                title: format!("review fyi {i}"),
                body: String::new(),
            });
        }
        for i in 1..=decide_count {
            let dec_id = format!("AD-dec-{i}");
            entries.push(LogEntryRow {
                repo: repo_s.clone(),
                feature: "001".into(),
                entry_id: dec_id.clone(),
                kind: "decision".into(),
                ts: "2026-11-28T00:00:00Z".into(),
                slice: None,
                phase: None,
                flag: Some("decide".into()),
                ref_id: None,
                verdict: None,
                title: format!("decide decision {i}"),
                body: String::new(),
            });
            entries.push(LogEntryRow {
                repo: repo_s.clone(),
                feature: "001".into(),
                entry_id: format!("rev-kept-{i}"),
                kind: "review".into(),
                ts: "2026-11-28T00:01:00Z".into(),
                slice: None,
                phase: None,
                flag: None,
                ref_id: Some(dec_id),
                verdict: Some("kept".into()),
                title: format!("review decide {i}"),
                body: String::new(),
            });
        }
        entries
    };

    let kept_id = format!("review_signal:conventions:kept:{repo_s}");

    db.replace_feature_log_entries(&repo_s, "001", &build_entries(10, 2))
        .unwrap();
    let fyi_heavy = learn(
        &fx,
        &[
            "--repo",
            repo.to_str().unwrap(),
            "--no-sync",
            "--json",
            "--all",
        ],
    );
    assert!(fyi_heavy.status.success());
    let fv: Value = serde_json::from_slice(&fyi_heavy.stdout).unwrap();
    assert!(
        fv["scars"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["id"].as_str() != Some(kept_id.as_str())),
        "expected no kept scar for 10 fyi + 2 decide reviews, got: {fv}"
    );

    db.replace_feature_log_entries(&repo_s, "001", &build_entries(10, 6))
        .unwrap();
    let decide_heavy = learn(
        &fx,
        &[
            "--repo",
            repo.to_str().unwrap(),
            "--no-sync",
            "--json",
            "--all",
        ],
    );
    assert!(decide_heavy.status.success());
    let dv: Value = serde_json::from_slice(&decide_heavy.stdout).unwrap();
    let scar = dv["scars"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"].as_str() == Some(kept_id.as_str()))
        .expect("expected kept scar for 6 decide reviews");
    assert_eq!(scar["detail"].as_str(), Some("6/6 kept (100%)"));
    let mut refs: Vec<&str> = scar["evidence_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    refs.sort_unstable();
    assert_eq!(
        refs,
        vec![
            "rev-kept-1",
            "rev-kept-2",
            "rev-kept-3",
            "rev-kept-4",
            "rev-kept-5",
            "rev-kept-6",
        ]
    );
}

#[test]
fn learn_sync_reports_a_failing_feature_and_syncs_the_rest() {
    let fx = Fixture::new("learn-sync-errors");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();

    let features_dir = repo.join("docs/features");
    if features_dir.exists() {
        fs::remove_dir_all(&features_dir).unwrap();
    }
    let feat_001 = features_dir.join("001-broken");
    let feat_002 = features_dir.join("002-healthy");
    fs::create_dir_all(feat_001.join("log.jsonl")).unwrap();
    fs::create_dir_all(&feat_002).unwrap();
    docs_log::add(&feat_002, Entry::new(Kind::Note, "synced note", "body")).unwrap();

    let sync_out = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(
        sync_out.status.success(),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&sync_out.stderr)
    );
    let v: Value = serde_json::from_slice(&sync_out.stdout).unwrap();
    assert_eq!(v["log_entries"].as_u64(), Some(1));
    let errors = v["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "expected 1 error, got: {v}");
    assert_eq!(errors[0]["repo"].as_str(), Some(repo_s.as_str()));
    assert_eq!(errors[0]["feature"].as_str(), Some("001"));
    assert_eq!(errors[0]["step"].as_str(), Some("log"));
    assert!(!errors[0]["message"].as_str().unwrap_or("").is_empty());

    let sync_stderr = String::from_utf8_lossy(&sync_out.stderr);
    let err_lines: Vec<&str> = sync_stderr
        .lines()
        .filter(|l| l.starts_with("learn sync: "))
        .collect();
    assert_eq!(err_lines.len(), 1, "stderr: {sync_stderr}");
    assert!(
        err_lines[0].contains(&repo_s) && err_lines[0].contains(" 001 log: "),
        "unexpected stderr line: {}",
        err_lines[0]
    );

    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();
    let titles: Vec<String> = db
        .conn()
        .prepare("SELECT title FROM log_entries WHERE repo = ?1 AND feature = '002'")
        .unwrap()
        .query_map([&repo_s], |r| r.get(0))
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(titles, vec!["synced note"]);

    let default_out = learn(&fx, &["--repo", repo.to_str().unwrap()]);
    assert!(default_out.status.success());
    let default_stderr = String::from_utf8_lossy(&default_out.stderr);
    let default_err_lines: Vec<&str> = default_stderr
        .lines()
        .filter(|l| l.starts_with("learn sync: "))
        .collect();
    assert_eq!(default_err_lines.len(), 1, "stderr: {default_stderr}");
    assert!(
        default_err_lines[0].contains(&repo_s) && default_err_lines[0].contains(" 001 log: "),
        "unexpected stderr line: {}",
        default_err_lines[0]
    );
    assert!(
        !String::from_utf8_lossy(&default_out.stdout)
            .trim()
            .is_empty()
    );

    fs::remove_dir(feat_001.join("log.jsonl")).unwrap();
    let clean_out = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(clean_out.status.success());
    let clean_v: Value = serde_json::from_slice(&clean_out.stdout).unwrap();
    assert_eq!(clean_v["errors"], serde_json::json!([]));
    assert!(
        String::from_utf8_lossy(&clean_out.stderr).trim().is_empty(),
        "expected empty stderr on clean sync, got: {}",
        String::from_utf8_lossy(&clean_out.stderr)
    );
}

#[test]
fn learn_sync_reclassifies_other_gates_idempotently() {
    let fx = Fixture::new("learn-reclassify-other");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();
    let data = data_dir(&fx);
    let db = Db::open(&data.join("factory.db")).unwrap();

    let run_id = "reclass-run-1";
    seed_run(&db, run_id, &repo_s);
    red_gate(&db, run_id, "other");

    let gate_dir = data.join("runs").join(run_id).join("gates");
    fs::create_dir_all(&gate_dir).unwrap();
    fs::write(
        gate_dir.join("1-1.log"),
        "Found 1 security vulnerability advisory affecting 1 package:\n\
         | Package | symfony/http-foundation |\n\
         | CVE | CVE-2026-12345 |\n\
         Script @composer audit handling the deps:audit event returned with error code 1\n",
    )
    .unwrap();

    let unchanged_run = "reclass-run-unchanged";
    seed_run(&db, unchanged_run, &repo_s);
    db.insert_gate(&GateInsert {
        run_id: unchanged_run,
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
        failure_class: Some("other"),
        failure_sig: Some("something completely unclassifiable"),
    })
    .unwrap();
    let unchanged_dir = data.join("runs").join(unchanged_run).join("gates");
    fs::create_dir_all(&unchanged_dir).unwrap();
    fs::write(
        unchanged_dir.join("1-1.log"),
        "something completely unclassifiable\n",
    )
    .unwrap();

    let first = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let fv: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(fv["gates_classified"].as_u64(), Some(1), "first sync: {fv}");

    let stored: String = db
        .conn()
        .query_row(
            "SELECT failure_class FROM gates WHERE run_id = ?1",
            [run_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, "deps");

    let second = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(
        second.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&second.stderr)
    );
    let sv: Value = serde_json::from_slice(&second.stdout).unwrap();
    assert_eq!(
        sv["gates_classified"].as_u64(),
        Some(0),
        "second sync should be idempotent: {sv}"
    );
}

#[test]
fn cross_repo_gate_class_scar_carries_evidence_refs() {
    let fx = Fixture::new("learn-cross-repo-refs");
    let repo_a = fx.path().canonicalize().unwrap();
    let repo_a_s = repo_a.to_string_lossy().to_string();
    let tmp_b = tempfile::TempDir::new().unwrap();
    let repo_b = tmp_b.path().canonicalize().unwrap();
    fs::create_dir_all(repo_b.join("docs/features/001-b")).unwrap();
    let repo_b_s = repo_b.to_string_lossy().to_string();
    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();

    let mut expected_runs = Vec::new();
    for (repo, prefix) in [(&repo_a_s, "xr-a"), (&repo_b_s, "xr-b")] {
        for i in 0..3 {
            let run = format!("{prefix}-{i}");
            seed_run(&db, &run, repo);
            red_gate(&db, &run, "deps");
            expected_runs.push(run);
        }
    }

    let out = learn(&fx, &["--all-repos", "--no-sync", "--json"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let scar = v["scars"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"].as_str() == Some("gate_red_rate:factory:class:deps"))
        .unwrap_or_else(|| panic!("expected cross-repo class:deps scar, got: {v}"));
    let refs: Vec<String> = scar["evidence_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    assert!(!refs.is_empty(), "expected non-empty evidence_refs");
    expected_runs.sort();
    let mut sorted_refs = refs;
    sorted_refs.sort();
    assert_eq!(sorted_refs, expected_runs);
}

#[test]
fn learn_sync_deduplicates_colliding_retro_steps() {
    let fx = Fixture::new("learn-retro-dedup");
    let repo = fx.path().canonicalize().unwrap();
    let repo_s = repo.to_string_lossy().to_string();

    let features_dir = repo.join("docs/features");
    if features_dir.exists() {
        fs::remove_dir_all(&features_dir).unwrap();
    }
    let feat = features_dir.join("001-dedup");
    fs::create_dir_all(&feat).unwrap();
    fs::write(
        feat.join("retro.md"),
        "# Retro\n\n\
         ## Cost vs catch\n\n\
         | Step | Cost | Caught | Verdict |\n\
         |---|---|---|---|\n\
         | Polish — second opinion fallback | 1m | nothing | keep |\n\
         | Polish — second opinion | 4m | 2 real bugs | tune · prompt too noisy |\n",
    )
    .unwrap();

    let out = learn(&fx, &["sync", "--repo", repo.to_str().unwrap(), "--json"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["errors"], serde_json::json!([]), "sync output: {v}");
    assert_eq!(v["retro_steps"].as_u64(), Some(1), "sync output: {v}");

    let db = Db::open(&data_dir(&fx).join("factory.db")).unwrap();
    let verdict: String = db
        .conn()
        .query_row(
            "SELECT verdict FROM retro_steps WHERE repo = ?1 AND feature = '001' AND step = 'polish_second_opinion'",
            [&repo_s],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(verdict, "tune");
}
