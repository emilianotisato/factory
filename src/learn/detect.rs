use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use rusqlite::params;
use serde::Serialize;
use serde_json::Value;

use crate::Result;
use crate::db::Db;
use crate::docs::board::{self, read_regular_capped};
use crate::pack::Part;

pub const WINDOW_FEATURES: usize = 10;
const PACK_BLOAT_CHARS: usize = 50_000;
const TOOL_OTHER_MIN: i64 = 100;

struct RecentFeatures(HashMap<String, HashSet<String>>);

impl RecentFeatures {
    fn contains(&self, repo: &str, feature: &str) -> bool {
        self.0
            .get(repo)
            .is_some_and(|features| features.contains(feature))
    }
}

fn recent_features(db: &Db) -> Result<RecentFeatures> {
    let mut by_repo: HashMap<String, HashMap<String, Option<String>>> = HashMap::new();

    for sql in [
        "SELECT repo, feature, MAX(NULLIF(started_at, '')) FROM runs GROUP BY repo, feature",
        "SELECT repo, feature, MAX(NULLIF(ts, '')) FROM log_entries GROUP BY repo, feature",
    ] {
        let mut stmt = db.conn().prepare(sql)?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        for row in rows {
            let (repo, feature, ts) = row?;
            let slot = by_repo
                .entry(repo)
                .or_default()
                .entry(feature)
                .or_insert(None);
            if ts > *slot {
                *slot = ts;
            }
        }
    }

    for sql in [
        "SELECT DISTINCT repo, feature FROM findings",
        "SELECT DISTINCT repo, feature FROM retro_steps",
    ] {
        let mut stmt = db.conn().prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (repo, feature) = row?;
            by_repo
                .entry(repo)
                .or_default()
                .entry(feature)
                .or_insert(None);
        }
    }

    let mut out = HashMap::new();
    for (repo, features) in by_repo {
        let mut ranked: Vec<(String, Option<String>)> = features.into_iter().collect();
        ranked.sort_by(|(fa, ta), (fb, tb)| {
            tb.cmp(ta).then_with(|| {
                (fb.parse::<u64>().ok(), fb.as_str()).cmp(&(fa.parse::<u64>().ok(), fa.as_str()))
            })
        });
        let keep: HashSet<String> = ranked
            .into_iter()
            .take(WINDOW_FEATURES)
            .map(|(f, _)| f)
            .collect();
        out.insert(repo, keep);
    }
    Ok(RecentFeatures(out))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Scar {
    pub id: String,
    pub scope: String,
    pub detector: String,
    pub repos: Vec<String>,
    pub title: String,
    pub detail: String,
    pub evidence_count: u64,
    pub evidence_refs: Vec<String>,
    pub recommended_tier: String,
    pub suggested_invariant: String,
    pub score: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UnharvestedRepo {
    pub repo: String,
    pub count: u64,
}

fn weight(detector: &str) -> u64 {
    match detector {
        "rubber_stamp_guard" | "finding_blind_spot" | "pack_or_telemetry_anomaly" => 3,
        "gate_red_rate" | "block_repeat" => 2,
        _ => 1,
    }
}

fn scope_rank(scope: &str) -> u8 {
    match scope {
        "factory" => 3,
        "project" => 2,
        "conventions" => 1,
        _ => 0,
    }
}

pub fn normalize_block_key(text: &str) -> String {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)\s+at\s+checkpoint\s+\d+").expect("checkpoint strip regex")
    });
    let before_colon = text.split(':').next().unwrap_or(text).trim();
    let stripped = re.replace_all(before_colon, "");
    let lower = stripped.trim().to_ascii_lowercase();
    if lower.chars().count() > 48 {
        lower.chars().take(48).collect()
    } else {
        lower
    }
}

