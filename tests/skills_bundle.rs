#[path = "common/passage.rs"]
mod passage;

use factory::skills::{
    self, FILES, LINK_DIRS, LOCK, Lock, Manifest, bundle_hash, check_lock, relock, tag_state,
};
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use passage::assert_unique_passage;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn walk(base: &Path, dir: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(base, &path, out);
        } else {
            let rel = path.strip_prefix(base).unwrap();
            let parts: Vec<_> = rel.iter().map(|p| p.to_string_lossy()).collect();
            out.insert(parts.join("/"));
        }
    }
}

#[test]
fn every_file_under_skills_is_in_the_bundle_byte_for_byte() {
    let skills = root().join("skills");
    let mut on_disk = BTreeSet::new();
    walk(&skills, &skills, &mut on_disk);
    // They describe the source folder, not the bundle.
    on_disk.remove("README.md");
    on_disk.remove("bundle.lock");

    let bundled: BTreeSet<String> = FILES.iter().map(|(p, _)| p.to_string()).collect();
    let missing: Vec<_> = on_disk.difference(&bundled).collect();
    assert!(
        missing.is_empty(),
        "on disk, not in the bundle: {missing:?}"
    );
    let gone: Vec<_> = bundled.difference(&on_disk).collect();
    assert!(gone.is_empty(), "in the bundle, not on disk: {gone:?}");

    for (path, content) in FILES {
        let bytes = fs::read(skills.join(path)).unwrap();
        assert!(bytes == content.as_bytes(), "{path} differs from its entry");
    }
}

#[test]
fn this_repos_claude_skills_link_into_the_source() {
    for dir in [".claude/skills", ".agents/skills"] {
        for name in LINK_DIRS {
            let link = root().join(dir).join(name);
            let target = fs::read_link(&link).unwrap_or_else(|e| panic!("{dir}/{name}: {e}"));
            assert_eq!(target, Path::new("../../skills").join(name), "{dir}/{name}");
            let file = if name == "_shared" {
                "models.md"
            } else {
                "SKILL.md"
            };
            assert!(
                link.join(file).is_file(),
                "{dir}/{name}/{file} does not resolve"
            );
        }
    }
}

fn numbered_decisions(rel: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.contains("DEC-"))
        .map(|(i, line)| format!("{rel}:{}: {line}", i + 1))
        .collect()
}

// Decisions are cited by their slug; the old numbered anchors are lowercase `dec-n`.
#[test]
fn no_skill_or_asset_asks_for_a_numbered_decision() {
    let cited = format!("a\nsee {}-1\n", "DEC");
    assert_eq!(numbered_decisions("x.md", &cited).len(), 1);
    let mut hits = Vec::new();
    for tree in ["skills", "assets"] {
        let base = root().join(tree);
        let mut files = BTreeSet::new();
        walk(&base, &base, &mut files);
        for rel in files {
            let Ok(text) = fs::read_to_string(base.join(&rel)) else {
                continue;
            };
            hits.extend(numbered_decisions(&format!("{tree}/{rel}"), &text));
        }
    }
    assert!(
        hits.is_empty(),
        "cite docs/decisions.md#{{slug}}:\n{}",
        hits.join("\n")
    );
}

// `models.md` names roles, never a machine's setup.
#[test]
fn models_md_holds_no_invocation_and_the_skills_call_review_second() {
    let read = |p: &str| fs::read_to_string(root().join("skills").join(p)).unwrap();
    let models = read("_shared/models.md");
    for bad in [
        "```bash",
        "grok-",
        "gpt-",
        "gemini-",
        "~/.local/bin",
        "--trust",
        "cursor-agent -p",
    ] {
        assert!(!models.contains(bad), "{bad:?} in models.md");
    }
    for (skill, call) in [
        (
            "polish/SKILL.md",
            "run `factory review second --diff <base-branch>` yourself",
        ),
        ("prd/SKILL.md", "factory review second"),
    ] {
        assert_unique_passage(skill, &read(skill), call);
    }
    let mut files = BTreeSet::new();
    let skills = root().join("skills");
    walk(&skills, &skills, &mut files);
    for f in files {
        let text = fs::read_to_string(skills.join(&f)).unwrap_or_default();
        assert!(!text.contains("\"A diff\" invocation"), "{f}");
    }
}

