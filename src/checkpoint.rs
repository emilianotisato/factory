//! Every step is re-entrant from the board and the run dir alone: a resume lands here before any spawn.
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;

use crate::answers;
use crate::commit;
use crate::config::Config;
use crate::db::GateInsert;
use crate::docs::project;
use crate::docs::{Docs, Status};
use crate::error::io;
use crate::events::{Event, EventKind};
use crate::gatecache::{self, Entry, GateCache};
use crate::land;
use crate::memcap;
use crate::pack::{Pack, QaRow, SentBack};
use crate::quota::{self, Hold, Limit};
use crate::run::{ActiveGate, Phase, Run, WorkerOutcome};
use crate::scheduler::{self, DEATH_CAP, pad_list, say, short};
use crate::stream::Summary;
use crate::worker::{self, Exit, Job, Worker};
use crate::{Result, clock, lanes, metrics, paths};

pub const RED_CAP: u32 = 3;
pub const GATES_DIR: &str = "gates";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// `fresh`: the block was written just now; else it was open on entry and the park stands.
    Parked {
        id: String,
        what: String,
        fresh: bool,
    },
    Stopped,
    Budget {
        weighted: u64,
        budget: u64,
    },
}

pub fn run(
    run: &mut Run,
    docs: &Docs,
    cfg: &Config,
    board: &Status,
    lane: u32,
    out: &mut dyn Write,
) -> Result<Outcome> {
    let feature = run.state().feature.clone();
    let repo = run.state().repo.clone();
    let feature_dir = repo.join(&board.dir);

    if let Some(open) = open_checkpoint_blocks(&feature_dir)?.into_iter().next() {
        return Ok(Outcome::Parked {
            what: park_line(&open.0, &open.1),
            id: open.0,
            fresh: false,
        });
    }

    let _ = reap_active_gate(run, out)?;

    let n = board.checkpoints.iter().map(|c| c.n).max().unwrap_or(0) + 1;
    let covers = board.unverified.clone();

    let (started, done) = run
        .events()?
        .iter()
        .fold((false, false), |(s, d), e| match &e.kind {
            EventKind::CheckpointStarted { n: m, .. }
            | EventKind::CheckpointResumed { n: m, .. } => (s || *m == n, d),
            EventKind::CheckpointDone { n: m, .. } => (s, d || *m == n),
            _ => (s, d),
        });
    let resumed = started && !done;
    run.emit(if resumed {
        EventKind::CheckpointResumed {
            n,
            covers: covers.clone(),
        }
    } else {
        EventKind::CheckpointStarted {
            n,
            covers: covers.clone(),
        }
    })?;
    run.set_phase(Phase::Checkpoint)?;
    say(
        out,
        &format!(
            "checkpoint {n} (covers {}) — {}",
            pad_list(&covers),
            if resumed { "resumed" } else { "started" }
        ),
    )?;

    // A cached red counts only between fix workers: an answer or a resume reruns the gate.
    let gate = docs.gate()?.trim().to_string();
    let final_cmd = if board.all_done {
        docs.gate_final()?
    } else {
        None
    };
    let mut ran_red_gate = false;
    let mut ran_red_final = false;
    let green_log: PathBuf;
    let mut green_cached;
    let leaks: String;
    loop {
        if run.state().stop_requested {
            return Ok(Outcome::Stopped);
        }
        // Reset before every run: the cache key counts untracked files, so only a clean lane keys on HEAD's tree.
        let (lane_dir, lane_def) = scheduler::prepare_lane(run, lane, true, out)?;
        let gate_result = gate_once(
            run,
            &lane_dir,
            &lane_def.env_for(&lane_dir),
            &gate,
            GateSite::Checkpoint(n),
            ran_red_gate,
            out,
        )?;
        let outcome = if gate_result.red {
            ran_red_gate = true;
            Err((gate.as_str(), gate_result))
        } else if let Some(ref fcmd) = final_cmd {
            run.reload()?;
            if run.state().stop_requested {
                return Ok(Outcome::Stopped);
            }
            let (lane_dir, lane_def) = scheduler::prepare_lane(run, lane, true, out)?;
            let final_result = gate_once(
                run,
                &lane_dir,
                &lane_def.env_for(&lane_dir),
                fcmd,
                GateSite::Checkpoint(n),
                ran_red_final,
                out,
            )?;
            if final_result.red {
                ran_red_final = true;
                Err((fcmd.as_str(), final_result))
            } else {
                Ok((gate_result.log, gate_result.cached))
            }
        } else {
            Ok((gate_result.log, gate_result.cached))
        };
        let (log_path, was_cached) = match outcome {
            Ok(green) => green,
            Err((failed_cmd, result)) => {
                let (reds, fixes) = reds_in_a_row(run, n, failed_cmd, &gate)?;
                if reds >= RED_CAP {
                    let tail = fs::read_to_string(&result.log).unwrap_or_default();
                    let line = if let Some(cap) = &result.oom_cap {
                        format!("gate hit its memory cap ({cap})")
                    } else {
                        failure_line(run, &result.log).unwrap_or_else(|| {
                            tail.lines()
                                .rev()
                                .map(str::trim)
                                .find(|l| !l.is_empty())
                                .unwrap_or("no output")
                                .to_string()
                        })
                    };
                    let title = answers::block_title(&format!(
                        "gate red three times at checkpoint {n}: {line}"
                    ));
                    let quoted: String = crate::pack::tail(&tail, 40)
                        .lines()
                        .map(|l| format!("  {l}\n"))
                        .collect();
                    let body = format!(
                        "**Happened:** the gate (`{failed_cmd}`) was red {reds} times in a row at checkpoint {n}; \
                         {fixes} fix worker(s) ran between the runs. The last transcript ({log}) ends:\n{quoted}\
                         **Options:**\n\
                         1. fix the failure by hand, leave the tree as the commit should be, answer this block — the gate runs again\n\
                         2. revert the covered slices' commits and set their slices back to `pending`\n\
                         **Recommended:** 1 — the gate stayed red through {fixes} fix worker(s); the cause is outside what the failing output names.\n",
                        log = result.log.display(),
                    );
                    let id =
                        answers::add_block(&feature_dir, None, Some("checkpoint"), &title, &body)?;
                    run.emit(EventKind::CheckpointBlocked {
                        n,
                        block_id: id.clone(),
                        question: title.clone(),
                    })?;
                    say(
                        out,
                        &format!(
                            "checkpoint {n}: gate red {reds} times — {id} written to log.jsonl: {line}"
                        ),
                    )?;
                    return Ok(Outcome::Parked {
                        what: park_line(&id, &title),
                        id,
                        fresh: true,
                    });
                }
                loop {
                    if let Some(o) = await_quota(run, out)? {
                        return Ok(o);
                    }
                    match fix_once(
                        run,
                        docs,
                        cfg,
                        board,
                        lane,
                        n,
                        result.attempt,
                        failed_cmd,
                        &result.log,
                        out,
                    )? {
                        Fixed::Gate => break,
                        Fixed::Again => {}
                        Fixed::End(o) => return Ok(o),
                    }
                }
                continue;
            }
        };
        green_log = log_path;
        green_cached = was_cached;
        let base = crate::closeout::default_branch(run, docs);
        let scanned = crate::leaks::scan(&lane_dir, crate::leaks::Input::Base(&base));
        if let Err(e) = &scanned {
            say(out, &format!("checkpoint {n}: leaks not run — {e}"))?;
        }
        leaks = leaks_section(&base, scanned);
        crate::testguard::sync_allow_answers(run, &feature_dir)?;
        let base_ref = commit::resolve_base_ref(&lane_dir, Some(&base))?;
        let (blocking, modified) = crate::testguard::partition(crate::testguard::check(
            &lane_dir,
            &base_ref,
            &run.state().authorized_tests,
        )?);
        if !blocking.is_empty() {
            let summary = blocking
                .iter()
                .map(|v| v.path.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let title =
                answers::block_title(&format!("{} {}", crate::testguard::BLOCK_PREFIX, summary));
            let body = crate::testguard::format_block_body(&blocking);
            let id = answers::add_block(&feature_dir, None, Some("checkpoint"), &title, &body)?;
            run.emit(EventKind::CheckpointBlocked {
                n,
                block_id: id.clone(),
                question: title.clone(),
            })?;
            say(
                out,
                &format!("checkpoint {n}: unauthorized test change — {id} written to log.jsonl"),
            )?;
            return Ok(Outcome::Parked {
                what: park_line(&id, &title),
                id,
                fresh: true,
            });
        }
        if !modified.is_empty() {
            let summary = modified
                .iter()
                .map(crate::testguard::Violation::token)
                .collect::<Vec<_>>()
                .join(", ");
            say(
                out,
                &format!(
                    "checkpoint {n}: unlisted pre-existing test edit(s) deferred to polish review — {summary}"
                ),
            )?;
        }
        break;
    }

    let mut records_seen = 0;
    let mut sent_back: Option<SentBack> = None;
    loop {
        if let Some(o) = await_quota(run, out)? {
            return Ok(o);
        }
        let before = spawned_before_answer(&run.events()?, n);
        let mine = |w: &crate::run::WorkerRef| {
            w.role == "checkpoint"
                && w.checkpoint == Some(n)
                && !before.contains(w.session_id.as_str())
        };
        let deaths = run
            .state()
            .workers
            .iter()
            .filter(|w| mine(w) && w.died())
            .count();
        if deaths >= DEATH_CAP {
            let title = format!("Two checkpoint workers died at checkpoint {n}");
            let sessions: Vec<String> = run
                .state()
                .workers
                .iter()
                .filter(|w| mine(w) && w.died())
                .map(|w| {
                    format!(
                        "`{}` ({})",
                        w.session_id,
                        w.outcome.as_deref().unwrap_or("?")
                    )
                })
                .collect();
            let body = format!(
                "**Happened:** {deaths} checkpoint workers exited without writing `CP-{n}` or a block: {sessions}. \
                 The gate is green; the driver's once-only respawn is spent. \
                 Streams and stderr are under `{dir}/`.\n\
                 **Options:** 1. read the last worker's `.stderr` and `.jsonl`, fix the environment (login, PATH, quota) and answer this block — a fresh worker runs; \
                 2. drive the Prove rows by hand, add `CP-{n}` (`factory docs log add {feature} --kind checkpoint --phase checkpoint --slice <last> --covers {covers_csv}`) and answer this block — the driver commits the checkpoint.\n\
                 **Recommended:** 1 — a worker that dies before its first tool call is the environment's fault, not the checkpoint's.\n",
                sessions = sessions.join(", "),
                dir = crate::worker::dir(run.dir()).display(),
                covers_csv = covers
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            );
            let id = answers::add_block(&feature_dir, None, Some("checkpoint"), &title, &body)?;
            run.emit(EventKind::CheckpointBlocked {
                n,
                block_id: id.clone(),
                question: title.clone(),
            })?;
            say(
                out,
                &format!(
                    "checkpoint {n}: second checkpoint worker died — {id} written to log.jsonl"
                ),
            )?;
            return Ok(Outcome::Parked {
                what: park_line(&id, &title),
                id,
                fresh: true,
            });
        }
        let attempt = run.state().workers.iter().filter(|w| mine(w)).count() as u32 + 1;
        let spawn = run.state().workers.len() as u32 + 1;
        let packs = scheduler::packs_dir(run.dir());
        let (lane_dir, lane_def) = scheduler::prepare_lane(run, lane, true, out)?;
        let lane_env = lane_def.env_for(&lane_dir);
        let pack = Pack::for_checkpoint_env(
            docs,
            board,
            n,
            &covers,
            &green_log,
            green_cached,
            &leaks,
            &packs,
            spawn,
            sent_back.as_ref(),
            &lane_env,
        )?;
        let open_before: HashSet<String> = open_checkpoint_blocks(&feature_dir)?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        drop_ref(run, board, n, "checkpoint")?;
        let resolved = worker::effective_worker(run, cfg, "checkpoint");
        let worker = Worker::spawn(
            run,
            Job::Checkpoint { n, attempt },
            &pack,
            &resolved,
            &lane_env,
            &lane_dir,
            Some(lane),
        )?;
        let session_id = worker.session_id.clone();
        let row_id = worker.row_id;
        say(
            out,
            &format!(
                "checkpoint {n}: worker {session_id} spawned (pid {}, attempt {attempt}, pack {})",
                worker.pid,
                pack.path.display()
            ),
        )?;
        let exit = worker.wait()?;
        green_cached = true; // a respawn reads the same transcript
        let after = docs.status(&feature)?;
        // `n` is max + 1, so every record numbered `n` or later was written for this checkpoint.
        let records: Vec<&crate::docs::Checkpoint> =
            after.checkpoints.iter().filter(|c| c.n >= n).collect();
        let newest = records.iter().max_by_key(|c| c.n);
        let fresh = records.len() > records_seen;
        records_seen = records.len();
        let evidence = crate::worker::evidence_dir(run.dir());
        let unproven = unproven_rows(&evidence, n, &pack.rows);
        let missing_tests = missing_named_tests(&lane_dir, &pack.rows);
        if newest.is_some_and(|c| covers.iter().all(|s| c.covers.contains(s)))
            && unproven.is_empty()
            && missing_tests.is_empty()
        {
            say(out, &format!("checkpoint {n}: {}", handed_line(&pack.rows)))?;
            let sha = match land_here(run, board, n, "checkpoint", attempt, lane, row_id, out)? {
                Ok(sha) => sha,
                Err(o) => {
                    if matches!(o, Outcome::Parked { .. }) {
                        settle(
                            run,
                            row_id,
                            &session_id,
                            &exit.summary,
                            WorkerOutcome::Blocked,
                        )?;
                    }
                    return Ok(o);
                }
            };
            if sha.is_none() {
                say(out, &format!("checkpoint {n} done — nothing to commit"))?;
            }
            settle(run, row_id, &session_id, &exit.summary, WorkerOutcome::Done)?;
            run.emit(EventKind::CheckpointDone { n, sha })?;
            return Ok(Outcome::Done);
        }
        if newest.is_some() && fresh && !missing_tests.is_empty() {
            settle(
                run,
                row_id,
                &session_id,
                &exit.summary,
                WorkerOutcome::Blocked,
            )?;
            let (id, title) = block_missing_tests(
                run,
                &feature_dir,
                n,
                &covers,
                &pack.rows,
                &missing_tests,
                ("lane", &lane_dir),
            )?;
            say(
                out,
                &format!("checkpoint {n}: missing named test — {id} written to log.jsonl: {title}"),
            )?;
            return Ok(Outcome::Parked {
                what: park_line(&id, &title),
                id,
                fresh: true,
            });
        }
        let open_now = open_checkpoint_blocks(&feature_dir)?;
        if let Some((id, title)) = open_now
            .into_iter()
            .find(|(id, _)| !open_before.contains(id))
        {
            settle(
                run,
                row_id,
                &session_id,
                &exit.summary,
                WorkerOutcome::Blocked,
            )?;
            run.emit(EventKind::CheckpointBlocked {
                n,
                block_id: id.clone(),
                question: title.clone(),
            })?;
            say(
                out,
                &format!(
                    "checkpoint {n}: worker {session_id} blocked — {id} in log.jsonl: {title}"
                ),
            )?;
            return Ok(Outcome::Parked {
                what: park_line(&id, &title),
                id,
                fresh: true,
            });
        }
        if let Some(thin) = newest.filter(|_| fresh) {
            let missing: Vec<u32> = covers
                .iter()
                .copied()
                .filter(|s| !thin.covers.contains(s))
                .collect();
            let rows = unproven.join(", ");
            let mut what = Vec::new();
            if !missing.is_empty() {
                what.push(format!(
                    "record CP-{} leaves out slice(s) {}",
                    thin.n,
                    pad_list(&missing)
                ));
            }
            if !unproven.is_empty() {
                what.push(format!("left no evidence for {rows}"));
            }
            if records.len() < 2 {
                settle(run, row_id, &session_id, &exit.summary, WorkerOutcome::Done)?;
                let mut short = Vec::new();
                if !missing.is_empty() {
                    short.push(format!("without slice(s) {}", pad_list(&missing)));
                }
                if !unproven.is_empty() {
                    short.push(format!("with no evidence for {rows}"));
                }
                say(
                    out,
                    &format!(
                        "checkpoint {n}: worker {session_id} wrote CP-{} {} — sent back once",
                        thin.n,
                        short.join(" and ")
                    ),
                )?;
                sent_back = Some(SentBack {
                    attempt,
                    missing_slices: missing.clone(),
                    unproven_rows: unproven.clone(),
                    prior_record: Some(thin.n),
                });
                crate::evidence::rotate_stale_evidence(&evidence, n)?;
                continue;
            }
            settle(
                run,
                row_id,
                &session_id,
                &exit.summary,
                WorkerOutcome::Blocked,
            )?;
            let ids: Vec<String> = records.iter().map(|c| format!("`CP-{}`", c.n)).collect();
            let mut happened = String::new();
            if !missing.is_empty() {
                happened += &format!(
                    "of the records {}, the newest, `CP-{}`, does not name slice(s) {}, so the checkpoint's slices stay unverified. ",
                    ids.join(", "),
                    thin.n,
                    pad_list(&missing)
                );
            }
            if !unproven.is_empty() {
                happened += &format!(
                    "`{}/cp-{n}/` holds no evidence for row(s) {rows}; a link, a file, or a capture not named with a width its row names counts as missing. \
                     The disk decides, whatever a record's **Prove:** line says. ",
                    evidence.display()
                );
            }
            let title = answers::block_title(&format!("Checkpoint {n} {}", what.join(" and ")));
            let body = format!(
                "**Happened:** the driver handed checkpoint {n} slices {handed} and {line}; {happened}\
                 The record was sent back once and the second worker's record was short again.\n\
                 **Options:** 1. read the last checkpoint worker's stream under `{dir}/`, fix what made it drop them and answer this block — a fresh checkpoint is handed the slices still unverified; \
                 2. drive the rows by hand, save each one's evidence under `{evidence}/cp-<n>/<key>/` (name each capture with its width when a row names widths), add a record naming the slices (`factory docs log add {feature} --kind checkpoint --phase checkpoint --slice <last> --covers {covers_csv}`) and answer this block — a record written after this block is the owner's and stands.\n\
                 **Recommended:** 1 — two workers dropping the same slices or rows points at the pack or the contract, not at one forgetful worker.\n",
                handed = pad_list(&covers),
                line = handed_line(&pack.rows),
                dir = crate::worker::dir(run.dir()).display(),
                evidence = evidence.display(),
                covers_csv = csv(&covers),
            );
            let id = answers::add_block(&feature_dir, None, Some("checkpoint"), &title, &body)?;
            run.emit(EventKind::CheckpointBlocked {
                n,
                block_id: id.clone(),
                question: title.clone(),
            })?;
            say(
                out,
                &format!(
                    "checkpoint {n}: second short record — {id} written to log.jsonl: {}",
                    what.join(" and ")
                ),
            )?;
            return Ok(Outcome::Parked {
                what: park_line(&id, &title),
                id,
                fresh: true,
            });
        }
        if let Some(limit) = Limit::from(&exit.summary) {
            settle(
                run,
                row_id,
                &session_id,
                &exit.summary,
                WorkerOutcome::RateLimited,
            )?;
            let until = quota::pause(run, &limit, out)?;
            say(
                out,
                &format!(
                    "checkpoint {n}: worker {session_id} hit a usage limit ({}) — paused until {}, a fresh worker follows",
                    limit.literal,
                    clock::rfc3339(until)
                ),
            )?;
            continue;
        }
        settle_dead(run, &feature_dir, n, &session_id, row_id, &exit, out)?;
    }
}

fn await_quota(run: &mut Run, out: &mut dyn Write) -> Result<Option<Outcome>> {
    loop {
        run.reload()?;
        if run.state().stop_requested {
            return Ok(Some(Outcome::Stopped));
        }
        match quota::hold(run)? {
            Some(Hold::Budget { weighted, budget }) => {
                return Ok(Some(Outcome::Budget { weighted, budget }));
            }
            Some(Hold::Paused { until }) => {
                if run.state().phase != Phase::Paused {
                    run.set_phase(Phase::Paused)?;
                }
                quota::pause_tick(run, until)?;
            }
            None => {
                if run.state().paused_until.is_some() {
                    quota::resume(run, Phase::Checkpoint, out)?;
                }
                return Ok(None);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GateSite {
    Checkpoint(u32),
    Closeout,
}

impl GateSite {
    fn kind(self) -> &'static str {
        match self {
            GateSite::Checkpoint(_) => "checkpoint",
            GateSite::Closeout => "closeout",
        }
    }

    fn checkpoint(self) -> Option<u32> {
        match self {
            GateSite::Checkpoint(n) => Some(n),
            GateSite::Closeout => None,
        }
    }

    fn event_n(self) -> u32 {
        match self {
            GateSite::Checkpoint(n) => n,
            GateSite::Closeout => 0,
        }
    }

    fn event_site(self) -> Option<String> {
        match self {
            GateSite::Checkpoint(_) => None,
            GateSite::Closeout => Some("closeout".to_string()),
        }
    }

    fn label(self) -> String {
        match self {
            GateSite::Checkpoint(n) => format!("checkpoint {n}"),
            GateSite::Closeout => "closeout".to_string(),
        }
    }

    fn slug(self) -> String {
        match self {
            GateSite::Checkpoint(n) => n.to_string(),
            GateSite::Closeout => "closeout".to_string(),
        }
    }
}

pub(crate) struct GateResult {
    pub(crate) red: bool,
    pub(crate) cached: bool,
    pub(crate) attempt: u32,
    pub(crate) log: PathBuf,
    pub(crate) oom_cap: Option<String>,
}

fn reds_in_a_row(run: &Run, n: u32, cmd: &str, gate: &str) -> Result<(u32, u32)> {
    let limited: HashSet<String> = run
        .state()
        .workers
        .iter()
        .filter(|w| w.outcome.as_deref() == Some(WorkerOutcome::RateLimited.as_str()))
        .map(|w| w.session_id.clone())
        .collect();
    let mut blocks: HashSet<String> = HashSet::new();
    let mut attempt_cmd: HashMap<u32, String> = HashMap::new();
    let (mut reds, mut fixes) = (0u32, 0u32);
    for e in run.events()? {
        match e.kind {
            EventKind::GateRun {
                n: m,
                attempt,
                cmd: ev_cmd,
                red,
                site: None,
                ..
            }
            | EventKind::GateCached {
                n: m,
                attempt,
                cmd: ev_cmd,
                red,
                site: None,
                ..
            } if m == n => {
                let effective = if ev_cmd.is_empty() {
                    gate
                } else {
                    ev_cmd.as_str()
                };
                attempt_cmd.insert(attempt, effective.to_string());
                if effective == cmd {
                    if red {
                        reds += 1;
                    } else {
                        (reds, fixes) = (0, 0);
                    }
                }
            }
            EventKind::FixSpawned {
                n: m,
                attempt,
                session_id,
                ..
            } if m == n
                && !limited.contains(&session_id)
                && attempt_cmd
                    .get(&attempt)
                    .map(String::as_str)
                    .unwrap_or(gate)
                    == cmd =>
            {
                fixes += 1;
            }
            EventKind::CheckpointBlocked { n: m, block_id, .. } if m == n => {
                blocks.insert(block_id);
            }
            EventKind::BlockAnswered { id, .. } if blocks.contains(&id) => {
                (reds, fixes) = (0, 0);
            }
            _ => {}
        }
    }
    Ok((reds, fixes))
}

pub(crate) fn gate_once(
    run: &mut Run,
    lane: &Path,
    env: &[(String, String)],
    gate: &str,
    site: GateSite,
    trust_red: bool,
    out: &mut dyn Write,
) -> Result<GateResult> {
    let attempt = run
        .db()
        .gates(run.id().as_str())?
        .iter()
        .filter(|g| match site {
            GateSite::Checkpoint(n) => g.checkpoint == Some(n),
            GateSite::Closeout => g.kind == "closeout" && g.checkpoint.is_none(),
        })
        .count() as u32
        + 1;
    let index = run.dir().join("gate-index");
    let key = gatecache::tree_key(lane, &index, gate)?;
    let mut cache = GateCache::load(run.dir())?;
    let at = clock::now_rfc3339();
    let label = site.label();
    let slug = site.slug();
    let fits = |h: &Entry| !h.red || trust_red;
    if let Some(hit) = cache.get(&key).filter(|h| fits(h)).cloned() {
        let failure = if hit.red {
            gate_failure(&run.state().repo, &run.dir().join(&hit.log), false)
        } else {
            (None, None)
        };
        run.db().insert_gate(&GateInsert {
            run_id: run.id().as_str(),
            source: "driver",
            kind: site.kind(),
            cmd: gate,
            red: hit.red,
            minutes: 0.0,
            at: &at,
            worker_id: None,
            cached: true,
            checkpoint: site.checkpoint(),
            attempt: Some(attempt),
            failure_class: failure.0.as_deref(),
            failure_sig: failure.1.as_deref(),
        })?;
        run.emit(EventKind::GateCached {
            n: site.event_n(),
            attempt,
            cmd: gate.to_string(),
            red: hit.red,
            log: hit.log.clone(),
            site: site.event_site(),
        })?;
        say(
            out,
            &format!(
                "{label}: gate attempt {attempt} cached — {} (tree unchanged since {})",
                if hit.red { "red" } else { "green" },
                hit.log
            ),
        )?;
        return Ok(GateResult {
            red: hit.red,
            cached: true,
            attempt,
            log: run.dir().join(&hit.log),
            oom_cap: None,
        });
    }

    let configured = project::load(&run.state().repo)
        .ok()
        .flatten()
        .and_then(|p| p.gate_memory_max);
    let limit = memcap::resolve_limit(configured.as_deref());
    let unit = format!("factory-gate-{}-{slug}-{attempt}", run.id());

    let rel = format!("{GATES_DIR}/{slug}-{attempt}.log");
    run.emit(EventKind::GateStarted {
        n: site.event_n(),
        attempt,
        cmd: gate.to_string(),
        log: rel.clone(),
        site: site.event_site(),
    })?;
    let log = run.dir().join(&rel);
    if let Some(parent) = log.parent() {
        fs::create_dir_all(parent).map_err(io(format!("mkdir {}", parent.display())))?;
    }
    let file = File::create(&log).map_err(io(format!("create {}", log.display())))?;
    let err = file
        .try_clone()
        .map_err(io(format!("clone {}", log.display())))?;
    say(out, &format!("{label}: gate attempt {attempt} — `{gate}`"))?;
    let started = Instant::now();
    let (mut cmd, scope) = memcap::shell_command(gate, limit.as_deref(), Some(&unit));
    cmd.current_dir(lane)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(err));
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(unix)]
    crate::signals::install();
    #[cfg(unix)]
    let watched = crate::signals::Guard::claim().map_err(|e| crate::Error::Tool {
        cmd: format!("gate at {label}"),
        detail: e.to_string(),
    })?;
    let mut child = cmd.spawn().map_err(|e| crate::Error::Tool {
        cmd: format!("gate at {label}"),
        detail: format!("could not start the gate: {e}"),
    })?;
    let pid = child.id();
    #[cfg(unix)]
    watched.set(pid as i32);
    if let Err(e) = run.set_active_gate(Some(ActiveGate {
        pid,
        pid_start: crate::run::start_time(pid),
        pgid: Some(pid),
        scope: scope.clone(),
        checkpoint: site.event_n(),
        site: site.event_site(),
    })) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    let status = child.wait().map_err(|e| {
        let _ = run.set_active_gate(None);
        crate::Error::Tool {
            cmd: format!("gate at {label}"),
            detail: format!("could not wait on the gate: {e}"),
        }
    })?;
    run.set_active_gate(None)?;
    let minutes = started.elapsed().as_secs_f64() / 60.0;
    let red = !status.success();
    let mut oom_cap = None;
    if red
        && scope.is_some()
        && let Some(cap) = &limit
        && memcap::detect_oom(&status, scope.as_deref(), &tail_from_log(&log))
    {
        let msg = format!("\nfactory: gate hit its memory cap ({cap})\n");
        let _ = OpenOptions::new()
            .append(true)
            .open(&log)
            .and_then(|mut f| f.write_all(msg.as_bytes()));
        oom_cap = Some(cap.clone());
    }
    let failure = if red {
        gate_failure(&run.state().repo, &log, oom_cap.is_some())
    } else {
        (None, None)
    };
    run.db().insert_gate(&GateInsert {
        run_id: run.id().as_str(),
        source: "driver",
        kind: site.kind(),
        cmd: gate,
        red,
        minutes,
        at: &at,
        worker_id: None,
        cached: false,
        checkpoint: site.checkpoint(),
        attempt: Some(attempt),
        failure_class: failure.0.as_deref(),
        failure_sig: failure.1.as_deref(),
    })?;
    cache.put(
        &key,
        Entry {
            red,
            minutes,
            at: at.clone(),
            log: rel.clone(),
        },
    )?;
    run.emit(EventKind::GateRun {
        n: site.event_n(),
        attempt,
        cmd: gate.to_string(),
        red,
        minutes,
        log: rel.clone(),
        site: site.event_site(),
    })?;
    say(
        out,
        &format!(
            "{label}: gate attempt {attempt} {} in {:.2} min ({rel})",
            if red { "red" } else { "green" },
            minutes
        ),
    )?;
    Ok(GateResult {
        red,
        cached: false,
        attempt,
        log,
        oom_cap,
    })
}

fn tail_from_log(log: &Path) -> String {
    const MAX: usize = 32_768;
    let Ok(meta) = fs::metadata(log) else {
        return String::new();
    };
    let len = meta.len() as usize;
    let Ok(bytes) = fs::read(log) else {
        return String::new();
    };
    let start = len.saturating_sub(MAX);
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

pub fn reap_active_gate(run: &mut Run, out: &mut dyn Write) -> Result<bool> {
    let Some(g) = run.state().active_gate.clone() else {
        return Ok(false);
    };
    if let Some(unit) = &g.scope {
        let _ = Command::new("systemctl")
            .args(["--user", "stop", &memcap::scope_unit_name(unit)])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let pgid = g.pgid.unwrap_or(g.pid);
    let pgid_i = pgid as i32;
    let leader_alive = crate::run::alive(g.pid, g.pid_start);
    #[cfg(unix)]
    let group_alive = {
        let pgid_live = unsafe { libc::kill(-pgid_i, 0) == 0 };
        let current_start = crate::run::start_time(g.pid);
        gate_group_alive(pgid_live, leader_alive, g.pid_start, current_start)
    };
    #[cfg(not(unix))]
    let group_alive = false;
    let mut reaped = false;
    if leader_alive || group_alive {
        #[cfg(unix)]
        {
            unsafe {
                libc::kill(-pgid_i, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if unsafe { libc::kill(-pgid_i, 0) } != 0 {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            if unsafe { libc::kill(-pgid_i, 0) } == 0 {
                unsafe {
                    libc::kill(-pgid_i, libc::SIGKILL);
                }
            }
            reaped = true;
            let where_ = match g.site.as_deref() {
                Some(site) => site.to_string(),
                None => format!("checkpoint {}", g.checkpoint),
            };
            say(
                out,
                &format!("reaped leftover gate pid {} ({where_})", g.pid),
            )?;
        }
    }
    run.set_active_gate(None)?;
    Ok(reaped)
}

#[cfg(any(unix, test, kani))]
pub(crate) fn gate_group_alive(
    pgid_live: bool,
    leader_alive: bool,
    recorded_start: Option<u64>,
    current_start: Option<u64>,
) -> bool {
    pgid_live
        && (leader_alive
            || recorded_start.is_some_and(|want| match current_start {
                None => true,
                Some(cur) => cur == want,
            }))
}

#[cfg(kani)]
mod kani_proofs {
    use super::gate_group_alive;

    #[kani::proof]
    fn verify_gate_group_alive() {
        let pgid_live: bool = kani::any();
        let leader_alive: bool = kani::any();
        let recorded_start: Option<u64> = kani::any();
        let current_start: Option<u64> = kani::any();

        // Model the OS invariant: if `leader_alive` is true and a start time was recorded,
        // the current process at that pid must still carry that same start time.
        if leader_alive && let Some(want) = recorded_start {
            kani::assume(current_start == Some(want));
        }

        let res = gate_group_alive(pgid_live, leader_alive, recorded_start, current_start);

        // Safety 1: Never signal a dead process group.
        if !pgid_live {
            assert!(!res);
        }

        // Safety 2: Never signal a process group whose leader PID was recycled by the OS
        // to an unrelated process (different start_time).
        if let (Some(want), Some(cur)) = (recorded_start, current_start)
            && cur != want
        {
            assert!(!res);
        }

        // Liveness / Cleanup: Always reap an orphaned child process group whose leader exited
        // (no recycled PID exists at `g.pid`) when we recorded a start time.
        if pgid_live && !leader_alive && recorded_start.is_some() && current_start.is_none() {
            assert!(res);
        }

        // Liveness / Cleanup: Always reap when the original leader itself is still alive in the group.
        if pgid_live && leader_alive {
            assert!(res);
        }
    }
}

enum Fixed {
    Gate,
    /// A usage limit: this attempt gets another fix worker, no gate run between.
    Again,
    End(Outcome),
}

/// The lane lands before the outcome is saved: a driver killed between leaves the landing to the resume.
#[allow(clippy::too_many_arguments)]
fn fix_once(
    run: &mut Run,
    docs: &Docs,
    cfg: &Config,
    board: &Status,
    lane: u32,
    n: u32,
    attempt: u32,
    gate_cmd: &str,
    gate_log: &Path,
    out: &mut dyn Write,
) -> Result<Fixed> {
    let spawn = run.state().workers.len() as u32 + 1;
    let packs = scheduler::packs_dir(run.dir());
    let (lane_dir, lane_def) = scheduler::prepare_lane(run, lane, true, out)?;
    let lane_env = lane_def.env_for(&lane_dir);
    let pack = Pack::for_fix_env(
        docs, board, n, attempt, gate_cmd, gate_log, &packs, spawn, &lane_env,
    )?;
    drop_ref(run, board, n, "fix")?;
    let resolved = worker::effective_worker(run, cfg, "fix");
    let worker = Worker::spawn(
        run,
        Job::Fix {
            checkpoint: n,
            attempt,
        },
        &pack,
        &resolved,
        &lane_env,
        &lane_dir,
        Some(lane),
    )?;
    let session_id = worker.session_id.clone();
    let row_id = worker.row_id;
    say(
        out,
        &format!(
            "checkpoint {n}: fix worker {session_id} spawned on gate attempt {attempt} in lane {lane} (pid {}, pack {})",
            worker.pid,
            pack.path.display()
        ),
    )?;
    let exit = worker.wait()?;
    let limit = Limit::from(&exit.summary);
    let dead = limit.is_none() && exit.summary.is_dead();
    match land_here(run, board, n, "fix", attempt, lane, row_id, out)? {
        Ok(Some(_)) => {}
        Ok(None) if !dead && limit.is_none() => {
            run.emit(EventKind::FixEmpty {
                n: Some(n),
                attempt: Some(attempt),
                session_id: Some(session_id.clone()),
                round: None,
            })?;
            say(
                out,
                &format!("checkpoint {n}: fix worker {session_id} changed nothing to commit"),
            )?;
        }
        Ok(None) => {}
        Err(o) => {
            if matches!(o, Outcome::Parked { .. }) {
                settle(
                    run,
                    row_id,
                    &session_id,
                    &exit.summary,
                    WorkerOutcome::Blocked,
                )?;
            }
            return Ok(Fixed::End(o));
        }
    }
    if let Some(limit) = limit {
        settle(
            run,
            row_id,
            &session_id,
            &exit.summary,
            WorkerOutcome::RateLimited,
        )?;
        let until = quota::pause(run, &limit, out)?;
        say(
            out,
            &format!(
                "checkpoint {n}: fix worker {session_id} hit a usage limit ({}) — paused until {}, the fix runs again",
                limit.literal,
                clock::rfc3339(until)
            ),
        )?;
        return Ok(Fixed::Again);
    }
    if dead {
        settle(run, row_id, &session_id, &exit.summary, WorkerOutcome::Dead)?;
        run.emit(EventKind::WorkerDead {
            slice: None,
            session_id: session_id.clone(),
            exit_code: exit.code,
        })?;
        say(
            out,
            &format!(
                "checkpoint {n}: fix worker {session_id} died ({}) — the gate runs again",
                exit.code
                    .map_or("code unknown".to_string(), |c| format!("exit {c}"))
            ),
        )?;
        return Ok(Fixed::Gate);
    }
    settle(run, row_id, &session_id, &exit.summary, WorkerOutcome::Done)?;
    Ok(Fixed::Gate)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landed {
    Done(Option<String>),
    Waiting(String),
    Conflict { paths: Vec<String>, name: String },
}

pub fn worker_ref(board: &Status, n: u32, role: &str) -> String {
    format!("refs/factory/{:03}/checkpoint-{n}-{role}", board.number)
}

fn worker_line(n: u32, role: &str) -> (&'static str, String) {
    if role == "fix" {
        ("fix", format!("gate red at checkpoint {n}"))
    } else {
        ("docs", format!("checkpoint {n}"))
    }
}

fn worker_subject(board: &Status, n: u32, role: &str) -> String {
    let (kind, text) = worker_line(n, role);
    commit::subject(board, kind, &text)
}

fn worker_message(board: &Status, n: u32, role: &str) -> String {
    let (kind, text) = worker_line(n, role);
    commit::message(board, kind, &text)
}

/// An unlanded ref from an earlier worker would land in place of the next worker's lane.
fn drop_ref(run: &Run, board: &Status, n: u32, role: &str) -> Result<()> {
    let repo = run.state().repo.clone();
    let name = worker_ref(board, n, role);
    if scheduler::resolve(&repo, &name)?.is_some() {
        scheduler::git_ok(&repo, &["update-ref", "-d", &name])?;
    }
    Ok(())
}

/// Idempotent: a resumed driver calls it again for the same worker and goes on from the step it reached.
#[allow(clippy::too_many_arguments)]
pub fn land_worker(
    run: &mut Run,
    board: &Status,
    n: u32,
    role: &str,
    attempt: u32,
    lane: Option<u32>,
    row_id: i64,
    out: &mut dyn Write,
) -> Result<Landed> {
    let landed = run
        .db()
        .workers(run.id().as_str())?
        .into_iter()
        .find(|w| w.id == row_id)
        .and_then(|w| w.commit_sha);
    if landed.is_some() {
        return Ok(Landed::Done(landed));
    }
    let repo = run.state().repo.clone();
    let board_files = commit::tool_files(board).to_vec();
    let name = worker_ref(board, n, role);
    let subject = worker_subject(board, n, role);
    let base = lane.and_then(|l| run.state().lane_bases.get(&l).cloned());
    let (Some(lane), Some(base)) = (lane, &base) else {
        return Ok(Landed::Done(commit_board(
            run, board, n, role, attempt, row_id, out,
        )?));
    };
    let main = lanes::main_tree(&repo)?;
    let lane_dir = lanes::dir(&paths::data_dir(), &main, lane);
    let protected = commit::protected_files(board);
    let spec = land::LandSpec {
        repo: &repo,
        lane_dir: &lane_dir,
        base,
        board_files: &board_files,
        protected: &protected,
        message: &worker_message(board, n, role),
        subject: &subject,
        ref_name: &name,
        reuse_held: true,
        require_parent_eq_base: false,
    };
    let who = if role == "fix" {
        "fix"
    } else {
        "checkpoint worker"
    };
    match land::land_lane(&spec, None)? {
        land::LandOutcome::AlreadyLanded { sha } => {
            record(run, n, role, attempt, row_id, &sha, out)?;
            Ok(Landed::Done(Some(sha)))
        }
        land::LandOutcome::Landed { sha, dropped } => {
            for path in &dropped {
                say(
                    out,
                    &format!(
                        "checkpoint {n}: {role} worker wrote {path}, which no {who} may — left out of the commit"
                    ),
                )?;
            }
            record(run, n, role, attempt, row_id, &sha, out)?;
            Ok(Landed::Done(Some(sha)))
        }
        land::LandOutcome::Nothing { .. } => Ok(Landed::Done(commit_board(
            run, board, n, role, attempt, row_id, out,
        )?)),
        land::LandOutcome::Dirty { paths, dropped } => {
            for path in &dropped {
                say(
                    out,
                    &format!(
                        "checkpoint {n}: {role} worker wrote {path}, which no {who} may — left out of the commit"
                    ),
                )?;
            }
            Ok(Landed::Waiting(format!(
                "checkpoint {n} cannot land: {} changed in the main tree — commit or discard them",
                paths.join(", ")
            )))
        }
        land::LandOutcome::Conflict { paths, dropped, .. } => {
            for path in &dropped {
                say(
                    out,
                    &format!(
                        "checkpoint {n}: {role} worker wrote {path}, which no {who} may — left out of the commit"
                    ),
                )?;
            }
            Ok(Landed::Conflict { paths, name })
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn land_here(
    run: &mut Run,
    board: &Status,
    n: u32,
    role: &str,
    attempt: u32,
    lane: u32,
    row_id: i64,
    out: &mut dyn Write,
) -> Result<std::result::Result<Option<String>, Outcome>> {
    let (mut parked, mut announced) = (false, false);
    loop {
        match land_worker(run, board, n, role, attempt, Some(lane), row_id, out)? {
            Landed::Done(sha) => {
                if parked {
                    say(
                        out,
                        &format!(
                            "checkpoint {n}: the landing went through — the checkpoint goes on"
                        ),
                    )?;
                    run.set_phase(Phase::Checkpoint)?;
                }
                return Ok(Ok(sha));
            }
            Landed::Waiting(what) => {
                scheduler::park_with(run, &mut parked, &mut announced, &[], &[], &what, out)?;
                scheduler::slow_tick(run)?;
                if run.state().stop_requested {
                    return Ok(Err(Outcome::Stopped));
                }
            }
            Landed::Conflict { paths, name } => {
                return Ok(Err(block_conflict(
                    run, board, n, role, attempt, row_id, &paths, &name, out,
                )?));
            }
        }
    }
}

/// A fix worker's board writes wait for the next commit; a checkpoint worker's `CP-n` lives in the main tree.
fn commit_board(
    run: &mut Run,
    board: &Status,
    n: u32,
    role: &str,
    attempt: u32,
    row_id: i64,
    out: &mut dyn Write,
) -> Result<Option<String>> {
    if role == "fix" {
        return Ok(None);
    }
    let repo = run.state().repo.clone();
    let files = commit::tool_files(board).to_vec();
    match commit::commit(&repo, &files, &worker_message(board, n, role))? {
        Some(c) => {
            record(run, n, role, attempt, row_id, &c.sha, out)?;
            Ok(Some(c.sha))
        }
        None => Ok(None),
    }
}

fn record(
    run: &mut Run,
    n: u32,
    role: &str,
    attempt: u32,
    row_id: i64,
    sha: &str,
    out: &mut dyn Write,
) -> Result<()> {
    let repo = run.state().repo.clone();
    let files = scheduler::nul_split(&scheduler::git_ok(
        &repo,
        &[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            "-z",
            sha,
        ],
    )?);
    run.db().set_worker_commit(row_id, sha)?;
    if role != "fix" {
        return say(
            out,
            &format!(
                "checkpoint {n} done — committed {} ({} file(s))",
                short(sha),
                files.len()
            ),
        );
    }
    say(
        out,
        &format!(
            "checkpoint {n}: fix committed {} — {} file(s): {}",
            short(sha),
            files.len(),
            files.join(", ")
        ),
    )?;
    run.emit(EventKind::FixCommitted {
        n,
        attempt,
        sha: sha.to_string(),
        files,
    })?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn block_conflict(
    run: &mut Run,
    board: &Status,
    n: u32,
    role: &str,
    attempt: u32,
    row_id: i64,
    paths: &[String],
    name: &str,
    out: &mut dyn Write,
) -> Result<Outcome> {
    commit_board(run, board, n, role, attempt, row_id, out)?;
    if role == "checkpoint" {
        let logged = run
            .events()?
            .iter()
            .any(|e| matches!(e.kind, EventKind::CheckpointDone { n: m, .. } if m == n));
        if !logged {
            run.emit(EventKind::CheckpointDone { n, sha: None })?;
        }
    }
    let feature_dir = run.state().repo.join(&board.dir);
    let title = answers::block_title(&format!(
        "checkpoint {n}: the {role} worker's commit conflicts with the feature tip in {}",
        paths.join(", ")
    ));
    // A checkpoint worker's `CP-n` is on the board by now: the answer goes past the checkpoint, not back into it.
    let next = if role == "checkpoint" {
        "the run goes on past the recorded checkpoint"
    } else {
        "the checkpoint goes on from the gate"
    };
    let body = format!(
        "**Happened:** the {role} worker's lane, committed as `{name}`, does not apply on the feature tip, \
         which moved during checkpoint {n}; it conflicts in {paths}. The main tree is untouched, and the run holds until this is answered.\n\
         **Options:**\n\
         1. `git cherry-pick {name}`, resolve, commit, answer this block — {next}\n\
         2. answer this block without it — {next} on the tip as it is, and the next {role} worker's spawn deletes the ref\n\
         **Recommended:** 1 — the commit holds everything the worker left in its lane.\n",
        paths = paths.join(", "),
    );
    let id = answers::add_block(&feature_dir, None, Some("checkpoint"), &title, &body)?;
    run.emit(EventKind::CheckpointBlocked {
        n,
        block_id: id.clone(),
        question: title.clone(),
    })?;
    say(
        out,
        &format!("checkpoint {n}: {role} worker's commit conflicts — {id} written to log.jsonl"),
    )?;
    Ok(Outcome::Parked {
        what: park_line(&id, &title),
        id,
        fresh: true,
    })
}

/// `MergeRefused` events of old runs carry v2 `docs log merge` output; only the cockpit shows it.
pub fn refusal_summary(detail: &str) -> String {
    let refusals: Vec<&str> = detail
        .lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix("✗ "))
        .collect();
    if refusals.is_empty() {
        detail
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("docs log merge failed")
            .to_string()
    } else {
        refusals.join("; ")
    }
}

fn settle_dead(
    run: &mut Run,
    feature_dir: &Path,
    n: u32,
    session_id: &str,
    row_id: i64,
    exit: &Exit,
    out: &mut dyn Write,
) -> Result<()> {
    let outcome = if exit.summary.is_dead() {
        WorkerOutcome::Dead
    } else {
        WorkerOutcome::Failed
    };
    settle(run, row_id, session_id, &exit.summary, outcome)?;
    run.emit(EventKind::WorkerDead {
        slice: None,
        session_id: session_id.to_string(),
        exit_code: exit.code,
    })?;
    let code = exit.code.map_or("exited (code unknown)".to_string(), |c| {
        format!("exited {c}")
    });
    let what = if exit.summary.is_dead() {
        "with no result"
    } else {
        "with a result but neither CP entry nor block"
    };
    answers::add_note(
        feature_dir,
        None,
        "Dead checkpoint worker",
        &format!("checkpoint {n}, session {session_id} {code} {what}."),
    )?;
    say(
        out,
        &format!("checkpoint {n}: worker {session_id} died ({code}, {what})"),
    )?;
    Ok(())
}

fn settle(
    run: &mut Run,
    row_id: i64,
    session_id: &str,
    summary: &Summary,
    outcome: WorkerOutcome,
) -> Result<()> {
    run.db()
        .finish_worker(row_id, summary, outcome.as_str(), &clock::now_rfc3339())?;
    // Never fails the exit: an unreadable dir is an event and null columns.
    let provider = worker::provider_of(run, session_id);
    let _ =
        metrics::record_subagents_for(run, row_id, session_id, summary.cwd.as_deref(), provider);
    metrics::record_exit(run, row_id, summary)?;
    run.set_worker_outcome(session_id, outcome.as_str())
}

pub use crate::evidence::rotate_stale_evidence;

/// The handed rows whose `cp-{n}/<key>/` under `evidence` is missing or empty, as bare keys, and the rows lacking,
/// for some of their widths, a regular file directly in that directory whose name carries the width as a whole
/// digit run, as `key (375px, …)`.
/// `evidence`, `cp-{n}` and `<key>` must be real directories, not links, and entries must not be links.
fn unproven_rows(evidence: &Path, n: u32, rows: &[QaRow]) -> Vec<String> {
    let real_dir = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let cp = evidence.join(format!("cp-{n}"));
    let base = real_dir(evidence) && real_dir(&cp);
    rows.iter()
        .filter_map(|r| {
            let dir = cp.join(&r.key);
            if !(base && real_dir(&dir)) {
                return Some(r.key.clone());
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                return Some(r.key.clone());
            };
            let mut has_real = false;
            let mut regular_files = Vec::new();
            for entry in entries.flatten() {
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                has_real = true;
                if ft.is_file() {
                    regular_files.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
            if !has_real {
                return Some(r.key.clone());
            }
            if r.widths.is_empty() {
                return None;
            }
            let missing: Vec<String> = r
                .widths
                .iter()
                .filter(|w| !regular_files.iter().any(|name| name_has_width(name, **w)))
                .map(|w| format!("{w}px"))
                .collect();
            if missing.is_empty() {
                None
            } else {
                Some(format!("{} ({})", r.key, missing.join(", ")))
            }
        })
        .collect()
}

fn name_has_width(name: &str, width: u32) -> bool {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if name[start..i].parse::<u32>().ok() == Some(width) {
            return true;
        }
    }
    false
}

const SKIP_WALK_DIRS: &[&str] = &["vendor", "node_modules", "target", "dist", ".git"];
const MAX_TEST_FILE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
struct MissingNamedTests {
    key: String,
    tokens: Vec<String>,
}

fn is_run_proof(proof: &str) -> bool {
    let stripped = proof.trim_start_matches(|c: char| c == '`' || c == '*' || c.is_whitespace());
    let end = stripped
        .bytes()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    stripped[..end].eq_ignore_ascii_case("run")
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_test_identifier(ident: &str) -> bool {
    let bytes = ident.as_bytes();
    if bytes.len() >= 5 && bytes[0].is_ascii_uppercase() && ident.ends_with("Test") {
        return true;
    }
    if bytes.len() >= 5 && ident.starts_with("Test") && bytes[4].is_ascii_uppercase() {
        return true;
    }
    if bytes.len() >= 6 && ident.starts_with("test_") {
        return true;
    }
    if bytes.len() >= 4 && ident.starts_with("it_") {
        return true;
    }
    false
}

fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut first = true;
    for word in text.split_whitespace() {
        if !first {
            out.push(' ');
        }
        out.push_str(word);
        first = false;
    }
    out
}

fn opens_quote(bytes: &[u8], i: usize) -> bool {
    let b = bytes[i];
    if b != b'"' && b != b'\'' {
        return false;
    }
    if i == 0 {
        return true;
    }
    let prev = bytes[i - 1];
    if is_ident_byte(prev) {
        return false;
    }
    if b == b'\'' {
        if prev == b')' {
            return false;
        }
        if (prev == b'`' || prev == b'*')
            && bytes[..i].iter().filter(|&&c| c == prev).count() % 2 == 0
        {
            return false;
        }
    }
    true
}

fn proof_test_tokens(proof: &str) -> Vec<String> {
    let bytes = proof.as_bytes();
    let mut tokens = Vec::new();
    let mut push = |tok: String| {
        if !tokens.contains(&tok) {
            tokens.push(tok);
        }
    };

    let mut i = 0;
    while i < bytes.len() {
        if is_ident_byte(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_ident_byte(bytes[i]) {
                i += 1;
            }
            let ident = &proof[start..i];
            if is_test_identifier(ident) {
                push(ident.to_string());
            }
        } else {
            i += 1;
        }
    }

    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if opens_quote(bytes, i)
            && let Some(rel) = bytes[i + 1..].iter().position(|&c| c == b)
        {
            let inner = &proof[i + 1..i + 1 + rel];
            let words: Vec<&str> = inner.split_whitespace().collect();
            if words.len() >= 4 {
                push(words.join(" "));
            }
            i = i + 1 + rel + 1;
            continue;
        }
        i += 1;
    }

    tokens
}

fn read_test_file(path: &Path) -> Option<Vec<u8>> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let file = opts.open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_TEST_FILE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_TEST_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_TEST_FILE_BYTES || bytes.contains(&0) {
        return None;
    }
    Some(bytes)
}

fn find_tokens_in_test_files(tree: &Path, remaining: &mut Vec<String>) {
    if remaining.is_empty() {
        return;
    }
    let walker = ignore::WalkBuilder::new(tree)
        .follow_links(false)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .ignore(false)
        .parents(false)
        .require_git(false)
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.path_is_symlink() || e.file_type().is_some_and(|t| t.is_symlink()) {
                return false;
            }
            if e.file_type().is_some_and(|t| t.is_dir())
                && e.file_name()
                    .to_str()
                    .is_some_and(|name| SKIP_WALK_DIRS.contains(&name))
            {
                return false;
            }
            true
        })
        .build();
    for entry in walker.flatten() {
        if remaining.is_empty() {
            return;
        }
        if entry.depth() == 0
            || entry.path_is_symlink()
            || !entry.file_type().is_some_and(|t| t.is_file())
        {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(tree) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if !crate::testguard::is_test_path(&rel) {
            continue;
        }
        if let Some(bytes) = read_test_file(entry.path()) {
            let collapsed = collapse_whitespace(&String::from_utf8_lossy(&bytes));
            remaining.retain(|tok| !collapsed.contains(tok.as_str()));
        }
    }
}

fn missing_named_tests(tree: &Path, rows: &[QaRow]) -> Vec<MissingNamedTests> {
    let mut row_tokens: Vec<(&str, Vec<String>)> = Vec::new();
    let mut remaining: Vec<String> = Vec::new();
    for r in rows {
        let Some(proof) = r.proof.as_deref() else {
            continue;
        };
        if !is_run_proof(proof) {
            continue;
        }
        let tokens = proof_test_tokens(proof);
        if tokens.is_empty() {
            continue;
        }
        for tok in &tokens {
            if !remaining.contains(tok) {
                remaining.push(tok.clone());
            }
        }
        row_tokens.push((r.key.as_str(), tokens));
    }
    if remaining.is_empty() {
        return Vec::new();
    }
    find_tokens_in_test_files(tree, &mut remaining);
    if remaining.is_empty() {
        return Vec::new();
    }
    row_tokens
        .into_iter()
        .filter_map(|(key, tokens)| {
            let missing: Vec<String> = tokens
                .into_iter()
                .filter(|t| remaining.contains(t))
                .collect();
            if missing.is_empty() {
                None
            } else {
                Some(MissingNamedTests {
                    key: key.to_string(),
                    tokens: missing,
                })
            }
        })
        .collect()
}

fn sanitize_token(tok: &str) -> String {
    tok.chars().filter(|c| !c.is_control()).collect()
}

fn inline_code(text: &str) -> String {
    let run = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(run + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{fence} {text} {fence}")
    } else {
        format!("{fence}{text}{fence}")
    }
}

fn block_missing_tests(
    run: &Run,
    feature_dir: &Path,
    n: u32,
    covers: &[u32],
    rows: &[QaRow],
    missing: &[MissingNamedTests],
    tree: (&str, &Path),
) -> Result<(String, String)> {
    let (tree_label, tree_path) = tree;
    let summary = missing
        .iter()
        .map(|m| {
            let toks = m
                .tokens
                .iter()
                .map(|t| sanitize_token(t))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{} ({toks})", m.key)
        })
        .collect::<Vec<_>>()
        .join("; ");
    let title = answers::block_title(&format!("Checkpoint {n} names missing test: {summary}"));
    let missing_list = missing
        .iter()
        .map(|m| {
            let toks = m
                .tokens
                .iter()
                .map(|t| inline_code(&sanitize_token(t)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("`{}` ({toks})", m.key)
        })
        .collect::<Vec<_>>()
        .join("; ");
    let body = format!(
        "**Happened:** the driver handed checkpoint {n} slices {handed} and {line}; \
         no test file under the {tree_label} (`{tree}`) contains the test named by {missing_list}. \
         A checkpoint worker cannot edit `prd.md`, so the driver blocked immediately instead of sending the worker back.\n\
         **Options:** 1. the Proof cell names the wrong test — fix `prd.md` and answer this block, and the checkpoint runs again; \
         2. the test should exist — answer this block saying so, and the next checkpoint worker may add the test file.\n\
         **Recommended:** 1 — a missing test name in a Prove run-row usually means `prd.md` drifted from the test suite.\n",
        handed = pad_list(covers),
        line = handed_line(rows),
        tree = tree_path.display(),
    );
    let id = answers::add_block(feature_dir, None, Some("checkpoint"), &title, &body)?;
    crate::events::emit(
        run.dir(),
        run.db(),
        run.id().as_str(),
        EventKind::CheckpointBlocked {
            n,
            block_id: id.clone(),
            question: title.clone(),
        },
    )?;
    Ok((id, title))
}

/// Whether a checkpoint worker of an earlier driver left what this driver would accept: the newest record numbered
/// `n` or later names every slice the checkpoint was handed, and every handed row has its evidence and named tests.
pub fn orphan_record_holds(run: &Run, board: &Status, n: u32) -> Result<bool> {
    let handed = run.events()?.iter().rev().find_map(|e| match &e.kind {
        EventKind::CheckpointStarted { n: m, covers }
        | EventKind::CheckpointResumed { n: m, covers }
            if *m == n =>
        {
            Some(covers.clone())
        }
        _ => None,
    });
    let newest = board
        .checkpoints
        .iter()
        .filter(|c| c.n >= n)
        .max_by_key(|c| c.n);
    let (Some(covers), Some(newest)) = (handed, newest) else {
        return Ok(false);
    };
    if !covers.iter().all(|s| newest.covers.contains(s)) {
        return Ok(false);
    }
    let repo = run.state().repo.clone();
    let prd = repo.join(&board.dir).join("prd.md");
    let prd_text = fs::read_to_string(&prd).map_err(io(format!("read {}", prd.display())))?;
    let (_, rows) = crate::pack::handed_qa(&repo, board, &covers, &prd_text)?;
    let missing_tests = missing_named_tests(&repo, &rows);
    if !missing_tests.is_empty() {
        let feature_dir = repo.join(&board.dir);
        if open_checkpoint_blocks(&feature_dir)?.is_empty() {
            block_missing_tests(
                run,
                &feature_dir,
                n,
                &covers,
                &rows,
                &missing_tests,
                ("main repo", &repo),
            )?;
        }
        return Ok(false);
    }
    Ok(unproven_rows(&crate::worker::evidence_dir(run.dir()), n, &rows).is_empty())
}

fn handed_line(rows: &[QaRow]) -> String {
    if rows.is_empty() {
        return "0 rows handed".to_string();
    }
    let all: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    let human: Vec<&str> = rows
        .iter()
        .filter(|r| r.human)
        .map(|r| r.key.as_str())
        .collect();
    let mut line = format!(
        "{} row{} handed, evidence owed for {}",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" },
        all.join(", "),
    );
    if !human.is_empty() {
        line += &format!("; a person also judges {}", human.join(", "));
    }
    line
}

fn csv(slices: &[u32]) -> String {
    slices
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Recomputes `unverified` and `checkpoint_due` from the records this run's driver accepted; `checkpoints` keeps every
/// record. A checkpoint it started and never finished owns the records numbered from it up to the next one started,
/// and those prove nothing, so their slices need a checkpoint again. A record written after that checkpoint's last
/// block and before the block's answer is the owner's, and stands.
pub fn accepted_only(board: &mut Status, events: &[Event], feature_dir: &Path) -> Result<()> {
    let mut started: Vec<u32> = Vec::new();
    let mut done: HashSet<u32> = HashSet::new();
    let mut last_block: std::collections::HashMap<u32, &str> = Default::default();
    for e in events {
        match &e.kind {
            EventKind::CheckpointStarted { n, .. } | EventKind::CheckpointResumed { n, .. } => {
                started.push(*n);
            }
            EventKind::CheckpointDone { n, .. } => {
                done.insert(*n);
            }
            EventKind::CheckpointBlocked { n, block_id, .. } => {
                last_block.insert(*n, block_id.as_str());
            }
            _ => {}
        }
    }
    started.sort_unstable();
    started.dedup();
    let unfinished: Vec<(u32, Option<u32>)> = started
        .iter()
        .enumerate()
        .filter(|(_, s)| !done.contains(s))
        .map(|(i, &s)| (s, started.get(i + 1).copied()))
        .collect();
    if unfinished.is_empty() {
        return Ok(());
    }
    let (entries, _) = crate::docs::log::entries(feature_dir)?;
    let line_of = |kind: crate::docs::log::Kind, id: &str| {
        entries
            .iter()
            .position(|e| e.kind == kind && e.id.as_deref() == Some(id))
    };
    let refused = |c: &crate::docs::Checkpoint| {
        unfinished.iter().any(|&(from, next)| {
            c.n >= from
                && next.is_none_or(|next| c.n < next)
                && match last_block.get(&from) {
                    None => true,
                    Some(block) => {
                        let record =
                            line_of(crate::docs::log::Kind::Checkpoint, &format!("CP-{}", c.n));
                        let answer = entries.iter().position(|e| {
                            e.kind == crate::docs::log::Kind::Answer
                                && e.reference.as_deref() == Some(block)
                        });
                        let block = line_of(crate::docs::log::Kind::Block, block);
                        match (record, block) {
                            (Some(r), Some(b)) => r < b || answer.is_some_and(|a| r > a),
                            _ => true,
                        }
                    }
                }
        })
    };
    let kept: Vec<&crate::docs::Checkpoint> =
        board.checkpoints.iter().filter(|c| !refused(c)).collect();
    if kept.len() == board.checkpoints.len() {
        return Ok(());
    }
    let covered = |s: u32| {
        kept.iter().any(|c| {
            if c.covers.is_empty() {
                c.after.is_some_and(|a| a >= s)
            } else {
                c.covers.contains(&s)
            }
        })
    };
    board.unverified = board
        .slices
        .iter()
        .filter(|s| s.status.as_deref() == Some("done"))
        .map(|s| s.number)
        .filter(|&s| !covered(s))
        .collect();
    board.checkpoint_due = !board.unverified.is_empty()
        && (board.unverified.len() as u32 >= board.checkpoint_every || board.all_done);
    Ok(())
}

pub fn open_checkpoint_blocks(feature_dir: &Path) -> Result<Vec<(String, String)>> {
    Ok(answers::entries(feature_dir)?
        .into_iter()
        .filter(|e| !e.resolved && e.phase.as_deref() == Some("checkpoint"))
        .map(|e| (e.id, e.title))
        .collect())
}

/// The death cap and the red count restart at the owner's latest answer to one of this checkpoint's blocks.
fn since_answer(events: &[Event], n: u32) -> usize {
    let mut mine: HashSet<&str> = HashSet::new();
    let mut from = 0;
    for (i, e) in events.iter().enumerate() {
        match &e.kind {
            EventKind::CheckpointBlocked { n: m, block_id, .. } if *m == n => {
                mine.insert(block_id.as_str());
            }
            EventKind::BlockAnswered {
                id, slice: None, ..
            } if mine.contains(id.as_str()) => from = i + 1,
            _ => {}
        }
    }
    from
}

/// A worker with no spawn event (killed inside the spawn) is not among them, so it counts.
fn spawned_before_answer(events: &[Event], n: u32) -> HashSet<String> {
    events[..since_answer(events, n)]
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::CheckpointSpawned {
                n: m, session_id, ..
            }
            | EventKind::FixSpawned {
                n: m, session_id, ..
            } if *m == n => Some(session_id.clone()),
            _ => None,
        })
        .collect()
}

fn gate_failure(repo: &Path, log: &Path, oom: bool) -> (Option<String>, Option<String>) {
    let bytes = crate::live::gate::read_log(log)
        .map(|r| r.text)
        .unwrap_or_else(|| fs::read(log).unwrap_or_default());
    if bytes.is_empty() {
        return (None, None);
    }
    let patterns = project::load(repo)
        .ok()
        .flatten()
        .map(|p| p.failure_patterns())
        .unwrap_or_default();
    let (class, sig) = crate::learn::classify::classify_gate_failure(&bytes, &patterns, oom);
    (Some(class), Some(sig))
}

/// The first line the excerpt matched in a gate log, if it matched any.
fn failure_line(run: &Run, log: &Path) -> Option<String> {
    let read = crate::live::gate::read_log(log)?;
    let patterns = crate::docs::project::load(&run.state().repo)
        .ok()
        .flatten()
        .map(|p| p.failure_patterns())
        .unwrap_or_default();
    crate::excerpt::excerpt(&read.text, &patterns)
        .into_iter()
        .find(|l| l.hit)
        .map(|l| l.text)
}

/// The body of the pack's `# Leaks`; a scan that fails reads `not run`, never a red.
fn leaks_section(base: &str, scanned: Result<crate::leaks::Report>) -> String {
    match scanned {
        Ok(report) => {
            let body = report.render();
            // Longer than any backtick run in the hits, so a hit's own fence cannot close it.
            let run = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
            let fence = "`".repeat(run.max(2) + 1);
            format!("<!-- factory leaks --base {base} -->\n\n{fence}\n{body}{fence}")
        }
        Err(e) => format!("not run: {e}"),
    }
}

pub(crate) fn park_line(id: &str, title: &str) -> String {
    format!(
        "checkpoint blocked — {title}: {id} in log.jsonl waits for the owner: `factory answer {id} \"<text>\"`"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: EventKind) -> Event {
        Event {
            seq: 0,
            ts: String::new(),
            kind,
        }
    }

    fn spawned(n: u32, session: &str) -> Event {
        ev(EventKind::CheckpointSpawned {
            n,
            attempt: 1,
            session_id: session.to_string(),
            pid: 1,
        })
    }

    fn blocked(n: u32, id: &str) -> Event {
        ev(EventKind::CheckpointBlocked {
            n,
            block_id: id.to_string(),
            question: "q".to_string(),
        })
    }

    fn answered(id: &str) -> Event {
        ev(EventKind::BlockAnswered {
            id: id.to_string(),
            slice: None,
            text: "a".to_string(),
        })
    }

    #[test]
    fn a_record_after_the_blocks_answer_is_a_workers_and_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let block = r#"{"kind":"block","id":"BLOCK-1","ts":"t","phase":"checkpoint","title":"q","body":"b"}"#;
        let answer = r#"{"kind":"answer","ts":"t","ref":"BLOCK-1","title":"","body":"go"}"#;
        let record = r#"{"kind":"checkpoint","id":"CP-1","ts":"t","phase":"checkpoint","slice":2,"covers":[1,2],"title":"c","body":"b"}"#;
        let started = ev(EventKind::CheckpointStarted {
            n: 1,
            covers: vec![1, 2],
        });
        let board = || Status {
            slices: [1, 2]
                .map(|number| crate::docs::Slice {
                    number,
                    status: Some("done".to_string()),
                    ..Default::default()
                })
                .to_vec(),
            checkpoints: vec![crate::docs::Checkpoint {
                n: 1,
                covers: vec![1, 2],
                ..Default::default()
            }],
            checkpoint_every: 2,
            ..Default::default()
        };
        let events = [started, blocked(1, "BLOCK-1")];
        for (lines, refused) in [
            ([block, record, answer], false),
            ([block, answer, record], true),
        ] {
            fs::write(tmp.path().join("log.jsonl"), lines.join("\n") + "\n").unwrap();
            let mut b = board();
            accepted_only(&mut b, &events, tmp.path()).unwrap();
            let want: Vec<u32> = if refused { vec![1, 2] } else { vec![] };
            assert_eq!(b.unverified, want, "{lines:?}");
        }
    }

    #[test]
    fn a_scan_that_fails_reads_not_run() {
        let tmp = tempfile::tempdir().unwrap();
        let scanned = crate::leaks::scan(tmp.path(), crate::leaks::Input::Base("main"));
        let body = leaks_section("main", scanned);
        assert!(body.starts_with("not run:"), "{body}");
        assert_eq!(body.lines().count(), 1, "{body}");
    }

    #[test]
    fn a_hit_holding_a_fence_cannot_close_the_leaks_block() {
        let line = crate::leaks::Added {
            path: "a.rs".into(),
            line: 1,
            text: "/// ```FR-3".into(),
        };
        let report = crate::leaks::check(&[], &[line], &[]);
        let body = leaks_section("main", Ok(report));
        assert!(
            body.contains("\n````\n") && body.ends_with("````"),
            "{body}"
        );
    }

    #[test]
    fn only_an_answer_to_this_checkpoints_block_spends_its_workers() {
        let mut events = vec![
            spawned(1, "a"),
            ev(EventKind::MergeRefused {
                block_id: "BLOCK-1".to_string(),
                detail: String::new(),
            }),
            answered("BLOCK-1"),
        ];
        assert_eq!(since_answer(&events, 1), 0);
        assert!(spawned_before_answer(&events, 1).is_empty());

        events.extend([blocked(1, "BLOCK-2"), answered("BLOCK-2")]);
        assert_eq!(since_answer(&events, 1), 5);
        assert_eq!(
            spawned_before_answer(&events, 1),
            HashSet::from(["a".to_string()])
        );

        events.extend([spawned(1, "b"), blocked(2, "BLOCK-3"), answered("BLOCK-3")]);
        assert_eq!(since_answer(&events, 1), 5);
        assert_eq!(
            spawned_before_answer(&events, 1),
            HashSet::from(["a".to_string()])
        );
        assert_eq!(since_answer(&events, 2), 8);
    }

    #[test]
    fn gate_group_alive_refuses_recycled_pid_and_reaps_orphaned_children() {
        assert!(!gate_group_alive(false, true, Some(10), Some(10)));
        assert!(gate_group_alive(true, true, Some(10), Some(10)));
        assert!(gate_group_alive(true, false, Some(10), None));
        assert!(gate_group_alive(true, false, Some(10), Some(10)));
        assert!(!gate_group_alive(true, false, Some(10), Some(99)));
        assert!(!gate_group_alive(true, false, None, Some(99)));
    }

    #[test]
    fn run_proof_prefix_and_token_extraction_match_rules() {
        for cell in [
            "run PendingTrayTimingTest",
            "`run` — Postgres CHECK constraints",
            "**run** test_case",
            "  run: check",
            "Run TestAlpha",
        ] {
            assert!(is_run_proof(cell), "expected run prefix for {cell:?}");
        }
        for cell in [
            "running PendingTrayTimingTest",
            "browser: open and run PendingTrayTimingTest",
            "check PendingTrayTimingTest",
            "",
        ] {
            assert!(!is_run_proof(cell), "unexpected run prefix for {cell:?}");
        }

        assert!(
            proof_test_tokens(
                "`run` — Postgres CHECK constraints; `ClientMerge`'s notes survive; **Worker**'s plan; (lane)'s copy; PurgeTenantAction; latest_version; exit_code; Test; Testing; test_; it_; the worker's notes and owner's review; \"only three words\""
            )
            .is_empty()
        );
        assert_eq!(
            proof_test_tokens(
                "run PendingTrayTimingTest TestRunner test_alpha it_beta \"a stored credential\n  never appears in a response or a log line\" `'one two three four'`"
            ),
            vec![
                "PendingTrayTimingTest",
                "TestRunner",
                "test_alpha",
                "it_beta",
                "a stored credential never appears in a response or a log line",
                "one two three four",
            ]
        );
        assert_eq!(
            inline_code(&sanitize_token("rejects `null`\x1b[31m in body")),
            "``rejects `null`[31m in body``"
        );
        assert_eq!(inline_code("`leading`"), "`` `leading` ``");
    }

    #[test]
    fn missing_named_tests_walks_only_real_test_files_outside_ignored_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("vendor/pkg/tests")).unwrap();
        fs::write(
            tmp.path().join("vendor/pkg/tests/VendoredTest.php"),
            "class VendoredTest {}",
        )
        .unwrap();
        fs::create_dir_all(tmp.path().join("node_modules/pkg")).unwrap();
        fs::write(
            tmp.path().join("node_modules/pkg/Mod.spec.ts"),
            "describe('ModTest', () => {})",
        )
        .unwrap();
        fs::create_dir_all(tmp.path().join("src")).unwrap();
        fs::write(tmp.path().join("src/inline.rs"), "fn test_only_in_src() {}").unwrap();
        fs::write(
            tmp.path().join("src/Foo.spec.ts"),
            "it('a stored credential\n  never appears in a response or a log line', () => {})",
        )
        .unwrap();
        fs::write(tmp.path().join(".gitignore"), "spec/ignored/\n").unwrap();
        fs::create_dir_all(tmp.path().join("spec/ignored")).unwrap();
        fs::write(
            tmp.path().join("spec/ignored/IgnoredTest.php"),
            "class IgnoredTest {}",
        )
        .unwrap();
        fs::write(
            tmp.path().join("spec/binary_test.bin"),
            b"\0class BinaryTest {}",
        )
        .unwrap();
        let mut oversized = vec![b' '; (MAX_TEST_FILE_BYTES as usize) + 64];
        oversized.extend_from_slice(b"class OversizedTest {}");
        fs::write(tmp.path().join("spec/oversized_test.txt"), oversized).unwrap();
        fs::write(outside.path().join("LinkedTest.php"), "class LinkedTest {}").unwrap();
        fs::write(
            outside.path().join("LinkedFileTest.php"),
            "class LinkedFileTest {}",
        )
        .unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.path(), tmp.path().join("tests")).unwrap();
            std::os::unix::fs::symlink(
                outside.path().join("LinkedFileTest.php"),
                tmp.path().join("spec/LinkedFileTest.php"),
            )
            .unwrap();
        }

        let row = |k: &str, proof: &str| QaRow {
            key: k.to_string(),
            human: false,
            proof: Some(proof.to_string()),
            widths: Vec::new(),
        };
        let rows = vec![
            row("A", "run VendoredTest"),
            row("B", "run ModTest"),
            row("C", "run test_only_in_src"),
            row("D", "run LinkedTest"),
            row("F", "run LinkedFileTest"),
            row("G", "run IgnoredTest"),
            row("H", "run BinaryTest"),
            row("I", "run OversizedTest"),
            row(
                "E",
                "run \"a stored credential never appears in a response or a log line\"",
            ),
        ];
        let missing = missing_named_tests(tmp.path(), &rows);
        let keys: Vec<&str> = missing.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(
            keys,
            ["A", "B", "C", "D", "F", "G", "H", "I"],
            "{missing:?}"
        );
    }

    #[test]
    fn a_capture_counts_for_a_width_only_by_a_whole_digit_run() {
        let tmp = tempfile::tempdir().unwrap();
        let evidence = tmp.path().join("evidence");
        let cp = evidence.join("cp-1");
        let outside = tmp.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("375.png"), "linked").unwrap();

        let row = |key: &str, widths: &[u32]| QaRow {
            key: key.to_string(),
            human: false,
            proof: None,
            widths: widths.to_vec(),
        };

        fs::create_dir_all(cp.join("ok")).unwrap();
        fs::write(cp.join("ok/home-375.png"), "shot").unwrap();

        fs::create_dir_all(cp.join("substr")).unwrap();
        fs::write(cp.join("substr/13750.png"), "shot").unwrap();

        fs::create_dir_all(cp.join("link-only")).unwrap();
        fs::create_dir_all(cp.join("link-with-file")).unwrap();
        fs::write(cp.join("link-with-file/home-1280.png"), "shot").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.join("375.png"), cp.join("link-only/375.png"))
                .unwrap();
            std::os::unix::fs::symlink(outside.join("375.png"), cp.join("link-with-file/375.png"))
                .unwrap();
        }

        fs::create_dir_all(cp.join("subdir/375")).unwrap();

        fs::create_dir_all(cp.join("no-widths")).unwrap();
        fs::write(cp.join("no-widths/proof.txt"), "log").unwrap();

        fs::create_dir_all(cp.join("empty")).unwrap();

        let rows = vec![
            row("ok", &[375]),
            row("substr", &[375]),
            row("link-only", &[375]),
            row("link-with-file", &[1280, 375]),
            row("subdir", &[375]),
            row("no-widths", &[]),
            row("empty", &[1280, 375]),
            row("missing", &[375]),
        ];

        assert_eq!(
            unproven_rows(&evidence, 1, &rows),
            [
                "substr (375px)",
                "link-only",
                "link-with-file (375px)",
                "subdir (375px)",
                "empty",
                "missing",
            ]
        );
    }

    #[test]
    fn reds_in_a_row_counts_gate_cached_per_command_and_legacy_empty_cmd() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("run");
        let mut run = Run::create(&dir, tmp.path(), "001", Some("feat/x".into()), 1).unwrap();
        run.emit(EventKind::GateCached {
            n: 1,
            attempt: 1,
            cmd: String::new(),
            red: true,
            log: "gates/1-1.log".into(),
            site: None,
        })
        .unwrap();
        assert_eq!(
            reds_in_a_row(&run, 1, "./gate.sh", "./gate.sh").unwrap(),
            (1, 0)
        );
        assert_eq!(
            reds_in_a_row(&run, 1, "./gate.sh --final", "./gate.sh").unwrap(),
            (0, 0)
        );

        run.emit(EventKind::GateCached {
            n: 1,
            attempt: 2,
            cmd: "./gate.sh --final".into(),
            red: true,
            log: "gates/1-2.log".into(),
            site: None,
        })
        .unwrap();
        run.emit(EventKind::GateCached {
            n: 1,
            attempt: 3,
            cmd: "./gate.sh".into(),
            red: false,
            log: "gates/1-3.log".into(),
            site: None,
        })
        .unwrap();
        run.emit(EventKind::GateCached {
            n: 1,
            attempt: 4,
            cmd: "./gate.sh --final".into(),
            red: true,
            log: "gates/1-4.log".into(),
            site: None,
        })
        .unwrap();
        assert_eq!(
            reds_in_a_row(&run, 1, "./gate.sh", "./gate.sh").unwrap(),
            (0, 0)
        );
        assert_eq!(
            reds_in_a_row(&run, 1, "./gate.sh --final", "./gate.sh").unwrap(),
            (2, 0)
        );
    }
}
