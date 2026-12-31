//! Every number is a `SELECT` over what the driver wrote as it ran; nothing is re-parsed from a transcript.
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use clap::Args;
use serde::Serialize;
use serde_json::Value;

use crate::db::Db;
use crate::db::{ToolCallRow, WorkerRow};
use crate::docs::Docs;
use crate::error::{io, json};
use crate::measure::{self, Measure};
use crate::metrics::{self, CTX_KINDS, LOOKUP_KINDS, SubagentsUnread};
use crate::pack::Part;
use crate::provider::Provider;
use crate::run::{GateCmds, Run};
use crate::stream::Findings;
use crate::{Error, Result, clock, paths, quota, stream, worker};

#[derive(Args, Debug, Clone)]
pub struct ReportArgs {
    /// The run id (`001-20261009-1a2b`)
    pub run: String,
    /// One JSON object instead of `key: value` lines
    #[arg(long)]
    pub json: bool,
    /// The cockpit session transcript(s), for `cockpit_tokens`
    #[arg(long, value_name = "SESSION.jsonl", num_args = 1..)]
    pub cockpit: Vec<PathBuf>,
    /// `ctx_share` and `repeat_rate` for each worker, after the run's keys
    #[arg(long)]
    pub per_worker: bool,
    /// Rewrite the run's token, context and `tool_calls` rows from the
    /// stored streams and the transcript dirs first (a finished run only)
    #[arg(long)]
    pub recount: bool,
}

/// The retro keys `retro.md` expects first, in its order, then the run keys.
pub const KEYS: [&str; 23] = [
    "score",
    "gate_runs",
    "gate_red",
    "gate_minutes",
    "ci_cycles",
    "slices",
    "checkpoints",
    "build_minutes",
    "polish_minutes",
    "out_tokens",
    "cache_read_tokens",
    "start_context",
    "peak_context",
    "input_tokens",
    "cache_write_tokens",
    "weighted_tokens",
    "cockpit_tokens",
    "workers",
    "lookup_chars",
    "ctx_share",
    "repeat_rate",
    "followup_reads",
    "pack_doc_read_chars",
];

pub const EXTRA_KEYS: [&str; 19] = [
    "worker_gate_runs",
    "worker_gate_red",
    "cockpit_peak_context",
    "cockpit_out_tokens",
    "cockpit_cache_read_tokens",
    "cockpit_start_context",
    "lookup_share_chars",
    "followup_reads_by_role",
    "weighted_by_role",
    "fix_commits",
    "ci_red_rounds",
    "ci_reruns",
    "findings",
    "decisions",
    "decide",
    "blocks",
    "knobs",
    "hypothesis",
    "pack_by_role",
];

// The report prints the comparison; acting on it is the owner's call.
/// `followup_reads` share above which the `ctx` answers are too thin.
pub const FOLLOWUP_THRESHOLD: f64 = 0.30;
/// `ctx_share` under which `ctx` is not taken up.
pub const CTX_SHARE_THRESHOLD: f64 = 0.10;
/// The `repeat_rate` baseline measured on the owner's transcripts.
pub const REPEAT_RATE_BASELINE: f64 = 0.267;

/// The `ctx` calls a read of a file they named followed within two calls, of all `ctx` calls.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Followups {
    pub count: u64,
    pub ctx_calls: u64,
    pub share: f64,
}

impl Followups {
    fn of<'a>(calls: impl Iterator<Item = &'a ToolCallRow>) -> Self {
        let (mut count, mut ctx_calls) = (0, 0);
        for c in calls.filter(|c| CTX_KINDS.contains(&c.kind.as_str())) {
            ctx_calls += 1;
            count += u64::from(c.label_followup == Some(true));
        }
        Followups {
            count,
            ctx_calls,
            share: ratio(count, ctx_calls),
        }
    }

    fn text(&self) -> String {
        format!(
            "{} of {} ctx calls ({}%)",
            self.count,
            self.ctx_calls,
            (self.share * 100.0).round()
        )
    }
}

/// A share with nothing under it reads `n/a`, not a pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Thresholds {
    pub followup: &'static str,
    pub ctx_share: &'static str,
    pub repeat_rate: &'static str,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds::of(None, None, None)
    }
}

const NO_DATA: &str = "n/a";

impl Thresholds {
    pub fn of(
        followup_share: Option<f64>,
        ctx_share: Option<f64>,
        repeat_rate: Option<f64>,
    ) -> Self {
        let read = |v: Option<f64>, past: fn(f64) -> bool, yes, no| {
            v.map_or(NO_DATA, |v| if past(v) { yes } else { no })
        };
        Thresholds {
            followup: read(followup_share, |v| v > FOLLOWUP_THRESHOLD, "over", "ok"),
            ctx_share: read(ctx_share, |v| v < CTX_SHARE_THRESHOLD, "under", "ok"),
            repeat_rate: read(
                repeat_rate,
                |v| v < REPEAT_RATE_BASELINE,
                "lower",
                "not lower",
            ),
        }
    }