#[test]
fn skills_are_harness_neutral_and_distinguish_disabled_review() {
    let read = |p: &str| fs::read_to_string(root().join("skills").join(p)).unwrap();
    for (skill, needles) in [
        (
            "_shared/models.md",
            [
                "using `[review]` in `~/.config/factory/config.toml` (configured via `factory setup`)",
                "An explicitly disabled second opinion (`disabled:`) skips the fallback",
                "Second opinion unavailable or unreviewed → a fresh subagent on the `judgment` model with **no inherited context**",
            ],
        ),
        (
            "polish/SKILL.md",
            [
                "the cross-vendor provider configured in `[review]` (`factory setup review`)",
                "`skipped (disabled in config)` means the owner opted out in `[review]`",
                "`2` with `disabled:` means the owner opted out: say so, and no fallback is owed. `2` with `unreviewed:` (the auth is gone, the model is missing, or no pass returned text) means the fallback below starts now",
            ],
        ),
        (
            "prd/SKILL.md",
            [
                "its provider set by `[review]` (`factory setup review`)",
                "Exit 2 with `disabled:` means the owner opted out: say the second opinion was disabled and skip the fallback",
                "Exit 2 with `unreviewed:` means it could not run: give the same instruction to a fresh local subagent",
            ],
        ),
    ] {
        let text = read(skill);
        for needle in needles {
            assert_unique_passage(skill, &text, needle);
        }
    }
    for skill in ["_shared/models.md", "polish/SKILL.md"] {
        let text = read(skill);
        for bad in [
            "Cursor CLI, unconditionally",
            "Cursor CLI is the cross-vendor path",
            "a fresh Claude agent",
        ] {
            assert!(!text.contains(bad), "{bad:?} in {skill}");
        }
    }
}

#[test]
fn polish_collect_starts_from_the_collected_file_with_the_last_resort_beside_it() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    for keep in [
        "factory review collect",
        "factory leaks --base",
        "**`factory review second --diff <base-branch>`**",
    ] {
        assert_unique_passage("polish §1", &collect, keep);
    }
}

#[test]
fn polish_fixers_run_one_after_another_with_no_lane_rule() {
    let fix = section("polish/SKILL.md", "## 5. Fix", "## 6.");
    let lower = fix.to_lowercase();
    for bad in ["lane", "sibling"] {
        assert!(!lower.contains(bad), "{bad:?} in polish §5:\n{fix}");
    }
    for keep in ["factory docs log add", "factory docs gate"] {
        assert_unique_passage("polish §5", &fix, keep);
    }
}

#[test]
fn gate_inner_loop_formats_in_write_mode_and_runs_tests_quiet() {
    let round = section("gate/SKILL.md", "**Round 3", "## 4.");
    for keep in [
        "**It runs the formatter in write mode",
        "check mode",
        "`cargo test -q`",
    ] {
        assert_unique_passage("gate round 3", &round, keep);
    }
    assert!(!round.contains("same string"), "gate round 3:\n{round}");

    let stacks = fs::read_to_string(root().join("skills/gate/references/stacks.md")).unwrap();
    let rows: Vec<&str> = stacks
        .lines()
        .filter(|l| l.starts_with("| format |"))
        .collect();
    assert!(rows.len() >= 6, "{rows:?}");
    for row in rows {
        let forms = row.split('|').nth(2).unwrap();
        assert!(forms.contains("` / `"), "one format form only: {row}");
    }
}

/// One `OnceLock` so a `FACTORY_BUNDLE_WRITE` rewrite happens once and no reader races it.
fn lock() -> &'static Result<Lock, String> {
    static LOCKED: OnceLock<Result<Lock, String>> = OnceLock::new();
    LOCKED.get_or_init(|| {
        let path = root().join(LOCK);
        let old = match fs::read_to_string(&path) {
            Ok(text) => Some(Lock::parse(&text)?),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(format!("read {LOCK}: {e}")),
        };
        let (version, hash) = (env!("CARGO_PKG_VERSION"), bundle_hash());
        if std::env::var_os("FACTORY_BUNDLE_WRITE").is_some() {
            let new = relock(old.as_ref(), version, &hash, || tag_state(&root(), version))?;
            fs::write(&path, new.text()).map_err(|e| format!("write {LOCK}: {e}"))?;
            return Ok(new);
        }
        let old = old.ok_or(format!("no {LOCK}: run FACTORY_BUNDLE_WRITE=1 cargo test"))?;
        check_lock(&old, version, &hash)?;
        Ok(old)
    })
}

