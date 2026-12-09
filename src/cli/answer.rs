//! The owner's half of a parked run: answer a block or a preflight ask, then wake the driver.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;

use crate::answers::{self, Answer};
use crate::config::{self, CiMode};
use crate::docs::{log, preflight, state};
use crate::error::io;
use crate::events::EventKind;
use crate::provider::{self, Provider, ReviewProvider};
use crate::quota::{self, Hold};
use crate::run::{self, Phase, Run};
use crate::{Error, Result, clock, daemon, paths, scheduler};

#[derive(Args, Debug, Clone)]
pub struct AnswerArgs {
    /// `BLOCK-n` or `ASK-n`
    pub id: String,
    /// The answer, as one argument or several words
    #[arg(required = true, trailing_var_arg = true)]
    pub text: Vec<String>,
    /// The run an `ASK-n` belongs to, when more than one open run asked it
    #[arg(long, value_name = "RUN")]
    pub run: Option<String>,
    /// The feature a `BLOCK-n` belongs to, when it is open in more than one
    #[arg(long, value_name = "NNN")]
    pub feature: Option<String>,
}

pub fn answer(args: &AnswerArgs, out: &mut dyn Write) -> Result<i32> {
    let cwd = std::env::current_dir().map_err(io("current directory"))?;
    let repo = paths::repo_root(&cwd)?;
    let data_dir = paths::data_dir();
    let id = args.id.trim().to_ascii_uppercase();
    let text = args.text.join(" ").trim().to_string();
    if text.is_empty() {
        return Err(Error::Msg("the answer is empty".into()));
    }
    if id.starts_with("BLOCK-") {
        answer_block(&repo, &data_dir, &id, &text, args.feature.as_deref(), out)
    } else if id.starts_with("ASK-") {
        answer_ask(&repo, &data_dir, &id, &text, args.run.as_deref(), out)
    } else {
        Err(Error::Msg(format!(
            "`{}` is neither BLOCK-n nor ASK-n",
            args.id
        )))
    }
}

fn answer_block(
    repo: &Path,
    data_dir: &Path,
    id: &str,
    text: &str,
    feature: Option<&str>,
    out: &mut dyn Write,
) -> Result<i32> {
    let wanted = feature
        .map(|f| f.trim().parse::<u32>())
        .transpose()
        .map_err(|_| {
            Error::Msg(format!(
                "--feature takes a feature number, not `{}`",
                feature.unwrap_or("")
            ))
        })?;
    let mut hits: Vec<(PathBuf, answers::BlockEntry)> = Vec::new();
    for dir in feature_dirs(repo)? {
        if wanted.is_some_and(|n| feature_number(&dir).ok().and_then(|d| d.parse().ok()) != Some(n))
        {
            continue;
        }
        if let Some(e) = answers::find(&dir, id)? {
            hits.push((dir, e));
        }
    }
    if hits.is_empty() {
        writeln!(
            out,
            "no {id} under {}: a block is a `kind: block` entry in a feature's log.jsonl",
            rel(repo, &repo.join("docs/features"))
        )
        .map_err(io("stdout"))?;
        return Ok(1);
    }
    let at = |e: &answers::BlockEntry| format!("{} line {}", rel(repo, &e.path), e.line);
    // Block ids restart per feature, so a resolved one of the same id is another block.
    let mut open: Vec<(PathBuf, answers::BlockEntry)> =
        hits.iter().filter(|(_, e)| !e.resolved).cloned().collect();
    if open.is_empty() {
        return answer_resolved(repo, data_dir, id, &hits, out);
    }
    if open.len() > 1 {
        // The parked run's feature first: that is the block a driver waits on.
        let mut parked = Vec::new();
        for (dir, e) in &open {
            let feature = feature_number(dir)?;
            if Run::find_resumable(data_dir, repo, &feature)?
                .is_some_and(|r| r.state().phase == Phase::WaitingOwner)
            {
                parked.push((dir.clone(), e.clone()));
            }
        }
        if !parked.is_empty() {
            open = parked;
        }
    }
    if open.len() > 1 {
        writeln!(
            out,
            "{id} is open in {} places — nothing resolved; name one with `--feature NNN`:",
            open.len()
        )
        .map_err(io("stdout"))?;
        for (_, e) in &open {
            writeln!(out, "  {} — {}", at(e), e.title).map_err(io("stdout"))?;
        }
        return Ok(1);
    }
    let (feature_dir, entry) = open.remove(0);
    let where_ = at(&entry);
    // What can refuse goes first: a block naming a slice with no file writes nothing.
    if let Some(n) = entry.slice {
        slice_file(&feature_dir, n)?;
    }
    let slice = entry.slice;
    let now = clock::now_rfc3339();
    let feature = feature_number(&feature_dir)?;
    let mut run = Run::find_resumable(data_dir, repo, &feature)?;
    // The answer file goes first, or a driver reading `building` takes the slice for a dead worker's.
    if let Some(run) = &mut run {
        answers::write(
            run.dir(),
            &Answer {
                id: id.to_string(),
                slice: entry.slice,
                text: text.to_string(),
                at: now.clone(),
            },
        )?;
        run.emit(EventKind::BlockAnswered {
            id: id.to_string(),
            slice: entry.slice,
            text: text.to_string(),
        })?;
    }
    // The `answer` entry before the flip: the respawned worker's pack quotes it from the log.
    answers::resolve(&feature_dir, &entry, text)?;
    if entry.title.starts_with(crate::testguard::BLOCK_PREFIX)
        && crate::testguard::is_allow_answer(text)
        && let Some(run) = &mut run
    {
        crate::testguard::sync_allow_answers(run, &feature_dir)?;
    }
    writeln!(out, "{id} resolved ({where_}): {text}").map_err(io("stdout"))?;
    deliver(repo, &feature_dir, &feature, slice, run, out)?;
    Ok(0)
}

