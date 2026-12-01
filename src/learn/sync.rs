use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::db::{Db, GateRow, LogEntryRow, RetroStepRow};
use crate::docs::board::{self, read_regular_capped};
use crate::docs::log::{self, Entry, Kind};
use crate::docs::{Docs, project};
use crate::error::io;
use crate::metrics;
use crate::paths;
use crate::provider::Provider;
use crate::run::{GateCmds, Run};
use crate::stream;
use crate::worker;
use crate::{Result, retro};

const MAX_FILE: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncError {
    pub repo: String,
    pub feature: Option<String>,
    pub step: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncSummary {
    pub repos: u64,
    pub log_entries: u64,
    pub retro_steps: u64,
    pub gates_classified: u64,
    pub cursor_repaired: u64,
    pub cursor_skipped: u64,
    pub errors: Vec<SyncError>,
}

pub fn sync(
    db: &Db,
    data_dir: &Path,
    repo_filter: Option<&Path>,
    cwd: &Path,
) -> Result<SyncSummary> {
    let mut summary = SyncSummary {
        repos: 0,
        log_entries: 0,
        retro_steps: 0,
        gates_classified: 0,
        cursor_repaired: 0,
        cursor_skipped: 0,
        errors: Vec::new(),
    };
    let repos = target_repos(db, repo_filter, cwd)?;
    summary.repos = repos.len() as u64;
    for repo in repos {
        let repo_s = repo.to_string_lossy();
        sync_repo(db, data_dir, &repo, &repo_s, &mut summary);
    }
    Ok(summary)
}

fn push_error(
    summary: &mut SyncSummary,
    repo: &str,
    feature: Option<String>,
    step: &str,
    message: String,
) {
    summary.errors.push(SyncError {
        repo: repo.to_string(),
        feature,
        step: step.to_string(),
        message,
    });
}

fn sync_repo(db: &Db, data_dir: &Path, repo: &Path, repo_s: &str, summary: &mut SyncSummary) {
    for (subdir, _) in [
        (repo.join("docs/features"), "features"),
        (repo.join("docs/archive"), "archive"),
    ] {
        let Ok(rd) = fs::read_dir(&subdir) else {
            continue;
        };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for ent in entries {
            let Ok(meta) = ent.metadata() else {
                continue;
            };
            if !meta.is_dir() || meta.file_type().is_symlink() {
                continue;
            }
            let name = ent.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some((n, _)) = board::folder_name(name) else {
                continue;
            };
            let feature = format!("{n:03}");
            let dir = ent.path();
            match sync_feature_log(db, repo_s, &feature, &dir) {
                Ok(logs) => summary.log_entries += logs as u64,
                Err(e) => push_error(summary, repo_s, Some(feature.clone()), "log", e.to_string()),
            }
            match sync_feature_retro(db, repo_s, &feature, &dir) {
                Ok(steps) => summary.retro_steps += steps as u64,
                Err(e) => push_error(summary, repo_s, Some(feature), "retro", e.to_string()),
            }
        }
    }
    match backfill_red_gates(db, data_dir, repo, repo_s) {
        Ok(n) => summary.gates_classified += n as u64,
        Err(e) => push_error(summary, repo_s, None, "gates", e.to_string()),
    }
    repair_cursor_runs(db, data_dir, repo_s, summary);
}

pub fn sync_feature_log(db: &Db, repo: &str, feature: &str, dir: &Path) -> Result<usize> {
    let (lines, _) = log::numbered(dir)?;
    let rows: Vec<LogEntryRow> = lines
        .into_iter()
        .map(|(line, e)| entry_row(repo, feature, line, &e))
        .collect();
    let n = rows.len();
    db.replace_feature_log_entries(repo, feature, &rows)?;
    Ok(n)
}

fn entry_row(repo: &str, feature: &str, line: usize, e: &Entry) -> LogEntryRow {
    let entry_id = e.id.clone().unwrap_or_else(|| {
        if let Some(ref id) = e.reference {
            format!("{}:{id}:{line}", kind_name(e.kind))
        } else {
            format!("{}:{line}", kind_name(e.kind))
        }
    });
    LogEntryRow {
        repo: repo.to_string(),
        feature: feature.to_string(),
        entry_id,
        kind: kind_name(e.kind).to_string(),
        ts: e.ts.clone(),
        slice: e.slice.map(i64::from),
        phase: e.phase.clone(),
        flag: e.flag.map(|f| format!("{f:?}").to_lowercase()),
        ref_id: e.reference.clone(),
        verdict: e.verdict.map(|v| format!("{v:?}").to_lowercase()),
        title: e.title.clone(),
        body: e.body.clone(),
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Decision => "decision",
        Kind::Block => "block",
        Kind::Answer => "answer",
        Kind::Checkpoint => "checkpoint",
        Kind::Ask => "ask",
        Kind::Review => "review",
        Kind::Note => "note",
    }
}

pub fn sync_feature_retro(db: &Db, repo: &str, feature: &str, dir: &Path) -> Result<usize> {
    let path = dir.join("retro.md");
    let Some(text) = read_regular_capped(&path, MAX_FILE) else {
        db.replace_feature_retro_steps(repo, feature, &[])?;
        return Ok(0);
    };
    let rows = parse_retro_steps(repo, feature, &text);
    let n = rows.len();
    db.replace_feature_retro_steps(repo, feature, &rows)?;
    Ok(n)
}

fn parse_retro_steps(repo: &str, feature: &str, text: &str) -> Vec<RetroStepRow> {
    let text = strip_numbers_block(text);
    let Some(section) = section_after(&text, "## Cost vs catch") else {
        return Vec::new();
    };
    let mut out: Vec<RetroStepRow> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for line in section.lines() {
        let line = line.trim();
        if !line.starts_with('|') || line.starts_with("|---") {
            continue;
        }
        let cols: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cols.len() < 4 {
            continue;
        }
        let step_raw = cols[0];
        if step_raw.eq_ignore_ascii_case("step") {
            continue;
        }
        let step = normalize_step(step_raw);
        let verdict = normalize_verdict(cols[3]);
        let row = RetroStepRow {
            repo: repo.to_string(),
            feature: feature.to_string(),
            step: step.clone(),
            verdict,
            cost: cols[1].to_string(),
            caught: cols[2].to_string(),
        };
        if let Some(&idx) = seen.get(&step) {
            if verdict_rank(&row.verdict) > verdict_rank(&out[idx].verdict) {
                out[idx] = row;
            }
        } else {
            seen.insert(step, out.len());
            out.push(row);
        }
    }
    out
}

fn verdict_rank(verdict: &str) -> u8 {
    match verdict {
        "cut" => 3,
        "tune" => 2,
        "keep" => 1,
        _ => 0,
    }
}

fn strip_numbers_block(text: &str) -> String {
    let mut out = text.to_string();
    while let Some(start) = out.find(retro::OPEN) {
        let Some(rel) = out[start..].find(retro::CLOSE) else {
            break;
        };
        let end = start + rel + retro::CLOSE.len();
        out.replace_range(start..end, "");
    }
    out
}

fn section_after<'a>(text: &'a str, heading: &str) -> Option<&'a str> {
    let start = text.find(heading)? + heading.len();
    let rest = &text[start..];
    let stop = rest.find("\n## ").map(|i| i + 1).unwrap_or(rest.len());
    Some(&rest[..stop])
}