// A skill edit cannot ship under the old version.
#[test]
fn bundle_lock_matches() {
    if let Err(e) = lock() {
        panic!("{e}");
    }
}

#[test]
fn the_lock_records_what_a_manifest_carries() {
    let lock = lock().as_ref().unwrap_or_else(|e| panic!("{e}"));
    let repo = tempfile::tempdir().unwrap();
    let ok = Command::new("git")
        .args(["init", "-q"])
        .current_dir(repo.path())
        .status()
        .unwrap();
    assert!(ok.success());
    skills::render(repo.path()).unwrap();
    let text = fs::read_to_string(repo.path().join(skills::MANIFEST)).unwrap();
    let manifest: Manifest = toml::from_str(&text).unwrap();
    assert_eq!(manifest.bundle, lock.sha256);
    assert_eq!(manifest.version, lock.version);
}

#[test]
fn the_prd_skill_offers_the_build_and_drops_the_clear_advice() {
    let text = fs::read_to_string(root().join("skills/prd/SKILL.md")).unwrap();
    for needle in [
        "Build it now (Recommended)",
        "**Slice only** /",
        "/ **Stop here**.",
        "invoke `/deliver NNN` yourself, in this session",
    ] {
        assert_unique_passage("prd/SKILL.md", &text, needle);
    }
    assert!(!text.contains("Say the `/clear` part"));
    assert!(!text.contains("Skill tool"));
}

#[test]
fn the_slice_skill_skips_the_write_question_only_for_deliver() {
    let text = fs::read_to_string(root().join("skills/slice/SKILL.md")).unwrap();
    for needle in [
        "Write these? [Y/n]",
        "`NNN from /deliver`",
        "**From `/deliver`** → print the board without the `Write these?` line",
        "**Typed by the owner** → ask",
    ] {
        assert_unique_passage("slice/SKILL.md", &text, needle);
    }
    assert!(!text.contains("/factory-deliver"));
}

#[test]
fn every_doctor_step_links_the_stale_tooling_rule() {
    let read = |p: &str| fs::read_to_string(root().join("skills").join(p)).unwrap();
    for skill in ["prd", "slice", "deliver", "lanes"] {
        let text = read(&format!("{skill}/SKILL.md"));
        assert_unique_passage(
            &format!("{skill}/SKILL.md"),
            &text,
            "(../_shared/stale-tooling.md)",
        );
    }
    let rule = read("_shared/stale-tooling.md");
    for needle in [
        "**Any `hand-edited:` line** → ask first",
        "**`ahead (…) → <hint>`**",
        "**`behind`, `differs` or `missing`**, no hand edit → `factory skills update`",
        "**`source checkout`**",
    ] {
        assert_unique_passage("_shared/stale-tooling.md", &rule, needle);
    }
}

#[test]
fn gate_skill_carries_ci_economics_guidance() {
    let ci = fs::read_to_string(root().join("skills/gate/references/ci.md")).unwrap();
    for needle in [
        "what cloud CI proves that the local gate did not",
        "if: github.event.pull_request.draft == false",
        "types: [opened, reopened, synchronize, ready_for_review]",
        "Duplicate `push: [main]` runs after a PR-gated merge",
        "`concurrency: { group: ..., cancel-in-progress: true }`",
        "add `paths-ignore: ['docs/**', '**.md']`",
        "Never on the workflow behind a required check",
        "Marking the PR ready for review (`ready_for_review`) is what triggers the check without needing commit tags.",
        "No dependency or build caches",
        "Local parallelism hardcoded on 2-vCPU runners",
        "`coverage: xdebug` without `--coverage`",
        "Heavy local-only tiers or daily cron jobs on metered minutes",
        "PR CI runs the fast clean-room core",
    ] {
        assert_unique_passage("gate/references/ci.md", &ci, needle);
    }
    assert!(
        !ci.contains("[skip ci]"),
        "gate/references/ci.md must not mention [skip ci]"
    );
    let round = section("gate/SKILL.md", "**Round 1", "**Round 2");
    for needle in [
        "[references/ci.md](references/ci.md)",
        "draft-silent clean-room CI plus the full local gate",
    ] {
        assert_unique_passage("gate round 1", &round, needle);
    }
    let audit = section("gate/SKILL.md", "## 5.", "## 6.");
    assert_unique_passage(
        "gate audit",
        &audit,
        "checklist against `.github/workflows/*.yml`",
    );
    let declare = section("gate/SKILL.md", "## 6.", "## Report");
    assert_unique_passage(
        "gate declare",
        &declare,
        "per [references/ci.md](references/ci.md)",
    );
}

