use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::Result;
use crate::db::Db;
use crate::error::{io, json};
use crate::learn::detect::{self, Scar, UnharvestedRepo};
use crate::learn::proposals::{self, EvaluatedProposal};
use crate::learn::sync::{self, SyncError, SyncSummary};
use crate::paths;
use crate::run::Run;
use clap::{Args, Subcommand};
use serde::Serialize;

#[derive(Args, Debug, Clone)]
pub struct LearnArgs {
    #[arg(long, value_name = "PATH")]
    pub repo: Option<PathBuf>,
    #[arg(long)]
    pub all_repos: bool,
    #[arg(long)]
    pub all: bool,
    #[arg(long)]
    pub no_sync: bool,
    #[arg(long)]
    pub json: bool,
    #[command(subcommand)]
    pub verb: Option<LearnVerb>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum LearnVerb {
    Sync {
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    Propose {
        #[arg(long)]
        scope: String,
        #[arg(long)]
        tier: String,
        #[arg(long)]
        title: String,
        #[arg(long = "invariant", value_name = "KIND:TARGET")]
        invariant: String,
        #[arg(long, default_value_t = 5)]
        window: i64,
        #[arg(long, value_name = "PATH")]
        repo: Option<PathBuf>,
        #[arg(long, value_name = "ID")]
        scar: Option<String>,
        #[arg(long, value_name = "REF")]
        artifact: Option<String>,
    },
    Proposals {
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    Check {
        #[arg(long)]
        json: bool,
    },
    Close {
        #[arg(value_name = "ID")]
        id: i64,
        #[arg(long)]
        status: String,
        #[arg(long)]
        note: Option<String>,
    },
}

#[derive(Serialize)]
struct LearnJson {
    window_features: usize,
    sync: Option<SyncSummary>,
    due_proposals: Vec<EvaluatedProposal>,
    scars: Vec<Scar>,
    unharvested_shipped: Vec<UnharvestedRepo>,
}

pub fn learn(args: &LearnArgs, out: &mut dyn Write) -> Result<i32> {
    match &args.verb {
        Some(LearnVerb::Sync {
            repo,
            json: as_json,
        }) => return run_sync(repo.as_deref(), as_json, out),
        Some(LearnVerb::Propose {
            scope,
            tier,
            title,
            invariant,
            window,
            repo,
            scar,
            artifact,
        }) => {
            return run_propose(
                proposals::ProposeInput {
                    scope,
                    tier,
                    title,
                    invariant,
                    window_runs: *window,
                    repo: None,
                    scar_id: scar.as_deref(),
                    artifact_ref: artifact.as_deref(),
                },
                repo.as_deref(),
                out,
            );
        }
        Some(LearnVerb::Proposals { all, json }) => return run_proposals(*all, *json, out),
        Some(LearnVerb::Check { json }) => return run_check(*json, out),
        Some(LearnVerb::Close { id, status, note }) => {
            return run_close(*id, status, note.as_deref(), out);
        }
        None => {}
    }
    run_default(args, out)
}

fn sync_error_field(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

fn write_sync_errors(errors: &[SyncError], err: &mut dyn Write) {
    for e in errors {
        let repo = sync_error_field(&e.repo);
        let feature = e
            .feature
            .as_deref()
            .map(sync_error_field)
            .unwrap_or_else(|| "-".into());
        let step = sync_error_field(&e.step);
        let msg = sync_error_field(&e.message);
        let _ = writeln!(err, "learn sync: {repo} {feature} {step}: {msg}");
    }
}

fn run_sync(repo: Option<&Path>, as_json: &bool, out: &mut dyn Write) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    let summary = sync::sync(&db, &paths::data_dir(), repo, Path::new("."))?;
    write_sync_errors(&summary.errors, &mut std::io::stderr());
    if *as_json {
        let line = serde_json::to_string(&summary).map_err(json("serialize learn sync"))?;
        writeln!(out, "{line}").map_err(io("stdout"))?;
    } else {
        let mut line = format!(
            "synced {} repos: {} log entries, {} retro steps, {} gates classified, {} cursor runs repaired",
            summary.repos,
            summary.log_entries,
            summary.retro_steps,
            summary.gates_classified,
            summary.cursor_repaired
        );
        if summary.cursor_skipped > 0 {
            line.push_str(&format!(" ({} skipped)", summary.cursor_skipped));
        }
        writeln!(out, "{line}").map_err(io("stdout"))?;
    }
    Ok(0)
}

fn user_error(e: Error) -> Result<i32> {
    Err(e)
}

fn run_propose(
    mut input: proposals::ProposeInput<'_>,
    repo_flag: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    input.repo = match proposals::repo_for_scope(input.scope, repo_flag, Path::new(".")) {
        Ok(r) => r,
        Err(e) => return user_error(e),
    };
    let id = match proposals::propose(&db, &input) {
        Ok(id) => id,
        Err(e) => return user_error(e),
    };
    writeln!(out, "proposal #{id}").map_err(io("stdout"))?;
    Ok(0)
}

fn run_proposals(all: bool, as_json: bool, out: &mut dyn Write) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    let rows = proposals::list_evaluated(&db, all)?;
    if as_json {
        let line = serde_json::to_string(&rows).map_err(json("serialize proposals"))?;
        writeln!(out, "{line}").map_err(io("stdout"))?;
    } else {
        for p in &rows {
            writeln!(
                out,
                "#{id} {scope} {tier} {:?} {elapsed}/{window} hits={hits} {verdict}",
                p.title,
                id = p.id,
                scope = p.scope,
                tier = p.tier,
                elapsed = p.elapsed_runs,
                window = p.window_runs,
                hits = p.hits_since,
                verdict = p.verdict,
            )
            .map_err(io("stdout"))?;
        }
    }
    Ok(0)
}

fn run_check(as_json: bool, out: &mut dyn Write) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    let due = proposals::check_due(&db)?;
    if as_json {
        let line = serde_json::to_string(&due).map_err(json("serialize learn check"))?;
        writeln!(out, "{line}").map_err(io("stdout"))?;
    } else if due.is_empty() {
        writeln!(out, "no proposals due").map_err(io("stdout"))?;
    } else {
        for p in &due {
            writeln!(
                out,
                "#{id} {scope} {tier} {:?} {elapsed}/{window} hits={hits} {verdict}",
                p.title,
                id = p.id,
                scope = p.scope,
                tier = p.tier,
                elapsed = p.elapsed_runs,
                window = p.window_runs,
                hits = p.hits_since,
                verdict = p.verdict,
            )
            .map_err(io("stdout"))?;
        }
    }
    Ok(0)
}

fn run_close(id: i64, status: &str, note: Option<&str>, out: &mut dyn Write) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    match proposals::close(&db, id, status, note) {
        Ok(()) => {
            writeln!(out, "closed proposal #{id}").map_err(io("stdout"))?;
            Ok(0)
        }
        Err(e) => user_error(e),
    }
}

