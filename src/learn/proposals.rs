use std::path::Path;

use rusqlite::params;
use serde::Serialize;
use serde_json::Value;

use crate::Result;
use crate::db::{Db, ProposalInsert, ProposalRow};
use crate::{Error, clock};

const SCOPES: &[&str] = &["project", "conventions", "factory"];
const TIERS: &[&str] = &["guardrail", "config", "refactor_idea", "prose"];
const CLOSE_STATUSES: &[&str] = &["verified", "failed", "pruned", "dismissed"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EvaluatedProposal {
    pub id: i64,
    pub scope: String,
    pub tier: String,
    pub title: String,
    pub invariant_kind: String,
    pub invariant_target: String,
    pub window_runs: i64,
    pub baseline_runs: i64,
    pub baseline_hits: i64,
    pub status: String,
    pub elapsed_runs: i64,
    pub hits_since: i64,
    pub verdict: String,
}

pub struct ProposeInput<'a> {
    pub scope: &'a str,
    pub tier: &'a str,
    pub title: &'a str,
    pub invariant: &'a str,
    pub window_runs: i64,
    pub repo: Option<String>,
    pub scar_id: Option<&'a str>,
    pub artifact_ref: Option<&'a str>,
}

pub fn parse_invariant(raw: &str) -> Result<(String, String)> {
    let (kind, target) = raw
        .split_once(':')
        .ok_or_else(|| Error::Msg(format!("invalid invariant {raw:?}: missing kind:target")))?;
    match kind {
        "gate_red_class" | "block_class" | "finding_class" | "overturn_class"
        | "retro_tune_step" | "custom" => {
            if target.is_empty() {
                return Err(Error::Msg(format!(
                    "invalid invariant {raw:?}: empty target"
                )));
            }
            Ok((kind.to_string(), target.to_string()))
        }
        "pack_section_over" => {
            let parts: Vec<&str> = target.split(':').collect();
            if parts.len() != 3 {
                return Err(Error::Msg(format!(
                    "invalid pack_section_over target {target:?}: want role:section:chars"
                )));
            }
            let chars: u64 = parts[2].parse().map_err(|_| {
                Error::Msg(format!(
                    "invalid pack_section_over chars {:?}: want u64",
                    parts[2]
                ))
            })?;
            let _ = chars;
            Ok((kind.to_string(), target.to_string()))
        }
        other => Err(Error::Msg(format!("unknown invariant kind {other:?}"))),
    }
}

fn validate_scope(scope: &str) -> Result<()> {
    if SCOPES.contains(&scope) {
        Ok(())
    } else {
        Err(Error::Msg(format!("invalid scope {scope:?}")))
    }
}

fn validate_tier(tier: &str) -> Result<()> {
    if TIERS.contains(&tier) {
        Ok(())
    } else {
        Err(Error::Msg(format!("invalid tier {tier:?}")))
    }
}

fn validate_window(window: i64) -> Result<()> {
    if window >= 1 {
        Ok(())
    } else {
        Err(Error::Msg(format!("window must be >= 1, got {window}")))
    }
}

fn validate_close_status(status: &str) -> Result<()> {
    if CLOSE_STATUSES.contains(&status) {
        Ok(())
    } else {
        Err(Error::Msg(format!("invalid close status {status:?}")))
    }
}

pub fn verdict_for(
    tier: &str,
    invariant_kind: &str,
    hits_since: i64,
    elapsed_runs: i64,
    window_runs: i64,
) -> &'static str {
    if invariant_kind != "custom" && hits_since > 0 {
        return "fail_now";
    }
    if tier == "prose" && hits_since == 0 && elapsed_runs >= window_runs {
        return "prose_review_due";
    }
    if tier != "prose" && hits_since == 0 && elapsed_runs >= window_runs {
        return "pass_due";
    }
    "tracking"
}

fn count_finished_runs(
    db: &Db,
    repo: Option<&str>,
    created_at: &str,
    baseline: bool,
) -> Result<i64> {
    let op = if baseline { "<=" } else { ">" };
    let sql = format!(
        "SELECT COUNT(*) FROM runs
         WHERE phase = 'finished' AND started_at {op} ?1
           AND (?2 IS NULL OR repo = ?2)"
    );
    let n: i64 = db
        .conn()
        .query_row(&sql, params![created_at, repo], |r| r.get(0))?;
    Ok(n)
}

