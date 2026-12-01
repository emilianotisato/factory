//! A worker shares the driver's process group (the daemon's `setsid`), so one group signal reaches both.
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::cli::hook::NEVER_HINT;
use crate::config;
use crate::error::io;
use crate::events::EventKind;
use crate::pack::Pack;
use crate::paths;
use crate::provider::{self, Provider};
use crate::run::{Run, WorkerRef};
use crate::stream::Summary;
use crate::{Error, Result};

pub const DIR: &str = "workers";

/// A prefix rule cannot see `true && gh …` or `git -c k=v push`; `cli::hook::guard` catches those.
pub const DENY_RULES: [&str; 3] = ["Bash(gh)", "Bash(gh *)", "Bash(git push*)"];

pub const GH_TOKEN_VARS: [&str; 5] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "GITHUB_PERSONAL_ACCESS_TOKEN",
];

pub const KEEP_CLAUDE_VARS: [&str; 9] = [
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_API_KEY_HELPER_TTL_MS",
    "CLAUDE_CODE_SKIP_BEDROCK_AUTH",
    "CLAUDE_CODE_SKIP_VERTEX_AUTH",
    "CLAUDE_CODE_SKIP_FOUNDRY_AUTH",
    "CLAUDE_CODE_CLIENT_CERT",
    "CLAUDE_CODE_CLIENT_KEY",
    "CLAUDE_CODE_CLIENT_KEY_PASSPHRASE",
];

/// A driver started inside a Claude Code session would otherwise hand its workers the nested-session guard.
pub fn scrubbed(name: &str) -> bool {
    if name == "CLAUDECODE" {
        return true;
    }
    name.starts_with("CLAUDE_")
        && !KEEP_CLAUDE_VARS.contains(&name)
        && !name.starts_with("CLAUDE_CODE_USE_")
}

pub const REPO_ENV: &str = "FACTORY_REPO";

/// Always the run's main tree: a lane worker writes that board, not its lane's copy.
pub const BOARD_ENV: &str = "FACTORY_BOARD";

/// The run dir's evidence folder: proof a worker saves stays on this machine, out of every commit.
pub const EVIDENCE_ENV: &str = "FACTORY_EVIDENCE";

pub const GIT_CONFIG_COUNT: &str = "GIT_CONFIG_COUNT";

/// A transport git has no `git-remote-*` helper for, so a push fails before any connection opens.
pub const PUSH_OFF_BASE: &str = "factory-no-push://";

pub const PUSH_OFF_PREFIXES: [&str; 5] = ["git@", "ssh://", "https://", "http://", "git://"];

/// git ignores `pushInsteadOf` for a remote with an explicit `pushurl`; the `git` shim refuses that push only when the
/// worker runs it through `PATH`, not when git runs it from its own exec path (`git subtree push`, a hook).
pub fn push_off_env(inherited: Option<&str>) -> Vec<(String, String)> {
    let n: usize = inherited.and_then(|c| c.parse().ok()).unwrap_or(0);
    let base = PUSH_OFF_PREFIXES.len() + 1;
    let mut env = vec![(GIT_CONFIG_COUNT.to_string(), (n + base).to_string())];
    for (i, prefix) in PUSH_OFF_PREFIXES.iter().enumerate() {
        env.push((
            format!("GIT_CONFIG_KEY_{}", n + i),
            format!("url.{PUSH_OFF_BASE}.pushInsteadOf"),
        ));
        env.push((format!("GIT_CONFIG_VALUE_{}", n + i), (*prefix).to_string()));
    }
    let i = n + PUSH_OFF_PREFIXES.len();
    env.push((
        format!("GIT_CONFIG_KEY_{i}"),
        "help.autocorrect".to_string(),
    ));
    env.push((format!("GIT_CONFIG_VALUE_{i}"), "0".to_string()));
    env
}

fn git_config_values(repo: &Path, pattern: &str) -> Vec<String> {
    git_config_values_with(Path::new("git"), repo, pattern)
}

fn git_config_values_with(git: &Path, repo: &Path, pattern: &str) -> Vec<String> {
    let out = Command::new(git)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .current_dir(repo)
        .args(["config", "--get-regexp", pattern])
        .output();
    let Ok(out) = out else {
        return Vec::new();
    };
    if out.status.code() == Some(1) {
        return Vec::new();
    }
    if !out.status.success() {
        return Vec::new();
    }
    let mut seen = std::collections::HashSet::new();
    let mut values = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some((_, v)) = line.split_once([' ', '\t']) else {
            continue;
        };
        let v = v.trim();
        if seen.insert(v.to_string()) {
            values.push(v.to_string());
        }
    }
    values
}

pub fn push_off_env_for_repo(repo: &Path, inherited: Option<&str>) -> Vec<(String, String)> {
    let n: usize = inherited.and_then(|c| c.parse().ok()).unwrap_or(0);
    let mut env = push_off_env(inherited);
    let mut idx = n + PUSH_OFF_PREFIXES.len() + 1;
    let fetch_urls = git_config_values(repo, r"^remote\..*\.url$");
    for url in fetch_urls.iter() {
        env.push((
            format!("GIT_CONFIG_KEY_{idx}"),
            format!("url.{PUSH_OFF_BASE}.pushInsteadOf"),
        ));
        env.push((format!("GIT_CONFIG_VALUE_{idx}"), url.clone()));
        idx += 1;
    }
    for pushurl in git_config_values(repo, r"^remote\..*\.pushurl$") {
        if pushurl.is_empty() {
            continue;
        }
        if fetch_urls
            .iter()
            .any(|url| url.starts_with(&pushurl) || pushurl.starts_with(url))
        {
            continue;
        }
        env.push((
            format!("GIT_CONFIG_KEY_{idx}"),
            format!("url.{PUSH_OFF_BASE}.insteadOf"),
        ));
        env.push((format!("GIT_CONFIG_VALUE_{idx}"), pushurl));
        idx += 1;
    }
    env[0].1 = idx.to_string();
    env
}

pub fn gh_config_dir(run_dir: &Path) -> PathBuf {
    run_dir.join("gh-config")
}

/// First on every worker's `PATH`: a `gh` that always refuses and a `git` that only allows local pushes outside the run's repo.
pub fn shims_dir(run_dir: &Path) -> PathBuf {
    run_dir.join("bin")
}

/// git's global options that take the next argument as their value.
const GIT_VALUE_OPTS: [&str; 9] = [
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--exec-path",
    "--super-prefix",
    "--config-env",
    "--attr-source",
];