pub fn rank_and_cap(mut scars: Vec<Scar>, all: bool) -> Vec<Scar> {
    scars.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(scope_rank(&b.scope).cmp(&scope_rank(&a.scope)))
            .then(a.id.cmp(&b.id))
    });
    if all {
        return scars;
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for s in scars {
        if seen.insert(s.detector.clone()) {
            out.push(s);
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

pub fn unharvested_shipped(repos: &[PathBuf]) -> Vec<UnharvestedRepo> {
    let mut out = Vec::new();
    for repo in repos {
        let Ok(features) = board::scan_folder(&repo.join("docs/features"), board::Kind::Live)
        else {
            continue;
        };
        let mut n = 0_u64;
        for f in &features {
            if f.status().as_deref() == Some("shipped") {
                n += 1;
            }
        }
        if n > 0 {
            out.push(UnharvestedRepo {
                repo: repo.to_string_lossy().into_owned(),
                count: n,
            });
        }
    }
    out.sort_by(|a, b| a.repo.cmp(&b.repo));
    out
}

pub fn detect(db: &Db, scope_repo: Option<&Path>, all_repos: bool) -> Result<Vec<Scar>> {
    let recent = recent_features(db)?;
    let mut scars = Vec::new();
    scars.extend(detect_gate_red_rate(db, &recent)?);
    scars.extend(detect_block_scars(db, &recent)?);
    scars.extend(detect_finding_blind_spot(db, &recent)?);
    scars.extend(detect_review_signal(db, &recent)?);
    scars.extend(detect_retro_tune_cluster(db, &recent)?);
    scars.extend(detect_pack_or_telemetry_anomaly(db, &recent)?);
    Ok(filter_scope(scars, scope_repo, all_repos))
}

fn filter_scope(scars: Vec<Scar>, scope_repo: Option<&Path>, all_repos: bool) -> Vec<Scar> {
    if all_repos || scope_repo.is_none() {
        return scars;
    }
    let needle = scope_repo
        .map(std::path::absolute)
        .transpose()
        .ok()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned())
        .or_else(|| scope_repo.map(|p| p.to_string_lossy().into_owned()));
    let Some(needle) = needle else {
        return scars;
    };
    scars
        .into_iter()
        .filter(|s| {
            s.scope == "factory"
                || s.repos
                    .iter()
                    .any(|r| repo_eq(r, &needle) || r.ends_with(&needle) || needle.ends_with(r))
        })
        .collect()
}

fn repo_eq(a: &str, b: &str) -> bool {
    let pa = std::path::absolute(a).ok();
    let pb = std::path::absolute(b).ok();
    match (pa, pb) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

fn cap_refs(refs: Vec<String>) -> Vec<String> {
    refs.into_iter().take(10).collect()
}

#[allow(clippy::too_many_arguments)]
fn make_scar(
    detector: &str,
    scope: &str,
    key: &str,
    repos: Vec<String>,
    title: &str,
    detail: &str,
    evidence_count: u64,
    evidence_refs: Vec<String>,
    recommended_tier: &str,
    suggested_invariant: &str,
) -> Scar {
    let w = weight(detector);
    Scar {
        id: format!("{detector}:{scope}:{key}"),
        scope: scope.into(),
        detector: detector.into(),
        repos,
        title: title.into(),
        detail: detail.into(),
        evidence_count,
        evidence_refs: cap_refs(evidence_refs),
        recommended_tier: recommended_tier.into(),
        suggested_invariant: suggested_invariant.into(),
        score: evidence_count * w,
    }
}

struct BlockRec {
    run_id: String,
    repo: String,
    block_id: String,
    key: String,
}

fn load_blocks(db: &Db, recent: &RecentFeatures) -> Result<Vec<BlockRec>> {
    let sql = "SELECT e.run_id, e.kind, e.payload, r.repo, r.feature
               FROM events e JOIN runs r ON r.id = e.run_id
               WHERE e.kind IN ('checkpoint_blocked','closeout_blocked','slice_blocked')
               ORDER BY e.run_id, e.seq";
    let mut stmt = db.conn().prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for row in rows.flatten() {
        let (run_id, _kind, payload, repo, feature) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&payload) else {
            continue;
        };
        let block_id = v
            .get("block_id")
            .or_else(|| v.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if block_id.is_empty() {
            continue;
        }
        let question = v
            .get("question")
            .or_else(|| v.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if question.is_empty() {
            continue;
        }
        let key = normalize_block_key(question);
        if key.is_empty() {
            continue;
        }
        if !seen.insert((run_id.clone(), block_id.clone())) {
            continue;
        }
        out.push(BlockRec {
            run_id,
            repo,
            block_id,
            key,
        });
    }
    Ok(out)
}

fn load_answers(db: &Db, recent: &RecentFeatures) -> Result<HashMap<(String, String), String>> {
    let sql = "SELECT e.run_id, e.payload, r.repo, r.feature
               FROM events e JOIN runs r ON r.id = e.run_id
               WHERE e.kind = 'block_answered'
               ORDER BY e.seq";
    let mut stmt = db.conn().prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = HashMap::new();
    for row in rows.flatten() {
        let (run_id, payload, repo, feature) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&payload) else {
            continue;
        };
        let id = v
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let text = v
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !id.is_empty() {
            out.insert((run_id, id), text);
        }
    }
    Ok(out)
}

fn is_rubber_stamp(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "allow" | "proceed" | "yes" | "ok"
    )
}

fn detect_block_scars(db: &Db, recent: &RecentFeatures) -> Result<Vec<Scar>> {
    let blocks = load_blocks(db, recent)?;
    let answers = load_answers(db, recent)?;
    let mut scars = Vec::new();
    let mut rubber_keys: HashSet<(String, String, String)> = HashSet::new();

    // Per-repo pass
    let mut by_repo_key: HashMap<(String, String), Vec<&BlockRec>> = HashMap::new();
    for b in &blocks {
        by_repo_key
            .entry((b.repo.clone(), b.key.clone()))
            .or_default()
            .push(b);
    }
    for ((repo, key), group) in &by_repo_key {
        let scoped = format!("{repo}:{key}");
        if let Some(scar) =
            rubber_stamp_scar("project", &scoped, vec![repo.clone()], group, &answers)
        {
            rubber_keys.insert(("project".into(), repo.clone(), key.clone()));
            scars.push(scar);
        }
    }
    for ((repo, key), group) in &by_repo_key {
        if rubber_keys.contains(&("project".into(), repo.clone(), key.clone())) {
            continue;
        }
        if group.len() >= 3 {
            let scoped = format!("{repo}:{key}");
            let refs: Vec<String> = group.iter().map(|b| b.run_id.clone()).collect();
            scars.push(make_scar(
                "block_repeat",
                "project",
                &scoped,
                vec![repo.clone()],
                &format!("Repeated block: {key}"),
                &format!("{} blocks with the same normalized key", group.len()),
                group.len() as u64,
                refs,
                "guardrail",
                &format!("guard: repeated blocks on `{key}`"),
            ));
        }
    }

    // Cross-repo factory pass
    let mut by_key: HashMap<String, Vec<&BlockRec>> = HashMap::new();
    for b in &blocks {
        by_key.entry(b.key.clone()).or_default().push(b);
    }
    for (key, group) in &by_key {
        let repos: BTreeSet<&str> = group.iter().map(|b| b.repo.as_str()).collect();
        if repos.len() < 2 {
            continue;
        }
        let repo_list: Vec<String> = repos.into_iter().map(str::to_string).collect();
        if let Some(scar) = rubber_stamp_scar("factory", key, repo_list.clone(), group, &answers) {
            rubber_keys.insert(("factory".into(), String::new(), key.clone()));
            scars.push(scar);
        }
    }
    for (key, group) in &by_key {
        if rubber_keys.contains(&("factory".into(), String::new(), key.clone())) {
            continue;
        }
        let repos: BTreeSet<&str> = group.iter().map(|b| b.repo.as_str()).collect();
        if repos.len() < 2 || group.len() < 3 {
            continue;
        }
        let repo_list: Vec<String> = repos.into_iter().map(str::to_string).collect();
        let refs: Vec<String> = group.iter().map(|b| b.run_id.clone()).collect();
        scars.push(make_scar(
            "block_repeat",
            "factory",
            key,
            repo_list,
            &format!("Cross-repo repeated block: {key}"),
            &format!("{} blocks across repos", group.len()),
            group.len() as u64,
            refs,
            "guardrail",
            &format!("guard: cross-repo blocks on `{key}`"),
        ));
    }
    Ok(scars)
}

fn rubber_stamp_scar(
    scope: &str,
    key: &str,
    repos: Vec<String>,
    blocks: &[&BlockRec],
    answers: &HashMap<(String, String), String>,
) -> Option<Scar> {
    let mut paired = Vec::new();
    for b in blocks {
        if let Some(text) = answers.get(&(b.run_id.clone(), b.block_id.clone())) {
            paired.push((b, text));
        }
    }
    if paired.len() < 5 {
        return None;
    }
    let stamps = paired.iter().filter(|(_, t)| is_rubber_stamp(t)).count();
    let pct = stamps as f64 / paired.len() as f64;
    if pct < 0.8 {
        return None;
    }
    let refs: Vec<String> = paired.iter().map(|(b, _)| b.run_id.clone()).collect();
    Some(make_scar(
        "rubber_stamp_guard",
        scope,
        key,
        repos,
        &format!("Rubber-stamp answers on: {key}"),
        &format!("{stamps}/{} answers are short allows", paired.len()),
        paired.len() as u64,
        refs,
        "guardrail",
        &format!("guard: owner must not rubber-stamp `{key}`"),
    ))
}

type GateSnap = (bool, bool, Option<String>, String);

fn detect_gate_red_rate(db: &Db, recent: &RecentFeatures) -> Result<Vec<Scar>> {
    let mut scars = Vec::new();
    let sql = "SELECT g.id, g.run_id, g.red, g.cached, g.failure_class, r.repo, r.feature
               FROM gates g JOIN runs r ON r.id = g.run_id
               WHERE g.source = 'driver' AND g.kind = 'checkpoint'";
    let mut stmt = db.conn().prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)? != 0,
            r.get::<_, i64>(3)? != 0,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        ))
    })?;

    let mut by_repo: HashMap<String, Vec<GateSnap>> = HashMap::new();
    for row in rows.flatten() {
        let (_, run_id, red, cached, fc, repo, feature) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        by_repo
            .entry(repo)
            .or_default()
            .push((red, cached, fc, run_id));
    }

    for (repo, gates) in &by_repo {
        let mut best: Option<Scar> = None;
        let live: Vec<_> = gates.iter().filter(|(_, c, _, _)| !c).collect();
        if live.len() >= 5 {
            let reds = live.iter().filter(|(r, _, _, _)| *r).count();
            let rate = reds as f64 / live.len() as f64;
            if rate >= 0.2 {
                let refs: Vec<String> = live
                    .iter()
                    .filter(|(r, _, _, _)| *r)
                    .map(|(_, _, _, run_id)| (*run_id).clone())
                    .collect();
                best = Some(make_scar(
                    "gate_red_rate",
                    "project",
                    &format!("rate:{repo}"),
                    vec![repo.clone()],
                    "High checkpoint gate red rate",
                    &format!("{reds}/{} red ({:.0}%)", live.len(), rate * 100.0),
                    reds as u64,
                    refs,
                    "guardrail",
                    "guard: checkpoint gate red rate",
                ));
            }
        }
        let mut by_class: HashMap<String, Vec<String>> = HashMap::new();
        for (red, cached, fc, run_id) in gates {
            if *cached || !*red {
                continue;
            }
            if let Some(c) = fc {
                by_class.entry(c.clone()).or_default().push(run_id.clone());
            }
        }
        for (class, runs) in &by_class {
            if runs.len() >= 3 {
                let tier = if class == "env" || class == "oom" {
                    "config"
                } else {
                    "guardrail"
                };
                let cand = make_scar(
                    "gate_red_rate",
                    "project",
                    &format!("class:{repo}:{class}"),
                    vec![repo.clone()],
                    &format!("Repeated gate failure class: {class}"),
                    &format!("{} red gates", runs.len()),
                    runs.len() as u64,
                    runs.clone(),
                    tier,
                    &format!("guard: failure class `{class}`"),
                );
                if best.as_ref().is_none_or(|b| cand.score > b.score) {
                    best = Some(cand);
                }
            }
        }
        if let Some(s) = best {
            scars.push(s);
        }
    }

    let mut class_repos: HashMap<String, BTreeMap<String, Vec<String>>> = HashMap::new();
    for (repo, gates) in &by_repo {
        for (red, cached, fc, run_id) in gates {
            if *cached || !*red {
                continue;
            }
            if let Some(c) = fc {
                class_repos
                    .entry(c.clone())
                    .or_default()
                    .entry(repo.clone())
                    .or_default()
                    .push(run_id.clone());
            }
        }
    }
    for (class, repos) in &class_repos {
        let qualifying: Vec<(&String, &Vec<String>)> =
            repos.iter().filter(|(_, runs)| runs.len() >= 3).collect();
        if qualifying.len() >= 2 {
            let repo_list: Vec<String> = qualifying.iter().map(|(r, _)| (*r).clone()).collect();
            let total: u64 = qualifying.iter().map(|(_, runs)| runs.len() as u64).sum();
            let mut refs: Vec<String> = qualifying
                .iter()
                .flat_map(|(_, runs)| runs.iter().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            refs.sort_by(|a, b| b.cmp(a));
            refs.truncate(10);
            scars.push(make_scar(
                "gate_red_rate",
                "factory",
                &format!("class:{class}"),
                repo_list,
                &format!("Cross-repo failure class: {class}"),
                &format!("{} repos with ≥3 reds each", qualifying.len()),
                total,
                refs,
                if class == "env" || class == "oom" {
                    "config"
                } else {
                    "guardrail"
                },
                &format!("guard: cross-repo `{class}`"),
            ));
        }
    }

    let fix_sql = "SELECT r.repo, r.feature, e.run_id FROM events e JOIN runs r ON r.id = e.run_id WHERE e.kind = 'fix_empty'";
    let mut fix_stmt = db.conn().prepare(fix_sql)?;
    let fix_rows = fix_stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    let mut fix_by_repo: HashMap<String, Vec<String>> = HashMap::new();
    for row in fix_rows.flatten() {
        let (repo, feature, run_id) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        fix_by_repo.entry(repo).or_default().push(run_id);
    }
    for (repo, runs) in fix_by_repo {
        if runs.len() >= 2 {
            scars.push(make_scar(
                "gate_red_rate",
                "project",
                &format!("fix_empty:{repo}"),
                vec![repo.clone()],
                "Repeated empty fix workers",
                &format!("{} fix_empty events", runs.len()),
                runs.len() as u64,
                runs,
                "guardrail",
                "guard: empty fix workers",
            ));
        }
    }
    Ok(scars)
}

