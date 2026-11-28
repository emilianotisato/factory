pub mod classify;
pub mod detect;
pub mod proposals;
pub mod sync;

use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// Resolve a path to the canonical git repo root string stored in `runs.repo`.
pub fn canonical_repo_root(p: &Path) -> Result<PathBuf> {
    let abs =
        std::path::absolute(p).map_err(|e| Error::Msg(format!("absolute {}: {e}", p.display())))?;
    let root = crate::paths::repo_root(&abs).unwrap_or(abs);
    Ok(root.canonicalize().unwrap_or(root))
}