/// Finishes a retry that failed after its `answer` entry landed; anything else is refused.
fn answer_resolved(
    repo: &Path,
    data_dir: &Path,
    id: &str,
    hits: &[(PathBuf, answers::BlockEntry)],
    out: &mut dyn Write,
) -> Result<i32> {
    let at = |e: &answers::BlockEntry| format!("{} line {}", rel(repo, &e.path), e.line);
    for (dir, e) in hits {
        let feature = feature_number(dir)?;
        let Some(run) = Run::find_resumable(data_dir, repo, &feature)? else {
            continue;
        };
        if answers::read(run.dir(), id)?.is_none_or(|a| a.slice != e.slice) {
            continue;
        }
        let blocked = match e.slice {
            Some(n) => slice_status(dir, n)?.as_deref() == Some("blocked"),
            None => false,
        };
        let unwoken = run.state().phase == Phase::WaitingOwner
            && !run.state().driver_alive()
            && !matches!(quota::hold(&run)?, Some(Hold::Budget { .. }));
        if blocked || unwoken {
            writeln!(
                out,
                "{id} is resolved ({}) and run {} holds its answer — finishing it",
                at(e),
                run.id()
            )
            .map_err(io("stdout"))?;
            deliver(repo, dir, &feature, e.slice, Some(run), out)?;
            return Ok(0);
        }
    }
    writeln!(out, "{id} is already resolved ({})", at(&hits[0].1)).map_err(io("stdout"))?;
    Ok(1)
}

fn deliver(
    repo: &Path,
    feature_dir: &Path,
    feature: &str,
    slice: Option<u32>,
    run: Option<Run>,
    out: &mut dyn Write,
) -> Result<()> {
    if let Some(n) = slice {
        let file = state::path(feature_dir);
        match slice_status(feature_dir, n)? {
            Some(s) if s == "blocked" => {
                state::set(feature_dir, &[(&format!("slices.{n}.status"), "building")])?;
                writeln!(out, "slice {n:02} → building ({})", rel(repo, &file))
                    .map_err(io("stdout"))?;
            }
            status => {
                writeln!(
                    out,
                    "slice {n:02} is {}: left as is ({})",
                    status.as_deref().unwrap_or("without a status"),
                    rel(repo, &file)
                )
                .map_err(io("stdout"))?;
            }
        }
    }
    match run {
        None => {
            writeln!(
                out,
                "no open run for PRD-{feature} — `factory run {feature}` starts one"
            )
            .map_err(io("stdout"))?;
        }
        Some(run) => wake(&run, out)?,
    }
    Ok(())
}

