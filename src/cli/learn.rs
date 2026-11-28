use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};

use crate::Result;
use crate::db::Db;
use crate::error::{io, json};
use crate::learn::sync;
use crate::paths;
use crate::run::Run;

#[derive(Args, Debug, Clone)]
pub struct LearnArgs {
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
}

pub fn learn(args: &LearnArgs, out: &mut dyn Write) -> Result<i32> {
    let LearnVerb::Sync {
        repo,
        json: as_json,
    } = match &args.verb {
        Some(v) => v.clone(),
        None => {
            return Err(crate::Error::Msg(
                "learn: pass a subcommand (try `learn sync`)".into(),
            ));
        }
    };
    let db = Db::open(&Run::db_path(&paths::data_dir()))?;
    let summary = sync::sync(&db, &paths::data_dir(), repo.as_deref(), Path::new("."))?;
    if as_json {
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