fn run_default(args: &LearnArgs, out: &mut dyn Write) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    let sync_summary = if args.no_sync {
        None
    } else {
        let repo = args.repo.as_deref();
        let summary = sync::sync(&db, &paths::data_dir(), repo, Path::new("."))?;
        write_sync_errors(&summary.errors, &mut std::io::stderr());
        Some(summary)
    };
    let scope_repo = scope_filter(args)?;
    let scars = detect::detect(&db, scope_repo.as_deref(), args.all_repos)?;
    let capped = detect::rank_and_cap(scars, args.all);
    let due_proposals = proposals::check_due(&db)?;
    let repos = repos_for_scan(&db, scope_repo.as_deref(), args.all_repos)?;
    let unharvested = detect::unharvested_shipped(&repos);

    if args.json {
        let body = LearnJson {
            window_features: detect::WINDOW_FEATURES,
            sync: sync_summary,
            due_proposals: due_proposals.clone(),
            scars: capped.clone(),
            unharvested_shipped: unharvested,
        };
        let line = serde_json::to_string(&body).map_err(json("serialize learn"))?;
        writeln!(out, "{line}").map_err(io("stdout"))?;
    } else if capped.is_empty() && due_proposals.is_empty() {
        writeln!(
            out,
            "no signals above threshold in each repo's last {} features",
            detect::WINDOW_FEATURES
        )
        .map_err(io("stdout"))?;
    } else {
        for p in &due_proposals {
            writeln!(
                out,
                "proposal #{id} {scope} {tier} {:?} {elapsed}/{window} hits={hits} {verdict}",
                p.title,
                id = p.id,
                scope = p.scope,
                tier = p.tier,
                elapsed = p.elapsed_runs,
                window = p.window_runs,
                hits = p.hits_since,
                verdict = p.verdict,
            )
            .map_err(io("stdout"))?;
        }
        if !capped.is_empty() {
            writeln!(
                out,
                "scars from each repo's last {} features",
                detect::WINDOW_FEATURES
            )
            .map_err(io("stdout"))?;
            for s in &capped {
                for line in format_scar_lines(s) {
                    writeln!(out, "{line}").map_err(io("stdout"))?;
                }
            }
        }
        if let Some(line) = format_unharvested_line(&unharvested) {
            writeln!(out, "{line}").map_err(io("stdout"))?;
        }
    }
    Ok(0)
}