    pub fn lines(&self) -> Vec<String> {
        vec![
            format!("followup threshold 30%: {}", self.followup),
            format!("ctx_share threshold 10%: {}", self.ctx_share),
            format!("repeat_rate vs 26.7%: {}", self.repeat_rate),
        ]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PerWorker {
    pub id: i64,
    pub role: String,
    /// `None` on a row written before workers had one.
    pub provider: Option<String>,
    pub slice: Option<u32>,
    pub session_id: Option<String>,
    pub lookups: u64,
    pub ctx_calls: u64,
    pub ctx_share: f64,
    pub repeat_rate: f64,
    pub weighted_own: u64,
    pub weighted_sub: Option<u64>,
    pub subagents: Option<i64>,
    pub model_id: Option<String>,
}

fn or_dash<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or_else(|| "—".to_string(), |n| n.to_string())
}

impl PerWorker {
    fn text(&self) -> String {
        let provider = self
            .provider
            .as_deref()
            .map_or(String::new(), |p| format!(" {p}"));
        let slice = self
            .slice
            .map_or(String::new(), |n| format!(" slice {n:02}"));
        let session = self.session_id.as_deref().map_or(String::new(), |s| {
            format!(" ({})", s.chars().take(8).collect::<String>())
        });
        format!(
            "worker {} {}{provider}{slice}{session}: lookups {}, ctx_share {:.3}, repeat_rate {:.3}, own {} sub {} subagents {}, model_id {}",
            self.id,
            self.role,
            self.lookups,
            self.ctx_share,
            self.repeat_rate,
            self.weighted_own,
            or_dash(self.weighted_sub),
            or_dash(self.subagents),
            or_dash(self.model_id.as_deref())
        )
    }
}

fn sub_unread(w: &WorkerRow) -> bool {
    [
        w.sub_input,
        w.sub_cache_write,
        w.sub_cache_read,
        w.sub_output,
    ]
    .iter()
    .all(Option::is_none)
}

fn lookup_counts<'a>(calls: impl Iterator<Item = &'a ToolCallRow>) -> (u64, u64, u64) {
    let mut out = (0, 0, 0);
    for c in calls.filter(|c| LOOKUP_KINDS.contains(&c.kind.as_str())) {
        out.0 += 1;
        out.1 += u64::from(CTX_KINDS.contains(&c.kind.as_str()));
        out.2 += u64::from(c.repeat_in_worker);
    }
    out
}

pub fn per_worker(workers: &[WorkerRow], calls: &[ToolCallRow]) -> Vec<PerWorker> {
    workers
        .iter()
        .map(|w| {
            let (lookups, ctx, repeats) =
                lookup_counts(calls.iter().filter(|c| c.worker_id == w.id));
            PerWorker {
                id: w.id,
                role: w.role.clone(),
                provider: w.provider.clone(),
                slice: w.slice,
                session_id: w.session_id.clone(),
                lookups,
                ctx_calls: ctx,
                ctx_share: ratio(ctx, lookups),
                repeat_rate: ratio(repeats, lookups),
                weighted_own: quota::weigh_own(w).round() as u64,
                weighted_sub: (!sub_unread(w)).then(|| quota::weigh_sub(w).round() as u64),
                subagents: w.subagents,
                model_id: w.model_id.clone(),
            }
        })
        .collect()
}

pub fn followups_by_role(
    workers: &[WorkerRow],
    calls: &[ToolCallRow],
) -> BTreeMap<String, Followups> {
    let role: BTreeMap<i64, &str> = workers.iter().map(|w| (w.id, w.role.as_str())).collect();
    let mut roles: Vec<&str> = role.values().copied().collect();
    roles.sort_unstable();
    roles.dedup();
    roles
        .into_iter()
        .map(|r| {
            let mine = calls
                .iter()
                .filter(|c| role.get(&c.worker_id).copied() == Some(r));
            (r.to_string(), Followups::of(mine))
        })
        .filter(|(_, f)| f.ctx_calls > 0)
        .collect()
}

fn by_role_text(by_role: &BTreeMap<String, Followups>) -> String {
    let known = ROLE_ORDER.iter().filter_map(|r| by_role.get_key_value(*r));
    let other = by_role
        .iter()
        .filter(|(r, _)| !ROLE_ORDER.contains(&r.as_str()));
    let parts: Vec<String> = known
        .chain(other)
        .map(|(r, f)| {
            format!(
                "{r} {} of {} ({}%)",
                f.count,
                f.ctx_calls,
                (f.share * 100.0).round()
            )
        })
        .collect();
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(", ")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct OwnSub {
    pub own: u64,
    pub sub: u64,
}

pub fn weighted_by_role(workers: &[WorkerRow]) -> BTreeMap<String, OwnSub> {
    let mut sums: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for w in workers {
        let e = sums.entry(w.role.clone()).or_default();
        e.0 += quota::weigh_own(w);
        e.1 += quota::weigh_sub(w);
    }
    sums.into_iter()
        .map(|(r, (own, sub))| {
            (
                r,
                OwnSub {
                    own: own.round() as u64,
                    sub: sub.round() as u64,
                },
            )
        })
        .collect()
}

fn weighted_by_role_text(by_role: &BTreeMap<String, OwnSub>) -> String {
    let known = ROLE_ORDER.iter().filter_map(|r| by_role.get_key_value(*r));
    let other = by_role
        .iter()
        .filter(|(r, _)| !ROLE_ORDER.contains(&r.as_str()));
    let parts: Vec<String> = known
        .chain(other)
        .map(|(r, w)| format!("{r} {}+{}", w.own, w.sub))
        .collect();
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" · ")
    }
}

/// Means over the role's rows with `pack_parts`; a row without a section counts 0, so sections sum to the total.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PackShare {
    #[serde(serialize_with = "in_order")]
    pub sections: Vec<(String, u64)>,
    pub total: u64,
    pub start_context: Option<u64>,
}

/// A JSON object, not an array of pairs, keys in pack order.
fn in_order<S: serde::Serializer>(
    sections: &[(String, u64)],
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    s.collect_map(sections.iter().map(|(k, n)| (k, n)))
}

type PackRow = (Vec<Part>, Option<i64>);

pub fn pack_by_role(workers: &[WorkerRow]) -> BTreeMap<String, Option<PackShare>> {
    let mut rows: BTreeMap<String, Vec<PackRow>> = BTreeMap::new();
    for w in workers {
        let role = rows.entry(w.role.clone()).or_default();
        if let Some(parts) = w
            .pack_parts
            .as_deref()
            .and_then(|t| serde_json::from_str::<Vec<Part>>(t).ok())
        {
            role.push((parts, w.start_context));
        }
    }
    let mean = |sum: u64, n: usize| (sum as f64 / n as f64).round() as u64;
    rows.into_iter()
        .map(|(role, rows)| {
            if rows.is_empty() {
                return (role, None);
            }
            let mut sums: Vec<(String, u64)> = Vec::new();
            for p in rows.iter().flat_map(|(parts, _)| parts) {
                match sums.iter_mut().find(|(s, _)| *s == p.section) {
                    Some(s) => s.1 += p.chars as u64,
                    None => sums.push((p.section.clone(), p.chars as u64)),
                }
            }
            let starts: Vec<u64> = rows.iter().filter_map(|r| r.1).map(|n| n as u64).collect();
            let share = PackShare {
                total: mean(sums.iter().map(|s| s.1).sum(), rows.len()),
                sections: sums
                    .into_iter()
                    .map(|(s, sum)| (s, mean(sum, rows.len())))
                    .collect(),
                start_context: (!starts.is_empty())
                    .then(|| mean(starts.iter().sum(), starts.len())),
            };
            (role, Some(share))
        })
        .collect()
}