fn section(rel: &str, heading: &str, next: &str) -> String {
    let text = fs::read_to_string(root().join("skills").join(rel)).unwrap();
    let start = text.find(heading).unwrap_or_else(|| panic!("{heading}"));
    let end = start + text[start..].find(next).unwrap_or_else(|| panic!("{next}"));
    text[start..end].to_string()
}

#[test]
fn polish_security_pass_reviews_the_base_range() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    let security = collect
        .split("\n\n")
        .find(|p| p.contains("**Then `security-review`"))
        .expect("the security paragraph");
    for keep in [
        "`git diff <base>...HEAD`",
        "not to take its range from the built-in skill",
        "names the range it reviewed",
        "reviewed nothing",
    ] {
        assert_unique_passage("polish §1 security paragraph", security, keep);
    }
}

#[test]
fn polish_starts_ux_first_and_holds_tests() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    let first = collect.find("**Start `/ux` first").expect("ux first");
    let local = collect.find("**Local review first**").expect("local");
    assert!(first < local, "the UX start comes after the local review");
    let fix = section("polish/SKILL.md", "## 5. Fix", "## 6.");
    assert_unique_passage("polish §5", &fix, "Fixes start after the UX pass returns");
}

#[test]
fn polish_lists_five_settled_sources() {
    let verify = section("polish/SKILL.md", "## 2.", "## 3.");
    for source in [
        "`OPEN-n`",
        "`docs/decisions.md`",
        "slice task text",
        "earlier AD",
        "Non-goals",
    ] {
        assert_unique_passage("polish §2", &verify, source);
    }
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    for keep in [
        "add `--feature <NNN>`, so every pass prompt carries what is settled",
        "--since <commit>",
        "git log -1 --format=%H -G '^reviewed' -- docs/features/<NNN>-*/state.toml",
        "A finding that contradicts an entry names it",
    ] {
        assert_unique_passage("polish §1", &collect, keep);
    }
}

#[test]
fn autonomy_has_the_overturn_and_safe_contract_rows() {
    let builder = factory::pack::builder_autonomy();
    let overturn = builder
        .lines()
        .find(|l| l.contains("may overturn an earlier `AD`"))
        .expect("the overturn rule reaches builders");
    assert_unique_passage("the overturn rule", overturn, "**Supersedes:** AD-n");

    let full = factory::pack::autonomy();
    let start = full.find("## Mapping").expect("mapping");
    let end = start + full[start..].find("\n## ").expect("after mapping");
    let mapping = &full[start..end];
    let row = mapping
        .lines()
        .find(|l| l.contains("changes a contract while today's behavior is safe"))
        .expect("the safe-contract row sits in the Mapping");
    assert_unique_passage("the safe-contract row", row, "`factory docs idea add`");
    assert_unique_passage("the safe-contract row", row, "never blocks");
}

#[test]
fn polish_closeout_keeps_the_summary_current() {
    let closeout = section("polish/SKILL.md", "## 9. Close out", "## Report");
    assert_unique_passage(
        "polish §9",
        &closeout,
        "the PRD's `summary` frontmatter, kept current: what landed and what remains. No PR number goes in it",
    );
    let text = fs::read_to_string(root().join("skills/polish/SKILL.md")).unwrap();
    assert!(!text.contains("the index **Notes** cell"), "{closeout}");
}

#[test]
fn polish_skips_ux_on_an_api_only_change() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    let paragraph = |start: &str| {
        collect
            .split("\n\n")
            .find(|p| p.starts_with(start))
            .unwrap_or_else(|| panic!("{start}"))
            .to_string()
    };
    assert_unique_passage(
        "polish §1 override rules",
        &paragraph("Two rules override the table."),
        "except a change whose only user surface is an API",
    );
    let skip = paragraph("Skip it when nothing user-visible changed");
    for keep in [
        "When the only user surface is an API",
        "skip `/ux` too, say so",
        "the QA plan's Human row",
    ] {
        assert_unique_passage("polish §1 UX skip", &skip, keep);
    }
}

fn precondition(n: &str) -> String {
    let pre = section("prune/SKILL.md", "## Preconditions", "## Full Mode");
    pre.lines()
        .find(|l| l.starts_with(&format!("{n}. ")))
        .unwrap_or_else(|| panic!("precondition {n}"))
        .to_string()
}