fn repo_basename(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
}

fn repo_label(repos: &[String]) -> String {
    match repos {
        [] => String::new(),
        [only] => format!("({}) ", repo_basename(only)),
        many => format!("({} repos) ", many.len()),
    }
}

fn format_scar_lines(s: &Scar) -> Vec<String> {
    let mut lines = vec![format!(
        "{} [{}] {}{} — {} (tier: {}, score: {})",
        s.detector,
        s.scope,
        repo_label(&s.repos),
        s.title,
        s.detail,
        s.recommended_tier,
        s.score,
    )];
    if !s.evidence_refs.is_empty() {
        let take = s.evidence_refs.len().min(3);
        let shown = s.evidence_refs[..take].join(", ");
        let rem = s.evidence_count.saturating_sub(take as u64);
        let suffix = if rem > 0 {
            format!(" (+{rem} more)")
        } else {
            String::new()
        };
        lines.push(format!("  refs: {shown}{suffix}"));
    }
    lines
}

fn format_unharvested_line(unharvested: &[UnharvestedRepo]) -> Option<String> {
    if unharvested.is_empty() {
        return None;
    }
    let mut sorted: Vec<&UnharvestedRepo> = unharvested.iter().collect();
    sorted.sort_by_key(|u| (Reverse(u.count), repo_basename(&u.repo), u.repo.as_str()));
    let total: u64 = sorted.iter().map(|u| u.count).sum();
    let mut items = sorted
        .iter()
        .take(5)
        .map(|u| format!("{} ({})", repo_basename(&u.repo), u.count))
        .collect::<Vec<_>>()
        .join(", ");
    if sorted.len() > 5 {
        items.push_str(", ...");
    }
    Some(format!(
        "unharvested shipped: {total} across {} repo(s) — {items}",
        unharvested.len()
    ))
}

fn scope_filter(args: &LearnArgs) -> Result<Option<PathBuf>> {
    if args.all_repos {
        return Ok(None);
    }
    if let Some(r) = &args.repo {
        return Ok(Some(crate::learn::canonical_repo_root(r)?));
    }
    if let Ok(root) = paths::repo_root(Path::new(".")) {
        return Ok(Some(crate::learn::canonical_repo_root(&root)?));
    }
    Ok(None)
}

