//! `workers[]`: every worker the run spawned, from `state.json`, the spawn events and the tail of its stream.
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path};

use serde_json::{Map, Value, json};

use super::redact::tokens;
use super::{Ctx, mtime};
use crate::events::EventKind;
use crate::provider::Provider;
use crate::run::WorkerRef;
use crate::stream::StatusHint;
use crate::{lanes, worker};

const BLOCK: u64 = 64 * 1024;
/// The most a reader takes from the end of one stream.
pub const BUDGET: u64 = 1024 * 1024;
/// Longer lines are skipped unparsed.
pub const LINE_MAX: usize = 64 * 1024;
const NARRATION_MAX: usize = 160;

pub fn workers(ctx: &Ctx) -> Value {
    let jobs = jobs(ctx);
    ctx.state
        .workers
        .iter()
        .map(|w| {
            let alive = ctx.state.worker_alive(w);
            let stream = worker::stream_path(&ctx.run_dir, &w.session_id);
            let provider = w.provider.unwrap_or(Provider::Claude);
            let tail = read_tail(&stream, alive, &Paths::of(ctx, w), provider);
            json!({
                "sessionId": w.session_id,
                "role": w.role,
                "provider": provider.as_str(),
                "slice": w.slice,
                "checkpoint": w.checkpoint,
                "lane": w.lane,
                "spawnedAt": w.spawned_at,
                "alive": alive,
                "lastWriteAt": mtime(&stream),
                "job": jobs.get(w.session_id.as_str()).copied(),
                "doing": tail.doing.map(|d| json!({
                    "tool": d.tool,
                    "label": d.label,
                    "at": tail.at,
                    "inSubagent": d.in_subagent,
                })),
                "narration": tail.narration,
                "running": tail.running.map(|(tool, secs)| json!({
                    "tool": tool,
                    "elapsedSeconds": secs,
                })),
                "outcome": tail.outcome.map(|(status, block)| json!({
                    "status": status,
                    "block": block,
                })),
            })
        })
        .collect()
}

/// A fix worker's job, told by the spawn event that names its session.
fn jobs(ctx: &Ctx) -> HashMap<&str, &'static str> {
    ctx.events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::FixSpawned { session_id, .. } => Some((session_id.as_str(), "gateFix")),
            EventKind::CiFixSpawned { session_id, .. } => Some((session_id.as_str(), "ciFix")),
            _ => None,
        })
        .collect()
}

/// The roots a tool's path label may be relative to, nearest first.
pub struct Paths {
    pub roots: Vec<std::path::PathBuf>,
}

fn push_root(roots: &mut Vec<std::path::PathBuf>, r: std::path::PathBuf) {
    roots.push(r.clone());
    if let Ok(c) = std::fs::canonicalize(&r)
        && c != r
    {
        roots.push(c);
    }
}

impl Paths {
    fn of(ctx: &Ctx, w: &WorkerRef) -> Paths {
        let mut roots = Vec::new();
        if let (Some(lane), Some(data_dir)) = (w.lane, ctx.run_dir.parent().and_then(Path::parent))
        {
            let r = lanes::dir(data_dir, &ctx.state.repo, lane);
            push_root(&mut roots, r);
        }
        push_root(&mut roots, ctx.state.repo.clone());
        Paths { roots }
    }

    /// Never absolute: a path outside every root gives `None`.
    fn relative(&self, path: &str) -> Option<String> {
        let p = Path::new(path);
        let rel = if p.is_absolute() {
            self.roots.iter().find_map(|r| p.strip_prefix(r).ok())?
        } else {
            p
        };
        let plain = rel.components().all(|c| matches!(c, Component::Normal(_)));
        let s = rel.to_string_lossy();
        (plain && !s.is_empty()).then(|| s.into_owned())
    }
}

#[derive(Debug, Default)]
pub struct Doing {
    pub tool: String,
    pub label: String,
    pub in_subagent: bool,
}

