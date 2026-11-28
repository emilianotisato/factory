use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::Result;
use crate::db::Db;
use crate::error::{io, json};
use crate::learn::detect::{self, Scar, UnharvestedRepo};
use crate::learn::proposals::{self, EvaluatedProposal};
use crate::learn::sync::{self, SyncSummary};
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

fn run_sync(repo: Option<&Path>, as_json: &bool, out: &mut dyn Write) -> Result<i32> {
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    let summary = sync::sync(&db, &paths::data_dir(), repo, Path::new("."))?;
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
        Some(sync::sync(&db, &paths::data_dir(), repo, Path::new("."))?)
    };
    let scope_repo = scope_filter(args)?;
    let scars = detect::detect(&db, scope_repo.as_deref(), args.all_repos)?;
    let capped = detect::rank_and_cap(scars, args.all);
    let due_proposals = proposals::check_due(&db)?;
    let repos = repos_for_scan(&db, scope_repo.as_deref(), args.all_repos)?;
    let unharvested = detect::unharvested_shipped(&repos);

    if args.json {
        let body = LearnJson {
            sync: sync_summary,
            due_proposals: due_proposals.clone(),
            scars: capped.clone(),
            unharvested_shipped: unharvested,
        };
        let line = serde_json::to_string(&body).map_err(json("serialize learn"))?;
        writeln!(out, "{line}").map_err(io("stdout"))?;
    } else if capped.is_empty() && due_proposals.is_empty() {
        writeln!(out, "no signals above threshold").map_err(io("stdout"))?;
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
        for s in &capped {
            writeln!(out, "{} [{}] {}", s.detector, s.scope, s.title).map_err(io("stdout"))?;
        }
    }
    Ok(0)
}

fn scope_filter(args: &LearnArgs) -> Result<Option<PathBuf>> {
    if args.all_repos {
        return Ok(None);
    }
    if let Some(r) = &args.repo {
        return Ok(Some(std::path::absolute(r).map_err(|e| {
            crate::Error::Msg(format!("absolute {}: {e}", r.display()))
        })?));
    }
    if let Ok(root) = paths::repo_root(Path::new(".")) {
        return Ok(Some(std::path::absolute(&root).unwrap_or(root)));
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
    Ok(vec![std::path::absolute(p).map_err(|e| {
        crate::Error::Msg(format!("absolute {}: {e}", p.display()))
    })?])
}