fn repos_for_scan(db: &Db, scope_repo: Option<&Path>, all_repos: bool) -> Result<Vec<PathBuf>> {
    if all_repos || scope_repo.is_none() {
        let mut set = BTreeSet::new();
        for sql in [
            "SELECT DISTINCT repo FROM runs",
            "SELECT DISTINCT CAST(repo AS TEXT) FROM retros",
        ] {
            let mut stmt = db.conn().prepare(sql)?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            for row in rows.flatten() {
                let p = PathBuf::from(&row);
                if p.is_dir() {
                    set.insert(std::path::absolute(&p).unwrap_or(p));
                }
            }
        }
        return Ok(set.into_iter().collect());
    }
    let p = scope_repo.unwrap();
    Ok(vec![crate::learn::canonical_repo_root(p)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_scar(repos: Vec<String>, refs: Vec<String>) -> Scar {
        Scar {
            id: "s1".into(),
            scope: "project".into(),
            detector: "gate_red_rate".into(),
            repos,
            title: "High checkpoint gate red rate".into(),
            detail: "5/5 red (100%)".into(),
            evidence_count: 5,
            evidence_refs: refs,
            recommended_tier: "guardrail".into(),
            suggested_invariant: "guard: test".into(),
            score: 10,
        }
    }

    #[test]
    fn repo_label_formats_zero_one_fallback_and_many() {
        assert_eq!(repo_label(&[]), "");
        assert_eq!(repo_label(&["/tmp/work/alpha".into()]), "(alpha) ");
        assert_eq!(repo_label(&["/".into()]), "(/) ");
        assert_eq!(repo_label(&["/a".into(), "/b".into()]), "(2 repos) ");
    }

    #[test]
    fn format_scar_lines_handles_empty_short_and_capped_refs() {
        let empty = format_scar_lines(&sample_scar(vec![], vec![]));
        assert_eq!(
            empty,
            vec![
                "gate_red_rate [project] High checkpoint gate red rate — 5/5 red (100%) (tier: guardrail, score: 10)"
            ]
        );

        let three = format_scar_lines(&sample_scar(
            vec!["/work/demo".into()],
            vec!["r1".into(), "r2".into(), "r3".into()],
        ));
        assert_eq!(
            three,
            vec![
                "gate_red_rate [project] (demo) High checkpoint gate red rate — 5/5 red (100%) (tier: guardrail, score: 10)",
                "  refs: r1, r2, r3 (+2 more)",
            ]
        );

        let mut exact_three = sample_scar(
            vec!["/work/demo".into()],
            vec!["r1".into(), "r2".into(), "r3".into()],
        );
        exact_three.evidence_count = 3;
        assert_eq!(
            format_scar_lines(&exact_three),
            vec![
                "gate_red_rate [project] (demo) High checkpoint gate red rate — 5/5 red (100%) (tier: guardrail, score: 10)",
                "  refs: r1, r2, r3",
            ]
        );

        let five = format_scar_lines(&sample_scar(
            vec!["/work/a".into(), "/work/b".into()],
            vec![
                "r1".into(),
                "r2".into(),
                "r3".into(),
                "r4".into(),
                "r5".into(),
            ],
        ));
        assert_eq!(
            five,
            vec![
                "gate_red_rate [project] (2 repos) High checkpoint gate red rate — 5/5 red (100%) (tier: guardrail, score: 10)",
                "  refs: r1, r2, r3 (+2 more)",
            ]
        );

        let mut heavy = sample_scar(
            vec!["/work/demo".into()],
            (1..=10).map(|i| format!("r{i}")).collect(),
        );
        heavy.evidence_count = 140;
        let heavy_lines = format_scar_lines(&heavy);
        assert_eq!(heavy_lines[1], "  refs: r1, r2, r3 (+137 more)");
    }

    #[test]
    fn format_unharvested_line_sorts_and_caps_at_five() {
        assert_eq!(format_unharvested_line(&[]), None);

        let repos = vec![
            UnharvestedRepo {
                repo: "/work/zeta".into(),
                count: 2,
            },
            UnharvestedRepo {
                repo: "/work/alpha".into(),
                count: 2,
            },
            UnharvestedRepo {
                repo: "/work/top".into(),
                count: 5,
            },
            UnharvestedRepo {
                repo: "/work/mid".into(),
                count: 3,
            },
            UnharvestedRepo {
                repo: "/work/beta".into(),
                count: 1,
            },
            UnharvestedRepo {
                repo: "/work/omega".into(),
                count: 1,
            },
        ];
        assert_eq!(
            format_unharvested_line(&repos).as_deref(),
            Some(
                "unharvested shipped: 14 across 6 repo(s) — top (5), mid (3), alpha (2), zeta (2), beta (1), ..."
            )
        );
    }

    #[test]
    fn write_sync_errors_formats_feature_and_repo_level_lines() {
        let errors = vec![
            SyncError {
                repo: "/work/demo".into(),
                feature: Some("001".into()),
                step: "log".into(),
                message: "is a\ndirectory".into(),
            },
            SyncError {
                repo: "/work/demo".into(),
                feature: None,
                step: "gates".into(),
                message: "db locked".into(),
            },
        ];
        let mut buf = Vec::new();
        write_sync_errors(&errors, &mut buf);
        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "learn sync: /work/demo 001 log: is a directory\nlearn sync: /work/demo - gates: db locked\n",
        );

        let mut buf2 = Vec::new();
        write_sync_errors(
            &[SyncError {
                repo: "/work/demo\nforked".into(),
                feature: None,
                step: "log".into(),
                message: "x".into(),
            }],
            &mut buf2,
        );
        let line = String::from_utf8(buf2).unwrap();
        assert_eq!(
            line.lines().count(),
            1,
            "repo newline must not split stderr"
        );
        assert!(line.starts_with("learn sync: /work/demo forked "));
    }
}