/// What the end of one stream says. Every field is `None` when the stream does not say it.
#[derive(Debug, Default)]
pub struct Tail {
    pub at: Option<String>,
    pub doing: Option<Doing>,
    pub narration: Option<String>,
    pub running: Option<(String, u64)>,
    pub outcome: Option<(Option<&'static str>, Option<String>)>,
}

/// Newest line first. A finished worker stops at its `result` line; a live one reads until every
/// field is decided or [`BUDGET`] is spent. A heartbeat older than a line too long to read is not
/// trusted: that line may be the result that ended its tool.
pub fn read_tail(path: &Path, alive: bool, paths: &Paths, provider: Provider) -> Tail {
    let claude_shaped = matches!(provider, Provider::Claude);
    let mut t = Tail::default();
    let mut at_done = false;
    let mut returned: HashSet<String> = HashSet::new();
    let mut blind = false;
    let _ = each_line_back(path, BUDGET, |line| {
        let Some(line) = line else {
            blind |= t.running.is_none();
            return true;
        };
        if !line.starts_with(b"{") || (claude_shaped && !wanted(&t, at_done, blind, line)) {
            return true;
        }
        let Ok(Value::Object(v)) = serde_json::from_slice::<Value>(line) else {
            return true;
        };
        let v = if claude_shaped {
            v
        } else {
            match as_claude(provider, &Value::Object(v)) {
                Some(v) => v,
                None => return true,
            }
        };
        if !at_done && let Some(ts) = v.get("timestamp").and_then(Value::as_str) {
            t.at = Some(ts.to_string());
            at_done = true;
        }
        match v.get("type").and_then(Value::as_str) {
            // A message with a `STATUS:` line is only the result when no tool ran after it.
            Some("result") if t.outcome.is_none() && (claude_shaped || t.doing.is_none()) => {
                t.outcome = Some(outcome(v.get("result").and_then(Value::as_str)));
                if !alive {
                    return false;
                }
            }
            Some("assistant") => assistant(&mut t, &v, paths),
            Some("user") => {
                for id in blocks(&v, "tool_result")
                    .filter_map(|b| b.get("tool_use_id").and_then(Value::as_str))
                {
                    returned.insert(id.to_string());
                }
            }
            Some("tool_progress") if t.running.is_none() && !blind => {
                let tool = v.get("parent_tool_use_id").and_then(Value::as_str);
                if let Some(id) = tool
                    && !returned.contains(id)
                {
                    t.running = Some((
                        v.get("tool_name")
                            .and_then(Value::as_str)
                            .unwrap_or("?")
                            .to_string(),
                        v.get("elapsed_time_seconds")
                            .and_then(Value::as_f64)
                            .map_or(0, |s| s.max(0.0) as u64),
                    ));
                }
            }
            _ => {}
        }
        !(alive
            && at_done
            && t.doing.is_some()
            && t.narration.is_some()
            && (t.running.is_some() || blind))
    });
    if !alive {
        t.running = None;
    }
    t
}

/// One line of a Codex, Cursor, agy or OpenCode stream as the Claude line it stands for; a final
/// message carrying a `STATUS:` line is that stream's `result`.
fn as_claude(provider: Provider, v: &Value) -> Option<Map<String, Value>> {
    let at = |p: &str| v.pointer(p).cloned();
    let s = |p: &str| v.pointer(p).and_then(Value::as_str).map(str::to_string);
    let said = |text: String| {
        if StatusHint::from_result(&text).is_some() {
            json!({"type": "result", "result": text})
        } else {
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}})
        }
    };
    let call = |name: &str, input: Value| {
        json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": name, "input": input}
        ]}})
    };
    if provider == Provider::Agy {
        let out = match s("/event")?.as_str() {
            "result" => {
                let is_err = s("/result/status").as_deref() == Some("ERROR")
                    || s("/result/error").is_some_and(|e| !e.trim().is_empty());
                let text = if is_err {
                    s("/result/error").or_else(|| s("/result/response"))
                } else {
                    s("/result/response")
                };
                json!({"type": "result", "result": text})
            }
            "step_update" => match s("/step_update/step_type")?.as_str() {
                "tool" => {
                    let raw =
                        s("/step_update/tool_name").or_else(|| s("/step_update/tool_info/name"))?;
                    let name = crate::stream::agy_tool_name(&raw);
                    let mut input = at("/step_update/tool_info/parameters").unwrap_or(Value::Null);
                    if let Value::Object(m) = &mut input {
                        if matches!(name.as_str(), "Read" | "Edit" | "Write")
                            && !m.contains_key("file_path")
                            && let Some(p) =
                                ["filePath", "path", "Path", "AbsolutePath", "TargetFile"]
                                    .iter()
                                    .find_map(|k| m.get(*k).cloned())
                        {
                            m.insert("file_path".into(), p);
                        } else if name == "Bash"
                            && !m.contains_key("command")
                            && let Some(c) = m.get("CommandLine").cloned()
                        {
                            m.insert("command".into(), c);
                        }
                    }
                    call(&name, input)
                }
                "agent_response" => {
                    let text = s("/step_update/text_delta")?;
                    if text.trim().is_empty() {
                        return None;
                    }
                    said(text)
                }
                _ => return None,
            },
            _ => return None,
        };
        return match out {
            Value::Object(m) => Some(m),
            _ => None,
        };
    }
    let out = match (provider, s("/type")?.as_str()) {
        (Provider::Codex, "item.started" | "item.completed") => match s("/item/type")?.as_str() {
            "agent_message" => said(s("/item/text")?),
            "command_execution" => call("Bash", json!({})),
            "file_change" => call("Edit", json!({"file_path": s("/item/changes/0/path")})),
            _ => return None,
        },
        (Provider::Codex, "turn.failed" | "error") => json!({"type": "result",
            "result": s("/error/message").or_else(|| s("/message"))}),
        (Provider::Cursor, "assistant" | "result") => v.clone(),
        (Provider::Cursor, "tool_call") => {
            let (key, body) = at("/tool_call")?
                .as_object()?
                .iter()
                .next()
                .map(|(k, b)| (k.clone(), b.clone()))?;
            let name = match key.strip_suffix("ToolCall").unwrap_or(&key) {
                "shell" => "Bash".to_string(),
                "function" => body
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("?")
                    .to_string(),
                other => capitalized(other),
            };
            let input = match key.as_str() {
                "function" => body
                    .get("arguments")
                    .and_then(Value::as_str)
                    .and_then(|a| serde_json::from_str(a).ok()),
                _ => body.get("args").cloned(),
            };
            call(&name, input.unwrap_or(Value::Null))
        }
        (Provider::Opencode, "text") => said(s("/part/text")?),
        (Provider::Opencode, "tool_use") => call(
            &capitalized(&s("/part/tool")?),
            at("/part/state/input").unwrap_or(Value::Null),
        ),
        (Provider::Opencode, "error") => {
            json!({"type": "result", "result": s("/error/data/message")
            .or_else(|| s("/error/message")).or_else(|| s("/data/message"))})
        }
        _ => return None,
    };
    match out {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

fn capitalized(name: &str) -> String {
    let mut c = name.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Only lines that can still decide something are parsed.
fn wanted(t: &Tail, at_done: bool, blind: bool, line: &[u8]) -> bool {
    let has = |n: &[u8]| line.windows(n.len()).any(|w| w == n);
    (!at_done && has(b"\"timestamp\""))
        || (t.doing.is_none() && has(b"\"tool_use\""))
        || (t.narration.is_none() && has(b"\"text\""))
        || (t.running.is_none() && !blind && (has(b"\"tool_progress\"") || has(b"\"tool_result\"")))
        || (t.outcome.is_none() && has(b"\"result\""))
}

fn assistant(t: &mut Tail, v: &Map<String, Value>, paths: &Paths) {
    if t.doing.is_none()
        && let Some(b) = blocks(v, "tool_use").last()
    {
        let tool = b
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string();
        t.doing = Some(Doing {
            label: label(&tool, b.get("input"), paths),
            tool,
            in_subagent: v.get("parent_tool_use_id").is_some_and(Value::is_string),
        });
    }
    if t.narration.is_none()
        && let Some(text) = blocks(v, "text")
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .map(one_line)
            .filter(|s| !s.is_empty())
            .last()
    {
        t.narration = Some(cut(&tokens(&text), NARRATION_MAX));
    }
}

/// Never the command and never tool output: a description the model wrote, a skill name, or a path.
fn label(tool: &str, input: Option<&Value>, paths: &Paths) -> String {
    let field = |k: &str| {
        input
            .and_then(|i| i.get(k))
            .and_then(Value::as_str)
            .map(one_line)
            .filter(|s| !s.is_empty())
    };
    let named = match tool {
        "Bash" => field("description"),
        "Skill" => field("skill").map(|s| format!("Skill {s}")),
        "Agent" | "Task" => field("description").map(|s| format!("Agent {s}")),
        _ => ["file_path", "notebook_path", "path", "filePath"]
            .into_iter()
            .find_map(field)
            .and_then(|p| paths.relative(&p))
            .map(|p| format!("{tool} {p}")),
    };
    cut(
        &tokens(&named.unwrap_or_else(|| tool.to_string())),
        NARRATION_MAX,
    )
}

fn outcome(text: Option<&str>) -> (Option<&'static str>, Option<String>) {
    let text = text.unwrap_or("");
    let status = match StatusHint::from_result(text) {
        Some(StatusHint::Done) => Some("done"),
        Some(StatusHint::Blocked) => Some("blocked"),
        _ => None,
    };
    let block = text
        .lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("BLOCK:"))
        .map(str::trim)
        .filter(|b| !b.is_empty() && !b.eq_ignore_ascii_case("none"))
        .map(|b| cut(&tokens(b), NARRATION_MAX));
    (status, block)
}

fn blocks<'a>(v: &'a Map<String, Value>, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(move |b| b.get("type").and_then(Value::as_str) == Some(kind))
}