#[test]
fn prune_counts_polish_own_edits_as_under_review() {
    let first = precondition("1");
    for keep in [
        "When polish invokes prune, attended or not",
        "slice docs, `docs/ideas/` files and the feature's log",
    ] {
        assert_unique_passage("prune precondition 1", &first, keep);
    }
    assert!(!first.contains("Inside a `factory` run"), "{first}");
}

#[test]
fn prune_lets_a_cited_name_go() {
    let fifth = precondition("5");
    for keep in [
        "A name cited only in frozen records does not bind: rename or merge freely",
        "old → new in the commit body, or in your report inside a `factory` run",
    ] {
        assert_unique_passage("prune precondition 5", &fifth, keep);
    }
    assert!(!fifth.contains("Prefer keeping the name"), "{fifth}");
}

#[test]
fn prune_pr_mode_reuses_the_polish_gate() {
    let pr = section("prune/SKILL.md", "## PR Mode Workflow", "## Final Report");
    for keep in [
        "**When the scoped tests are most of the suite**, the branch is really full mode",
        "full mode's coverage baseline",
        "**When polish invokes prune right after a green gate**, with no code or test change since",
        "that gate result replaces the 3 repeat runs: cite it in the report",
    ] {
        assert_unique_passage("prune PR mode", &pr, keep);
    }
}

#[test]
fn prove_takes_its_expected_result_from_the_spec() {
    let design = section("slice/SKILL.md", "## 2.", "## 3.");
    let prove = design
        .lines()
        .find(|l| l.starts_with("- **Every slice ends in two tasks.**"))
        .expect("the Prove bullet");
    assert_unique_passage(
        "slice §2 Prove",
        prove,
        "comes from the PRD, the spec or the input file, never from what the command printed",
    );
}

#[test]
fn slices_that_write_one_file_are_linked() {
    let design = section("slice/SKILL.md", "## 2.", "## 3.");
    for needle in [
        "**Two slices whose tasks write the same file are one slice, or the later depends on the earlier.**",
        "Reading the same file does not link them.",
    ] {
        assert_unique_passage("slice §2", &design, needle);
    }
}

#[test]
fn slice_asks_for_a_passage_that_occurs_once() {
    let write = section("slice/SKILL.md", "## 4.", "## 5.");
    assert_unique_passage(
        "slice §4",
        &write,
        "**A skill-text Acceptance asserts that the passage it quotes occurs exactly once**",
    );
}

#[test]
fn every_skill_that_fills_a_date_names_utc() {
    for skill in ["deliver", "polish", "harvest", "prd", "ux", "prune"] {
        let rel = format!("{skill}/SKILL.md");
        let text = fs::read_to_string(root().join("skills").join(&rel)).unwrap();
        assert_unique_passage(&rel, &text, "the UTC date, `date -u +%F`");
    }
}

#[test]
fn guard_loosening_acceptance_lines_occur_once_in_prd_and_slice_skills() {
    let prd = fs::read_to_string(root().join("skills/prd/SKILL.md")).unwrap();
    assert_unique_passage(
        "prd/SKILL.md",
        &prd,
        "Any FR that loosens a guard (a hook, a deny rule, a validator) carries the acceptance line: everything the old guard denied that this FR does not mean to allow stays denied, proven by replaying a regression corpus.",
    );
    let slice = fs::read_to_string(root().join("skills/slice/SKILL.md")).unwrap();
    assert_unique_passage(
        "slice/SKILL.md",
        &slice,
        "When a PRD FR loosens a guard, carry its regression-corpus replay into the Prove task.",
    );
}

#[test]
fn checkpoint_contract_allows_clean_tree_gate_log_citation() {
    let text = fs::read_to_string(root().join("assets/contract-checkpoint.md")).unwrap();
    assert_unique_passage(
        "contract-checkpoint Prove",
        &text,
        "you may cite that test from the **full** gate log file named in `# Gate transcript`'s header comment — not only the 200-line tail in the pack",
    );
}

#[test]
fn slice_skill_carries_ui_prove_rules() {
    let text = fs::read_to_string(root().join("skills/slice/SKILL.md")).unwrap();
    assert_unique_passage(
        "slice/SKILL.md narrow form",
        &text,
        "Each form a slice adds gets one empty submit and one narrow-screen drive (375px).",
    );
    assert_unique_passage(
        "slice/SKILL.md option seed",
        &text,
        "A Prove row that picks between options seeds a state where the options give different results.",
    );
}