fn slice_status(feature_dir: &Path, n: u32) -> Result<Option<String>> {
    Ok(state::read(feature_dir)?.and_then(|s| s.slices.get(&n).map(|s| s.status.clone())))
}

/// Whether a failed earlier try already logged this ask's answer.
fn preflight_logged(entries: &[log::Entry], title: &str, text: &str) -> bool {
    let chose = format!("**Chose:** {text}");
    entries
        .iter()
        .any(|e| e.kind == log::Kind::Ask && e.title == title && e.body.lines().any(|l| l == chose))
}

fn answer_ask(
    repo: &Path,
    data_dir: &Path,
    id: &str,
    text: &str,
    only: Option<&str>,
    out: &mut dyn Write,
) -> Result<i32> {
    // ASK ids restart per run, so every open run that asked this one is a candidate.
    let mut asked: Vec<(Run, String, bool)> = Vec::new();
    for s in run::list_open(data_dir, repo)?.into_iter().rev() {
        if only.is_some_and(|o| o != s.id.as_str()) {
            continue;
        }
        let run = Run::open(data_dir, s.id.as_str())?;
        let item = run.events()?.into_iter().find_map(|e| match e.kind {
            EventKind::AskOpened { id: i, text } if i == id => Some(text),
            _ => None,
        });
        if let Some(item) = item {
            let answered = answers::read(run.dir(), id)?.is_some();
            asked.push((run, item, answered));
        }
    }
    let waiting = asked.iter().filter(|(_, _, answered)| !answered).count();
    if waiting > 1 {
        writeln!(
            out,
            "{waiting} open runs wait on {id} — nothing answered; name one with `factory answer {id} --run <id> \"<text>\"`:"
        )
        .map_err(io("stdout"))?;
        for (run, item, _) in asked.iter().filter(|(_, _, answered)| !answered) {
            writeln!(out, "  {} (PRD-{}) — {item}", run.id(), run.state().feature)
                .map_err(io("stdout"))?;
        }
        return Ok(1);
    }
    let Some(i) = asked.iter().position(|(_, _, answered)| !answered) else {
        // A retry whose wake failed: every ask on file, the parked run without a driver.
        if let Some((run, _, _)) = asked.iter().find(|(run, _, _)| {
            run.state().phase == Phase::WaitingOwner && !run.state().driver_alive()
        }) && answers::asks_pending(run)?.is_empty()
        {
            writeln!(out, "{id} is answered and run {} has no driver", run.id())
                .map_err(io("stdout"))?;
            wake(run, out)?;
            return Ok(0);
        }
        writeln!(out, "no open run of this repo waits on {id}").map_err(io("stdout"))?;
        return Ok(1);
    };
    let (mut run, item, _) = asked.swap_remove(i);
    if item.starts_with(preflight::CI_MODE_ASK_PREFIX) && !ci_mode_answer(&mut run, id, text, out)?
    {
        return Ok(1);
    }
    if item.starts_with(preflight::REVIEW_ASK_PREFIX) && !review_answer(&mut run, id, text, out)? {
        return Ok(1);
    }
    if item.starts_with(preflight::WORKER_ASK_PREFIX) && !worker_answer(&mut run, id, text, out)? {
        return Ok(1);
    }
    let now = clock::now_rfc3339();
    let feature = run.state().feature.clone();
    let dir = feature_dir(repo, &feature)?;
    // The answer file goes last: it takes the ask off the list, so a failed try leaves it open.
    let title = format!("Preflight {id}: {item}");
    let (logged, _) = log::entries(&dir)?;
    if !preflight_logged(&logged, &title, text) {
        let mut entry = log::Entry::new(
            log::Kind::Ask,
            &title,
            &format!(
                "**Chose:** {text}\n**Because:** the owner's answer to a preflight ask, before any slice started.\n**Review:** no\n"
            ),
        );
        entry.phase = Some("preflight".to_string());
        log::add(&dir, entry)?;
    }
    let emitted = run.events()?.into_iter().any(
        |e| matches!(&e.kind, EventKind::AskAnswered { id: i, text: t } if i == id && t == text),
    );
    if !emitted {
        run.emit(EventKind::AskAnswered {
            id: id.to_string(),
            text: text.to_string(),
        })?;
    }
    answers::write(
        run.dir(),
        &Answer {
            id: id.to_string(),
            slice: None,
            text: text.to_string(),
            at: now,
        },
    )?;
    writeln!(
        out,
        "{id} answered: {text} — noted in {}",
        rel(repo, &log::path(&dir))
    )
    .map_err(io("stdout"))?;
    let remaining = answers::asks_pending(&run)?;
    if remaining.is_empty() {
        writeln!(out, "every ask answered — the run proceeds").map_err(io("stdout"))?;
        wake(&run, out)?;
    } else {
        writeln!(
            out,
            "{} ask(s) still open: {}",
            remaining.len(),
            remaining
                .iter()
                .map(|(i, _)| i.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
        .map_err(io("stdout"))?;
    }
    Ok(0)
}

/// `local` and `remote` are saved for every repo, `proceed` is remote for this run only; false leaves the ask open.
fn ci_mode_answer(run: &mut Run, id: &str, text: &str, out: &mut dyn Write) -> Result<bool> {
    let (mode, saved) = match text.trim().to_ascii_lowercase().as_str() {
        "local" => (CiMode::Local, true),
        "remote" => (CiMode::Remote, true),
        "proceed" => (CiMode::Remote, false),
        _ => {
            writeln!(
                out,
                "{id} not answered: {text:?} is not a ci mode — answer `local`, `remote` or `proceed`"
            )
            .map_err(io("stdout"))?;
            return Ok(false);
        }
    };
    let source = if saved {
        let path = config::write_ci_mode(&paths::config_dir(), mode)?;
        writeln!(out, "ci mode {mode} saved to {}", path.display()).map_err(io("stdout"))?;
        config::Source::User
    } else {
        writeln!(
            out,
            "ci mode {mode} for this run only; config.toml left unset"
        )
        .map_err(io("stdout"))?;
        config::Source::Default
    };
    run.set_ci_mode(Some(mode))?;
    super::run::set_knob(run, "ci", serde_json::json!(mode), source)?;
    Ok(true)
}

/// A provider or `none` is saved for every repo, `proceed` skips the second opinion for this run only; false leaves
/// the ask open.
fn review_answer(run: &mut Run, id: &str, text: &str, out: &mut dyn Write) -> Result<bool> {
    let answer = text.trim();
    let lower = answer.to_ascii_lowercase();
    if lower == "proceed" {
        run.set_review_override(Some(ReviewProvider::None))?;
        writeln!(
            out,
            "second opinion skipped for this run only; config.toml left unset"
        )
        .map_err(io("stdout"))?;
        return Ok(true);
    }
    let set = |key: &str, v: Option<&str>| config::Patch {
        table: "review".into(),
        key: key.into(),
        value: v.map(|v| toml::Value::String(v.into())),
    };
    if lower == "none" {
        let path = config::patch(
            &paths::config_dir(),
            &[set("provider", Some("none")), set("agent", None)],
        )?;
        run.set_review_override(Some(ReviewProvider::None))?;
        writeln!(out, "second opinion disabled, saved to {}", path.display())
            .map_err(io("stdout"))?;
        return Ok(true);
    }
    let (p, model, effort) = match review_choice(answer) {
        Ok(c) => c,
        Err(why) => {
            writeln!(
                out,
                "{id} not answered: {why} — answer `<provider>`, `<provider>:<model>` or `<provider>:<model>:<effort>` \
                 with a provider of `claude`, `codex`, `cursor`, `agy` or `opencode`; `none`; or `proceed`"
            )
            .map_err(io("stdout"))?;
            return Ok(false);
        }
    };
    let path = config::patch(
        &paths::config_dir(),
        &[
            set("provider", Some(p.as_str())),
            set("model", Some(&model)),
            set("effort", effort.as_deref()),
            set("agent", None),
        ],
    )?;
    run.set_review_override(None)?;
    let effort = effort.map_or(String::new(), |e| format!(" at {e} effort"));
    writeln!(
        out,
        "second opinion from {p} with {model}{effort}, saved to {}",
        path.display()
    )
    .map_err(io("stdout"))?;
    Ok(true)
}

/// A provider is saved as `[workers]` for every repo, `proceed` runs the first installed CLI with a default model for
/// this run only; either way the run keeps what it resolved. False leaves the ask open.
fn worker_answer(run: &mut Run, id: &str, text: &str, out: &mut dyn Write) -> Result<bool> {
    let answer = text.trim();
    if answer.eq_ignore_ascii_case("proceed") {
        let Some(d) = provider::detect_installed()
            .into_iter()
            .find(|d| !d.provider.default_model().is_empty())
        else {
            writeln!(
                out,
                "{id} not answered: no CLI with a default model is on PATH — install one, or name a provider and model \
                 as `<provider>:<model>`, or run `factory setup workers`"
            )
            .map_err(io("stdout"))?;
            return Ok(false);
        };
        let w = config::ResolvedWorker::defaults(d.provider);
        writeln!(
            out,
            "every worker runs on {w} for this run only; config.toml left unset"
        )
        .map_err(io("stdout"))?;
        run.set_worker_config(Some(config::ResolvedWorkers::uniform(w)))?;
        super::run::set_worker_knobs(run, None, out)?;
        return Ok(true);
    }
    let choice = if answer.contains('=') {
        Err("a role is set with `factory setup workers --role <role>`, not here".to_string())
    } else {
        config::parse_provider_choice(answer)
    };
    let (p, model, effort) = match choice {
        Ok(c) => c,
        Err(why) => {
            writeln!(
                out,
                "{id} not answered: {why} — answer `<provider>`, `<provider>:<model>` or `<provider>:<model>:<effort>` \
                 with a provider of `claude`, `codex`, `cursor`, `agy` or `opencode`; or `proceed`"
            )
            .map_err(io("stdout"))?;
            return Ok(false);
        }
    };
    let config_dir = paths::config_dir();
    let mut planned = config::load(&config_dir)?;
    // The ask fires only while `[workers]` names no provider, and such a table holds Claude's model and effort.
    let (model, effort) = match p {
        Provider::Claude => (
            model.or_else(|| planned.config.workers.model.clone()),
            effort.or_else(|| planned.config.workers.effort.clone()),
        ),
        _ => (model, effort),
    };
    let model = model.unwrap_or_else(|| p.default_model().to_string());
    let env_provider = std::env::var(config::WORKER_PROVIDER_ENV)
        .ok()
        .and_then(|v| v.trim().parse::<Provider>().ok());
    let clears = config::stale_role_clears(&planned, env_provider, p);
    let table = &mut planned.config.workers;
    table.provider = Some(p);
    table.model = Some(model.clone());
    table.effort = effort.clone();
    config::clear_stale_roles_in_memory(&mut planned, &clears);
    let Some(resolved) = config::resolve_workers(&planned, &[]).0 else {
        return Err(Error::Msg(format!(
            "[workers] provider {p} leaves a role with no provider"
        )));
    };
    let refused = preflight::worker_refusals(&resolved);
    if !refused.is_empty() {
        writeln!(
            out,
            "{id} not answered: {} — config.toml left as it was",
            refused.join("; ")
        )
        .map_err(io("stdout"))?;
        return Ok(false);
    }
    let set = |key: &str, v: Option<&str>| config::Patch {
        table: "workers".into(),
        key: key.into(),
        value: v.map(|v| toml::Value::String(v.into())),
    };
    let mut patches = vec![
        set("provider", Some(p.as_str())),
        set("model", Some(&model)),
        set("effort", effort.as_deref()),
    ];
    patches.extend(clears.iter().cloned());
    let path = config::patch(&config_dir, &patches)?;
    let loaded = config::load(&config_dir)?;
    run.set_worker_config(Some(resolved.clone()))?;
    super::run::set_worker_knobs(run, Some(&loaded), out)?;
    writeln!(
        out,
        "workers: {}; [workers] saved to {}",
        preflight::workers_line(&resolved),
        path.display()
    )
    .map_err(io("stdout"))?;
    for e in &clears {
        writeln!(out, "  [{}] {} removed", e.table, e.key).map_err(io("stdout"))?;
    }
    Ok(true)
}

/// `<provider>[:<model>[:<effort>]]`: the model defaults to the provider's, the effort is left to the CLI.
fn review_choice(answer: &str) -> std::result::Result<(Provider, String, Option<String>), String> {
    let (p, model, effort) = config::parse_provider_choice(answer).map_err(|why| {
        let name = answer.split_once(':').map_or(answer, |(n, _)| n);
        match name.trim().parse::<Provider>() {
            Ok(_) => why,
            Err(_) => format!("{answer:?} names no reviewer: {why}"),
        }
    })?;
    Ok((
        p,
        model.unwrap_or_else(|| p.default_model().to_string()),
        effort,
    ))
}

/// A budget-parked run gets no driver: it would only park again.
fn wake(run: &Run, out: &mut dyn Write) -> Result<()> {
    let pid = run.state().pid;
    if run.state().driver_alive() {
        writeln!(
            out,
            "run {}: the driver (pid {pid}) picks it up within {} s",
            run.id(),
            scheduler::SLOW_TICK.as_secs()
        )
        .map_err(io("stdout"))?;
    } else if let Some(Hold::Budget { weighted, budget }) = quota::hold(run)? {
        writeln!(
            out,
            "run {} is parked on its budget ({weighted} weighted tokens, budget {budget}) — `factory run {} --budget <higher>` resumes it",
            run.id(),
            run.state().feature
        )
        .map_err(io("stdout"))?;
    } else if run.state().phase == Phase::WaitingOwner {
        let pid = daemon::spawn(run)?;
        writeln!(
            out,
            "run {}: driver pid {pid} — log {}",
            run.id(),
            daemon::log_path(run.dir()).display()
        )
        .map_err(io("stdout"))?;
    } else {
        writeln!(
            out,
            "run {} is {} with no live driver — `factory run {}` resumes it",
            run.id(),
            run.state().phase,
            run.state().feature
        )
        .map_err(io("stdout"))?;
    }
    Ok(())
}

fn feature_dirs(repo: &Path) -> Result<Vec<PathBuf>> {
    let features = repo.join("docs/features");
    let rd = match fs::read_dir(&features) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io(format!("read {}", features.display()))(e)),
    };
    let mut dirs: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs)
}