pub(super) fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn cut(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some(_) => {
            let mut out: String = s.chars().take(max - 1).collect();
            out.push('…');
            out
        }
        None => s.to_string(),
    }
}

/// Calls `f` on each whole line from the newest, until it returns false or `budget` bytes are read.
/// A line longer than [`LINE_MAX`] reaches `f` as `None`; the last line without its newline and the
/// line cut by the budget never reach it.
pub fn each_line_back(
    path: &Path,
    budget: u64,
    mut f: impl FnMut(Option<&[u8]>) -> bool,
) -> std::io::Result<()> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let floor = len.saturating_sub(budget);
    let mut pos = len;
    let mut carry: Vec<u8> = Vec::new();
    let mut oversized = false;
    let mut partial = true;
    let mut buf = Vec::new();
    while pos > floor {
        let start = pos.saturating_sub(BLOCK).max(floor);
        buf.resize((pos - start) as usize, 0);
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(&mut buf)?;
        pos = start;
        let mut end = buf.len();
        while let Some(i) = buf[..end].iter().rposition(|&b| b == b'\n') {
            let seg = &buf[i + 1..end];
            if partial {
                partial = false;
            } else if !oversized && seg.len() + carry.len() <= LINE_MAX {
                let line = [seg, &carry[..]].concat();
                if !f(Some(&line)) {
                    return Ok(());
                }
            } else if !f(None) {
                return Ok(());
            }
            carry.clear();
            oversized = false;
            end = i;
        }
        if !oversized {
            if end + carry.len() > LINE_MAX {
                oversized = true;
                carry.clear();
            } else {
                carry.splice(0..0, buf[..end].iter().copied());
            }
        }
    }
    if pos == 0 && !partial && !oversized && !carry.is_empty() {
        f(Some(&carry));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_back(text: &[u8], budget: u64) -> Vec<String> {
        let dir = std::env::temp_dir().join(format!("live-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = dir.join(format!("{n}.jsonl"));
        std::fs::write(&path, text).unwrap();
        let mut out = Vec::new();
        each_line_back(&path, budget, |l| {
            let line = l.map_or("<long>".into(), |l| String::from_utf8_lossy(l).into_owned());
            out.push(line);
            true
        })
        .unwrap();
        out
    }

    #[test]
    fn lines_come_newest_first_without_the_partial_one() {
        assert_eq!(lines_back(b"a\nb\nc\n", BUDGET), ["c", "b", "a"]);
        assert_eq!(lines_back(b"a\nb\n{\"c", BUDGET), ["b", "a"]);
        assert!(lines_back(b"no newline", BUDGET).is_empty());
    }

    #[test]
    fn a_line_across_blocks_is_whole_and_an_oversized_one_is_skipped() {
        let long = "x".repeat(BLOCK as usize + 10);
        let mut text = format!("first\n{long}\nlast\n").into_bytes();
        let got = lines_back(&text, BUDGET);
        assert_eq!(got, ["last", "<long>", "first"]);

        let mid = "y".repeat(40 * 1024);
        text = format!("first\n{mid}\nlast\n").into_bytes();
        let got = lines_back(&text, BUDGET);
        assert_eq!(got.len(), 3);
        assert_eq!(got[1], mid);
    }

    #[test]
    fn a_heartbeat_older_than_an_oversized_line_is_not_running() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        let beat = json!({"type": "tool_progress", "tool_name": "Read",
            "parent_tool_use_id": "t1", "elapsed_time_seconds": 3});
        let result = json!({"type": "user", "message": {"content": [{"type": "tool_result",
            "tool_use_id": "t1", "content": "r".repeat(LINE_MAX)}]}});
        std::fs::write(&path, format!("{beat}\n")).unwrap();
        let paths = Paths { roots: Vec::new() };
        assert!(
            read_tail(&path, true, &paths, Provider::Claude)
                .running
                .is_some()
        );
        std::fs::write(&path, format!("{beat}\n{result}\n")).unwrap();
        assert_eq!(
            read_tail(&path, true, &paths, Provider::Claude).running,
            None
        );
    }

    #[test]
    fn the_budget_drops_the_line_it_cuts() {
        assert_eq!(lines_back(b"aaaa\nbb\ncc\n", 7), ["cc", "bb"]);
        assert_eq!(lines_back(b"aaaa\nbb\ncc\n", 5), ["cc"]);
    }

    #[test]
    fn canonical_roots_match_symlinked_lane_paths() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real-repo");
        std::fs::create_dir_all(real.join("src")).unwrap();
        let link = dir.path().join("repo-link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let lane = dir.path().join("lanes/lane-1");
        std::fs::create_dir_all(&lane).unwrap();
        let mut roots = Vec::new();
        push_root(&mut roots, lane.clone());
        push_root(&mut roots, link.clone());
        let file = real.join("src/foo.rs");
        std::fs::write(&file, "//\n").unwrap();
        let paths = Paths { roots };
        let canon = std::fs::canonicalize(&file).unwrap();
        assert_eq!(
            paths.relative(&canon.to_string_lossy()),
            Some("src/foo.rs".into())
        );
    }

    #[test]
    fn a_label_is_never_an_absolute_path() {
        let paths = Paths {
            roots: vec!["/lanes/lane-2".into(), "/repo".into()],
        };
        let l = |tool: &str, input: Value| label(tool, Some(&input), &paths);
        assert_eq!(
            l("Edit", json!({"file_path": "/lanes/lane-2/src/a.rs"})),
            "Edit src/a.rs"
        );
        assert_eq!(
            l("Read", json!({"file_path": "/repo/docs/x.md"})),
            "Read docs/x.md"
        );
        assert_eq!(l("Read", json!({"file_path": "/etc/passwd"})), "Read");
        assert_eq!(l("Read", json!({"file_path": "../up"})), "Read");
        assert_eq!(l("Bash", json!({"command": "echo hi"})), "Bash");
        assert_eq!(l("Agent", json!({"description": "look"})), "Agent look");
    }

    #[test]
    fn the_block_line_is_found_anywhere_and_none_is_null() {
        assert_eq!(
            outcome(Some(
                "x\ny\nSTATUS: blocked\nBLOCK: the index forbids soft-delete"
            )),
            (
                Some("blocked"),
                Some("the index forbids soft-delete".into())
            )
        );
        assert_eq!(
            outcome(Some("STATUS: done\nBLOCK: none")),
            (Some("done"), None)
        );
        assert_eq!(outcome(None), (None, None));
    }
}