#[test]
fn deliver_skill_reminds_to_strip_squash_merge_skip_ci() {
    let text = fs::read_to_string(root().join("skills/deliver/SKILL.md")).unwrap();
    assert!(
        !text.contains("[skip ci]"),
        "deliver/SKILL.md must not mention [skip ci]"
    );
    assert!(
        !text.contains("skip-CI"),
        "deliver/SKILL.md must not mention skip-CI"
    );
    assert_unique_passage(
        "deliver/SKILL.md draft-silent local CI",
        &text,
        "With `ci` `\"local\"`, add that remote CI watch was skipped and draft-silent PR workflows (`if: github.event.pull_request.draft == false`) keep draft pushes quiet without commit tags.",
    );
}

#[test]
fn prd_and_slice_skills_wire_authorized_tests_frontmatter() {
    let prd = fs::read_to_string(root().join("skills/prd/SKILL.md")).unwrap();
    assert_unique_passage(
        "prd/SKILL.md authorized_tests frontmatter",
        &prd,
        "list their exact `path` or `path::test_name` entries in `authorized_tests: [...]` so `testguard` allows those planned updates.",
    );
    assert_unique_passage(
        "prd/SKILL.md recon authorized_tests",
        &prd,
        "record their exact `path` or `path::test_name` entries for frontmatter `authorized_tests`.",
    );
    let slice = fs::read_to_string(root().join("skills/slice/SKILL.md")).unwrap();
    assert_unique_passage(
        "slice/SKILL.md recon authorized_tests",
        &slice,
        "any unlisted pre-existing test file or function a slice's FR legitimately changes must be added to the PRD's frontmatter `authorized_tests` before the run starts",
    );
}

#[test]
fn harvest_upstream_post_names_the_hash_flag() {
    let text = fs::read_to_string(root().join("skills/harvest/SKILL.md")).unwrap();
    assert_unique_passage(
        "harvest/SKILL.md",
        &text,
        "factory upstream post <draft> --hash <hash>",
    );
    assert!(
        !text.contains("Neither the check nor `--done` sees a home"),
        "stale no-trailing-slash caveat must be gone"
    );
}

#[test]
fn reflect_skill_carries_guardrails_scopes_hierarchy_and_utc_date() {
    let text = fs::read_to_string(root().join("skills/reflect/SKILL.md")).unwrap();
    for needle in [
        "../_shared/models.md",
        "../_shared/stale-tooling.md",
        "the UTC date, `date -u +%F`",
        "factory learn --json",
        "factory learn propose",
        "factory learn close",
        "factory upstream post <draft> --hash <hash>",
        "1. **Deterministic guardrail**",
        "4. **Prose rule (dead last)**",
        "**Scope A (`project`)**",
        "**Scope B (`conventions`)**",
        "**Scope C (`factory`)**",
    ] {
        assert_unique_passage("reflect/SKILL.md", &text, needle);
    }
}

#[test]
fn formal_playbook_is_shared_and_referenced_across_lifecycle_skills() {
    let read = |p: &str| fs::read_to_string(root().join("skills").join(p)).unwrap();
    let formal = read("_shared/formal.md");
    for needle in [
        "It is **not** a top-level skill",
        "Creating a new protocol or math spec is attended work.",
        "Prove it goes red — and prove it is not vacuous.",
        "Close the spec-vs-code drift loop.",
    ] {
        assert_unique_passage("_shared/formal.md", &formal, needle);
    }
    for (skill, needle) in [
        ("prd/SKILL.md", "../_shared/formal.md"),
        ("slice/SKILL.md", "../_shared/formal.md"),
        ("gate/SKILL.md", "../_shared/formal.md"),
        ("gate/references/tiers.md", "../../_shared/formal.md"),
        ("polish/SKILL.md", "../_shared/formal.md"),
        ("harvest/SKILL.md", "../_shared/formal.md"),
        ("reflect/SKILL.md", "../_shared/formal.md"),
    ] {
        assert_unique_passage(skill, &read(skill), needle);
    }
}