fn normalize_step(raw: &str) -> String {
    let t = raw.trim();
    let lower = t.to_lowercase();
    if lower.starts_with("inner loop") {
        return "inner_loop".into();
    }
    if lower.starts_with("checkpoints") {
        return "checkpoint_gate".into();
    }
    if lower.starts_with("prove") {
        return "prove".into();
    }
    if lower.contains("polish") && lower.contains("local") {
        return "polish_local".into();
    }
    if lower.contains("polish") && lower.contains("security") {
        return "polish_security".into();
    }
    if lower.contains("polish") && lower.contains("ux") {
        return "polish_ux".into();
    }
    if lower.contains("polish") && lower.contains("second opinion") {
        return "polish_second_opinion".into();
    }
    if lower == "prune" {
        return "prune".into();
    }
    t.to_lowercase()
}

fn normalize_verdict(col: &str) -> String {
    let word = col
        .trim()
        .split(|c: char| c.is_whitespace() || c == '·')
        .find(|w| !w.is_empty())
        .unwrap_or("")
        .to_lowercase();
    match word.as_str() {
        "keep" => "keep".into(),
        "tune" => "tune".into(),
        "cut" => "cut".into(),
        _ => "other".into(),
    }
}

fn backfill_red_gates(db: &Db, data_dir: &Path, repo: &Path, repo_s: &str) -> Result<usize> {
    let gates = unclassified_red_gates(db, repo_s)?;
    if gates.is_empty() {
        return Ok(0);
    }
    let patterns = project::load(repo)
        .ok()
        .flatten()
        .map(|p| p.failure_patterns())
        .unwrap_or_default();
    let mut n = 0;
    for g in gates {
        let Some(cp) = g.checkpoint else { continue };
        let Some(att) = g.attempt else { continue };
        let log_path = data_dir
            .join("runs")
            .join(&g.run_id)
            .join("gates")
            .join(format!("{cp}-{att}.log"));
        let bytes = read_capped_bytes(&log_path)?;
        if bytes.is_empty() {
            continue;
        }
        let (class, sig) = crate::learn::classify::classify_gate_failure(&bytes, &patterns, false);
        if g.failure_class.as_deref() == Some(class.as_str())
            && g.failure_sig.as_deref() == Some(sig.as_str())
        {
            continue;
        }
        db.update_gate_failure(g.id, &class, &sig)?;
        n += 1;
    }
    Ok(n)
}