fn detect_finding_blind_spot(db: &Db, recent: &RecentFeatures) -> Result<Vec<Scar>> {
    let mut scars = Vec::new();
    let sql = "SELECT repo, feature, category, file, severity, disposition, run_id FROM findings";
    let mut stmt = db.conn().prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        ))
    })?;
    let mut active: Vec<(String, String, Option<String>, String)> = Vec::new();
    for row in rows.flatten() {
        let (repo, feature, cat, file, sev, disp, run_id) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        if disp == "rebutted" {
            continue;
        }
        if sev != "high" && sev != "medium" {
            continue;
        }
        active.push((repo, cat, file, run_id));
    }

    let mut by_repo_cat: HashMap<(String, String), Vec<String>> = HashMap::new();
    for (repo, cat, _, run) in &active {
        by_repo_cat
            .entry((repo.clone(), cat.clone()))
            .or_default()
            .push(run.clone());
    }
    for ((repo, cat), runs) in &by_repo_cat {
        if runs.len() < 3 {
            continue;
        }
        let mut prefix_count: HashMap<String, usize> = HashMap::new();
        for (r, c, file, _) in active
            .iter()
            .filter(|(rp, ct, _, _)| rp == repo && ct == cat)
        {
            if let Some(f) = file {
                let top = f.split('/').next().unwrap_or(f).to_string();
                *prefix_count.entry(top).or_insert(0) += 1;
            }
            let _ = (r, c);
        }
        let tier = if prefix_count.values().any(|n| *n >= 3) {
            "refactor_idea"
        } else {
            "guardrail"
        };
        scars.push(make_scar(
            "finding_blind_spot",
            "project",
            &format!("{repo}:{cat}"),
            vec![repo.clone()],
            &format!("Finding cluster: {cat}"),
            &format!("{} high/medium findings", runs.len()),
            runs.len() as u64,
            runs.clone(),
            tier,
            &format!("guard: findings category `{cat}`"),
        ));
    }

    let mut by_cat: HashMap<String, (BTreeSet<String>, Vec<String>)> = HashMap::new();
    for (repo, cat, _, run) in &active {
        let e = by_cat.entry(cat.clone()).or_default();
        e.0.insert(repo.clone());
        e.1.push(run.clone());
    }
    for (cat, (repos, runs)) in by_cat {
        if repos.len() < 2 || runs.len() < 3 {
            continue;
        }
        scars.push(make_scar(
            "finding_blind_spot",
            "factory",
            &cat,
            repos.into_iter().collect(),
            &format!("Cross-repo finding cluster: {cat}"),
            &format!("{} findings", runs.len()),
            runs.len() as u64,
            runs,
            "guardrail",
            &format!("guard: cross-repo `{cat}` findings"),
        ));
    }

    let repos_with_findings: BTreeSet<String> =
        active.iter().map(|(r, _, _, _)| r.clone()).collect();
    let all_repos: BTreeSet<String> = db
        .conn()
        .prepare("SELECT DISTINCT repo, feature FROM runs")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .flatten()
        .filter(|(repo, feature)| recent.contains(repo, feature))
        .map(|(repo, _)| repo)
        .collect();
    for repo in all_repos {
        if repos_with_findings.contains(&repo) {
            continue;
        }
        let sql = "SELECT id, feature, findings_high FROM runs WHERE repo = ?1 AND findings_high IS NOT NULL";
        let mut stmt = db.conn().prepare(sql)?;
        let runs: Vec<(String, i64)> = stmt
            .query_map(params![repo], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .flatten()
            .filter(|(_, feature, _)| recent.contains(&repo, feature))
            .map(|(id, _, h)| (id, h))
            .collect();
        if runs.len() < 5 {
            continue;
        }
        let avg = runs.iter().map(|(_, h)| *h as f64).sum::<f64>() / runs.len() as f64;
        if avg >= 2.0 {
            let refs: Vec<String> = runs.iter().map(|(id, _)| id.clone()).collect();
            scars.push(make_scar(
                "finding_blind_spot",
                "project",
                &format!("fallback:{repo}"),
                vec![repo.clone()],
                "Historical high findings without log rows",
                &format!("avg findings_high {:.1} over {} runs", avg, runs.len()),
                runs.len() as u64,
                refs,
                "guardrail",
                "guard: findings blind spot (legacy)",
            ));
        }
    }
    Ok(scars)
}