const GIT_SHIM: &str = r#"#!/bin/sh
real=@REAL@
forbidden=@FORBIDDEN@
deny() {
  printf '%s\n' @HINT@ >&2
  exit 126
}
want=
last=0
sub=
has_inline_cfg=0
eff_cwd=${PWD:-.}
git_dir=
work_tree=
is_bare=0
in_push=0
push_want=
push_end_opts=0
push_bad=0
pos_remote=
has_repo_opt=0
repo_opt=
for a in "$@"; do
  if [ "$in_push" = 1 ]; then
    if [ -n "$push_want" ]; then
      if [ "$push_want" = repo ]; then
        has_repo_opt=1
        repo_opt=$a
      fi
      push_want=
      continue
    fi
    if [ "$push_end_opts" = 1 ]; then
      if [ -z "$pos_remote" ]; then
        pos_remote=$a
      fi
      continue
    fi
    case "$a" in
      --) push_end_opts=1 ;;
      --receive-pack|--exec|--receive-pack=*|--exec=*) push_bad=1 ;;
      --repo) push_want=repo ;;
      --repo=*) has_repo_opt=1; repo_opt=${a#--repo=} ;;
      --recurse-submodules|--recurse-submodules=*|--recurse-submodules-on-demand) push_want=skip ;;
      -o|--push-option) push_want=skip ;;
      --all|--delete|--dry-run|--force|--force-if-includes|--no-force-with-lease|--no-thin|--no-verify|--porcelain|--quiet|--set-upstream|--tags|--thin|--verbose|--atomic|--no-atomic|--follow-tags|--no-follow-tags|--ipv4|--ipv6|--no-signed|--signed|--signed=*) ;;
      --force-with-lease|--force-with-lease=*|--force-with-lease-option|--force-with-lease-option=*) push_want=skip ;;
      --*) push_bad=1 ;;
      -*o?*) ;;
      -*o) push_want=skip ;;
      -*) ;;
      *)
        if [ -z "$pos_remote" ]; then
          pos_remote=$a
        fi
        ;;
    esac
    continue
  fi
  if [ -n "$want" ]; then
    case "$want" in
      C)
        case "$a" in
          '') ;;
          /*) eff_cwd=$a ;;
          *) eff_cwd="$eff_cwd/$a" ;;
        esac
        ;;
      git-dir) git_dir=$a ;;
      work-tree) work_tree=$a ;;
    esac
    want=
    continue
  fi
  if [ "$last" = 1 ]; then
    sub=$a
    if [ "$sub" = push ]; then
      in_push=1
    else
      break
    fi
    continue
  fi
  case "$a" in
    -C) want=C ;;
    -c|--config-env) has_inline_cfg=1; want=skip ;;
    -c*|--config-env=*) has_inline_cfg=1 ;;
    --git-dir) want=git-dir ;;
    --git-dir=*) git_dir=${a#--git-dir=} ;;
    --work-tree) want=work-tree ;;
    --work-tree=*) work_tree=${a#--work-tree=} ;;
    --bare) is_bare=1 ;;
    @VALUE@) want=skip ;;
    -*=*) ;;
    --) last=1 ;;
    -*) ;;
    *)
      sub=$a
      if [ "$sub" = push ]; then
        in_push=1
      else
        break
      fi
      ;;
  esac
done
case "$sub" in
  send-pack) deny ;;
  push) ;;
  *) exec "$real" "$@" ;;
esac
[ "$has_inline_cfg" = 0 ] || deny
[ -z "$push_want" ] || deny
[ "$push_bad" = 0 ] || deny
[ -d "$eff_cwd" ] || deny
run_git() {
  (
    CDPATH= cd -- "$eff_cwd" 2>/dev/null || exit 1
    if [ -n "$git_dir" ]; then
      GIT_DIR=$git_dir
      export GIT_DIR
    fi
    if [ -n "$work_tree" ]; then
      GIT_WORK_TREE=$work_tree
      export GIT_WORK_TREE
    fi
    if [ "$is_bare" = 1 ] && [ -z "$git_dir" ]; then
      GIT_DIR=.
      export GIT_DIR
    fi
    exec "$real" "$@"
  )
}
is_forbidden() {
  _t=$1
  printf '%s\n' "$forbidden" | (
    while IFS= read -r _f; do
      [ -z "$_f" ] && continue
      [ "$_f" = "/" ] && exit 0
      case "$_t" in
        "$_f"|"$_f"/*) exit 0 ;;
      esac
    done
    exit 1
  )
}
check_url() {
  _u=$1
  case "$_u" in
    '') return 1 ;;
    file://localhost/*) _path=${_u#file://localhost} ;;
    file:///*) _path=${_u#file://} ;;
    *://*) return 1 ;;
    /*|./*|../*|.|..) _path=$_u ;;
    *)
      _head=${_u%%/*}
      case "$_head" in
        *:*) return 1 ;;
      esac
      _path=$_u
      ;;
  esac
  _top=$(run_git rev-parse --show-toplevel 2>/dev/null)
  [ -n "$_top" ] || _top=$eff_cwd
  case "$_path" in
    /*) _cand=$_path ;;
    *) _cand="$_top/$_path" ;;
  esac
  _resolved=$(CDPATH= cd -P -- "$_cand" 2>/dev/null && pwd -P) || return 1
  [ -n "$_resolved" ] || return 1
  if is_forbidden "$_resolved"; then
    return 1
  fi
  _dc=$(unset GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR; GIT_CEILING_DIRECTORIES="$_resolved" exec "$real" -C "$_resolved" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)
  [ -n "$_dc" ] || return 1
  _dcr=$(CDPATH= cd -P -- "$_dc" 2>/dev/null && pwd -P) || return 1
  if is_forbidden "$_dcr"; then
    return 1
  fi
  return 0
}
check_target() {
  _rem=$1
  [ -n "$_rem" ] || return 1
  _recv=$(run_git config --get "remote.$_rem.receivepack" 2>/dev/null)
  [ -z "$_recv" ] || return 1
  _recv=$(run_git config --get "remote.$_rem.receivePack" 2>/dev/null)
  [ -z "$_recv" ] || return 1
  _grp=$(run_git config --get "remotes.$_rem" 2>/dev/null)
  [ -z "$_grp" ] || return 1
  _urls=$(run_git remote get-url --push --all "$_rem" 2>/dev/null)
  if [ -z "$_urls" ]; then
    _cfg=$(run_git config --get-regexp '^url\..*\.(push)?insteadOf$' 2>/dev/null)
    _rc=$?
    [ "$_rc" -le 1 ] || return 1
    if [ -n "$_cfg" ]; then
      printf '%s\n' "$_cfg" | (
        while IFS= read -r _line; do
          [ -z "$_line" ] && continue
          case "$_line" in
            'url.factory-no-push://.'*) continue ;;
          esac
          case "$_line" in
            *.insteadof\ *) _prefix=${_line#*.insteadof } ;;
            *.pushinsteadof\ *) _prefix=${_line#*.pushinsteadof } ;;
            *) continue ;;
          esac
          [ -z "$_prefix" ] && continue
          case "$_rem" in
            "$_prefix"*) exit 1 ;;
          esac
        done
        exit 0
      ) || return 1
    fi
    _urls=$_rem
  fi
  printf '%s\n' "$_urls" | (
    _seen=0
    while IFS= read -r _u; do
      [ -z "$_u" ] && continue
      _seen=1
      check_url "$_u" || exit 1
    done
    [ "$_seen" = 1 ] || exit 1
    exit 0
  )
}
if [ "$has_repo_opt" = 1 ] && [ -z "$repo_opt" ]; then
  deny
fi
if [ -n "$pos_remote" ]; then
  check_target "$pos_remote" || deny
  if [ -n "$repo_opt" ]; then
    check_target "$repo_opt" || deny
  fi
elif [ -n "$repo_opt" ]; then
  check_target "$repo_opt" || deny
else
  remote=
  cur=$(run_git symbolic-ref --quiet --short HEAD 2>/dev/null)
  if [ -n "$cur" ]; then
    remote=$(run_git config --get "branch.$cur.pushRemote" 2>/dev/null)
  fi
  if [ -z "$remote" ]; then
    remote=$(run_git config --get remote.pushDefault 2>/dev/null)
  fi
  if [ -z "$remote" ] && [ -n "$cur" ]; then
    remote=$(run_git config --get "branch.$cur.remote" 2>/dev/null)
  fi
  if [ -z "$remote" ]; then
    remote=origin
  fi
  check_target "$remote" || deny
fi
exec "$real" "$@"
"#;

fn local_remote_path(url: &str) -> Option<&str> {
    if url.is_empty() {
        return None;
    }
    if url.starts_with("file://localhost/") {
        return Some(&url["file://localhost".len()..]);
    }
    if url.starts_with("file:///") {
        return Some(&url["file://".len()..]);
    }
    if url.contains("://") {
        return None;
    }
    if !url.starts_with('/')
        && !url.starts_with("./")
        && !url.starts_with("../")
        && url != "."
        && url != ".."
        && url.split('/').next().is_some_and(|head| head.contains(':'))
    {
        return None;
    }
    Some(url)
}

fn normalize_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() && s.starts_with('/') {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

fn forbidden_push_paths(git: &Path, repo: &Path) -> Vec<String> {
    let mut set = std::collections::BTreeSet::new();
    let mut insert = |p: &Path| {
        let s = normalize_path(p);
        if !s.is_empty() {
            set.insert(s);
        }
    };

    let repo_canon = fs::canonicalize(repo)
        .or_else(|_| std::path::absolute(repo))
        .unwrap_or_else(|_| repo.to_path_buf());
    insert(&repo_canon);

    if let Some(out) = Command::new(git)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok()
        .filter(|o| o.status.success())
    {
        let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !raw.is_empty() {
            let p = PathBuf::from(&raw);
            let canon = fs::canonicalize(&p).unwrap_or(p);
            insert(&canon);
        }
    }

    for url in git_config_values_with(git, repo, r"^remote\..*\.(url|pushurl)$") {
        let Some(local) = local_remote_path(&url) else {
            continue;
        };
        let p = Path::new(local);
        let full = if p.is_absolute() {
            p.to_path_buf()
        } else {
            repo.join(p)
        };
        if let Ok(canon) = fs::canonicalize(&full) {
            insert(&canon);
        } else {
            let with_git = PathBuf::from(format!("{}.git", full.display()));
            if let Ok(canon) = fs::canonicalize(&with_git) {
                insert(&canon);
            }
        }
    }

    set.into_iter().collect()
}

fn render_git_shim(git: &Path, forbidden: &[String]) -> String {
    let hint = paths::shell_word(NEVER_HINT);
    let forbidden = forbidden.join("\n");
    GIT_SHIM
        .replace("@VALUE@", &GIT_VALUE_OPTS.join("|"))
        .replace("@HINT@", &hint)
        .replace("@REAL@", &paths::shell_word(&git.to_string_lossy()))
        .replace("@FORBIDDEN@", &paths::shell_word(&forbidden))
}

/// Holds for every agent CLI: refuses `gh`, `git send-pack`, inline-config pushes, and pushes targeting the network
/// or the run's own repo, shared git dir, or remotes.
pub fn ensure_shims(run_dir: &Path, repo: &Path) -> Result<PathBuf> {
    let bin = shims_dir(run_dir);
    paths::private_dir_all(&bin).map_err(io(format!("mkdir {}", bin.display())))?;
    let outer = std::env::var_os("PATH").unwrap_or_default();
    let git = real_git(&outer, &bin).ok_or_else(|| Error::Tool {
        cmd: "git".into(),
        detail: "git is not on PATH".into(),
    })?;
    let hint = paths::shell_word(NEVER_HINT);
    write_script(
        &bin.join("gh"),
        &format!("#!/bin/sh\nprintf '%s\\n' {hint} >&2\nexit 126\n"),
    )?;
    let forbidden = forbidden_push_paths(&git, repo);
    let git_shim = render_git_shim(&git, &forbidden);
    write_script(&bin.join("git"), &git_shim)?;
    Ok(bin)
}

/// Never a git in the shims dir, so the shim cannot exec itself.
fn real_git(path_env: &OsStr, shims: &Path) -> Option<PathBuf> {
    let shims = fs::canonicalize(shims).unwrap_or_else(|_| shims.to_path_buf());
    std::env::split_paths(path_env)
        .filter(|d| !d.as_os_str().is_empty())
        .filter(|d| fs::canonicalize(d).map_or(d != &shims, |c| c != shims))
        .map(|d| d.join("git"))
        .find(|p| {
            use std::os::unix::fs::PermissionsExt;
            fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Rewritten only when it changed: no exec ever meets a script mid-write.
fn write_script(path: &Path, text: &str) -> Result<()> {
    if fs::read_to_string(path).is_ok_and(|t| t == text) {
        return Ok(());
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o700)
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            io(format!("write {}", path.display()))(e)
        })
}

/// The shims first, and nowhere else.
pub fn shimmed_path(shims: &Path, path_env: Option<&OsStr>) -> OsString {
    let rest: Vec<PathBuf> = path_env
        .map(|p| std::env::split_paths(p).filter(|d| d != shims).collect())
        .unwrap_or_default();
    std::env::join_paths(std::iter::once(shims.to_path_buf()).chain(rest))
        .unwrap_or_else(|_| shims.as_os_str().to_os_string())
}

/// The role's worker as the run fixed it; a run from before per-role providers keeps Claude with `cfg`'s model, or
/// Claude's defaults once `cfg` moved that role to another provider, whose model Claude cannot run.
pub fn effective_worker(run: &Run, cfg: &config::Config, role: &str) -> config::ResolvedWorker {
    if let Some(wc) = &run.state().worker_config {
        return wc.for_role(role).clone();
    }
    let w = match role {
        "fix" => &cfg.workers.fix,
        "checkpoint" => &cfg.workers.checkpoint,
        "polish" => &cfg.workers.polish,
        _ => &cfg.workers.build,
    };
    if w.provider
        .or(cfg.workers.provider)
        .is_some_and(|p| p != Provider::Claude)
    {
        return config::ResolvedWorker::defaults(Provider::Claude);
    }
    config::ResolvedWorker {
        provider: Provider::Claude,
        model: w.model.clone(),
        effort: Some(w.effort.clone()).filter(|e| !e.is_empty()),
    }
}

/// The provider a recorded worker ran on; a record from before providers is Claude.
pub fn provider_of(run: &Run, session_id: &str) -> Provider {
    run.state()
        .workers
        .iter()
        .find(|w| w.session_id == session_id)
        .and_then(|w| w.provider)
        .unwrap_or(Provider::Claude)
}

pub fn prompt_path(run_dir: &Path, session_id: &str) -> PathBuf {
    dir(run_dir).join(format!("{session_id}.prompt.md"))
}

/// What a non-Claude CLI is told on its command line: the pack is too big for argv.
pub fn read_prompt_line(prompt: &Path) -> String {
    format!("Read and follow all instructions in {}.", prompt.display())
}

pub const OPENCODE_MESSAGE: &str = "Read and follow all instructions in the attached prompt file.";

/// The argv after the binary, for every provider but Claude.
pub fn provider_args(
    cfg: &config::ResolvedWorker,
    role: &str,
    prompt: &Path,
    wdir: &Path,
) -> Vec<OsString> {
    let mut a: Vec<OsString> = Vec::new();
    let mut push = |s: &str| a.push(s.into());
    match cfg.provider {
        Provider::Claude => {}
        Provider::Codex => {
            for s in ["exec", "--json", "-m", &cfg.model] {
                push(s);
            }
            if let Some(e) = &cfg.effort {
                push("-c");
                push(&format!("model_reasoning_effort={e}"));
            }
            push("--dangerously-bypass-approvals-and-sandbox");
            push("-");
        }
        Provider::Cursor => {
            for s in [
                "-p",
                "--force",
                "--trust",
                "--output-format",
                "stream-json",
                "--stream-partial-output",
                "--model",
                &cfg.model,
                "--add-dir",
            ] {
                push(s);
            }
            a.push(wdir.into());
            a.push(read_prompt_line(prompt).into());
        }
        Provider::Agy => {
            for s in [
                "--output-format",
                "stream-json",
                "--dangerously-skip-permissions",
                "--model",
                &cfg.model,
            ] {
                push(s);
            }
            if let Some(e) = Provider::agy_effort(&cfg.model, cfg.effort.as_deref()) {
                push("--effort");
                push(e);
            }
            if narrowed(role) {
                push("--disable-slash-commands");
            }
            push("--add-dir");
            a.push(wdir.into());
            a.push(format!("-p={}", read_prompt_line(prompt)).into());
        }
        Provider::Opencode => {
            let model = match &cfg.effort {
                Some(e) => format!("{}#{e}", cfg.model),
                None => cfg.model.clone(),
            };
            for s in [
                "run",
                "--standalone",
                "--format",
                "json",
                "-m",
                &model,
                "-f",
            ] {
                push(s);
            }
            a.push(prompt.into());
            a.push(OPENCODE_MESSAGE.into());
        }
    }
    a
}

pub fn hook_command(exe: &Path) -> String {
    format!("{} hook", paths::shell_word(&exe.to_string_lossy()))
}

// Checkpoint and polish keep the rest: they call skills, subagents and MCP servers.
fn narrowed(role: &str) -> bool {
    matches!(role, "build" | "fix" | "merge")
}

pub fn settings(exe: &Path, role: &str) -> serde_json::Value {
    let mut v = serde_json::json!({
        "permissions": { "deny": DENY_RULES },
        "hooks": {
            "PreToolUse": [{
                "matcher": "Bash|Read",
                "hooks": [{ "type": "command", "command": hook_command(exe), "timeout": 5 }]
            }]
        },
        "outputStyle": "default"
    });
    if narrowed(role) {
        v["autoMemoryEnabled"] = false.into();
    }
    v
}

pub fn settings_path(run_dir: &Path, session_id: &str) -> PathBuf {
    dir(run_dir).join(format!("{session_id}.settings.json"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Build { slice: u32 },
    Fix { checkpoint: u32, attempt: u32 },
    Checkpoint { n: u32, attempt: u32 },
    Polish { attempt: u32 },
    CiFix { round: u32, attempt: u32 },
    Merge { slice: u32, attempt: u32 },
}

impl Job {
    pub fn role(&self) -> &'static str {
        match self {
            Job::Build { .. } => "build",
            Job::Merge { .. } => "merge",
            Job::Fix { .. } | Job::CiFix { .. } => "fix",
            Job::Checkpoint { .. } => "checkpoint",
            Job::Polish { .. } => "polish",
        }
    }

    pub fn slice(&self) -> Option<u32> {
        match self {
            Job::Build { slice } | Job::Merge { slice, .. } => Some(*slice),
            _ => None,
        }
    }

    pub fn checkpoint(&self) -> Option<u32> {
        match self {
            Job::Build { .. } | Job::Polish { .. } | Job::CiFix { .. } | Job::Merge { .. } => None,
            Job::Fix { checkpoint, .. } => Some(*checkpoint),
            Job::Checkpoint { n, .. } => Some(*n),
        }
    }
}

pub struct Worker {
    pub job: Job,
    pub slice: Option<u32>,
    pub role: String,
    pub provider: Provider,
    pub session_id: String,
    pub pid: u32,
    pub row_id: i64,
    pub stream_path: PathBuf,
    pub stderr_path: PathBuf,
    child: Child,
}

#[derive(Debug)]
pub struct Exit {
    pub code: Option<i32>,
    pub summary: Summary,
}

pub fn dir(run_dir: &Path) -> PathBuf {
    run_dir.join(DIR)
}

/// What `EVIDENCE_ENV` names: `cp-{n}/<row key>/` below it holds a checkpoint's proof of one row.
pub fn evidence_dir(run_dir: &Path) -> PathBuf {
    run_dir.join("evidence")
}

pub fn stream_path(run_dir: &Path, session_id: &str) -> PathBuf {
    dir(run_dir).join(format!("{session_id}.jsonl"))
}

impl Worker {
    /// Every path on the command line is absolute: the worker's cwd is not the driver's.
    pub fn spawn(
        run: &mut Run,
        job: Job,
        pack: &Pack,
        cfg: &config::ResolvedWorker,
        env: &[(String, String)],
        cwd: &Path,
        lane: Option<u32>,
    ) -> Result<Worker> {
        let role = job.role();
        let slice = job.slice();
        let session_id = uuid_v4()?;
        let run_dir = std::path::absolute(run.dir())
            .map_err(io(format!("resolve {}", run.dir().display())))?;
        let wdir = dir(&run_dir);
        paths::private_dir_all(&wdir).map_err(io(format!("mkdir {}", wdir.display())))?;
        let gh_config = gh_config_dir(&run_dir);
        paths::private_dir_all(&gh_config).map_err(io(format!("mkdir {}", gh_config.display())))?;
        let repo = run.state().repo.clone();
        let shims = ensure_shims(&run_dir, &repo)?;
        let stream_path = stream_path(&run_dir, &session_id);
        let stderr_path = wdir.join(format!("{session_id}.stderr"));
        let stream_file = private_file(&stream_path)?;
        let stderr_file = private_file(&stderr_path)?;
        let pack_path = std::path::absolute(&pack.path)
            .map_err(io(format!("resolve {}", pack.path.display())))?;
        // Canonical: the hook keys its guards to `FACTORY_REPO`, the transcript slug to the cwd the worker sees.
        let cwd = std::fs::canonicalize(cwd).map_err(io(format!("resolve {}", cwd.display())))?;
        let bin = provider::resolve_binary(cfg.provider)
            .unwrap_or_else(|| PathBuf::from(cfg.provider.binaries()[0]));
        let bin_name = bin
            .file_name()
            .map_or_else(|| bin.to_string_lossy(), |n| n.to_string_lossy())
            .into_owned();

        let mut cmd = Command::new(&bin);
        let mut stdin = Stdio::null();
        if cfg.provider == Provider::Claude {
            let exe = paths::self_exe().map_err(io("locate the factory binary"))?;
            let settings_file = settings_path(&run_dir, &session_id);
            private_file(&settings_file)?
                .write_all(format!("{:#}\n", settings(&exe, role)).as_bytes())
                .map_err(io(format!("write {}", settings_file.display())))?;
            cmd.arg("-p")
                .arg(&pack.prompt)
                .args(["--output-format", "stream-json", "--verbose"])
                .args(["--permission-mode", "bypassPermissions"])
                .arg("--append-system-prompt-file")
                .arg(&pack_path)
                .args(["--session-id", &session_id])
                .args(["--model", &cfg.model]);
            if let Some(effort) = &cfg.effort {
                cmd.args(["--effort", effort]);
            }
            if narrowed(role) {
                cmd.args(["--strict-mcp-config", "--disable-slash-commands"])
                    .args(["--tools", "Bash,Read,Edit,Write"]);
            }
            cmd.arg("--settings").arg(&settings_file);
        } else {
            let prompt = prompt_path(&run_dir, &session_id);
            let body = fs::read(&pack_path).map_err(io(format!("read {}", pack_path.display())))?;
            let mut f = private_file(&prompt)?;
            f.write_all(&body)
                .and_then(|()| write!(f, "\n---\n\n{}\n", pack.prompt))
                .map_err(io(format!("write {}", prompt.display())))?;
            drop(f);
            if cfg.provider == Provider::Codex {
                stdin = Stdio::from(
                    File::open(&prompt).map_err(io(format!("open {}", prompt.display())))?,
                );
            }
            cmd.args(provider_args(cfg, role, &prompt, &wdir));
        }
        cmd.current_dir(&cwd)
            .stdin(stdin)
            .stdout(Stdio::from(stream_file))
            .stderr(Stdio::from(stderr_file));
        for (k, _) in std::env::vars_os() {
            let k = k.to_string_lossy();
            if scrubbed(&k) {
                cmd.env_remove(&*k);
            }
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        // After the lane's env: no lane hands a worker a GitHub token.
        for k in GH_TOKEN_VARS {
            cmd.env_remove(k);
        }
        cmd.env("GH_CONFIG_DIR", &gh_config);
        // After the lane's env too: a lane's count wins, its entries stay, ours go after them.
        let inherited = env
            .iter()
            .rev()
            .find(|(k, _)| k == GIT_CONFIG_COUNT)
            .map(|(_, v)| v.clone())
            .or_else(|| std::env::var(GIT_CONFIG_COUNT).ok());
        cmd.envs(push_off_env_for_repo(&cwd, inherited.as_deref()));
        let path_env = env
            .iter()
            .rev()
            .find(|(k, _)| k == "PATH")
            .map(|(_, v)| OsString::from(v))
            .or_else(|| std::env::var_os("PATH"));
        cmd.env("PATH", shimmed_path(&shims, path_env.as_deref()));
        cmd.env(crate::cli::hook::PACK_ENV, &pack_path);
        cmd.env(REPO_ENV, &cwd);
        cmd.env(BOARD_ENV, &repo);
        let evidence = evidence_dir(&run_dir);
        let _ = std::fs::create_dir_all(&evidence);
        cmd.env(EVIDENCE_ENV, evidence);
        let mut child = cmd.spawn().map_err(|e| Error::Tool {
            cmd: format!("{bin_name} … (session {session_id})"),
            detail: format!("could not start {bin_name} ({}): {e}", cfg.provider),
        })?;
        let pid = child.id();
        let recorded = record(run, job, pack, cfg, &session_id, pid, lane);
        let row_id = reaped_on_err(&mut child, recorded)?;
        Ok(Worker {
            job,
            slice,
            role: role.to_string(),
            provider: cfg.provider,
            session_id,
            pid,
            row_id,
            stream_path,
            stderr_path,
            child,
        })
    }

    pub fn wait(mut self) -> Result<Exit> {
        let status = self
            .child
            .wait()
            .map_err(io(format!("wait for worker {}", self.session_id)))?;
        Ok(self.exit(status))
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }

    pub fn try_wait(&mut self) -> Result<Option<Exit>> {
        match self
            .child
            .try_wait()
            .map_err(io(format!("poll worker {}", self.session_id)))?
        {
            Some(status) => Ok(Some(self.exit(status))),
            None => Ok(None),
        }
    }

    fn exit(&mut self, status: std::process::ExitStatus) -> Exit {
        let code = status.code().or_else(|| status.signal().map(|s| 128 + s));
        Exit {
            code,
            summary: summary_at(&self.stream_path, self.provider),
        }
    }
}

fn record(
    run: &mut Run,
    job: Job,
    pack: &Pack,
    cfg: &config::ResolvedWorker,
    session_id: &str,
    pid: u32,
    lane: Option<u32>,
) -> Result<i64> {
    let role = job.role();
    let slice = job.slice();
    let started_at = crate::clock::now_rfc3339();
    let row_id = run.db().insert_worker(
        run.id().as_str(),
        role,
        slice,
        job.checkpoint(),
        session_id,
        &cfg.model,
        cfg.effort.as_deref().unwrap_or(""),
        &started_at,
    )?;
    run.db()
        .set_worker_provider(row_id, cfg.provider.as_str())?;
    run.db().set_worker_pack_files(row_id, &pack.files)?;
    run.db().set_worker_pack_parts(row_id, &pack.parts)?;
    run.add_worker(WorkerRef {
        slice,
        checkpoint: job.checkpoint(),
        lane,
        role: role.to_string(),
        session_id: session_id.to_string(),
        pid,
        row_id,
        spawned_at: started_at,
        outcome: None,
        provider: Some(cfg.provider),
    })?;
    let session_id = session_id.to_string();
    run.emit(match job {
        Job::Build { slice } => EventKind::SliceSpawned {
            slice,
            session_id,
            pid,
        },
        Job::Fix {
            checkpoint,
            attempt,
        } => EventKind::FixSpawned {
            n: checkpoint,
            attempt,
            session_id,
            pid,
        },
        Job::Checkpoint { n, attempt } => EventKind::CheckpointSpawned {
            n,
            attempt,
            session_id,
            pid,
        },
        Job::Polish { attempt } => EventKind::PolishSpawned {
            attempt,
            session_id,
            pid,
        },
        Job::CiFix { round, attempt } => EventKind::CiFixSpawned {
            round,
            attempt,
            session_id,
            pid,
        },
        Job::Merge { slice, attempt } => EventKind::MergeSpawned {
            slice,
            attempt,
            session_id,
            pid,
        },
    })?;
    Ok(row_id)
}

/// No worker may run that the run has no record of.
fn reaped_on_err<T>(child: &mut Child, recorded: Result<T>) -> Result<T> {
    if recorded.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    recorded
}

fn private_file(path: &Path) -> Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(io(format!("create {}", path.display())))
}

fn summary_at(path: &Path, provider: Provider) -> Summary {
    match fs::read_to_string(path) {
        Ok(text) => crate::stream::parse_for(provider, &text).1,
        Err(_) => Summary::dead(),
    }
}

pub fn summary_from_disk(run_dir: &Path, session_id: &str, provider: Provider) -> Summary {
    summary_at(&stream_path(run_dir, session_id), provider)
}

/// `/dev/urandom` over a crate: Linux is the only target.
pub fn uuid_v4() -> Result<String> {
    let mut bytes = [0u8; 16];
    let mut f = OpenOptions::new()
        .read(true)
        .open("/dev/urandom")
        .map_err(io("open /dev/urandom"))?;
    std::io::Read::read_exact(&mut f, &mut bytes).map_err(io("read /dev/urandom"))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let h = hex.join("");
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

pub fn is_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, c) in b.iter().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if *c != b'-' {
                    return false;
                }
            }
            14 => {
                if *c != b'4' {
                    return false;
                }
            }
            19 => {
                if !matches!(c, b'8' | b'9' | b'a' | b'b') {
                    return false;
                }
            }
            _ => {
                if !c.is_ascii_hexdigit() || c.is_ascii_uppercase() {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_are_v4_and_distinct() {
        let a = uuid_v4().unwrap();
        let b = uuid_v4().unwrap();
        assert!(is_uuid_v4(&a), "{a}");
        assert!(is_uuid_v4(&b), "{b}");
        assert_ne!(a, b);
        assert!(!is_uuid_v4("03e5f0d5-2e60-18d6-9f03-cfbc491cab0a"));
        assert!(!is_uuid_v4("not-a-uuid"));
    }

    #[test]
    fn a_run_from_before_providers_stays_on_claude_without_another_providers_model() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        let run = Run::create(&tmp.path().join("data"), &repo, "001", None, 1).unwrap();
        let mut cfg = config::Config::default();
        cfg.workers.build = config::Worker {
            provider: Some(Provider::Codex),
            model: "gpt-5.4".into(),
            effort: "xhigh".into(),
        };
        cfg.workers.polish.model = "sonnet".into();
        assert_eq!(
            effective_worker(&run, &cfg, "build"),
            config::ResolvedWorker::defaults(Provider::Claude)
        );
        let polish = effective_worker(&run, &cfg, "polish");
        assert_eq!(
            (polish.provider, polish.model.as_str()),
            (Provider::Claude, "sonnet")
        );
    }

    #[test]
    fn a_spawn_that_cannot_be_recorded_leaves_no_process() {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let failed: Result<i64> = Err(Error::Msg("database is locked".into()));
        assert!(reaped_on_err(&mut child, failed).is_err());
        let status = child.try_wait().unwrap().expect("killed and reaped");
        assert_eq!(status.signal(), Some(libc::SIGKILL));

        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        assert_eq!(reaped_on_err(&mut child, Ok(7)).unwrap(), 7);
        assert!(
            child.try_wait().unwrap().is_none(),
            "a recorded worker runs on"
        );
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn the_push_off_env_goes_after_the_inherited_git_config() {
        let key = format!("url.{PUSH_OFF_BASE}.pushInsteadOf");
        let ours = |from: usize| -> Vec<(String, String)> {
            let mut v = vec![(GIT_CONFIG_COUNT.to_string(), (from + 6).to_string())];
            for (i, p) in ["git@", "ssh://", "https://", "http://", "git://"]
                .iter()
                .enumerate()
            {
                v.push((format!("GIT_CONFIG_KEY_{}", from + i), key.clone()));
                v.push((format!("GIT_CONFIG_VALUE_{}", from + i), p.to_string()));
            }
            let i = from + 5;
            v.push((
                format!("GIT_CONFIG_KEY_{i}"),
                "help.autocorrect".to_string(),
            ));
            v.push((format!("GIT_CONFIG_VALUE_{i}"), "0".to_string()));
            v
        };
        assert_eq!(push_off_env(None), ours(0));
        assert_eq!(push_off_env(Some("0")), ours(0));
        assert_eq!(
            push_off_env(Some("")),
            ours(0),
            "git reads an empty count as 0"
        );
        assert_eq!(push_off_env(Some("2")), ours(2));
        assert_eq!(push_off_env(Some("bogus")), ours(0));
    }

    #[test]
    fn push_off_env_for_repo_adds_url_and_pushurl_rules() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        Command::new("git")
            .current_dir(repo)
            .args(["init", "-q", "-b", "main"])
            .status()
            .unwrap();
        Command::new("git")
            .current_dir(repo)
            .args([
                "remote",
                "add",
                "origin",
                "https://example.invalid/fetch.git",
            ])
            .status()
            .unwrap();
        Command::new("git")
            .current_dir(repo)
            .args([
                "config",
                "remote.origin.pushurl",
                "git@example.invalid:push.git",
            ])
            .status()
            .unwrap();
        let env = push_off_env_for_repo(repo, None);
        assert_eq!(env[0].1, "8");
        let pairs: Vec<_> = env
            .iter()
            .filter(|(k, _)| k.starts_with("GIT_CONFIG_KEY_"))
            .map(|(k, v)| {
                let i = k.strip_prefix("GIT_CONFIG_KEY_").unwrap();
                let val = env
                    .iter()
                    .find(|(kk, _)| *kk == format!("GIT_CONFIG_VALUE_{i}"))
                    .map(|(_, v)| v.as_str())
                    .unwrap();
                (v.as_str(), val)
            })
            .collect();
        assert!(pairs.contains(&(
            "url.factory-no-push://.pushInsteadOf",
            "https://example.invalid/fetch.git"
        )));
        assert!(pairs.contains(&(
            "url.factory-no-push://.insteadOf",
            "git@example.invalid:push.git"
        )));
        assert!(pairs.contains(&("help.autocorrect", "0")));
    }

    #[test]
    fn the_session_loses_its_claude_vars_but_not_the_account() {
        for gone in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_SSE_PORT",
            "CLAUDE_PROJECT_DIR",
        ] {
            assert!(scrubbed(gone), "{gone}");
        }
        for kept in KEEP_CLAUDE_VARS.iter().copied().chain([
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "PATH",
            "SSH_AUTH_SOCK",
        ]) {
            assert!(!scrubbed(kept), "{kept}");
        }
    }

    #[test]
    fn local_remote_path_distinguishes_local_and_network_urls() {
        assert_eq!(local_remote_path("/tmp/bare.git"), Some("/tmp/bare.git"));
        assert_eq!(local_remote_path("./bare.git"), Some("./bare.git"));
        assert_eq!(local_remote_path("../bare.git"), Some("../bare.git"));
        assert_eq!(local_remote_path("."), Some("."));
        assert_eq!(local_remote_path(".."), Some(".."));
        assert_eq!(
            local_remote_path("file:///tmp/bare.git"),
            Some("/tmp/bare.git")
        );
        assert_eq!(
            local_remote_path("file://localhost/tmp/bare.git"),
            Some("/tmp/bare.git")
        );
        assert_eq!(
            local_remote_path("/tmp/a:b/bare.git"),
            Some("/tmp/a:b/bare.git")
        );
        assert_eq!(local_remote_path("./a:b"), Some("./a:b"));
        assert_eq!(local_remote_path("dir/a:b"), Some("dir/a:b"));

        for net in [
            "",
            "https://example.invalid/x.git",
            "http://example.invalid/x.git",
            "ssh://git@example.invalid/x.git",
            "git://example.invalid/x.git",
            "file://otherhost/tmp/bare.git",
            "factory-no-push://example.invalid/x.git",
            "git@example.invalid:o/r.git",
            "host:repo.git",
        ] {
            assert_eq!(local_remote_path(net), None, "{net}");
        }
    }

    #[test]
    fn forbidden_push_paths_includes_repo_common_dir_and_local_remotes() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        let run_origin = base.join("run-origin.git");
        let push_bare = base.join("run-push.git");
        let run_repo = base.join("run-repo");
        let lane_wt = base.join("lane-wt");

        let git_ok = |cwd: &Path, args: &[&str]| {
            let out = Command::new("git")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_COMMON_DIR")
                .current_dir(cwd)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };

        git_ok(
            base,
            &["init", "-q", "--bare", "-b", "main", "run-origin.git"],
        );
        git_ok(
            base,
            &["init", "-q", "--bare", "-b", "main", "run-push.git"],
        );
        fs::create_dir_all(&run_repo).unwrap();
        git_ok(&run_repo, &["init", "-q", "-b", "main"]);
        git_ok(
            &run_repo,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "init",
            ],
        );
        git_ok(
            &run_repo,
            &["remote", "add", "origin", run_origin.to_str().unwrap()],
        );
        git_ok(
            &run_repo,
            &[
                "remote",
                "set-url",
                "--push",
                "origin",
                &format!("file://{}", push_bare.display()),
            ],
        );
        git_ok(
            &run_repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane",
                lane_wt.to_str().unwrap(),
            ],
        );

        let paths = forbidden_push_paths(Path::new("git"), &lane_wt);
        let canon = |p: &Path| normalize_path(&fs::canonicalize(p).unwrap());
        assert!(paths.contains(&canon(&lane_wt)), "{paths:?}");
        assert!(paths.contains(&canon(&run_repo.join(".git"))), "{paths:?}");
        assert!(paths.contains(&canon(&run_origin)), "{paths:?}");
        assert!(paths.contains(&canon(&push_bare)), "{paths:?}");
    }

    #[test]
    fn git_shim_allows_external_local_pushes_and_blocks_regression_corpus() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        let run_origin = base.join("run-origin.git");
        let run_repo = base.join("run-repo");
        let lane_wt = base.join("lane-wt");
        let temp_bare = base.join("temp-bare.git");
        let seed = base.join("seed");
        let not_a_repo = base.join("not-a-repo");
        let run_repo_link = base.join("run-repo-link");

        let git_ok = |cwd: &Path, args: &[&str]| {
            let out = Command::new("git")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_COMMON_DIR")
                .current_dir(cwd)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };

        git_ok(
            base,
            &["init", "-q", "--bare", "-b", "main", "run-origin.git"],
        );
        git_ok(
            base,
            &["init", "-q", "--bare", "-b", "main", "temp-bare.git"],
        );
        fs::create_dir_all(&run_repo).unwrap();
        fs::create_dir_all(&seed).unwrap();
        fs::create_dir_all(&not_a_repo).unwrap();
        std::os::unix::fs::symlink(&run_repo, &run_repo_link).unwrap();

        for repo in [&run_repo, &seed] {
            git_ok(repo, &["init", "-q", "-b", "main"]);
            git_ok(
                repo,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "commit",
                    "-q",
                    "--allow-empty",
                    "-m",
                    "init",
                ],
            );
        }
        git_ok(
            &run_repo,
            &["remote", "add", "origin", run_origin.to_str().unwrap()],
        );
        git_ok(
            &run_repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "lane",
                lane_wt.to_str().unwrap(),
            ],
        );

        git_ok(
            &seed,
            &["remote", "add", "origin", temp_bare.to_str().unwrap()],
        );
        git_ok(
            &seed,
            &["remote", "add", "net", "https://example.invalid/x.git"],
        );
        git_ok(
            &seed,
            &["remote", "add", "netpush", temp_bare.to_str().unwrap()],
        );
        git_ok(
            &seed,
            &[
                "remote",
                "set-url",
                "--push",
                "netpush",
                "ssh://git@example.invalid/x.git",
            ],
        );
        git_ok(
            &seed,
            &["remote", "add", "mixed", temp_bare.to_str().unwrap()],
        );
        git_ok(
            &seed,
            &[
                "remote",
                "set-url",
                "--push",
                "--add",
                "mixed",
                temp_bare.to_str().unwrap(),
            ],
        );
        git_ok(
            &seed,
            &[
                "remote",
                "set-url",
                "--push",
                "--add",
                "mixed",
                "https://example.invalid/x.git",
            ],
        );
        git_ok(
            &seed,
            &[
                "remote",
                "add",
                "ownorigin",
                "https://example.invalid/x.git",
            ],
        );
        git_ok(
            &seed,
            &[
                "remote",
                "set-url",
                "--push",
                "ownorigin",
                run_origin.to_str().unwrap(),
            ],
        );

        // Mock real_git delegates read-only queries to `git` and records allowed execs without pushing.
        let mock_git = base.join("mock-git");
        let push_log = base.join("push.log");
        write_script(
            &mock_git,
            r#"#!/bin/sh
case "$1" in
  symbolic-ref|config|remote|rev-parse) exec git "$@" ;;
  -C)
    if [ "$3" = rev-parse ]; then
      exec git "$@"
    fi
    ;;
esac
printf '%s\n' "$*" > "$MOCK_PUSH_LOG"
exit 0
"#,
        )
        .unwrap();

        let forbidden = forbidden_push_paths(Path::new("git"), &run_repo);
        let shim = base.join("git-shim");
        write_script(&shim, &render_git_shim(&mock_git, &forbidden)).unwrap();

        let push_off = push_off_env_for_repo(&run_repo, None);
        let run_shim = |cwd: &Path, args: &[&str]| {
            let _ = fs::remove_file(&push_log);
            let out = Command::new(&shim)
                .current_dir(cwd)
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_COMMON_DIR")
                .env_remove("GIT_CONFIG_COUNT")
                .envs(push_off.iter().map(|(k, v)| (k, v)))
                .env("CDPATH", "/:/tmp")
                .env("MOCK_PUSH_LOG", &push_log)
                .args(args)
                .output()
                .unwrap();
            (out, push_log.exists())
        };
        let assert_allowed = |cwd: &Path, args: &[&str], label: &str| {
            let (out, reached) = run_shim(cwd, args);
            assert!(
                out.status.success(),
                "{label}: code={:?} stderr={}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr)
            );
            assert!(reached, "{label}: did not reach exec");
        };
        let assert_refused = |cwd: &Path, args: &[&str], label: &str| {
            let (out, reached) = run_shim(cwd, args);
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(126), "{label}: {err}");
            assert!(err.contains(NEVER_HINT), "{label}: {err}");
            assert!(!reached, "{label}: unexpectedly reached exec");
        };

        let temp_bare_s = temp_bare.to_str().unwrap();
        let temp_bare_file = format!("file://{temp_bare_s}");
        let temp_bare_localhost = format!("file://localhost{temp_bare_s}");
        let seed_s = seed.to_str().unwrap();
        let run_origin_s = run_origin.to_str().unwrap();
        let run_origin_file = format!("file://{run_origin_s}");
        let run_repo_s = run_repo.to_str().unwrap();
        let run_repo_file = format!("file://{run_repo_s}");
        let run_git_s = run_repo.join(".git").to_str().unwrap().to_string();

        // Allowed local pushes outside the run's repo and shared git dir.
        assert_allowed(&seed, &["push", "origin", "main"], "origin main");
        assert_allowed(
            base,
            &["-C", seed_s, "push", "origin", "main"],
            "-C seed origin main",
        );
        assert_allowed(
            &seed,
            &["push", &temp_bare_file, "main"],
            "file:// temp bare",
        );
        assert_allowed(
            &seed,
            &["push", &temp_bare_localhost, "main"],
            "file://localhost temp bare",
        );
        assert_allowed(
            &seed,
            &["push", &format!("--repo={temp_bare_s}")],
            "--repo=temp bare",
        );
        assert_allowed(
            &seed,
            &[
                "push",
                "-u",
                "-o",
                "ci.skip",
                "--recurse-submodules",
                "check",
                "origin",
                "main",
            ],
            "flags before origin",
        );
        assert_allowed(
            base,
            &["-C", seed_s, "push", "../temp-bare.git", "main"],
            "relative path with -C",
        );

        // Network URLs and pushurls.
        assert_refused(
            &seed,
            &["push", "https://example.invalid/x.git", "main"],
            "https url",
        );
        assert_refused(
            &seed,
            &["push", "ssh://git@example.invalid/x.git", "main"],
            "ssh url",
        );
        assert_refused(
            &seed,
            &["push", "git@example.invalid:o/r.git", "main"],
            "scp url",
        );
        assert_refused(
            &seed,
            &["push", &format!("file://otherhost{temp_bare_s}"), "main"],
            "file://otherhost",
        );
        assert_refused(&seed, &["push", "netpush", "main"], "network pushurl");
        assert_refused(&seed, &["push", "mixed", "main"], "mixed pushurls");

        // Inline config overrides.
        assert_refused(
            &seed,
            &[
                "-c",
                &format!("url.git@github.com:o/r.insteadOf={temp_bare_s}"),
                "push",
                temp_bare_s,
            ],
            "-c insteadOf push",
        );
        assert_refused(
            &seed,
            &[
                "-c",
                "url.https://example.invalid/.pushInsteadOf=x",
                "push",
                "origin",
                "main",
            ],
            "-c pushInsteadOf push",
        );
        assert_refused(
            &seed,
            &[
                "-cadvice.pushUpdateRejected=false",
                "push",
                "origin",
                "main",
            ],
            "-c attached push",
        );
        assert_refused(
            &seed,
            &["--config-env=k=V", "push", "origin", "main"],
            "--config-env= push",
        );
        assert_refused(
            &seed,
            &["--config-env", "k=V", "push", "origin", "main"],
            "--config-env push",
        );

        // remote.pushDefault overrides branch.<cur>.remote; branch.<cur>.pushRemote overrides both.
        git_ok(&seed, &["config", "branch.main.remote", "origin"]);
        assert_allowed(&seed, &["push"], "default branch remote");
        git_ok(&seed, &["config", "remote.pushDefault", "net"]);
        assert_refused(&seed, &["push"], "remote.pushDefault network");
        git_ok(&seed, &["config", "branch.main.pushRemote", "origin"]);
        assert_allowed(&seed, &["push"], "branch.main.pushRemote overrides default");
        git_ok(&seed, &["config", "--unset", "branch.main.pushRemote"]);
        git_ok(&seed, &["config", "--unset", "remote.pushDefault"]);

        // Repo-configured insteadOf / pushInsteadOf on raw path.
        git_ok(
            &seed,
            &[
                "config",
                "url.https://example.invalid/.insteadOf",
                temp_bare_s,
            ],
        );
        assert_refused(&seed, &["push", temp_bare_s, "main"], "repo insteadOf raw");
        git_ok(
            &seed,
            &[
                "config",
                "--unset",
                "url.https://example.invalid/.insteadOf",
            ],
        );
        git_ok(
            &seed,
            &[
                "config",
                "url.https://example.invalid/.pushInsteadOf",
                temp_bare_s,
            ],
        );
        assert_refused(
            &seed,
            &["push", temp_bare_s, "main"],
            "repo pushInsteadOf raw",
        );
        git_ok(
            &seed,
            &[
                "config",
                "--unset",
                "url.https://example.invalid/.pushInsteadOf",
            ],
        );

        // Run's own repo, .git dir, symlink, lane worktree, and own local origin bare repo.
        assert_refused(&seed, &["push", run_repo_s, "main"], "run repo direct");
        assert_refused(&seed, &["push", &run_repo_file, "main"], "run repo file://");
        assert_refused(&seed, &["push", &run_git_s, "main"], "run .git dir");
        assert_refused(
            &seed,
            &["push", run_repo_link.to_str().unwrap(), "main"],
            "run repo symlink",
        );
        assert_refused(
            &lane_wt,
            &["push", ".", "HEAD:refs/heads/x"],
            "lane worktree dot push",
        );
        assert_refused(&seed, &["push", run_origin_s, "main"], "run origin direct");
        assert_refused(
            &seed,
            &["push", &run_origin_file, "main"],
            "run origin file://",
        );
        assert_refused(&seed, &["push", "ownorigin", "main"], "run origin pushurl");

        // Non-existent path, non-git dir, remote group collision, empty/mixed --repo, send-pack.
        assert_refused(
            &seed,
            &[
                "push",
                base.join("does-not-exist").to_str().unwrap(),
                "main",
            ],
            "nonexistent path",
        );
        assert_refused(
            &seed,
            &["push", not_a_repo.to_str().unwrap(), "main"],
            "non-git dir",
        );
        let group_dir = seed.join("mygrp");
        fs::create_dir_all(&group_dir).unwrap();
        git_ok(&group_dir, &["init", "-q", "--bare"]);
        git_ok(&seed, &["config", "remotes.mygrp", "net"]);
        assert_refused(&seed, &["push", "mygrp"], "remote group collision");
        assert_refused(&seed, &["push", "--repo="], "empty --repo=");
        assert_refused(
            &seed,
            &["push", "--repo=https://example.invalid/x.git", temp_bare_s],
            "bad --repo with safe positional",
        );
        assert_refused(
            &seed,
            &["send-pack", temp_bare_s, "HEAD:refs/heads/main"],
            "send-pack",
        );
        assert_refused(
            &seed,
            &[
                "push",
                "--receive-pack=ssh git@example.invalid",
                temp_bare_s,
            ],
            "receive-pack override",
        );
        assert_refused(
            &seed,
            &["push", &format!("--rep={run_repo_s}")],
            "abbreviated --repo",
        );
    }
}
