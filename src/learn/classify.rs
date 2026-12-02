use std::sync::LazyLock;

use regex::Regex;

use crate::excerpt;
use crate::live::redact::tokens;

static TIMEOUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\btimed out\b|\btimeout\b|returned with error code 124").unwrap()
});
static ENV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)No such file or directory|command not found|could not connect|Connection refused|ECONNREFUSED|permission denied|vendor/.*missing|Cannot find module",
    )
    .unwrap()
});
static DEPS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)composer audit|deps:audit|npm audit|cargo audit|CVE-\d{4}-|github\.com/advisories/|affected by [1-9]\d* vulnerabilit",
    )
    .unwrap()
});
static DEPS_ADVISORY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)deps:audit|CVE-\d{4}-|github\.com/advisories/|affected by [1-9]\d* vulnerabilit|Found \d+ security vulnerability",
    )
    .unwrap()
});
static COMPLEXITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)above CRAP|test:crap|handling the crap event").unwrap());
static BUILD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)build:check|public/build lags|handling the build(?::check)? event").unwrap()
});
static LINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)clippy|rustfmt|cargo fmt|\bfmt::|eslint|pint|rubocop|ruff|biome|prettier|leaks",
    )
    .unwrap()
});
static LINT_FAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^Diff in |(?i)✖\s*\d+\s+problem|potentially fixable with the .*--fix").unwrap()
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
    Regex::new(
        r"(?i)test result: FAILED|AssertionError|Expected .* to|\bFAIL\s+\S|__pest_evaluable_|vendor/bin/pest|handling the test event|mutating \d+ changed class|\|\s*[1-9]\d*\s+failed\b|handling the mutat(?:e|ion) event",
    )
    .unwrap()
});
static OOM_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bmemory cap\b|\bKilled\b|\bOut of memory\b").unwrap());
static TIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^=== \d+\.").unwrap());
static EXIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"returned with error code|make(\[\d+\])?: \*\*\*.*Error").unwrap()
});

const FALLBACK_LINES: usize = 40;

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
    let fallback;
    let scan = if lines.is_empty() {
        fallback = tail_lines(bytes, FALLBACK_LINES);
        fallback.as_slice()
    } else {
        lines.as_slice()
    };
    let class = pick_class(scan, oom);
    let sig = failure_sig(bytes, &lines);
    (class, sig)
}

fn tail_lines(bytes: &[u8], limit: usize) -> Vec<excerpt::Line> {
    let cleaned = excerpt::clean(&String::from_utf8_lossy(bytes));
    let mut tail: Vec<excerpt::Line> = cleaned
        .lines()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(limit)
        .map(|l| excerpt::Line {
            text: l.to_string(),
            hit: false,
        })
        .collect();
    tail.reverse();
    tail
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
    if deps_match(lines) {
        return "deps".into();
    }
    if excerpt_matches(lines, &COMPLEXITY) {
        return "complexity".into();
    }
    if excerpt_matches(lines, &BUILD) {
        return "build".into();
    }
    if excerpt_matches(lines, &LINT_FAIL) || line_match(lines, &LINT) {
        return "lint".into();
    }
    if line_match(lines, &TYPES) {
        return "types".into();
    }
    if line_match(lines, &BROWSER) {
        return "browser".into();
    }
    if excerpt_matches(lines, &TEST) {
        return "test".into();
    }
    "other".into()
}

fn line_match(lines: &[excerpt::Line], re: &Regex) -> bool {
    lines.iter().any(|l| {
        (l.hit || TIER.is_match(&l.text) || EXIT.is_match(&l.text)) && re.is_match(&l.text)
    })
}

fn deps_match(lines: &[excerpt::Line]) -> bool {
    line_match(lines, &DEPS)
        || lines
            .iter()
            .any(|l| EXIT.is_match(&l.text) && DEPS.is_match(&l.text))
        || excerpt_matches(lines, &DEPS_ADVISORY)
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

    #[test]
    fn classify_real_gate_failure_logs_out_of_other() {
        let cases: &[(&str, &str, &[u8])] = &[
            (
                "cargo fmt diff",
                "lint",
                b"Diff in /path/src/db.rs:\n-    foo();\n+    bar();\n",
            ),
            (
                "eslint problem count",
                "lint",
                b"/app/src/App.tsx\n  12:5  error  Unexpected any  @typescript-eslint/no-explicit-any\n\n\xe2\x9c\x96 1 problem (1 error, 0 warnings)\n",
            ),
            (
                "eslint fixable hint",
                "lint",
                b"  1 error and 0 warnings potentially fixable with the `--fix` option.\n",
            ),
            (
                "vitest failed count",
                "test",
                b" \xe2\x9d\xaf tests/preview-page-url.test.tsx (4 tests | 1 failed) 15ms\n   \xc3\x97 builds preview url\n",
            ),
            (
                "pest evaluable symbol",
                "test",
                b"P\\Tests\\Feature\\Foo::__pest_evaluable_bar\n",
            ),
            (
                "pest exit 143 after passing prettier and vue-tsc",
                "test",
                b"Checking formatting...\nAll matched files use Prettier code style!\n> vue-tsc --noEmit\n> vendor/bin/pest --parallel\nScript vendor/bin/pest --parallel handling the test event returned with error code 143\n",
            ),
            (
                "pest mutation",
                "test",
                b"mutating 45 changed class(es)\n  UNTESTED  app/Models/Order.php\nScript @php artisan test --mutate handling the mutate event returned with error code 1\n",
            ),
            (
                "php crap complexity",
                "complexity",
                b"1 method(s) above CRAP 30\nScript @php artisan test:crap handling the crap event returned with error code 1\n",
            ),
            (
                "composer audit advisory",
                "deps",
                b"> ./vendor/bin/pint --test\nFound 1 security vulnerability advisory affecting 1 package:\n| Package | symfony/http-foundation |\n| CVE | CVE-2026-12345 |\nScript @composer audit handling the deps:audit event returned with error code 1\n",
            ),
            (
                "npm audit advisory",
                "deps",
                b"lodash  <=4.17.20\nSeverity: high\nPrototype Pollution - https://github.com/advisories/GHSA-jf85-cpcp-j695\n",
            ),
            (
                "build check after passing prettier and vue-tsc",
                "build",
                b"> prettier --check resources/js\nAll matched files use Prettier code style!\n> vue-tsc --noEmit\nbuild:check: public/build lags resources/js by 1 file\nScript npm run build:check handling the build:check event returned with error code 1\n",
            ),
            (
                "timeout exit 124",
                "timeout",
                b"> vendor/bin/pest --parallel\nScript vendor/bin/pest --parallel handling the test event returned with error code 124\n",
            ),
            (
                "eslint with npm audit hint in tail",
                "lint",
                b"added 42 packages\n3 vulnerabilities\nRun `npm audit` for details.\n\n\xe2\x9c\x96 1 problem (1 error, 0 warnings)\n",
            ),
        ];
        for (label, want, log) in cases {
            let (got, _) = classify_gate_failure(log, &[], false);
            assert_eq!(got, *want, "case {label}");
        }
    }
}
