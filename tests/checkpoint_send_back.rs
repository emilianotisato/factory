#[path = "harness/mod.rs"]
mod harness;

#[path = "common/passage.rs"]
mod passage;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

use factory::evidence::rotate_stale_evidence;
use harness::Fixture;
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_factory");
const FEATURE_DIR: &str = "docs/features/001-fixture";
fn prd_code(n: u32) -> String {
    format!("{}-{n:03}", "PRD")
}

fn checkpoint_prompt(n: u32) -> String {
    format!(
        "Run checkpoint {n} of {} as the appended system prompt says. Return the STATUS block.",
        prd_code(1)
    )
}

fn row_key(n: u32) -> String {
    format!("FR-{n}")
}

fn cp_dir(n: u32) -> String {
    format!("cp-{n}")
}

fn sent_back_dir(n: u32, k: u32) -> String {
    format!("cp-{n}.sent-back-{k}")
}

fn factory(fx: &Fixture, args: &[&str]) -> Output {
    fx.command(BIN).args(args).output().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn data_dir(fx: &Fixture) -> PathBuf {
    PathBuf::from(&fx.env()["FACTORY_DATA_DIR"])
}

fn only_run_dir(fx: &Fixture) -> PathBuf {
    let mut v: Vec<PathBuf> = fs::read_dir(data_dir(fx).join("runs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    v.sort();
    assert_eq!(v.len(), 1, "{v:?}");
    v[0].clone()
}

fn state(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("state.json")).unwrap()).unwrap()
}

fn driver_log(dir: &Path) -> String {
    fs::read_to_string(dir.join("driver.log")).unwrap_or_default()
}

fn wait_phase(_fx: &Fixture, dir: &Path, phase: &str, secs: u64) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while state(dir)["phase"] != phase {
        if Instant::now() >= deadline {
            panic!("timed out waiting for phase {phase}\n{}", driver_log(dir));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn start(fx: &Fixture) -> PathBuf {
    let out = factory(fx, &["run", "001"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    only_run_dir(fx)
}

fn done() -> Value {
    json!({"outcome": "done"})
}

fn pack_of(call: &Value) -> (String, String) {
    let argv: Vec<&str> = call["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let i = argv
        .iter()
        .position(|a| *a == "--append-system-prompt-file")
        .unwrap();
    let path = PathBuf::from(argv[i + 1]);
    (
        path.file_name().unwrap().to_str().unwrap().to_string(),
        fs::read_to_string(&path).unwrap(),
    )
}

fn qa_plan(fx: &Fixture, table: &[&str], named: &str) {
    let p = fx.path().join(FEATURE_DIR).join("prd.md");
    let text = fs::read_to_string(&p).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.starts_with("| FR |")).unwrap();
    let end = start
        + lines[start..]
            .iter()
            .take_while(|l| l.starts_with('|'))
            .count();
    let mut out: Vec<&str> = lines[..start].to_vec();
    out.extend(table);
    out.extend(&lines[end..]);
    fs::write(&p, out.join("\n") + "\n").unwrap();
    let first_row = row_key(1);
    let prove_needle = format!("the {first_row} row.");
    for n in 1..=2 {
        let s = fx.slice_path(n);
        let text = fs::read_to_string(&s).unwrap();
        assert!(text.contains(&prove_needle), "{}", s.display());
        fs::write(&s, text.replace(&prove_needle, named)).unwrap();
    }
    fx.git(&["add", "-A"]);
    fx.git(&["commit", "-q", "-m", "chore: the QA plan"]);
}

fn rows_table(rows: &[(u32, &str)]) -> Vec<String> {
    let mut t = vec![
        "| FR | Proof on the real surface | Evidence | Human? |".into(),
        "|---|---|---|---|".into(),
    ];
    for (i, (row_n, human)) in rows.iter().enumerate() {
        let fr = row_key(*row_n);
        t.push(format!(
            "| {fr} | run step {i} in the fixture | transcript | {human} |"
        ));
    }
    t
}

#[test]
fn checkpoint_send_back_tells_respawn_why_and_rotates_stale_evidence() {
    let fx = Fixture::new("send-back-pack");
    fx.chain();
    let row_a = row_key(1);
    let row_b = row_key(2);
    let cp_one = cp_dir(1);
    let table = rows_table(&[(1, "no"), (2, "no")]);
    qa_plan(
        &fx,
        &table.iter().map(String::as_str).collect::<Vec<_>>(),
        &format!("the {row_a} and {row_b} rows."),
    );
    let mut ev_second = serde_json::Map::new();
    ev_second.insert(row_b.clone(), json!("absent"));
    let mut ev_both = serde_json::Map::new();
    ev_both.insert(row_a.clone(), json!("absent"));
    fx.write_plan(&[
        done(),
        done(),
        json!({"outcome": "checkpoint", "covers": [1], "evidence": Value::Object(ev_second)}),
        json!({"outcome": "checkpoint", "covers": [1, 2], "evidence": Value::Object(ev_both)}),
    ]);
    let dir = start(&fx);
    wait_phase(&fx, &dir, "waiting-owner", 90);

    let evidence = dir.join("evidence");
    assert!(
        evidence
            .join(format!("{}/{}", sent_back_dir(1, 1), row_a))
            .join("proof.txt")
            .is_file()
    );
    assert!(!evidence.join(format!("{cp_one}/{row_a}")).exists());

    let calls: Vec<Value> = fx.calls().to_vec();
    let cp_calls: Vec<_> = calls
        .iter()
        .filter(|c| c["prompt"] == checkpoint_prompt(1))
        .collect();
    assert_eq!(cp_calls.len(), 2, "{calls:?}");
    let (_, pack0) = pack_of(cp_calls[0]);
    assert!(!pack0.contains("# Sent back"), "{pack0}");
    let (_, pack) = pack_of(cp_calls[1]);
    assert!(pack.contains("# Sent back"), "{pack}");
    assert!(pack.contains("Missing slices: 02"), "{pack}");
    assert!(
        pack.contains("re-drive and save fresh evidence for EVERY row of checkpoint 1"),
        "{pack}"
    );

    let text = driver_log(&dir);
    let no_ev = format!("no evidence for {row_a}");
    assert!(
        text.contains(&format!("left {no_ev}")) || text.contains(&no_ev),
        "{text}"
    );
    assert_eq!(fx.log_of("block").len(), 1);

    fs::create_dir_all(evidence.join(format!("{cp_one}/{row_a}"))).unwrap();
    fs::write(
        evidence.join(format!("{cp_one}/{row_a}/proof.txt")),
        "fresh",
    )
    .unwrap();
    let second = rotate_stale_evidence(&evidence, 1).unwrap().unwrap();
    assert_eq!(second, evidence.join(sent_back_dir(1, 2)));

    let skills = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skills");
    passage::assert_unique_passage(
        "prd",
        &fs::read_to_string(skills.join("prd/SKILL.md")).unwrap(),
        "verify external platform behavior",
    );
    passage::assert_unique_passage(
        "slice",
        &fs::read_to_string(skills.join("slice/SKILL.md")).unwrap(),
        "verify external CLI flags against the live binary",
    );
    passage::assert_unique_passage(
        "polish",
        &fs::read_to_string(skills.join("polish/SKILL.md")).unwrap(),
        "never invoke third-party CLIs or lazy shims not under review",
    );
}

fn proof_table(rows: &[(u32, &str, &str)]) -> Vec<String> {
    let mut t = vec![
        "| FR | Proof | Evidence | Human? |".into(),
        "|---|---|---|---|".into(),
    ];
    for (row_n, proof, human) in rows {
        let key = row_key(*row_n);
        t.push(format!("| {key} | {proof} | transcript | {human} |"));
    }
    t
}

fn events_of_kind(dir: &Path, kind: &str) -> Vec<Value> {
    fs::read_to_string(dir.join("events.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect(l))
        .filter(|e| e["kind"] == kind)
        .collect()
}

fn wait_until(dir: &Path, what: &str, secs: u64, mut ok: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while !ok() {
        if Instant::now() >= deadline {
            panic!("timed out waiting for {what}\n{}", driver_log(dir));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn pid_alive(pid: u32) -> bool {
    // SAFETY: kill(pid, 0) only probes process existence.
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

fn commit_file(fx: &Fixture, rel: &str, content: &str) {
    let path = fx.path().join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, content).unwrap();
    fx.git(&["add", rel]);
    fx.git(&["commit", "-q", "-m", "test: add fixture test file"]);
}

fn wait_waiting_owner(dir: &Path, secs: u64) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        let phase = state(dir)["phase"].as_str().unwrap_or("").to_string();
        if phase == "waiting-owner" {
            return;
        }
        assert_ne!(
            phase,
            "finished",
            "expected waiting-owner block, but run finished:\n{}",
            driver_log(dir)
        );
        if Instant::now() >= deadline {
            panic!("timed out waiting for waiting-owner\n{}", driver_log(dir));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn cp_calls(fx: &Fixture) -> Vec<Value> {
    fx.calls()
        .into_iter()
        .filter(|c| c["prompt"] == checkpoint_prompt(1))
        .collect()
}

#[test]
fn a_missing_named_test_blocks_and_a_present_one_closes() {
    let row_a = row_key(1);
    let row_b = row_key(2);
    let row_c = row_key(3);
    let row_d = row_key(4);
    let sentence = "a stored credential never appears in a response or a log line";

    // 1. Prose run-rows, apostrophes, and non-run rows all reach CheckpointDone.
    {
        let fx = Fixture::new("named-test-prose-and-non-run");
        fx.chain();
        let table = proof_table(&[
            (
                1,
                "`run` — Postgres CHECK constraints; `ClientMerge` moves notes",
                "no",
            ),
            (2, "run inspect the worker's notes", "no"),
            (3, "browser: check PendingTrayTimingTest", "no"),
            (4, "run check mobile tray layout", "yes"),
        ]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a}, {row_b}, {row_c} and {row_d} rows."),
        );
        fx.write_plan(&[
            done(),
            done(),
            json!({"outcome": "checkpoint"}),
            done(),
            json!({"outcome": "checkpoint"}),
        ]);
        let dir = start(&fx);
        wait_phase(&fx, &dir, "finished", 90);
        assert!(
            events_of_kind(&dir, "checkpoint_done")
                .iter()
                .any(|e| e["n"] == 1),
            "{}",
            driver_log(&dir)
        );
        assert!(fx.log_of("block").is_empty(), "{:?}", fx.log_of("block"));
    }

    // 2. Quoted sentence blocks on the first miss (no send-back) and closes when a test file contains it.
    {
        let fx = Fixture::new("named-test-quoted-miss");
        fx.chain();
        let proof = format!("run the test \"{sentence}\"");
        let table = proof_table(&[(1, &proof, "no")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        fx.write_plan(&[done(), done(), json!({"outcome": "checkpoint"})]);
        let dir = start(&fx);
        wait_waiting_owner(&dir, 90);

        assert_eq!(cp_calls(&fx).len(), 1, "must block without send-back");
        assert!(events_of_kind(&dir, "checkpoint_done").is_empty());
        assert!(!driver_log(&dir).contains("sent back once"));
        let blocks = fx.log_of("block");
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        let body = blocks[0]["body"].as_str().unwrap();
        let lane_text = factory::paths::home_to_tilde(
            cp_calls(&fx)[0]["cwd"].as_str().unwrap(),
            &factory::paths::home(),
        );
        assert!(
            body.contains(&format!("`{row_a}` (`{sentence}`)")),
            "{body}"
        );
        assert!(body.contains("lane"), "{body}");
        assert!(body.contains(&lane_text), "{body}");
        assert!(
            !body.contains("fresh checkpoint is handed the slices"),
            "{body}"
        );
        assert!(body.contains("**Recommended:** 1"), "{body}");
    }
    {
        let fx = Fixture::new("named-test-quoted-hit");
        fx.chain();
        commit_file(
            &fx,
            "tests/credentials.test.ts",
            "it('a stored credential\n  never appears in a response or a log line', () => {})\n",
        );
        let proof = format!("run the test \"{sentence}\"");
        let table = proof_table(&[(1, &proof, "no")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        fx.write_plan(&[
            done(),
            done(),
            json!({"outcome": "checkpoint"}),
            done(),
            json!({"outcome": "checkpoint"}),
        ]);
        let dir = start(&fx);
        wait_phase(&fx, &dir, "finished", 90);
        assert!(
            events_of_kind(&dir, "checkpoint_done")
                .iter()
                .any(|e| e["n"] == 1),
            "{}",
            driver_log(&dir)
        );
        assert!(fx.log_of("block").is_empty());
    }

    // 3. Identifier blocks when absent and closes when tests/Feature/PendingTrayTimingTest.php contains it.
    {
        let fx = Fixture::new("named-test-ident-miss");
        fx.chain();
        let table = proof_table(&[(1, "run PendingTrayTimingTest", "no")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        fx.write_plan(&[done(), done(), json!({"outcome": "checkpoint"})]);
        let dir = start(&fx);
        wait_waiting_owner(&dir, 90);

        assert_eq!(cp_calls(&fx).len(), 1, "must block without send-back");
        assert!(events_of_kind(&dir, "checkpoint_done").is_empty());
        let blocks = fx.log_of("block");
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        let body = blocks[0]["body"].as_str().unwrap();
        let lane_text = factory::paths::home_to_tilde(
            cp_calls(&fx)[0]["cwd"].as_str().unwrap(),
            &factory::paths::home(),
        );
        assert!(
            body.contains(&format!("`{row_a}` (`PendingTrayTimingTest`)")),
            "{body}"
        );
        assert!(body.contains("lane"), "{body}");
        assert!(body.contains(&lane_text), "{body}");
        assert!(
            !body.contains("fresh checkpoint is handed the slices"),
            "{body}"
        );
    }
    {
        let fx = Fixture::new("named-test-ident-hit");
        fx.chain();
        let table = proof_table(&[(1, "run PendingTrayTimingTest", "no")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        fx.write_plan(&[
            done(),
            done(),
            json!({
                "outcome": "checkpoint",
                "wait_sh": "mkdir -p tests/Feature && printf '<?php\\nclass PendingTrayTimingTest {}\\n' > tests/Feature/PendingTrayTimingTest.php"
            }),
            done(),
            json!({"outcome": "checkpoint"}),
        ]);
        let dir = start(&fx);
        wait_phase(&fx, &dir, "finished", 90);
        assert!(
            events_of_kind(&dir, "checkpoint_done")
                .iter()
                .any(|e| e["n"] == 1),
            "{}",
            driver_log(&dir)
        );
        assert!(fx.log_of("block").is_empty());
    }

    // 4. Empty evidence directory still takes send-back when the named token exists.
    {
        let fx = Fixture::new("named-test-empty-evidence");
        fx.chain();
        commit_file(
            &fx,
            "tests/Feature/PendingTrayTimingTest.php",
            "<?php\nclass PendingTrayTimingTest {}\n",
        );
        let table = proof_table(&[(1, "run PendingTrayTimingTest", "no")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        let mut ev_empty = serde_json::Map::new();
        ev_empty.insert(row_a.clone(), json!("empty"));
        fx.write_plan(&[
            done(),
            done(),
            json!({"outcome": "checkpoint", "evidence": Value::Object(ev_empty)}),
            json!({"outcome": "checkpoint"}),
            done(),
            json!({"outcome": "checkpoint"}),
        ]);
        let dir = start(&fx);
        wait_phase(&fx, &dir, "finished", 90);

        assert_eq!(
            cp_calls(&fx).len(),
            2,
            "must send back once on empty evidence"
        );
        let log = driver_log(&dir);
        assert!(
            log.contains(&format!("with no evidence for {row_a}")),
            "{log}"
        );
        assert!(fx.log_of("block").is_empty());
        assert!(
            events_of_kind(&dir, "checkpoint_done")
                .iter()
                .any(|e| e["n"] == 1)
        );
    }

    // 5. Resume whose orphan record cites a missing token does not land and blocks walking main repo.
    {
        let fx = Fixture::new("named-test-resume-miss");
        fx.chain();
        let table = proof_table(&[(1, "run PendingTrayTimingTest", "no")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        fx.write_plan(&[
            done(),
            done(),
            json!({
                "outcome": "checkpoint",
                "delay_ms": 3000,
                "wait_sh": "mkdir -p tests/Feature && printf '<?php\\nclass PendingTrayTimingTest {}\\n' > tests/Feature/PendingTrayTimingTest.php"
            }),
            done(),
            json!({"outcome": "checkpoint"}),
        ]);
        let dir = start(&fx);
        let driver = state(&dir)["pid"].as_u64().unwrap() as u32;
        wait_until(&dir, "checkpoint worker spawn", 30, || {
            fx.calls().len() == 3 && !events_of_kind(&dir, "checkpoint_spawned").is_empty()
        });
        // SAFETY: SIGKILL stops the test's own detached driver so its checkpoint worker runs as an orphan.
        assert_eq!(unsafe { libc::kill(driver as i32, libc::SIGKILL) }, 0);
        wait_until(&dir, "driver death", 5, || !pid_alive(driver));
        wait_until(&dir, "orphan checkpoint record", 20, || {
            !fx.log_of("checkpoint").is_empty()
        });

        let out = factory(&fx, &["run", "001"]);
        assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
        wait_waiting_owner(&dir, 90);

        assert!(
            events_of_kind(&dir, "checkpoint_done").is_empty(),
            "orphan record with missing test must not land"
        );
        assert!(
            !fx.git(&["log", "--format=%s"])
                .lines()
                .any(|s| s == "docs(001): checkpoint 1"),
            "orphan commit must not land"
        );
        assert_eq!(
            cp_calls(&fx).len(),
            1,
            "resume must block without spawning a second checkpoint worker"
        );
        let blocks = fx.log_of("block");
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        let body = blocks[0]["body"].as_str().unwrap();
        let repo_text = factory::paths::home_to_tilde(
            &fx.path().display().to_string(),
            &factory::paths::home(),
        );
        let log = driver_log(&dir);
        assert!(log.contains("named a missing test"), "{log}");
        assert!(!log.contains("the checkpoint runs again"), "{log}");
        let workers = state(&dir)["workers"].as_array().unwrap().clone();
        let cp_worker = workers
            .iter()
            .find(|w| w["role"] == "checkpoint" && w["checkpoint"] == 1)
            .expect("checkpoint worker in state.json");
        assert_eq!(cp_worker["outcome"], "blocked", "{cp_worker:?}");
        assert!(
            body.contains(&format!("`{row_a}` (`PendingTrayTimingTest`)")),
            "{body}"
        );
        assert!(body.contains("main repo"), "{body}");
        assert!(body.contains(&repo_text), "{body}");
        assert!(
            !body.contains("fresh checkpoint is handed the slices"),
            "{body}"
        );

        let run_id = dir.file_name().unwrap().to_str().unwrap();
        let run = factory::run::Run::open(&data_dir(&fx), run_id).unwrap();
        let docs = factory::docs::Docs::open(fx.path()).unwrap();
        let board = docs.status("001").unwrap();
        assert!(!factory::checkpoint::orphan_record_holds(&run, &board, 1).unwrap());
        assert_eq!(
            fx.log_of("block").len(),
            1,
            "re-checking orphan_record_holds must not duplicate the open block"
        );
    }

    // 6. A Human? = yes run row naming a missing test blocks on the first miss.
    {
        let fx = Fixture::new("named-test-human-miss");
        fx.chain();
        let table = proof_table(&[(1, "run PendingTrayTimingTest", "yes")]);
        qa_plan(
            &fx,
            &table.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("the {row_a} row."),
        );
        fx.write_plan(&[done(), done(), json!({"outcome": "checkpoint"})]);
        let dir = start(&fx);
        wait_waiting_owner(&dir, 90);

        assert_eq!(cp_calls(&fx).len(), 1, "must block without send-back");
        assert!(events_of_kind(&dir, "checkpoint_done").is_empty());
        let blocks = fx.log_of("block");
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        let body = blocks[0]["body"].as_str().unwrap();
        assert!(
            body.contains(&format!("`{row_a}` (`PendingTrayTimingTest`)")),
            "{body}"
        );
    }
}

#[test]
fn template_proof_header_blocks_on_missing_named_test() {
    let fx = Fixture::new("named-test-template-header");
    fx.chain();
    let row_a = row_key(1);
    let row = format!("| {row_a} | run PendingTrayTimingTest | transcript | no |");
    let table = [
        "| FR | Proof on the real surface | Evidence | Human? |",
        "|---|---|---|---|",
        row.as_str(),
    ];
    qa_plan(&fx, &table, &format!("the {row_a} row."));
    fx.write_plan(&[done(), done(), json!({"outcome": "checkpoint"})]);
    let dir = start(&fx);
    wait_waiting_owner(&dir, 90);

    assert_eq!(cp_calls(&fx).len(), 1, "must block without send-back");
    assert!(events_of_kind(&dir, "checkpoint_done").is_empty());
    let blocks = fx.log_of("block");
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    let body = blocks[0]["body"].as_str().unwrap();
    assert!(
        body.contains(&format!("`{row_a}` (`PendingTrayTimingTest`)")),
        "{body}"
    );
}