fn feature_number(feature_dir: &Path) -> Result<String> {
    let name = feature_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return Err(Error::Msg(format!(
            "{} is not a NNN-slug feature folder",
            feature_dir.display()
        )));
    }
    Ok(digits)
}

fn feature_dir(repo: &Path, feature: &str) -> Result<PathBuf> {
    feature_dirs(repo)?
        .into_iter()
        .find(|d| feature_number(d).is_ok_and(|n| n == feature))
        .ok_or_else(|| Error::Msg(format!("no docs/features/{feature}-* folder")))
}

fn slice_file(feature_dir: &Path, n: u32) -> Result<PathBuf> {
    let prefix = format!("slice-{n:02}-");
    fs::read_dir(feature_dir)
        .map_err(io(format!("read {}", feature_dir.display())))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| {
            p.file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f.starts_with(&prefix) && f.ends_with(".md"))
        })
        .ok_or_else(|| Error::Msg(format!("no slice-{n:02}-*.md in {}", feature_dir.display())))
}

fn rel(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reviewer_answer_leaves_effort_unset_and_keeps_colons_in_the_model() {
        let ok = |a: &str| review_choice(a).unwrap();
        let own = |p, m: &str, e: Option<&str>| (p, m.to_string(), e.map(str::to_string));
        assert_eq!(ok("codex"), own(Provider::Codex, "gpt-5.4", None));
        assert_eq!(
            ok("codex:o3:high"),
            own(Provider::Codex, "o3", Some("high"))
        );
        assert_eq!(
            ok("claude::max"),
            own(Provider::Claude, "opus", Some("max"))
        );
        assert_eq!(
            ok("opencode:ollama/llama3:8b"),
            own(Provider::Opencode, "ollama/llama3:8b", None)
        );
        assert_eq!(
            ok("opencode:ollama/llama3:8b:high"),
            own(Provider::Opencode, "ollama/llama3:8b", Some("high"))
        );
        for bad in [
            "opencode",
            "cursor:grok-4.7-high:high",
            "codex:o3:max",
            "codex:--auto",
            "gemini",
        ] {
            assert!(review_choice(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_logged_answer_is_found_by_its_title_and_choice() {
        let title = "Preflight ASK-1: lanes";
        let ask = log::Entry::new(
            log::Kind::Ask,
            title,
            "**Chose:** proceed\n**Review:** no\n",
        );
        let decision = log::Entry::new(
            log::Kind::Decision,
            "Preflight ASK-2: x",
            "**Chose:** proceed\n",
        );
        let log = vec![ask, decision];
        assert!(preflight_logged(&log, title, "proceed"));
        assert!(!preflight_logged(&log, title, "fix it"));
        assert!(!preflight_logged(&log, "Preflight ASK-2: x", "proceed"));
    }

    #[test]
    fn a_state_toml_that_does_not_parse_is_an_error_not_no_status() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(state::path(dir.path()), "status = \n").unwrap();
        assert!(slice_status(dir.path(), 1).is_err());
        assert_eq!(
            slice_status(tempfile::tempdir().unwrap().path(), 1).unwrap(),
            None
        );
    }

    #[test]
    fn answer_block_syncs_authorized_tests_on_allow_with_reason_and_ignores_negation() {
        let run_case = |reply: &str| -> Vec<String> {
            let tmp = tempfile::tempdir().unwrap();
            let repo = tmp.path().join("repo");
            let data = tmp.path().join("data");
            let feature_dir = repo.join("docs/features/001-sample");
            fs::create_dir_all(&feature_dir).unwrap();
            let run = Run::create(&data, &repo, "001", None, 1).unwrap();
            let body = crate::testguard::format_block_body(&[crate::testguard::Violation {
                path: "tests/existing_test.rs".into(),
                test_name: Some("sample_test".into()),
                deleted: false,
                kind: crate::testguard::Kind::DeletedTest,
            }]);
            let title = answers::block_title(&format!(
                "{} tests/existing_test.rs",
                crate::testguard::BLOCK_PREFIX
            ));
            let block_id =
                answers::add_block(&feature_dir, None, Some("checkpoint"), &title, &body).unwrap();
            let mut out = Vec::new();
            let code = answer_block(&repo, &data, &block_id, reply, Some("001"), &mut out).unwrap();
            assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
            Run::open(&data, run.id().as_str())
                .unwrap()
                .state()
                .authorized_tests
                .clone()
        };

        assert_eq!(
            run_case("allow — reviewed"),
            vec!["tests/existing_test.rs".to_string()]
        );
        assert!(run_case("do not allow").is_empty());
    }
}