fn detect_review_signal(db: &Db, recent: &RecentFeatures) -> Result<Vec<Scar>> {
    let mut scars = Vec::new();
    let changed_sql =
        "SELECT repo, feature, title, entry_id FROM log_entries WHERE verdict = 'changed'";
    let mut stmt = db.conn().prepare(changed_sql)?;
    let rows: Vec<(String, String, String)> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .flatten()
        .filter(|(repo, feature, _, _)| recent.contains(repo, feature))
        .map(|(repo, _, title, id)| (repo, title, id))
        .collect();
    let mut by_repo: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (repo, title, id) in rows {
        by_repo.entry(repo).or_default().push((title, id));
    }
    for (repo, items) in by_repo {
        if items.len() >= 3 {
            let mut detail = items
                .iter()
                .take(3)
                .map(|(t, _)| t.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let repo_path = PathBuf::from(&repo);
            if let Some(text) =
                read_regular_capped(&repo_path.join("docs/decisions.md"), 512 * 1024)
            {
                let headings = text.lines().filter(|l| l.starts_with("## ")).count();
                detail.push_str(&format!("; decisions.md has {headings} entries"));
            }
            let refs: Vec<String> = items.iter().map(|(_, id)| id.clone()).collect();
            scars.push(make_scar(
                "review_signal",
                "conventions",
                &format!("overturn:{repo}"),
                vec![repo.clone()],
                "Decision overturn cluster",
                &detail,
                items.len() as u64,
                refs,
                "guardrail",
                "prose: docs/decisions.md entry",
            ));
        }
    }

    let decide_sql = "SELECT r.repo, r.feature, r.entry_id, r.verdict
                      FROM log_entries r
                      JOIN log_entries d
                        ON d.repo = r.repo
                       AND d.feature = r.feature
                       AND d.entry_id = r.ref_id
                       AND d.kind = 'decision'
                       AND d.flag = 'decide'
                      WHERE r.kind = 'review'
                        AND r.ref_id IS NOT NULL
                        AND r.verdict IS NOT NULL";
    let mut dstmt = db.conn().prepare(decide_sql)?;
    let reviewed: Vec<(String, String, String)> = dstmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .flatten()
        .filter(|(repo, feature, _, _)| recent.contains(repo, feature))
        .map(|(repo, _, eid, verdict)| (repo, eid, verdict))
        .collect();
    let mut by_repo_rev: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (repo, eid, verdict) in reviewed {
        by_repo_rev.entry(repo).or_default().push((eid, verdict));
    }
    for (repo, items) in by_repo_rev {
        let n = items.len();
        if n < 5 {
            continue;
        }
        let kept = items.iter().filter(|(_, v)| v == "kept").count();
        let rate = kept as f64 / n as f64;
        if (n >= 10 && rate >= 0.9) || (n >= 5 && kept == n) {
            let refs: Vec<String> = items.iter().map(|(id, _)| id.clone()).collect();
            scars.push(make_scar(
                "review_signal",
                "conventions",
                &format!("kept:{repo}"),
                vec![repo.clone()],
                "Silent rubber-stamping on decide entries",
                &format!("{kept}/{n} kept ({:.0}%)", rate * 100.0),
                n as u64,
                refs,
                "config",
                "config: lower decide bar to fyi",
            ));
        }
    }
    Ok(scars)
}

fn detect_retro_tune_cluster(db: &Db, recent: &RecentFeatures) -> Result<Vec<Scar>> {
    let mut scars = Vec::new();
    let sql =
        "SELECT repo, feature, step, verdict FROM retro_steps WHERE verdict IN ('tune','cut')";
    let mut stmt = db.conn().prepare(sql)?;
    let rows: Vec<(String, String, String)> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .flatten()
        .filter(|(repo, feature, _, _)| recent.contains(repo, feature))
        .map(|(repo, _, step, verdict)| (repo, step, verdict))
        .collect();
    let mut by_repo_step: HashMap<(String, String), u64> = HashMap::new();
    for (repo, step, _) in &rows {
        *by_repo_step
            .entry((repo.clone(), step.clone()))
            .or_insert(0) += 1;
    }
    for ((repo, step), n) in &by_repo_step {
        if *n >= 3 {
            scars.push(make_scar(
                "retro_tune_cluster",
                "project",
                &format!("{repo}:{step}"),
                vec![repo.clone()],
                &format!("Retro tune/cut cluster: {step}"),
                &format!("{n} tune/cut verdicts"),
                *n,
                Vec::new(),
                "config",
                &format!("config: retro step `{step}`"),
            ));
        }
    }
    let mut by_step: HashMap<String, (BTreeSet<String>, u64)> = HashMap::new();
    for (repo, step, _) in rows {
        let e = by_step.entry(step).or_default();
        e.0.insert(repo);
        e.1 += 1;
    }
    for (step, (repos, n)) in by_step {
        if repos.len() >= 2 && n >= 3 {
            scars.push(make_scar(
                "retro_tune_cluster",
                "factory",
                &step,
                repos.into_iter().collect(),
                &format!("Cross-repo retro cluster: {step}"),
                &format!("{n} tune/cut verdicts"),
                n,
                Vec::new(),
                "guardrail",
                &format!("guard: retro step `{step}`"),
            ));
        }
    }
    Ok(scars)
}

fn detect_pack_or_telemetry_anomaly(db: &Db, recent: &RecentFeatures) -> Result<Vec<Scar>> {
    let mut scars = Vec::new();
    let sql = "SELECT w.id, w.run_id, w.role, w.pack_parts, w.provider, r.repo, r.feature
               FROM workers w JOIN runs r ON r.id = w.run_id
               WHERE w.pack_parts IS NOT NULL";
    let mut stmt = db.conn().prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        ))
    })?;
    let mut bloat_workers: HashMap<(String, String), HashSet<i64>> = HashMap::new();
    let mut bloat_runs: HashMap<(String, String), Vec<String>> = HashMap::new();
    for row in rows.flatten() {
        let (wid, run_id, role, parts_json, _provider, repo, feature) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        let Ok(parts) = serde_json::from_str::<Vec<Part>>(&parts_json) else {
            continue;
        };
        for p in parts {
            if p.chars > PACK_BLOAT_CHARS {
                let key = (role.clone(), p.section.clone());
                bloat_workers.entry(key.clone()).or_default().insert(wid);
                let runs = bloat_runs.entry(key).or_default();
                if !runs.contains(&run_id) {
                    runs.push(run_id.clone());
                }
            }
        }
    }
    for ((role, section), workers) in bloat_workers {
        let n = workers.len() as u64;
        if n >= 3 {
            let key = format!("pack:{role}:{section}");
            let refs = bloat_runs
                .get(&(role.clone(), section.clone()))
                .cloned()
                .unwrap_or_default();
            scars.push(make_scar(
                "pack_or_telemetry_anomaly",
                "factory",
                &key,
                Vec::new(),
                &format!("Pack bloat: {role}/{section}"),
                &format!("{n} workers exceed {PACK_BLOAT_CHARS} chars"),
                n,
                refs,
                "guardrail",
                &format!("guard: pack section `{section}` size"),
            ));
        }
    }

    let tel_sql = "SELECT DISTINCT w.provider, r.repo, r.feature FROM tool_calls t
                   JOIN workers w ON w.id = t.worker_id
                   JOIN runs r ON r.id = t.run_id
                   WHERE t.tool = 'CompletedAtMs' AND w.provider IS NOT NULL";
    let mut tel_stmt = db.conn().prepare(tel_sql)?;
    let providers: Vec<String> = tel_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .flatten()
        .filter(|(_, repo, feature)| recent.contains(repo, feature))
        .map(|(provider, _, _)| provider)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !providers.is_empty() {
        scars.push(make_scar(
            "pack_or_telemetry_anomaly",
            "factory",
            "completed_at_ms",
            Vec::new(),
            "Corrupted CompletedAtMs tool rows",
            &format!("providers: {}", providers.join(", ")),
            providers.len() as u64,
            providers,
            "guardrail",
            "guard: repair CompletedAtMs telemetry",
        ));
    }

    let other_sql =
        "SELECT r.repo, r.feature, COUNT(*), SUM(CASE WHEN t.kind = 'other' THEN 1 ELSE 0 END)
                     FROM tool_calls t
                     JOIN runs r ON r.id = t.run_id
                     WHERE t.in_subagent = 0
                     GROUP BY r.repo, r.feature";
    let mut other_stmt = db.conn().prepare(other_sql)?;
    let mut total: i64 = 0;
    let mut other: i64 = 0;
    for row in other_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .flatten()
    {
        let (repo, feature, n_total, n_other) = row;
        if !recent.contains(&repo, &feature) {
            continue;
        }
        total += n_total;
        other += n_other;
    }
    if total >= TOOL_OTHER_MIN && other as f64 / total as f64 > 0.5 {
        scars.push(make_scar(
            "pack_or_telemetry_anomaly",
            "factory",
            "tool_other_rate",
            Vec::new(),
            "High unclassified tool call rate",
            &format!("{other}/{total} kind=other"),
            other as u64,
            Vec::new(),
            "guardrail",
            "guard: tool call classification",
        ));
    }
    Ok(scars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_block_titles_group_checkpoints() {
        let a = normalize_block_key("gate red three times at checkpoint 1: err");
        let b = normalize_block_key("gate red three times at checkpoint 2: detail");
        assert_eq!(a, b);
        assert_eq!(a, "gate red three times");
        assert!(!a.contains('1'));
    }

    #[test]
    fn rank_orders_by_score_scope_id() {
        let scars = vec![
            Scar {
                id: "b:project:x".into(),
                scope: "project".into(),
                detector: "gate_red_rate".into(),
                repos: vec![],
                title: String::new(),
                detail: String::new(),
                evidence_count: 5,
                evidence_refs: vec![],
                recommended_tier: String::new(),
                suggested_invariant: String::new(),
                score: 10,
            },
            Scar {
                id: "a:factory:x".into(),
                scope: "factory".into(),
                detector: "rubber_stamp_guard".into(),
                repos: vec![],
                title: String::new(),
                detail: String::new(),
                evidence_count: 5,
                evidence_refs: vec![],
                recommended_tier: String::new(),
                suggested_invariant: String::new(),
                score: 15,
            },
            Scar {
                id: "c:conventions:x".into(),
                scope: "conventions".into(),
                detector: "review_signal".into(),
                repos: vec![],
                title: String::new(),
                detail: String::new(),
                evidence_count: 10,
                evidence_refs: vec![],
                recommended_tier: String::new(),
                suggested_invariant: String::new(),
                score: 10,
            },
        ];
        let ranked = rank_and_cap(scars, false);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].id, "a:factory:x");
        assert_eq!(ranked[1].id, "b:project:x");
        assert_eq!(ranked[2].id, "c:conventions:x");
    }

    #[test]
    fn cap_keeps_one_per_detector_and_limits_three() {
        let scars = vec![
            make_scar(
                "gate_red_rate",
                "project",
                "a",
                vec![],
                "",
                "",
                10,
                vec![],
                "",
                "",
            ),
            make_scar(
                "gate_red_rate",
                "factory",
                "b",
                vec![],
                "",
                "",
                5,
                vec![],
                "",
                "",
            ),
            make_scar(
                "rubber_stamp_guard",
                "factory",
                "c",
                vec![],
                "",
                "",
                5,
                vec![],
                "",
                "",
            ),
            make_scar(
                "finding_blind_spot",
                "project",
                "d",
                vec![],
                "",
                "",
                3,
                vec![],
                "",
                "",
            ),
            make_scar(
                "review_signal",
                "conventions",
                "e",
                vec![],
                "",
                "",
                3,
                vec![],
                "",
                "",
            ),
        ];
        let capped = rank_and_cap(scars, false);
        assert_eq!(capped.len(), 3);
        let detectors: HashSet<_> = capped.iter().map(|s| s.detector.as_str()).collect();
        assert_eq!(detectors.len(), 3);
    }

    fn seed_test_run(db: &Db, id: &str, repo: &str, feature: &str, started_at: &str) {
        db.conn()
            .execute(
                "INSERT INTO runs (id, repo, feature, branch, started_at, finished_at, phase, budget_weighted_tokens)
                 VALUES (?1, ?2, ?3, NULL, ?4, '2026-11-28T01:00:00Z', 'finished', 1000)",
                params![id, repo, feature, started_at],
            )
            .unwrap();
    }

    #[test]
    fn recent_features_ranks_by_activity_then_feature_id_per_repo() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = Db::open(&dir.path().join("factory.db")).unwrap();

        for i in 1..=9_u32 {
            let feat = format!("{i:03}");
            let ts = format!("2026-11-{:02}T00:00:00Z", i + 1);
            seed_test_run(&db, &format!("r-{feat}"), "/repo/a", &feat, &ts);
        }
        seed_test_run(&db, "r-020", "/repo/a", "020", "2026-11-01T00:00:00Z");
        db.replace_feature_log_entries(
            "/repo/a",
            "020",
            &[crate::db::LogEntryRow {
                repo: "/repo/a".into(),
                feature: "020".into(),
                entry_id: "log-entry-bump".into(),
                kind: "decision".into(),
                ts: "2026-11-25T00:00:00Z".into(),
                slice: None,
                phase: None,
                flag: None,
                ref_id: None,
                verdict: None,
                title: "bump".into(),
                body: String::new(),
            }],
        )
        .unwrap();

        for feat in ["030", "031"] {
            db.replace_feature_retro_steps(
                "/repo/a",
                feat,
                &[crate::db::RetroStepRow {
                    repo: "/repo/a".into(),
                    feature: feat.into(),
                    step: "Inner loop".into(),
                    verdict: "tune".into(),
                    cost: "1".into(),
                    caught: "x".into(),
                }],
            )
            .unwrap();
        }

        seed_test_run(&db, "r-b1", "/repo/b", "001", "2026-10-01T00:00:00Z");

        let recent = recent_features(&db).unwrap();
        assert!(recent.contains("/repo/a", "020"));
        for i in 1..=9_u32 {
            assert!(recent.contains("/repo/a", &format!("{i:03}")));
        }
        assert!(!recent.contains("/repo/a", "030"));
        assert!(!recent.contains("/repo/a", "031"));
        assert!(recent.contains("/repo/b", "001"));
    }

    #[test]
    fn window_excludes_old_fallback_findings_and_telemetry() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = Db::open(&dir.path().join("factory.db")).unwrap();

        for i in 1..=12_u32 {
            let feat = format!("{i:03}");
            let ts = format!("2026-11-{i:02}T00:00:00Z");
            seed_test_run(&db, &format!("run-{feat}"), "/repo/x", &feat, &ts);
        }
        for j in 0..5_u32 {
            let run = format!("old-high-{j}");
            seed_test_run(&db, &run, "/repo/x", "001", "2026-11-01T00:00:00Z");
            db.conn()
                .execute(
                    "UPDATE runs SET findings_high = 5 WHERE id = ?1",
                    params![run],
                )
                .unwrap();
        }

        let wid = db
            .insert_worker(
                "run-001",
                "build",
                Some(1),
                None,
                "s1",
                "m",
                "high",
                "2026-11-01T00:00:00Z",
            )
            .unwrap();
        db.set_worker_provider(wid, "cursor").unwrap();
        let calls: Vec<crate::db::ToolCallInsert<'_>> = (0..120)
            .map(|seq| crate::db::ToolCallInsert {
                run_id: "run-001",
                worker_id: wid,
                seq,
                tool: if seq == 0 { "CompletedAtMs" } else { "weird" },
                kind: "other",
                result_chars: None,
                target_hash: "h",
                repeat_in_worker: false,
                repeat_in_run: false,
                ts: None,
                label_followup: None,
                label_expanded: None,
                pack_doc: false,
                in_subagent: false,
            })
            .collect();
        db.insert_tool_calls(&calls).unwrap();

        let scars = detect(&db, None, true).unwrap();
        assert!(
            scars.is_empty(),
            "expected old fallback findings and telemetry to be excluded, got: {scars:?}"
        );
    }
}