pub fn count_hits(
    db: &Db,
    repo: Option<&str>,
    invariant_kind: &str,
    invariant_target: &str,
    since_ts: &str,
    is_baseline: bool,
) -> Result<i64> {
    if invariant_kind == "custom" {
        return Ok(0);
    }
    let op = if is_baseline { "<=" } else { ">" };
    match invariant_kind {
        "gate_red_class" => {
            let sql = format!(
                "SELECT COUNT(*) FROM gates g
                 JOIN runs r ON r.id = g.run_id
                 WHERE r.phase = 'finished' AND r.started_at {op} ?1
                   AND (?2 IS NULL OR r.repo = ?2)
                   AND g.source = 'driver' AND g.red = 1 AND g.cached = 0
                   AND g.failure_class = ?3"
            );
            let n: i64 =
                db.conn()
                    .query_row(&sql, params![since_ts, repo, invariant_target], |r| {
                        r.get(0)
                    })?;
            Ok(n)
        }
        "block_class" => {
            let sql = format!(
                "SELECT COUNT(*) FROM events e
                 JOIN runs r ON r.id = e.run_id
                 WHERE r.phase = 'finished' AND r.started_at {op} ?1
                   AND (?2 IS NULL OR r.repo = ?2)
                   AND e.kind IN ('checkpoint_blocked','closeout_blocked','slice_blocked')
                   AND lower(e.payload) LIKE '%' || lower(?3) || '%'"
            );
            let n: i64 =
                db.conn()
                    .query_row(&sql, params![since_ts, repo, invariant_target], |r| {
                        r.get(0)
                    })?;
            Ok(n)
        }
        "finding_class" => {
            let sql = format!(
                "SELECT COUNT(*) FROM findings f
                 JOIN runs r ON r.id = f.run_id
                 WHERE r.phase = 'finished' AND r.started_at {op} ?1
                   AND (?2 IS NULL OR r.repo = ?2)
                   AND f.severity IN ('high','medium') AND f.disposition != 'rebutted'
                   AND f.category = ?3"
            );
            let n: i64 =
                db.conn()
                    .query_row(&sql, params![since_ts, repo, invariant_target], |r| {
                        r.get(0)
                    })?;
            Ok(n)
        }
        "overturn_class" => {
            let sql = format!(
                "SELECT COUNT(*) FROM log_entries rev
                 LEFT JOIN log_entries d
                   ON d.repo = rev.repo AND d.feature = rev.feature AND d.entry_id = rev.ref_id
                 WHERE rev.kind = 'review' AND rev.verdict = 'changed' AND rev.ts {op} ?1
                   AND (?2 IS NULL OR rev.repo = ?2)
                   AND (?3 = '*' OR lower(coalesce(d.title,'') || ' ' || coalesce(d.phase,''))
                        LIKE '%' || lower(?3) || '%')"
            );
            let n: i64 =
                db.conn()
                    .query_row(&sql, params![since_ts, repo, invariant_target], |r| {
                        r.get(0)
                    })?;
            Ok(n)
        }
        "retro_tune_step" => {
            let sql = format!(
                "SELECT COUNT(*) FROM retro_steps rs
                 JOIN runs ON runs.repo = rs.repo AND runs.feature = rs.feature
                 WHERE rs.step = ?3 AND rs.verdict IN ('tune','cut')
                   AND runs.phase = 'finished' AND runs.started_at {op} ?1
                   AND (?2 IS NULL OR runs.repo = ?2)"
            );
            let n: i64 =
                db.conn()
                    .query_row(&sql, params![since_ts, repo, invariant_target], |r| {
                        r.get(0)
                    })?;
            Ok(n)
        }
        "pack_section_over" => count_pack_section_over(db, repo, invariant_target, since_ts, op),
        other => Err(Error::Msg(format!("unsupported invariant kind {other}"))),
    }
}

fn count_pack_section_over(
    db: &Db,
    repo: Option<&str>,
    target: &str,
    since_ts: &str,
    op: &str,
) -> Result<i64> {
    let parts: Vec<&str> = target.split(':').collect();
    let role = parts[0];
    let section = parts[1];
    let limit: u64 = parts[2]
        .parse()
        .map_err(|_| Error::Msg(format!("invalid pack_section_over chars {:?}", parts[2])))?;
    let sql = format!(
        "SELECT w.pack_parts FROM workers w
         JOIN runs r ON r.id = w.run_id
         WHERE r.phase = 'finished' AND r.started_at {op} ?1
           AND (?2 IS NULL OR r.repo = ?2)
           AND w.role = ?3 AND w.pack_parts IS NOT NULL"
    );
    let mut stmt = db.conn().prepare(&sql)?;
    let rows = stmt.query_map(params![since_ts, repo, role], |r| r.get::<_, String>(0))?;
    let mut hits = 0_i64;
    for pack in rows.flatten() {
        let Ok(Value::Array(parts)) = serde_json::from_str::<Value>(&pack) else {
            continue;
        };
        for part in parts {
            let Some(obj) = part.as_object() else {
                continue;
            };
            if obj.get("section").and_then(Value::as_str) != Some(section) {
                continue;
            }
            let Some(c) = obj.get("chars").and_then(Value::as_u64) else {
                continue;
            };
            if c > limit {
                hits += 1;
            }
        }
    }
    Ok(hits)
}

