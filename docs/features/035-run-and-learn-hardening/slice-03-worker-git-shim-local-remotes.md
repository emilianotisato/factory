# Slice 03 — Worker git shim local-path remote allowance

**Source**: [`prd.md`](prd.md) → §2, §7 FR-5. **Depends on**: — (independent of slices 01 and 02; touches only `src/worker.rs` and `tests/worker.rs`)
**Created**: 2026-12-01

**Progress**: Built `ensure_shims(run_dir, repo)` + `forbidden_push_paths` + POSIX `/bin/sh` `GIT_SHIM` in `src/worker.rs` (bakes canonical repo root, `git-common-dir`, and local remote URLs/pushurls into the shim; allows local/`file://` pushes outside forbidden paths and shared `git-common-dir`; refuses `gh`, `git send-pack`, `-c`/`--config-env` pushes, repo `insteadOf`/`pushInsteadOf` raw-path rewrites, `remotes.<group>` collisions, non-git/non-existent dirs, network URLs/pushurls, `remote.pushDefault` network remotes, and own repo/`.git`/lane worktree/own `origin.git` with exit 126) and updated `tests/worker.rs::universal_path_shims_block_gh_and_git_push_including_pushurl_while_passing_normal_git` plus added unit tests in `src/worker.rs`. Inner loop: 1 run, 0 red, 0.5 min (`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q --lib` 545/545 + `cargo test -q --test worker --no-run` + `the_stream_outlives_the_driver` 1/1; per BLOCK-1 resolution, the 6 `factory run` tests in `tests/worker.rs` hit the parent worker's pre-slice-03 `git` shim during closeout and run at the checkpoint gate outside the worker shim). Deliberate reds verified in `src/worker.rs`:
- `git_shim_allows_external_local_pushes_and_blocks_regression_corpus` (removing `is_forbidden "$_dcr"` check): failed on `lane worktree dot push` with `left: Some(0), right: Some(126)`.
- `git_shim_allows_external_local_pushes_and_blocks_regression_corpus` (moving `remote.pushDefault` below `branch.$cur.remote`): failed on `remote.pushDefault network` with `left: Some(0), right: Some(126)`.
- `git_shim_allows_external_local_pushes_and_blocks_regression_corpus` (removing `[ "$has_inline_cfg" = 0 ] || deny`): failed on `-c insteadOf push` with `left: Some(0), right: Some(126)`.
- `git_shim_allows_external_local_pushes_and_blocks_regression_corpus` (disabling repo-config `insteadOf` check): failed on `repo insteadOf raw` with `left: Some(0), right: Some(126)`.
- `universal_path_shims_block_gh_and_git_push_including_pushurl_while_passing_normal_git`: Prove row FR-5 left for checkpoint outside the worker shim; shares the exact `GIT_SHIM` logic whose four deliberate reds above fail with exit 0 instead of 126 when each guard is removed.
- Checkpoint cp-1: cp-1/FR-5/transcript.txt.

**Slice**: After this slice, the worker `PATH` `git` shim allows `git push` to local filesystem or `file://` temporary bare repos strictly outside the run's own repo, shared `git-common-dir` (including lane worktrees), and own remotes, while continuing to refuse all network pushes, `-c`/`--config-env` push overrides, `insteadOf`-rewritten raw paths, own-repo/lane pushes, `git send-pack`, and `gh` with exit 126. Leaves `testguard`, `learn/`, and `ci = local` to Slices 01 and 02.

**Highest risk: task 1.** This loosens a security/isolation guard in POSIX `/bin/sh` (`GIT_SHIM` in `src/worker.rs`). Every edge case (argument parsing, `-c`/`--config-env`, `insteadOf` on raw paths, `remote.pushDefault` precedence, lane worktree `.git` pointing into the shared `git-common-dir`, `CDPATH` pollution, symlinks) must fail closed with exit 126.

## Current code / environment

- **Current shim**: `src/worker.rs:165-223` (`GIT_VALUE_OPTS`, `GIT_SHIM`, `ensure_shims(run_dir)`). Currently exits 126 on any `push|send-pack`. `ensure_shims` has a single caller at `src/worker.rs:519` where `run.state().repo` is already available at `:526`.
- **Lane worktrees share `git-common-dir`**: `src/lanes.rs:197,257` puts lane worktrees under `data/lanes/<key>/lane-N`, outside the main checkout directory, with a `.git` file pointing into the main repo's `git-common-dir`. Checking only the destination's directory path misses `git push . HEAD:refs/heads/x` from a lane — the shim must ALSO check the destination's `rev-parse --path-format=absolute --git-common-dir`.
- **Git's real push-remote precedence**: `branch.<cur>.pushRemote` → `remote.pushDefault` → `branch.<cur>.remote` → `origin` (`remote.pushDefault` overrides `branch.<cur>.remote` for all branches).
- **Pre-existing test authorized in PRD frontmatter**: `tests/worker.rs::universal_path_shims_block_gh_and_git_push_including_pushurl_while_passing_normal_git` (`:602-730`) currently sets `remote.origin.pushurl` to a temp bare repo `bare` outside `fx.path()` and asserts exit 126. Under FR-5, pushing to a temp bare repo outside the run's repo succeeds, while pushing to a network `pushurl` or to the run's own repo/origin bare repo stays refused with exit 126.
- **Portability trap**: Never use bare `(cd "$dir" && pwd -P)` — if `CDPATH` is set, `cd` prints the resolved directory and pollutes stdout. Always use `(CDPATH= cd -P -- "$dir" 2>/dev/null && pwd -P)`.

## Tasks

### 1. Allow safe local-path `git push` targets in `ensure_shims` / `GIT_SHIM` — high — blocked by: —
**Source**: §7 FR-5: "Pass the run's repo path into `ensure_shims(run_dir: &Path, repo: &Path)`. Bake the run's forbidden local destinations directly into the generated `git` shim script (canonical repo root, canonical `git-common-dir`, canonical local-path `remote.*.url` and `remote.*.pushurl`). Unconditionally refuse `git send-pack`, `gh`, and `git -c … push` / `git --config-env … push`. Allow `git push` only when every resolved push URL is a local filesystem / `file://` path to an existing directory outside every forbidden path and whose own `git-common-dir` is not inside the run's forbidden `git-common-dir`, with no `insteadOf`/`pushInsteadOf` rewrite on raw paths."

`src/worker.rs`.
- Update `ensure_shims(run_dir: &Path, repo: &Path)` (`:204`) and its sole caller at `:519` (moving `let repo = run.state().repo.clone();` above `:519`).
- Compute forbidden canonical paths in Rust for `repo`:
  1. `fs::canonicalize(repo)` (fallback `std::path::absolute(repo)`),
  2. `git -C <repo> rev-parse --path-format=absolute --git-common-dir` canonicalized,
  3. every local-path / `file://` value from `git_config_values(repo, r"^remote\..*\.(url|pushurl)$")` canonicalized (when it exists on disk).
  Bake them into `GIT_SHIM` as a newline-separated shell-quoted constant (never an env var a worker could unset).
- In `GIT_SHIM`:
  - Walk global options before `$sub`: collect `-C <d>`, `--git-dir <d>` / `--git-dir=<d>`, `--work-tree <d>` / `--work-tree=<d>` (keeping track of the effective working dir from `-C` flags for resolving relative push paths!), and set `has_inline_cfg=1` if `-c`, `-c*`, `--config-env`, or `--config-env=*` appears before `$sub`.
  - On `send-pack`: print `@HINT@` to stderr and `exit 126`.
  - On `push`:
    - If `has_inline_cfg=1`: refuse (`exit 126`).
    - Parse push args after `push` to locate the target remote: handle `--repo=<r>` / `--repo <r>`, skip known push value options (`--receive-pack`, `--exec`, `-o`, `--push-option`), stop option parsing at `--`, and take the first positional arg as `$remote` (if any).
    - If `$remote` is empty, resolve using the collected global opts in git's real order: current branch (`symbolic-ref --quiet --short HEAD`) → `branch.<cur>.pushRemote` → `remote.pushDefault` → `branch.<cur>.remote` → `origin`.
    - Run `"$real" [global opts] remote get-url --push --all "$remote" 2>/dev/null`.
    - If that returns non-empty URLs, validate EVERY line; if it fails/empty (meaning `$remote` is a raw URL/path), first check `"$real" [global opts] config --get-regexp '^url\..*\.(push)?insteadOf$' 2>/dev/null`: if any non-`factory-no-push://` entry's value is a prefix of `$remote`, refuse (`exit 126`), then validate `$remote`.
    - Validate each URL:
      - If it starts with `file://localhost/`, strip `file://localhost`; else if `file:///`, strip `file://`; else if it matches `*://*` (including `file://otherhost/...`, `http://`, `https://`, `ssh://`, `git://`, `factory-no-push://`), refuse (`exit 126`).
      - Reject SCP-like `host:path`: if the path does not start with `/` or `./` or `../` and contains `:` before any `/`, refuse (`exit 126`).
      - Resolve relative paths against the effective `-C` dir (or `$PWD`), canonicalize via `(CDPATH= cd -P -- "$candidate" 2>/dev/null && pwd -P)` — if that fails (non-existent or not a directory), refuse (`exit 126`).
      - Check `$resolved` against every forbidden path `$f`: refuse if `$resolved = "$f"` or `$resolved` starts with `"$f/"`.
      - Also resolve destination's shared git dir: `dest_common=$("$real" -C "$resolved" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)` canonicalized via `(CDPATH= cd -P -- "$dest_common" 2>/dev/null && pwd -P)`. If non-empty and equal to or nested inside any forbidden path, refuse (`exit 126`).
    - Only if at least one URL was checked and all passed, `exec "$real" "$@"`. Otherwise print `@HINT@` to stderr and `exit 126`.

**The trap**: Do not use non-POSIX bashisms (arrays, `[[`, `local` without care — `GIT_SHIM` uses `#!/bin/sh`, which is `dash` on Debian/Ubuntu CI!). Test carefully with `sh` (`dash`/POSIX sh) semantics, e.g. pass global opts cleanly or handle `-C` without arrays (a helper function or positional args using `set --`).

**Acceptance:** Unit tests in `src/worker.rs` and integration tests in `tests/worker.rs` prove local temp-repo pushes succeed and the entire regression corpus exits 126 (task 2).

### 2. Update `universal_path_shims` and add full FR-5 regression corpus — high — blocked by: 1
**Source**: §7 FR-5 Acceptance: "A worker running `git push origin main` (and `git -C <seed> push origin main`, and `file://` URL) into a temporary bare repo outside the run's repo succeeds (exit 0) and updates the bare repo's ref. Regression corpus: everything the old guard denied that this FR does not mean to allow stays denied with exit 126."

`tests/worker.rs`.
- Update `universal_path_shims_block_gh_and_git_push_including_pushurl_while_passing_normal_git` (authorized in PRD frontmatter) and add dedicated FR-5 assertions covering:
  - **Allowed:** `git push origin main`, `git -C <seed> push origin main`, and `git push file://<bare> main` into a temp bare repo outside `fx.path()` succeed (exit 0) and update the bare repo's `refs/heads/main`.
  - **Refused (exit 126) regression corpus:**
    1. `gh pr list`, `gh api repos/x/y`
    2. `git push` to `https://example.invalid/x.git`, `ssh://git@example.invalid/x.git`, `git@example.invalid:o/r.git`
    3. a remote with a network `pushurl` (`ssh://git@example.invalid/x.git`)
    4. `git -c url.git@github.com:o/r.insteadOf=/tmp/x push /tmp/x` and `git -c url.https://example.invalid/.pushInsteadOf=x push ...`
    5. a target repo with configured `url.https://example.invalid/.insteadOf = <temp-bare-path>` when running `git push <temp-bare-path> main`
    6. `git push` with `remote.pushDefault` pointing to a network remote while `branch.main.remote` is a local bare repo
    7. `git push` targeting the run's own repo working tree (`fx.path()`), its `.git` dir, a lane worktree (`git push . HEAD:refs/heads/x` from a worktree attached to `fx.path()`), and the run's own local `origin` bare repo (both directly, via `file://`, and via `pushurl`)
    8. `git push` to a non-existent local path
    9. `git send-pack <bare> HEAD:refs/heads/main`

**Acceptance:** `cargo test --test worker universal_path_shims` passes; removing the forbidden-`git-common-dir` check makes the lane worktree `git push .` case fail (exit 0 instead of 126), removing the `remote.pushDefault` precedence makes the `pushDefault` case fail, and removing the `-c` / `insteadOf` check makes the rewrite cases fail.

### 3. Verify — medium — blocked by: 1, 2
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test -q` _(the inner loop; the full gate runs at this slice's checkpoint)_

**Acceptance:** inner loop green, one commit.

### 4. Prove — at the checkpoint — blocked by: 3
Row **FR-5** of [`prd.md`](prd.md) §9 QA plan:
- **FR-5:** run `cargo test --test worker universal_path_shims` — verify worker `git push` to temp local bare repo (including `-C` and `file://`) succeeds, while the full regression corpus (network URLs, network `pushurl`, `-c url... push`, repo-configured `insteadOf` on raw path, `remote.pushDefault` precedence, own repo/`.git`/lane worktree/own origin bare repo, `send-pack`, `gh`) exits 126.

**Acceptance:** after the checkpoint, transcript for FR-5 is recorded in **Progress**.

**Code-review fixes (2026-12-01).**
- Refuse `--receive-pack` / `--exec` and configured `receivepack` pushes; deny unknown long push options and abbreviated value flags (`src/worker.rs` `GIT_SHIM`).
- Resolve relative push URLs from the worktree top-level and set `GIT_CEILING_DIRECTORIES` on destination `rev-parse` (symlink and parent-repo escapes).
- Regression asserts for `--receive-pack=` and abbreviated `--repo` (`src/worker.rs` tests); mock `git` delegates bare `rev-parse` so mixed-pushurl refusal stays observable.