#[test]
fn polish_skill_runs_the_gate_with_run_full() {
    let text = fs::read_to_string(root().join("skills/polish/SKILL.md")).unwrap();
    assert_unique_passage("polish/SKILL.md", &text, "factory docs gate --run --full");
    assert!(
        !text.contains("factory docs gate --full"),
        "polish/SKILL.md must not keep the print-only `factory docs gate --full`"
    );
    let fix = section("polish/SKILL.md", "## 5. Fix", "## 6.");
    assert_unique_passage("polish §5", &fix, "Its exit code is the verdict.");
    assert!(
        !fix.contains("prints it"),
        "polish §5 must not say the gate command prints it"
    );
    assert_unique_passage("polish §5", &fix, "when it says `no gate declared`");
    assert!(
        !fix.contains("when it exits 1"),
        "polish §5 must not read a red gate's exit 1 as no gate"
    );
}

#[test]
fn polish_skill_waits_for_every_reviewer_and_notes_headless_turn() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    assert_unique_passage("polish §1", &collect, "ending your turn ends the session");
    assert_unique_passage("polish §1", &collect, "Wait for every reviewer you started");
}

#[test]
fn polish_contract_treats_missing_status_or_retro_as_dead() {
    let text = fs::read_to_string(root().join("assets/contract-polish.md")).unwrap();
    assert_unique_passage(
        "assets/contract-polish.md",
        &text,
        "counts as a dead worker",
    );
    assert_unique_passage(
        "assets/contract-polish.md",
        &text,
        "a return without the `STATUS:` block, or `STATUS: done` without `retro.md`, counts as a dead worker",
    );
    let retro = text
        .lines()
        .find(|l| l.starts_with("RETRO:"))
        .expect("RETRO line in return block");
    assert!(
        retro.contains("not written") && retro.contains("blocked"),
        "RETRO line must restrict `not written` to `blocked`: {retro}"
    );
}

#[test]
fn negative_checks_carry_a_positive_twin() {
    let passage = "A check that something is absent (a selector matches nothing, a count is 0, a line is missing) runs its positive twin in the same script: the same selector, run as the role or state that should see it, matches at least once. A negative check with no twin is vacuous and does not count as evidence.";
    let template =
        fs::read_to_string(root().join("skills/harness/references/skill-template.md")).unwrap();
    assert_unique_passage("harness skill-template proof standards", &template, passage);
    let checkpoint = fs::read_to_string(root().join("assets/contract-checkpoint.md")).unwrap();
    assert_unique_passage("assets/contract-checkpoint.md", &checkpoint, passage);
}

#[test]
fn acceptance_lines_name_a_red_if_the_builder_runs() {
    let slice = fs::read_to_string(root().join("skills/slice/SKILL.md")).unwrap();
    assert_unique_passage(
        "skills/slice/SKILL.md",
        &slice,
        "Under each build task's Acceptance (code or skill text; not the scaffold's Verify and Prove tasks), write `red if: <the smallest one-line change to the code under test that breaks the behavior>`. For a skill-text Acceptance, `red if:` is deleting the quoted passage.",
    );
    let scaffold = fs::read_to_string(root().join("assets/docs/slice.scaffold.md")).unwrap();
    assert_unique_passage("assets/docs/slice.scaffold.md", &scaffold, "red if:");
    assert_unique_passage(
        "assets/docs/slice.scaffold.md",
        &scaffold,
        "red if: _(the smallest one-line change to the code under test that breaks the behavior)_",
    );
    let contract = fs::read_to_string(root().join("assets/contract-slice.md")).unwrap();
    let bullet = "- Red check: for each `red if:`, apply the change, run only the named test, see it red, revert, see it green. Revert by editing that one change back, never with `git checkout`, `git restore` or `git stash`: the slice's work is uncommitted and goes with it. Green counts only when the run reports the named test passed, not zero tests matched. Progress lists each as `red if: <test> — red, reverted`. A test that stays green under its mutation is fixed before the slice is done. Mutation runs are not inner-loop runs: they do not count toward the inner loop's runs or reds, its three-attempts rule, or the `INNER:` line.";
    assert_unique_passage("assets/contract-slice.md", &contract, bullet);
    assert_unique_passage("assets/contract-slice.md", &contract, "not inner-loop runs");
}

#[test]
fn widths_are_written_with_px() {
    let passage = "Write viewport widths as `375px` so the checkpoint requires a capture for each named width.";
    let prd = fs::read_to_string(root().join("skills/prd/SKILL.md")).unwrap();
    assert_unique_passage("skills/prd/SKILL.md", &prd, passage);
    let scaffold = fs::read_to_string(root().join("assets/docs/prd.scaffold.md")).unwrap();
    assert_unique_passage("assets/docs/prd.scaffold.md", &scaffold, passage);
}