fn pack_by_role_text(by_role: &BTreeMap<String, Option<PackShare>>) -> String {
    let known = ROLE_ORDER.iter().filter_map(|r| by_role.get_key_value(*r));
    let other = by_role
        .iter()
        .filter(|(r, _)| !ROLE_ORDER.contains(&r.as_str()));
    let parts: Vec<String> = known
        .chain(other)
        .map(|(r, share)| match share {
            None => format!("{r} —"),
            Some(p) => {
                let sections: Vec<String> =
                    p.sections.iter().map(|(s, n)| format!("{s} {n}")).collect();
                format!(
                    "{r} {} total {} start_context {}",
                    sections.join(" "),
                    p.total,
                    or_dash(p.start_context)
                )
            }
        })
        .collect();
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" · ")
    }
}

fn own_calls(db: &Db, run_id: &str) -> Result<Vec<ToolCallRow>> {
    Ok(db
        .tool_calls(run_id)?
        .into_iter()
        .filter(|c| !c.in_subagent)
        .collect())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Workers {
    pub total: u64,
    #[serde(flatten)]
    pub by_role: BTreeMap<String, u64>,
}

pub const ROLE_ORDER: [&str; 5] = ["build", "merge", "fix", "checkpoint", "polish"];

impl Workers {
    fn text(&self) -> String {
        let mut parts: Vec<String> = ROLE_ORDER
            .iter()
            .filter_map(|r| self.by_role.get(*r).map(|n| format!("{r} {n}")))
            .collect();
        for (r, n) in &self.by_role {
            if !ROLE_ORDER.contains(&r.as_str()) {
                parts.push(format!("{r} {n}"));
            }
        }
        if parts.is_empty() {
            format!("{} (none)", self.total)
        } else {
            format!("{} ({})", self.total, parts.join(", "))
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
    /// The owner's; never computed.
    pub score: Option<f64>,
    pub gate_runs: u64,
    pub gate_red: u64,
    pub gate_minutes: f64,
    pub ci_cycles: u64,
    pub slices: u64,
    pub checkpoints: u64,
    pub build_minutes: f64,
    pub polish_minutes: f64,
    pub out_tokens: u64,
    pub cache_read_tokens: u64,
    pub start_context: u64,
    pub peak_context: u64,
    pub input_tokens: u64,
    pub cache_write_tokens: u64,
    pub weighted_tokens: u64,
    pub cockpit_tokens: Option<u64>,
    pub workers: Workers,
    pub lookup_chars: u64,
    pub ctx_share: f64,
    pub repeat_rate: f64,
    pub followup_reads: Followups,
    pub pack_doc_read_chars: u64,
    pub worker_gate_runs: u64,
    pub worker_gate_red: u64,
    pub cockpit_peak_context: Option<u64>,
    pub cockpit_out_tokens: Option<u64>,
    pub cockpit_cache_read_tokens: Option<u64>,
    pub cockpit_start_context: Option<u64>,
    pub lookup_share_chars: f64,
    pub followup_reads_by_role: BTreeMap<String, Followups>,
    pub weighted_by_role: BTreeMap<String, OwnSub>,
    pub fix_commits: u64,
    pub ci_red_rounds: u64,
    pub ci_reruns: u64,
    pub findings: Option<Findings>,
    /// Stored at ship; `None` before it.
    pub decisions: Option<u32>,
    pub decide: Option<u32>,
    pub blocks: Option<u32>,
    pub knobs: Option<Value>,
    pub hypothesis: Option<String>,
    pub pack_by_role: BTreeMap<String, Option<PackShare>>,
    pub thresholds: Thresholds,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_worker: Option<Vec<PerWorker>>,
}

fn round(x: f64, places: i32) -> f64 {
    let p = 10f64.powi(places);
    (x * p).round() / p
}

fn ratio(num: u64, den: u64) -> f64 {
    if den == 0 {
        0.0
    } else {
        round(num as f64 / den as f64, 3)
    }
}

pub fn worker_ms(w: &WorkerRow) -> Option<u64> {
    if let (Some(start), Some(end)) = (
        clock::from_rfc3339(&w.started_at),
        w.ended_at.as_deref().and_then(clock::from_rfc3339),
    ) && let Some(secs) = end.checked_sub(start)
    {
        return Some(secs.saturating_mul(1000));
    }
    w.duration_ms.map(|v| v.max(0) as u64)
}

pub fn compute(db: &Db, run_id: &str, cockpit: Option<&Measure>) -> Result<Report> {
    let workers = db.workers(run_id)?;
    let gates = db.gates(run_id)?;
    let calls = own_calls(db, run_id)?;
    let events = db.events(run_id)?;
    let row = db.run_row(run_id)?;
    let n = |v: Option<i64>| v.unwrap_or(0).max(0) as u64;
    let count = |kind: &str| events.iter().filter(|e| e.kind == kind).count() as u64;
    let minutes = |roles: &[&str]| {
        let ms: u64 = workers
            .iter()
            .filter(|w| roles.contains(&w.role.as_str()))
            .map(|w| worker_ms(w).unwrap_or(0))
            .sum();
        round(ms as f64 / 60_000.0, 2)
    };

    let driver: Vec<_> = gates.iter().filter(|g| g.source == "driver").collect();
    let worker_gates: Vec<_> = gates.iter().filter(|g| g.source == "worker").collect();
    let mut by_role = BTreeMap::new();
    for w in &workers {
        *by_role.entry(w.role.clone()).or_insert(0) += 1;
    }
    let lookup: Vec<_> = calls
        .iter()
        .filter(|c| LOOKUP_KINDS.contains(&c.kind.as_str()))
        .collect();
    let lookup_chars: u64 = lookup.iter().map(|c| n(c.result_chars)).sum();
    let all_chars: u64 = calls.iter().map(|c| n(c.result_chars)).sum();
    let (lookups, ctx_calls, repeats) = lookup_counts(calls.iter());
    let followup_reads = Followups::of(calls.iter());
    let ctx_share = ratio(ctx_calls, lookups);
    let repeat_rate = ratio(repeats, lookups);

    Ok(Report {
        score: None,
        gate_runs: driver.len() as u64,
        gate_red: driver.iter().filter(|g| g.red).count() as u64,
        gate_minutes: round(driver.iter().map(|g| g.minutes).sum(), 2),
        ci_cycles: count("ci_fix_committed"),
        slices: count("slice_done"),
        checkpoints: count("checkpoint_done"),
        build_minutes: minutes(&["build", "fix"]),
        polish_minutes: minutes(&["polish"]),
        out_tokens: workers.iter().map(|w| n(w.output) + n(w.sub_output)).sum(),
        cache_read_tokens: workers
            .iter()
            .map(|w| n(w.cache_read) + n(w.sub_cache_read))
            .sum(),
        start_context: workers
            .iter()
            .filter_map(|w| w.start_context)
            .min()
            .map_or(0, |v| v.max(0) as u64),
        peak_context: workers
            .iter()
            .filter_map(|w| w.peak_context)
            .max()
            .map_or(0, |v| v.max(0) as u64),
        input_tokens: workers.iter().map(|w| n(w.input) + n(w.sub_input)).sum(),
        cache_write_tokens: workers
            .iter()
            .map(|w| n(w.cache_write) + n(w.sub_cache_write))
            .sum(),
        weighted_tokens: quota::weighted(db, run_id)?,
        cockpit_tokens: cockpit.map(Measure::weighted),
        workers: Workers {
            total: workers.len() as u64,
            by_role,
        },
        lookup_chars,
        ctx_share,
        repeat_rate,
        thresholds: Thresholds::of(
            (ctx_calls > 0).then_some(followup_reads.share),
            (lookups > 0).then_some(ctx_share),
            (lookups > 0).then_some(repeat_rate),
        ),
        followup_reads,
        pack_doc_read_chars: calls
            .iter()
            .filter(|c| c.pack_doc)
            .map(|c| n(c.result_chars))
            .sum(),
        worker_gate_runs: worker_gates.len() as u64,
        worker_gate_red: worker_gates.iter().filter(|g| g.red).count() as u64,
        cockpit_peak_context: cockpit.map(|m| m.peak_context),
        cockpit_out_tokens: cockpit.map(|m| m.out_tokens),
        cockpit_cache_read_tokens: cockpit.map(|m| m.cache_read_tokens),
        cockpit_start_context: cockpit.map(|m| m.start_context),
        lookup_share_chars: ratio(lookup_chars, all_chars),
        followup_reads_by_role: followups_by_role(&workers, &calls),
        weighted_by_role: weighted_by_role(&workers),
        fix_commits: count("fix_committed"),
        ci_red_rounds: count("ci_red"),
        ci_reruns: count("ci_rerun"),
        findings: row.as_ref().and_then(|r| r.findings),
        decisions: row.as_ref().and_then(|r| r.decisions),
        decide: row.as_ref().and_then(|r| r.decide),
        blocks: row.as_ref().and_then(|r| r.blocks),
        knobs: row
            .as_ref()
            .and_then(|r| r.knobs.as_deref())
            .and_then(|t| serde_json::from_str(t).ok()),
        hypothesis: row.as_ref().and_then(|r| r.hypothesis.clone()),
        pack_by_role: pack_by_role(&workers),
        per_worker: None,
    })
}

impl Report {
    pub fn lines(&self) -> Vec<String> {
        let absent = "0 (no --cockpit)".to_string();
        let opt = |v: Option<u64>| v.map_or_else(|| absent.clone(), |n| n.to_string());
        vec![
            "score: ".to_string(),
            format!("gate_runs: {}", self.gate_runs),
            format!("gate_red: {}", self.gate_red),
            format!("gate_minutes: {:.2}", self.gate_minutes),
            format!("ci_cycles: {}", self.ci_cycles),
            format!("slices: {}", self.slices),
            format!("checkpoints: {}", self.checkpoints),
            format!("build_minutes: {:.2}", self.build_minutes),
            format!("polish_minutes: {:.2}", self.polish_minutes),
            format!("out_tokens: {}", self.out_tokens),
            format!("cache_read_tokens: {}", self.cache_read_tokens),
            format!("start_context: {}", self.start_context),
            format!("peak_context: {}", self.peak_context),
            format!("input_tokens: {}", self.input_tokens),
            format!("cache_write_tokens: {}", self.cache_write_tokens),
            format!("weighted_tokens: {}", self.weighted_tokens),
            format!("cockpit_tokens: {}", opt(self.cockpit_tokens)),
            format!("workers: {}", self.workers.text()),
            format!("lookup_chars: {}", self.lookup_chars),
            format!("ctx_share: {:.3}", self.ctx_share),
            format!("repeat_rate: {:.3}", self.repeat_rate),
            format!("followup_reads: {}", self.followup_reads.text()),
            format!("pack_doc_read_chars: {}", self.pack_doc_read_chars),
            format!("worker_gate_runs: {}", self.worker_gate_runs),
            format!("worker_gate_red: {}", self.worker_gate_red),
            format!("cockpit_peak_context: {}", opt(self.cockpit_peak_context)),
            format!("cockpit_out_tokens: {}", opt(self.cockpit_out_tokens)),
            format!(
                "cockpit_cache_read_tokens: {}",
                opt(self.cockpit_cache_read_tokens)
            ),
            format!("cockpit_start_context: {}", opt(self.cockpit_start_context)),
            format!("lookup_share_chars: {:.3}", self.lookup_share_chars),
            format!(
                "followup_reads_by_role: {}",
                by_role_text(&self.followup_reads_by_role)
            ),
            format!(
                "weighted_by_role: {}",
                weighted_by_role_text(&self.weighted_by_role)
            ),
            format!("fix_commits: {}", self.fix_commits),
            format!("ci_red_rounds: {}", self.ci_red_rounds),
            format!("ci_reruns: {}", self.ci_reruns),
            format!("findings: {}", findings_text(self.findings)),
            format!("decisions: {}", dash(self.decisions)),
            format!("decide: {}", dash(self.decide)),
            format!("blocks: {}", dash(self.blocks)),
            format!("knobs: {}", knobs_text(self.knobs.as_ref())),
            format!("hypothesis: {}", or_dash(self.hypothesis.as_deref())),
            format!("pack_by_role: {}", pack_by_role_text(&self.pack_by_role)),
        ]
    }

    pub fn quality_line(&self) -> String {
        let findings = match self.findings {
            Some(f) => format!("findings {}", f.text()),
            None => "findings: —".to_string(),
        };
        format!(
            "quality: gate_red {} · worker_gate_red {} · fix_commits {} · ci_red_rounds {} · ci_reruns {} · {findings} · decisions {} decide {} blocks {}",
            self.gate_red,
            self.worker_gate_red,
            self.fix_commits,
            self.ci_red_rounds,
            self.ci_reruns,
            dash(self.decisions),
            dash(self.decide),
            dash(self.blocks),
        )
    }
}

fn dash(v: Option<u32>) -> String {
    v.map_or_else(|| "—".to_string(), |n| n.to_string())
}

fn findings_text(f: Option<Findings>) -> String {
    f.map_or_else(|| "—".to_string(), |f| f.text())
}

/// A row written before workers had a provider keeps its old `<model>/<effort>` and `claude <version>` shape.
pub fn knobs_text(k: Option<&Value>) -> String {
    let Some(k) = k else {
        return "—".to_string();
    };
    let s = |v: &Value| v.as_str().unwrap_or("—").to_string();
    let mut parts: Vec<String> = ROLE_ORDER
        .iter()
        .map(|role| (role, &k["workers"][role]))
        .filter(|(_, w)| !w.is_null())
        .map(|(role, w)| {
            let mut src = s(&w["source"]);
            if let Some(e) = w["effort_source"].as_str() {
                src = format!("{src}/{e}");
            }
            match w["provider"].as_str() {
                Some(p) => {
                    let effort = w["effort"]
                        .as_str()
                        .filter(|e| !e.is_empty())
                        .map_or(String::new(), |e| format!("/{e}"));
                    format!("{role} {p}:{}{effort} {src}", s(&w["model"]))
                }
                None => format!("{role} {}/{} {src}", s(&w["model"]), s(&w["effort"])),
            }
        })
        .collect();
    parts.extend([
        format!(
            "budget {} {}",
            or_dash(k["budget"]["value"].as_u64()),
            s(&k["budget"]["source"])
        ),
        format!("lanes {}", or_dash(k["lanes"].as_u64())),
        format!("factory {}", s(&k["factory_version"])),
    ]);
    // A provider whose probe failed still shows, with no version.
    let mut versions: BTreeMap<&str, Option<&str>> = k["workers"]
        .as_object()
        .into_iter()
        .flat_map(|w| w.values())
        .filter_map(|w| w["provider"].as_str())
        .map(|p| (p, None))
        .collect();
    if let Some(probed) = k["provider_versions"].as_object() {
        versions.extend(probed.iter().map(|(p, v)| (p.as_str(), v.as_str())));
    }
    match versions.is_empty() {
        false => parts.extend(
            versions
                .iter()
                .map(|(p, v)| format!("{p} {}", or_dash(v.map(version_number)))),
        ),
        true => parts.push(format!(
            "claude {}",
            or_dash(
                k["claude_version"]
                    .as_str()
                    .and_then(|v| v.split_whitespace().next())
            )
        )),
    }
    parts.join(" · ")
}

/// `2.1.296 (Claude Code)` reads `2.1.296`, `codex-cli 0.172.0` reads `0.172.0`.
fn version_number(v: &str) -> &str {
    v.split_whitespace()
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))
        .or_else(|| v.split_whitespace().next())
        .unwrap_or("—")
}

/// A live run is refused: the budget and the quota pause read these rows as it goes.
pub fn recount(run: &Run, out: &mut dyn Write) -> Result<()> {
    let phase = run.state().phase;
    if !phase.is_over() {
        return Err(Error::Msg(format!(
            "report --recount: run {} is {phase}; only a finished, stopped or failed run is recounted",
            run.id()
        )));
    }
    let db = run.db();
    let run_id = run.id().as_str();
    let repo = run.state().repo.clone();
    let mut workers = db.workers(run_id)?;
    // `repeat_in_run` depends on who came first: the live record flags at exit, so the recount goes in exit order.
    workers.sort_by(|a, b| (&a.ended_at, a.id).cmp(&(&b.ended_at, b.id)));
    // Every stream is read before any row is written, and lines print after: a failure leaves the store whole.
    let mut lines = Vec::new();
    let mut ended = Vec::new();
    for w in &workers {
        let short: String = w
            .session_id
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(8)
            .collect();
        if w.ended_at.is_none() {
            lines.push(format!(
                "recount: {} {short} no result yet, skipped",
                w.role
            ));
            continue;
        }
        let session = w.session_id.as_deref().unwrap_or("");
        let path = worker::stream_path(run.dir(), session);
        let text = fs::read_to_string(&path).map_err(|e| {
            Error::Msg(format!(
                "report --recount: worker {} stream {}: {e}; nothing rewritten",
                w.id,
                path.display()
            ))
        })?;
        let provider = w
            .provider
            .as_deref()
            .and_then(|p| p.parse().ok())
            .unwrap_or(Provider::Claude);
        ended.push((w, session, short, stream::parse_for(provider, &text).1));
    }
    // The gate pair as the driver reads it, so an inner-loop run keeps its kind.
    let gate = Docs::open(&repo).ok().and_then(|d| {
        let gate = d.gate().ok()?;
        let inner = d.gate_inner().ok().filter(|s| !s.is_empty());
        Some(GateCmds { gate, inner })
    });
    let config = paths::claude_config_dir();
    db.delete_tool_calls(run_id)?;
    let mut seen_run = HashSet::new();
    for (w, session, short, summary) in &ended {
        db.update_worker_usage(w.id, summary)?;
        metrics::insert_calls(
            db,
            run_id,
            w.id,
            &summary.tool_uses,
            gate.as_ref(),
            metrics::worker_dir(summary.cwd.as_deref(), &repo),
            &mut seen_run,
        )?;
        let transcript = metrics::transcript_of(&config, summary.cwd.as_deref(), &repo, session);
        let claude = w.provider.as_deref().is_none_or(|p| p == "claude");
        let (sub, note) = match claude.then(|| metrics::read_subagents(&transcript)) {
            // Only Claude writes subagent transcripts.
            None => (None, String::new()),
            Some(read) => match read {
                Ok(cols) => (Some(cols), String::new()),
                Err(SubagentsUnread::TranscriptMissing) => {
                    (None, ", transcript missing, own tokens only".to_string())
                }
                Err(SubagentsUnread::Unreadable(e)) => {
                    (None, format!(", subagents unreadable: {e}"))
                }
            },
        };
        db.set_worker_subagents(w.id, sub)?;
        let u = summary.usage.as_ref();
        let own = quota::weigh(
            u.and_then(|u| u.input_tokens).unwrap_or(0),
            u.and_then(|u| u.cache_creation_input_tokens).unwrap_or(0),
            u.and_then(|u| u.cache_read_input_tokens).unwrap_or(0),
            u.and_then(|u| u.output_tokens).unwrap_or(0),
        );
        let n = |v: i64| v.max(0) as u64;
        let sub_weighted = sub.map(|s| quota::weigh(n(s.0), n(s.1), n(s.2), n(s.3)).round() as u64);
        lines.push(format!(
            "recount: {} {short} own {} sub {} subagents {}{note}",
            w.role,
            own.round() as u64,
            or_dash(sub_weighted),
            or_dash(sub.map(|s| s.4))
        ));
    }
    for line in lines {
        writeln!(out, "{line}").map_err(io("stdout"))?;
    }
    Ok(())
}

pub fn report(args: &ReportArgs, out: &mut dyn Write) -> Result<i32> {
    let run = Run::open(&paths::data_dir(), &args.run)?;
    let cockpit = if args.cockpit.is_empty() {
        None
    } else {
        Some(measure::combine(&args.cockpit)?)
    };
    if args.recount {
        // The JSON on stdout stays one object.
        let mut err = std::io::stderr();
        let lines: &mut dyn Write = if args.json { &mut err } else { out };
        recount(&run, lines)?;
    }
    let mut r = compute(run.db(), run.id().as_str(), cockpit.as_ref())?;
    if args.per_worker {
        let db = run.db();
        let id = run.id().as_str();
        r.per_worker = Some(per_worker(&db.workers(id)?, &own_calls(db, id)?));
    }
    if args.json {
        let text = serde_json::to_string_pretty(&r).map_err(json("report"))?;
        writeln!(out, "{text}").map_err(io("stdout"))?;
    } else {
        let workers = r.per_worker.iter().flatten().map(PerWorker::text);
        for line in r
            .lines()
            .into_iter()
            .chain([r.quality_line()])
            .chain(r.thresholds.lines())
            .chain(workers)
        {
            writeln!(out, "{line}").map_err(io("stdout"))?;
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_carry_the_keys_in_order() {
        let r = Report::default();
        let keys: Vec<String> = r
            .lines()
            .iter()
            .map(|l| l.split_once(':').unwrap().0.to_string())
            .collect();
        let want: Vec<&str> = KEYS.iter().chain(EXTRA_KEYS.iter()).copied().collect();
        assert_eq!(keys, want);
        assert_eq!(r.lines()[0], "score: ");
        assert_eq!(r.lines()[16], "cockpit_tokens: 0 (no --cockpit)");
        assert_eq!(r.lines()[17], "workers: 0 (none)");
        assert_eq!(r.lines()[21], "followup_reads: 0 of 0 ctx calls (0%)");
        assert_eq!(EXTRA_KEYS[8], "weighted_by_role");
        assert_eq!(r.lines()[KEYS.len() + 8], "weighted_by_role: none");
        assert_eq!(
            &EXTRA_KEYS[9..16],
            [
                "fix_commits",
                "ci_red_rounds",
                "ci_reruns",
                "findings",
                "decisions",
                "decide",
                "blocks"
            ]
        );
        assert_eq!(r.lines()[KEYS.len() + 15], "blocks: —");
        assert_eq!(&EXTRA_KEYS[16..18], ["knobs", "hypothesis"]);
        assert_eq!(r.lines()[KEYS.len() + 17], "hypothesis: —");
        assert_eq!(r.lines()[KEYS.len() + 16], "knobs: —");
        assert_eq!(EXTRA_KEYS.last(), Some(&"pack_by_role"));
        assert_eq!(r.lines().last().unwrap(), "pack_by_role: none");
    }

    #[test]
    fn pack_by_role_means_each_section_in_pack_order() {
        let row = |role: &str, parts: Option<&str>, start: Option<i64>| WorkerRow {
            role: role.to_string(),
            start_context: start,
            pack_parts: parts.map(str::to_string),
            ..WorkerRow::default()
        };
        let workers = [
            row("polish", Some(r#"[{"section":"branch","chars":10}]"#), None),
            row(
                "build",
                Some(r#"[{"section":"slice","chars":100},{"section":"outline","chars":51}]"#),
                Some(1000),
            ),
            row(
                "build",
                Some(
                    r#"[{"section":"slice","chars":200},{"section":"block_and_answer","chars":10},{"section":"outline","chars":50}]"#,
                ),
                Some(2001),
            ),
            row("build", None, Some(9999)),
            row("fix", None, None),
        ];
        let m = pack_by_role(&workers);
        let build = m["build"].as_ref().unwrap();
        assert_eq!(
            build.sections,
            [
                ("slice".to_string(), 150),
                ("outline".to_string(), 51),
                ("block_and_answer".to_string(), 5)
            ]
        );
        assert_eq!((build.total, build.start_context), (206, Some(1501)));
        assert_eq!(m["fix"], None);
        assert_eq!(
            pack_by_role_text(&m),
            "build slice 150 outline 51 block_and_answer 5 total 206 start_context 1501 · fix — · polish branch 10 total 10 start_context —"
        );
        let json = serde_json::to_value(&m).unwrap();
        assert_eq!(json["build"]["sections"]["outline"], 51);
        assert_eq!(json["fix"], Value::Null);
    }

    #[test]
    fn the_quality_line_dashes_what_is_null() {
        let mut r = Report {
            fix_commits: 2,
            ci_red_rounds: 1,
            ..Report::default()
        };
        assert_eq!(
            r.quality_line(),
            "quality: gate_red 0 · worker_gate_red 0 · fix_commits 2 · ci_red_rounds 1 · ci_reruns 0 · findings: — · decisions — decide — blocks —"
        );
        r.findings = Some(Findings {
            high: 1,
            medium: 2,
            low: 3,
            fixed: 4,
            parked: 2,
        });
        (r.decisions, r.decide, r.blocks) = (Some(3), Some(0), Some(0));
        assert!(
            r.quality_line().ends_with(
                " · findings high=1 medium=2 low=3 fixed=4 parked=2 · decisions 3 decide 0 blocks 0"
            ),
            "{}",
            r.quality_line()
        );
        assert!(
            r.lines()
                .contains(&"findings: high=1 medium=2 low=3 fixed=4 parked=2".to_string())
        );
    }

    #[test]
    fn knobs_text_names_each_roles_scope() {
        let k = serde_json::json!({
            "workers": {
                "build": {"model": "opus", "effort": "high", "source": "default"},
                "fix": {"model": "opus", "effort": "high", "source": "default"},
                "checkpoint": {"model": "opus", "effort": "high", "source": "default"},
                "polish": {"model": "sonnet", "effort": "low", "source": "project", "effort_source": "user"},
            },
            "budget": {"value": 30000000, "source": "user"},
            "lanes": 1,
            "factory_version": "0.1.0",
            "claude_version": "2.1.296 (Claude Code)",
        });
        assert_eq!(
            knobs_text(Some(&k)),
            "build opus/high default · fix opus/high default · checkpoint opus/high default · \
             polish sonnet/low project/user · budget 30000000 user · lanes 1 · factory 0.1.0 · claude 2.1.296"
        );
        let old = serde_json::json!({"budget": {"value": 5, "source": "flag"}, "lanes": null, "claude_version": null});
        assert_eq!(
            knobs_text(Some(&old)),
            "budget 5 flag · lanes — · factory — · claude —"
        );
    }

    #[test]
    fn report_knobs_renders_multi_provider_and_legacy_rows() {
        let k = serde_json::json!({
            "workers": {
                "build": {"provider": "codex", "model": "gpt-5.4", "effort": "xhigh", "source": "user"},
                "fix": {"provider": "cursor", "model": "grok-4.7-high", "effort": null, "source": "user"},
                "checkpoint": {"provider": "claude", "model": "opus", "effort": "high", "source": "default",
                               "provider_source": "flag"},
                "polish": {"provider": "opencode", "model": "zai/glm-5", "effort": "", "source": "flag",
                           "effort_source": "default"},
            },
            "review": {"provider": "cursor", "model": "grok-4.7-high", "source": "default"},
            "budget": {"value": 30000000, "source": "user"},
            "lanes": 2,
            "factory_version": "0.1.0",
            "provider_versions": {"codex": "codex-cli 0.172.0", "claude": "2.1.296 (Claude Code)"},
            "claude_version": "2.1.296 (Claude Code)",
        });
        assert_eq!(
            knobs_text(Some(&k)),
            "build codex:gpt-5.4/xhigh user · fix cursor:grok-4.7-high user · \
             checkpoint claude:opus/high default · polish opencode:zai/glm-5 flag/default · \
             budget 30000000 user · lanes 2 · factory 0.1.0 · claude 2.1.296 · codex 0.172.0 · \
             cursor — · opencode —"
        );

        let legacy = serde_json::json!({
            "workers": {
                "build": {"model": "opus", "effort": "high", "source": "default"},
                "polish": {"model": "sonnet", "effort": "low", "source": "user"},
            },
            "budget": {"value": 5, "source": "flag"},
            "lanes": 1,
            "factory_version": "0.1.0",
            "claude_version": "2.1.296 (Claude Code)",
        });
        assert_eq!(
            knobs_text(Some(&legacy)),
            "build opus/high default · polish sonnet/low user · budget 5 flag · lanes 1 · factory 0.1.0 · \
             claude 2.1.296"
        );

        let none_probed =
            serde_json::json!({"workers": {}, "provider_versions": {}, "claude_version": null});
        assert!(knobs_text(Some(&none_probed)).ends_with(" · claude —"));
        let probe_failed = serde_json::json!({
            "workers": {"build": {"provider": "codex", "model": "gpt-5.4", "effort": "high", "source": "user"}},
            "provider_versions": {},
            "claude_version": null,
        });
        assert!(knobs_text(Some(&probe_failed)).ends_with(" · factory — · codex —"));
    }

    #[test]
    fn per_worker_lines_name_the_provider_when_the_row_has_one() {
        let row = |id, provider: Option<&str>| WorkerRow {
            id,
            role: "build".to_string(),
            slice: Some(1),
            provider: provider.map(str::to_string),
            ..WorkerRow::default()
        };
        let lines: Vec<String> = per_worker(&[row(1, Some("codex")), row(2, None)], &[])
            .iter()
            .map(PerWorker::text)
            .collect();
        assert!(
            lines[0].starts_with("worker 1 build codex slice 01:"),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].starts_with("worker 2 build slice 01:"),
            "{}",
            lines[1]
        );
    }

    #[test]
    fn weighted_by_role_text_puts_own_before_subagents() {
        let mut m = BTreeMap::new();
        m.insert("polish".to_string(), OwnSub { own: 3, sub: 4 });
        m.insert("audit".to_string(), OwnSub { own: 9, sub: 0 });
        m.insert("build".to_string(), OwnSub { own: 1, sub: 0 });
        assert_eq!(
            weighted_by_role_text(&m),
            "build 1+0 · polish 3+4 · audit 9+0"
        );
    }

    #[test]
    fn threshold_lines_compare_against_the_ctx_reversal_limits() {
        assert_eq!(
            Thresholds::of(Some(0.5), Some(0.05), Some(0.267)).lines(),
            vec![
                "followup threshold 30%: over",
                "ctx_share threshold 10%: under",
                "repeat_rate vs 26.7%: not lower",
            ]
        );
        assert_eq!(
            Thresholds::of(Some(0.3), Some(0.1), Some(0.2)).lines(),
            vec![
                "followup threshold 30%: ok",
                "ctx_share threshold 10%: ok",
                "repeat_rate vs 26.7%: lower",
            ]
        );
        assert_eq!(
            Thresholds::default().lines(),
            vec![
                "followup threshold 30%: n/a",
                "ctx_share threshold 10%: n/a",
                "repeat_rate vs 26.7%: n/a",
            ]
        );
        assert_eq!(Thresholds::of(None, Some(0.0), Some(0.0)).followup, "n/a");
        let f = Followups {
            count: 1,
            ctx_calls: 3,
            share: ratio(1, 3),
        };
        assert_eq!(f.text(), "1 of 3 ctx calls (33%)");
    }

    #[test]
    fn followups_by_role_text_lists_roles_in_the_table_order() {
        let f = |count, ctx_calls| Followups {
            count,
            ctx_calls,
            share: ratio(count, ctx_calls),
        };
        let mut m = BTreeMap::new();
        assert_eq!(by_role_text(&m), "none");
        m.insert("polish".to_string(), f(5, 14));
        m.insert("build".to_string(), f(2, 7));
        assert_eq!(by_role_text(&m), "build 2 of 7 (29%), polish 5 of 14 (36%)");
    }

    #[test]
    fn workers_text_lists_roles_in_the_table_order() {
        let mut w = Workers {
            total: 5,
            by_role: BTreeMap::new(),
        };
        w.by_role.insert("checkpoint".to_string(), 1);
        w.by_role.insert("build".to_string(), 3);
        w.by_role.insert("fix".to_string(), 1);
        assert_eq!(w.text(), "5 (build 3, fix 1, checkpoint 1)");
        w.by_role.insert("merge".to_string(), 1);
        assert_eq!(w.text(), "5 (build 3, merge 1, fix 1, checkpoint 1)");
    }

    #[test]
    fn json_round_trips_with_nulls_for_the_absent() {
        let r = Report {
            weighted_tokens: 7,
            ..Report::default()
        };
        let v: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(v["weighted_tokens"], 7);
        assert!(v["score"].is_null());
        assert!(v["cockpit_tokens"].is_null());
        assert_eq!(v["workers"]["total"], 0);
    }

    #[test]
    fn polish_minutes_are_the_workers_wall_clock() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let run = Run::create(&tmp.path().join("data"), &repo, "001", None, 1).unwrap();
        run.db()
            .conn()
            .execute(
                "INSERT INTO workers (run_id, role, started_at, ended_at, duration_ms) VALUES (?1, 'polish', ?2, ?3, ?4)",
                rusqlite::params![
                    run.id().as_str(),
                    "2026-12-12T18:53:39Z",
                    "2026-12-12T19:11:09Z",
                    16_815i64,
                ],
            )
            .unwrap();

        let minutes_cell = |numbers: &str| {
            let line = numbers
                .lines()
                .find(|l| l.starts_with("| polish |"))
                .expect("polish row");
            line.split('|')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .nth(5)
                .expect("minutes cell")
                .to_string()
        };

        let r = compute(run.db(), run.id().as_str(), None).unwrap();
        assert!(
            r.lines().iter().any(|l| l == "polish_minutes: 17.50"),
            "{:?}",
            r.lines()
        );
        let nums = crate::retro::numbers(run.db(), run.id().as_str(), &repo).unwrap();
        assert_eq!(minutes_cell(&nums), "18");

        run.db()
            .conn()
            .execute(
                "UPDATE workers SET ended_at = NULL WHERE run_id = ?1",
                rusqlite::params![run.id().as_str()],
            )
            .unwrap();
        let r = compute(run.db(), run.id().as_str(), None).unwrap();
        assert!(
            r.lines().iter().any(|l| l == "polish_minutes: 0.28"),
            "{:?}",
            r.lines()
        );
        let nums = crate::retro::numbers(run.db(), run.id().as_str(), &repo).unwrap();
        assert_eq!(minutes_cell(&nums), "0");

        run.db()
            .conn()
            .execute(
                "UPDATE workers SET started_at = 'x', ended_at = ?2 WHERE run_id = ?1",
                rusqlite::params![run.id().as_str(), "2026-12-12T19:11:09Z"],
            )
            .unwrap();
        let r = compute(run.db(), run.id().as_str(), None).unwrap();
        assert!(
            r.lines().iter().any(|l| l == "polish_minutes: 0.28"),
            "{:?}",
            r.lines()
        );
        let nums = crate::retro::numbers(run.db(), run.id().as_str(), &repo).unwrap();
        assert_eq!(minutes_cell(&nums), "0");

        run.db()
            .conn()
            .execute(
                "UPDATE workers SET started_at = ?2, ended_at = ?3 WHERE run_id = ?1",
                rusqlite::params![
                    run.id().as_str(),
                    "2026-12-12T19:11:09Z",
                    "2026-12-12T18:53:39Z",
                ],
            )
            .unwrap();
        let r = compute(run.db(), run.id().as_str(), None).unwrap();
        assert!(
            r.lines().iter().any(|l| l == "polish_minutes: 0.28"),
            "{:?}",
            r.lines()
        );

        run.db()
            .conn()
            .execute(
                "UPDATE workers SET ended_at = NULL, duration_ms = NULL WHERE run_id = ?1",
                rusqlite::params![run.id().as_str()],
            )
            .unwrap();
        let r = compute(run.db(), run.id().as_str(), None).unwrap();
        assert!(
            r.lines().iter().any(|l| l == "polish_minutes: 0.00"),
            "{:?}",
            r.lines()
        );
        let nums = crate::retro::numbers(run.db(), run.id().as_str(), &repo).unwrap();
        assert_eq!(minutes_cell(&nums), "—");
    }
}