pub fn evaluate(db: &Db, proposal: &ProposalRow) -> Result<EvaluatedProposal> {
    let repo = proposal.repo.as_deref();
    let elapsed_runs = count_finished_runs(db, repo, &proposal.created_at, false)?;
    let hits_since = count_hits(
        db,
        repo,
        &proposal.invariant_kind,
        &proposal.invariant_target,
        &proposal.created_at,
        false,
    )?;
    let verdict = verdict_for(
        &proposal.tier,
        &proposal.invariant_kind,
        hits_since,
        elapsed_runs,
        proposal.window_runs,
    )
    .to_string();
    Ok(EvaluatedProposal {
        id: proposal.id,
        scope: proposal.scope.clone(),
        tier: proposal.tier.clone(),
        title: proposal.title.clone(),
        invariant_kind: proposal.invariant_kind.clone(),
        invariant_target: proposal.invariant_target.clone(),
        window_runs: proposal.window_runs,
        baseline_runs: proposal.baseline_runs,
        baseline_hits: proposal.baseline_hits,
        status: proposal.status.clone(),
        elapsed_runs,
        hits_since,
        verdict,
    })
}

pub fn propose(db: &Db, input: &ProposeInput<'_>) -> Result<i64> {
    validate_scope(input.scope)?;
    validate_tier(input.tier)?;
    validate_window(input.window_runs)?;
    let (invariant_kind, invariant_target) = parse_invariant(input.invariant)?;
    match input.scope {
        "project" | "conventions" if input.repo.is_none() => {
            return Err(Error::Msg(format!("scope {} requires a repo", input.scope)));
        }
        "factory" if input.repo.is_some() => {
            return Err(Error::Msg("scope factory must not set a repo".into()));
        }
        _ => {}
    }
    let created_at = clock::now_rfc3339();
    let repo = input.repo.as_deref();
    let baseline_runs = count_finished_runs(db, repo, &created_at, true)?;
    let baseline_hits = if invariant_kind == "custom" {
        0
    } else {
        count_hits(
            db,
            repo,
            &invariant_kind,
            &invariant_target,
            &created_at,
            true,
        )?
    };
    let row = ProposalInsert {
        repo: input.repo.clone(),
        scope: input.scope.to_string(),
        tier: input.tier.to_string(),
        title: input.title.to_string(),
        scar_id: input.scar_id.map(str::to_string),
        invariant_kind,
        invariant_target,
        window_runs: input.window_runs,
        baseline_runs,
        baseline_hits,
        status: "active".into(),
        artifact_ref: input.artifact_ref.map(str::to_string),
        created_at,
    };
    db.insert_proposal(&row)
}

pub fn list_evaluated(db: &Db, all: bool) -> Result<Vec<EvaluatedProposal>> {
    let status = if all { None } else { Some("active") };
    let rows = db.proposals(status)?;
    rows.iter().map(|r| evaluate(db, r)).collect()
}

pub fn check_due(db: &Db) -> Result<Vec<EvaluatedProposal>> {
    Ok(list_evaluated(db, false)?
        .into_iter()
        .filter(|p| is_due_verdict(&p.verdict))
        .collect())
}

pub fn is_due_verdict(verdict: &str) -> bool {
    matches!(verdict, "fail_now" | "pass_due" | "prose_review_due")
}

pub fn close(db: &Db, id: i64, status: &str, note: Option<&str>) -> Result<()> {
    validate_close_status(status)?;
    let Some(row) = db.proposal(id)? else {
        return Err(Error::Msg(format!("unknown proposal #{id}")));
    };
    if row.status != "active" {
        return Err(Error::Msg(format!("proposal #{id} is not active")));
    }
    db.close_proposal(id, status, note)
}

pub fn repo_for_scope(scope: &str, repo_flag: Option<&Path>, cwd: &Path) -> Result<Option<String>> {
    validate_scope(scope)?;
    match scope {
        "factory" => Ok(None),
        "project" | "conventions" => {
            let root = match repo_flag {
                Some(p) => std::path::absolute(p)
                    .map_err(|e| Error::Msg(format!("absolute {}: {e}", p.display())))?,
                None => crate::paths::repo_root(cwd)?,
            };
            Ok(Some(
                root.canonicalize()
                    .unwrap_or(root)
                    .to_string_lossy()
                    .into_owned(),
            ))
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_section_over_malformed_target() {
        assert!(parse_invariant("pack_section_over:build").is_err());
        assert!(parse_invariant("pack_section_over:a:b:not-u64").is_err());
    }

    #[test]
    fn invalid_scope_tier_and_window() {
        assert!(validate_scope("bogus").is_err());
        assert!(validate_tier("bogus").is_err());
        assert!(validate_window(0).is_err());
    }

    #[test]
    fn verdict_fail_now_before_window() {
        assert_eq!(
            verdict_for("guardrail", "gate_red_class", 1, 1, 5),
            "fail_now"
        );
    }

    #[test]
    fn prose_kill_switch_not_pass_due() {
        assert_eq!(
            verdict_for("prose", "block_class", 0, 5, 5),
            "prose_review_due"
        );
        assert_ne!(verdict_for("prose", "block_class", 0, 5, 5), "pass_due");
    }

    #[test]
    fn guardrail_pass_due_after_window() {
        assert_eq!(
            verdict_for("guardrail", "gate_red_class", 0, 5, 5),
            "pass_due"
        );
    }

    #[test]
    fn tracking_before_window() {
        assert_eq!(
            verdict_for("guardrail", "gate_red_class", 0, 4, 5),
            "tracking"
        );
    }
}
