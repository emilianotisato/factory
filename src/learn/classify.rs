use std::sync::LazyLock;

use regex::Regex;

use crate::excerpt;
use crate::live::redact::tokens;

static TIMEOUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\btimed out\b|\btimeout\b").unwrap());
static ENV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)No such file or directory|command not found|could not connect|Connection refused|ECONNREFUSED|permission denied|vendor/.*missing|Cannot find module",
    )
    .unwrap()
});
static LINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)clippy|rustfmt|cargo fmt|\bfmt::|eslint|pint|rubocop|ruff|biome|prettier|leaks",
    )
    .unwrap()
});
static TYPES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)error\[E\d+\]|error TS\d+|phpstan|psalm|mypy|pyright|typecheck|cannot compile|could not compile",
    )
    .unwrap()
});
static BROWSER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)Browser|Playwright|Dusk|playwright|browser").unwrap());
static TEST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)test result: FAILED|AssertionError|Expected .* to|\bFAIL\s+\S").unwrap()
});
static OOM_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bmemory cap\b|\bKilled\b|\bOut of memory\b").unwrap());
static TIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^=== \d+\.").unwrap());

static SHA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9a-f]{7,}\b").unwrap());
static LINE_COL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\d+:\d+").unwrap());
static DURATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d+(?:\.\d+)?\s*(?:ms|s|sec|secs|seconds)\b").unwrap());
static TMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/tmp/[^/\s]+").unwrap());

pub fn classify_gate_failure(
    bytes: &[u8],
    project_patterns: &[Regex],
    oom: bool,
) -> (String, String) {
    let lines = excerpt::excerpt(bytes, project_patterns);
    let class = pick_class(&lines, oom);
    let sig = failure_sig(bytes, &lines);
    (class, sig)
}

fn pick_class(lines: &[excerpt::Line], oom: bool) -> String {
    if oom || excerpt_matches(lines, &OOM_TEXT) {
        return "oom".into();
    }
    if excerpt_matches(lines, &TIMEOUT) {
        return "timeout".into();
    }
    if excerpt_matches(lines, &ENV) {
        return "env".into();
    }
    if line_match(lines, &LINT) {
        return "lint".into();
    }
    if line_match(lines, &TYPES) {
        return "types".into();
    }
    if line_match(lines, &BROWSER) {
        return "browser".into();
    }
    if lines.iter().any(|l| l.hit && TEST.is_match(&l.text)) {
        return "test".into();
    }
    "other".into()
}

fn line_match(lines: &[excerpt::Line], re: &Regex) -> bool {
    lines
        .iter()
        .any(|l| (l.hit || TIER.is_match(&l.text)) && re.is_match(&l.text))
}

fn excerpt_matches(lines: &[excerpt::Line], re: &Regex) -> bool {
    lines.iter().any(|l| re.is_match(&l.text))
}

fn failure_sig(bytes: &[u8], lines: &[excerpt::Line]) -> String {
    let borrowed = lines.iter().find(|l| l.hit).map(|l| l.text.as_str());
    let owned;
    let raw = if let Some(s) = borrowed {
        s
    } else {
        owned = String::from_utf8_lossy(bytes)
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("")
            .to_string();
        owned.as_str()
    };
    normalize_sig(&tokens(raw))
}

fn normalize_sig(text: &str) -> String {
    let mut s = SHA.replace_all(text, "").into_owned();
    s = LINE_COL.replace_all(&s, "").into_owned();
    s = DURATION.replace_all(&s, "").into_owned();
    s = TMP.replace_all(&s, "").into_owned();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.to_lowercase();
    if s.chars().count() > 120 {
        s = s.chars().take(120).collect();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oom_beats_other_signals() {
        let (c, _) = classify_gate_failure(b"Killed\nFAIL foo", &[], true);
        assert_eq!(c, "oom");
    }

    #[test]
    fn timeout_class() {
        let (c, _) = classify_gate_failure(b"request timed out after 30s", &[], false);
        assert_eq!(c, "timeout");
    }

    #[test]
    fn env_class() {
        let (c, _) = classify_gate_failure(b"error: command not found: cargo", &[], false);
        assert_eq!(c, "env");
    }

    #[test]
    fn lint_class() {
        let (c, _) = classify_gate_failure(b"=== 1. clippy ===\nerror: lint", &[], false);
        assert_eq!(c, "lint");
    }

    #[test]
    fn types_class() {
        let (c, sig) = classify_gate_failure(
            b"error[E0308]: mismatched types -- expected i32, found &str",
            &[],
            false,
        );
        assert_eq!(c, "types");
        assert!(sig.contains("mismatched types"));
    }

    #[test]
    fn browser_class() {
        let (c, _) = classify_gate_failure(b"error: Browser launch failed", &[], false);
        assert_eq!(c, "browser");
    }

    #[test]
    fn test_class() {
        let (c, _) = classify_gate_failure(b"FAIL tests/foo.rs", &[], false);
        assert_eq!(c, "test");
    }

    #[test]
    fn other_when_nothing_matches() {
        let (c, _) = classify_gate_failure(b"something unexpected", &[], false);
        assert_eq!(c, "other");
    }

    #[test]
    fn secrets_and_volatile_tokens_are_stripped_from_sig() {
        let (c, sig) = classify_gate_failure(
            b"error[E0308]: bad at lib entry 12:34 sha abcdef0123456 /tmp/foo123",
            &[],
            false,
        );
        assert_eq!(c, "types");
        assert!(!sig.contains("abcdef0"));
        assert!(!sig.contains(":12:34"));
        assert!(!sig.contains("/tmp/"));
    }

    #[test]
    fn truncation_is_on_char_boundaries() {
        let long = format!("error[E0308]: {}", "x".repeat(200));
        let (_, sig) = classify_gate_failure(long.as_bytes(), &[], false);
        assert!(sig.chars().count() <= 120);
    }
}