fn read_capped_bytes(path: &Path) -> Result<Vec<u8>> {
    if !fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file()) {
        return Ok(Vec::new());
    }
    let file = fs::File::open(path).map_err(io(format!("open {}", path.display())))?;
    let mut buf = Vec::new();
    file.take(MAX_FILE)
        .read_to_end(&mut buf)
        .map_err(io(format!("read {}", path.display())))?;
    Ok(buf)
}

fn unclassified_red_gates(db: &Db, repo: &str) -> Result<Vec<GateRow>> {
    let mut stmt = db.conn().prepare(
        "SELECT g.id, g.run_id, g.source, g.kind, g.cmd, g.red, g.minutes, g.at, g.worker_id,
                g.cached, g.checkpoint, g.attempt, g.failure_class, g.failure_sig
         FROM gates g
         JOIN runs r ON r.id = g.run_id
         WHERE r.repo = ?1
           AND g.source = 'driver'
           AND g.red = 1
           AND (g.failure_class IS NULL OR g.failure_class = 'other')
           AND g.checkpoint IS NOT NULL
           AND g.attempt IS NOT NULL",
    )?;
    let rows = stmt.query_map([repo], |r| {
        Ok(GateRow {
            id: r.get(0)?,
            run_id: r.get(1)?,
            source: r.get(2)?,
            kind: r.get(3)?,
            cmd: r.get(4)?,
            red: r.get::<_, i64>(5)? != 0,
            minutes: r.get(6)?,
            at: r.get(7)?,
            worker_id: r.get(8)?,
            cached: r.get::<_, i64>(9)? != 0,
            checkpoint: r.get::<_, Option<i64>>(10)?.map(|n| n as u32),
            attempt: r.get::<_, Option<i64>>(11)?.map(|n| n as u32),
            failure_class: r.get(12)?,
            failure_sig: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}

fn repair_cursor_runs(db: &Db, data_dir: &Path, repo_s: &str, summary: &mut SyncSummary) {
    let runs = match cursor_broken_runs(db, repo_s) {
        Ok(runs) => runs,
        Err(e) => {
            push_error(summary, repo_s, None, "cursor", e.to_string());
            return;
        }
    };
    for (run_id, feature) in runs {
        match repair_one_cursor_run(db, data_dir, repo_s, &run_id) {
            Ok(true) => summary.cursor_repaired += 1,
            Ok(false) => summary.cursor_skipped += 1,
            Err(e) => {
                summary.cursor_skipped += 1;
                push_error(
                    summary,
                    repo_s,
                    (!feature.is_empty()).then_some(feature),
                    "cursor",
                    format!("run {run_id}: {e}"),
                );
            }
        }
    }
}

fn cursor_broken_runs(db: &Db, repo_s: &str) -> Result<Vec<(String, String)>> {
    let mut stmt = db.conn().prepare(
        "SELECT DISTINCT r.id, r.feature FROM runs r
         JOIN tool_calls t ON t.run_id = r.id
         WHERE r.repo = ?1
           AND r.phase IN ('finished', 'stopped', 'failed')
           AND t.tool = 'CompletedAtMs'
         ORDER BY r.id",
    )?;
    let rows = stmt.query_map([repo_s], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}

fn repair_one_cursor_run(db: &Db, data_dir: &Path, repo_s: &str, run_id: &str) -> Result<bool> {
    let workers = db.workers(run_id)?;
    let ended_cursor: Vec<_> = workers
        .iter()
        .filter(|w| w.ended_at.is_some() && w.provider.as_deref() == Some("cursor"))
        .collect();
    if ended_cursor.is_empty() {
        return Ok(false);
    }
    let run_dir = data_dir.join("runs").join(run_id);
    for w in &ended_cursor {
        let sid = w.session_id.as_deref().unwrap_or("");
        let path = worker::stream_path(&run_dir, sid);
        let meta = fs::symlink_metadata(&path);
        if !meta.is_ok_and(|m| m.file_type().is_file()) {
            return Ok(false);
        }
    }
    let repo = PathBuf::from(repo_s);
    let gate = Docs::open(&repo).ok().and_then(|d| {
        let gate = d.gate().ok()?;
        let inner = d.gate_inner().ok().filter(|s| !s.is_empty());
        Some(GateCmds { gate, inner })
    });
    let mut cursor_workers: Vec<_> = ended_cursor;
    cursor_workers.sort_by(|a, b| (&a.ended_at, a.id).cmp(&(&b.ended_at, b.id)));

    let mut parsed = Vec::with_capacity(cursor_workers.len());
    for w in cursor_workers {
        let sid = w.session_id.as_deref().unwrap_or("");
        let text = fs::read_to_string(worker::stream_path(&run_dir, sid))
            .map_err(io(format!("read cursor stream for worker {}", w.id)))?;
        let summary = stream::parse_for(Provider::Cursor, &text).1;
        parsed.push((w.id, summary));
    }

    let mut seen_run: HashSet<String> = db
        .conn()
        .prepare(
            "SELECT DISTINCT t.target_hash FROM tool_calls t
             JOIN workers w ON w.id = t.worker_id
             WHERE t.run_id = ?1 AND COALESCE(w.provider, 'claude') != 'cursor'",
        )?
        .query_map([run_id], |r| r.get(0))?
        .collect::<std::result::Result<HashSet<_>, _>>()?;

    let tx = db.conn().unchecked_transaction()?;
    for (worker_id, summary) in &parsed {
        db.delete_worker_tool_calls(*worker_id)?;
        db.update_worker_usage(*worker_id, summary)?;
        metrics::insert_calls(
            db,
            run_id,
            *worker_id,
            &summary.tool_uses,
            gate.as_ref(),
            metrics::worker_dir(summary.cwd.as_deref(), &repo),
            &mut seen_run,
        )?;
    }
    tx.commit()?;
    Ok(true)
}

fn target_repos(db: &Db, repo_filter: Option<&Path>, cwd: &Path) -> Result<Vec<PathBuf>> {
    if let Some(r) = repo_filter {
        return Ok(vec![crate::learn::canonical_repo_root(r)?]);
    }
    let mut set = BTreeSet::new();
    for sql in [
        "SELECT DISTINCT repo FROM runs",
        "SELECT DISTINCT CAST(repo AS TEXT) FROM retros",
    ] {
        let mut stmt = db.conn().prepare(sql)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows.flatten() {
            let p = PathBuf::from(&row);
            if under_temp(&p) {
                continue;
            }
            if p.is_dir() {
                set.insert(std::path::absolute(&p).unwrap_or(p));
            }
        }
    }
    if let Ok(root) = paths::repo_root(cwd)
        && root.join("docs").is_dir()
    {
        set.insert(std::path::absolute(&root).unwrap_or(root));
    }
    Ok(set.into_iter().collect())
}

fn under_temp(p: &Path) -> bool {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let tmp = std::env::temp_dir();
    abs.starts_with("/tmp/") || abs.starts_with(tmp)
}

pub fn best_effort_feature_log(dir: &Path, err: &mut dyn std::io::Write) {
    let Ok(repo) = paths::repo_root(dir) else {
        return;
    };
    let name = match dir.file_name().and_then(|s| s.to_str()) {
        Some(n) => n,
        None => return,
    };
    let Some((n, _)) = board::folder_name(name) else {
        return;
    };
    let feature = format!("{n:03}");
    let repo_s = repo.to_string_lossy();
    match Db::open(&Run::db_path(&paths::data_dir())) {
        Ok(db) => {
            if let Err(e) = sync_feature_log(&db, &repo_s, &feature, dir) {
                let _ = std::io::Write::write_fmt(err, format_args!("learn sync: {e}\n"));
            }
        }
        Err(e) => {
            let _ = std::io::Write::write_fmt(err, format_args!("learn sync: {e}\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_retro_steps_deduplicates_normalized_steps_keeping_worst_verdict() {
        let tune_then_keep = "# Retro\n\n## Cost vs catch\n\
            | Step | Cost | Caught | Verdict |\n\
            |---|---|---|---|\n\
            | Inner loop | 2m | lint | keep |\n\
            | Polish — second opinion | 5m | 1 bug | tune |\n\
            | Polish — second opinion fallback | 1m | nothing | keep |\n";
        let rows = parse_retro_steps("/repo", "001", tune_then_keep);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].step, "inner_loop");
        assert_eq!(rows[1].step, "polish_second_opinion");
        assert_eq!(rows[1].verdict, "tune");
        assert_eq!(rows[1].cost, "5m");

        let keep_then_cut = "# Retro\n\n## Cost vs catch\n\
            | Step | Cost | Caught | Verdict |\n\
            |---|---|---|---|\n\
            | Polish — second opinion | 1m | nothing | keep |\n\
            | Prove | 3m | 0 | keep |\n\
            | Polish — second opinion fallback | 8m | noise | cut |\n";
        let rows = parse_retro_steps("/repo", "002", keep_then_cut);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].step, "polish_second_opinion");
        assert_eq!(rows[0].verdict, "cut");
        assert_eq!(rows[0].cost, "8m");
        assert_eq!(rows[1].step, "prove");

        let keep_then_keep = "# Retro\n\n## Cost vs catch\n\
            | Step | Cost | Caught | Verdict |\n\
            |---|---|---|---|\n\
            | Polish — second opinion | 4m | first | keep |\n\
            | Polish — second opinion fallback | 9m | second | keep |\n";
        let rows = parse_retro_steps("/repo", "003", keep_then_keep);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].step, "polish_second_opinion");
        assert_eq!(rows[0].verdict, "keep");
        assert_eq!(rows[0].cost, "4m");
        assert_eq!(rows[0].caught, "first");
    }
}