#[test]
fn polish_names_the_two_hazards_while_ux_drives() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    for needle in [
        "writes the database the driven app reads (a test run that uses it, a migration, a seeder)",
        "edits a file the running build or the harness's freshness check reads (the frontend sources a bundle is built from)",
        "A briefed reviewer (the local review, the security pass) may confirm a claim with a test run that touches no database the drive uses.",
        "When that is unclear, the safe reading is that it does.",
        "Put both hazards in the local review's and the security pass's prompts",
        "in the same batch",
    ] {
        assert_unique_passage("polish §1", &collect, needle);
    }
    assert!(
        !collect.contains("Run no test and no fix in that checkout until the UX pass returns"),
        "polish §1 must drop the blanket test/fix ban"
    );
    assert!(
        !collect.contains("in the order below"),
        "polish §1 must drop \"in the order below\""
    );
}

#[test]
fn polish_waits_for_ux_in_one_foreground_batch() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    for needle in [
        "In one message, start each reviewer that applies as a foreground call: an Agent subagent whose task is to run `/ux`, the security subagent, and the local review (`code-review`).",
        "Run it inside an Agent subagent rather than via a Skill call, because a Skill call runs `/ux` inline on the main thread",
        "when a collect that is still running ends up owing them, they run as a second foreground batch after the first one returns.",
        "background work gets at most a 10-minute grace, then it is stopped",
        "nothing polls, sleeps or reads a subagent transcript.",
        "The batch starts after the plan is known",
        "They run side by side, and the turn resumes when the last one returns",
        "those fallback subagents join the batch",
        "read the file when it exits; the review batch below starts then.",
    ] {
        assert_unique_passage("polish §1", &collect, needle);
    }
    assert!(
        !collect.contains("the local review can run meanwhile"),
        "polish §1 must not start the local review before the batch"
    );
}

#[test]
fn ux_cites_checkpoint_files_only_for_checks_they_answer() {
    let drive = section("ux/SKILL.md", "### 3.", "### 4.");
    for needle in [
        "A checkpoint file stands in for a fresh capture of a state only for the checks its content answers: a screenshot answers layout, overflow and whether the state exists; an ARIA snapshot answers accessible names and colour-only state.",
        "Every other check on that state runs live: contrast from computed colours, measured widths, tab order, focus.",
        "it exists under `$FACTORY_EVIDENCE` (when it is not on disk — an attended polish or a later run — drive everything)",
        "`git log` shows no commit after that checkpoint's `docs(NNN): checkpoint n` commit touching the files that render the surface",
        "the checkpoint commit itself touches none of them, since it carries fixes made after its captures",
        "`git status` shows none of them changed, since a polish fix is not committed yet",
        "Before driving, read the checkpoint files the slices' Progress lines name.",
        "States no file shows are driven and captured as usual.",
    ] {
        assert_unique_passage("ux §3", &drive, needle);
    }
}

#[test]
fn polish_redrives_flagged_states_before_the_gate() {
    let fix = section("polish/SKILL.md", "## 5. Fix", "## 6.");
    let subagent = "When a fix lands for a state `/ux` flagged, start a fresh foreground Agent subagent that runs `/ux` on exactly those states.";
    for needle in [
        subagent,
        "Its brief carries the first pass's findings for those states, their capture paths, and the fix's diff.",
        "The result checks that Fix item; it does not open a new collector.",
        "If a flagged state is still broken, or the fix broke it a new way, fix it again inside the same Fix item; any other finding is parked (§6).",
        "When no UX fix lands, there is no re-drive.",
    ] {
        assert_unique_passage("polish §5", &fix, needle);
    }
    let redrive = fix.find(subagent).expect("re-drive passage");
    let gate = fix
        .find("factory docs gate --run --full")
        .expect("gate command");
    assert!(redrive < gate, "UX re-drive must come before the gate run");
}

#[test]
fn polish_fallback_brief_forbids_test_runs() {
    let collect = section("polish/SKILL.md", "## 1.", "## 2.");
    assert_unique_passage(
        "polish §1",
        &collect,
        "Read-only: no git switch, checkout, stash, or test runs (a UX drive may own the database).",
    );
    assert!(
        !collect.contains("Read-only: no git switch, checkout or stash."),
        "polish §1 fallback brief must forbid test runs"
    );
}
