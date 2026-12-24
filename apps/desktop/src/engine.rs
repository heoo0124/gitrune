//! Minimal V5 engine facade (scaffold), authored from scratch against the real `crates/ide-*`
//! public APIs on this branch — NOT a copy of the V4 facade (V5 directive: the engine is
//! rewritten). It exposes exactly what the scaffold proof needs, named after the Tauri IPC
//! commands it will eventually mirror command-for-command (`src-tauri/src/commands/*.rs`):
//!
//! | facade method        | Tauri command        | engine call                        |
//! |----------------------|----------------------|------------------------------------|
//! | `open_project`       | `open_project`       | `ide_vcs::Repo::discover`          |
//! | `vcs_branch_info`    | `vcs_branch_info`    | `ide_vcs::Repo::branch_info`       |
//! | `fs_read_dir`        | `fs_read_dir`        | `ide_vfs::read_dir`                |
//! | `recent_projects`    | `recent_projects`    | `ide_workspace::RecentProjects`    |
//! | `remove_recent_project` | `remove_recent_project` | `RecentProjects::remove`    |
//!
//! The engine itself decides how it reads/writes (gix for reads, the `git` executable for
//! mutations); this facade only ever calls `ide-*` public APIs — it never shells out to git and
//! never touches `crates/ide-*` (H8, read-only path deps).
//!
//! Data-directory discipline (lessons §4.13): the shell's own config dir is
//! `%APPDATA%\dev.gitrune.rune` (`dirs::config_dir()`), never the reference product's
//! `dev.gitrune.app`; a non-empty `GITRUNE_RECENTS_DIR` env var overrides it so tests and
//! acceptance runs point recents at a temp directory.
//!
//! Windows paths: `canonicalize` yields `\\?\` extended prefixes (lessons §4.2), so this facade
//! never canonicalizes — it strips `\\?\` defensively when a value comes back from the engine.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use ide_workspace::{RecentProject, RecentProjects};

/// Engine errors as strings: this facade crosses into UI code that only displays them. The
/// scaffold does not need `ide_core::ErrorKind` routing yet; the full facade will carry it.
pub type EngineResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Strips the Windows `\\?\` extended-path prefix (lessons §4.2) so displayed and compared paths
/// stay plain (`C:\a\b`). Other prefixes (UNC, plain) pass through untouched.
pub fn strip_verbatim(path: &Path) -> Cow<'_, Path> {
    #[cfg(windows)]
    {
        let bytes = path.as_os_str().as_encoded_bytes();
        if bytes.starts_with(b"\\\\?\\")
            && let Ok(s) = std::str::from_utf8(&bytes[4..])
        {
            return Cow::Owned(PathBuf::from(s));
        }
        Cow::Borrowed(path)
    }
    #[cfg(not(windows))]
    {
        Cow::Borrowed(path)
    }
}

/// The synchronous facade the shell UI drives. Holds the opened repository and the recents store
/// rooted at the shell's own config directory.
pub struct Engine {
    config_dir: PathBuf,
    recents: RecentProjects,
    repo: Option<ide_vcs::Repo>,
}

impl Engine {
    /// Binds the facade to `config_dir` (the caller resolves env override + platform default;
    /// see [`recents_dir_from_env`]).
    pub fn new(config_dir: PathBuf) -> Self {
        let recents = RecentProjects::load(&config_dir);
        Self { config_dir, recents, repo: None }
    }

    /// The directory backing `recent.json` for this process.
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Mirrors the Tauri `open_project` command: discovers the repository at/containing `path`
    /// and makes it current. `Err` when the path is not under git. On success the project is
    /// recorded in recents (the Tauri command's side effect) with its branch.
    pub fn open_project(&mut self, path: &Path) -> EngineResult<()> {
        let repo = ide_vcs::Repo::discover(path)
            .map_err(err)?
            .ok_or_else(|| format!("{} is not a git repository", path.display()))?;
        let branch = repo.branch_info().ok().and_then(|b| b.head);
        self.recents.touch(repo.root(), branch).map_err(err)?;
        self.repo = Some(repo);
        Ok(())
    }

    /// Whether a repository is open.
    pub fn is_open(&self) -> bool {
        self.repo.is_some()
    }

    /// The opened repository's work-tree root, verbatim prefix stripped (lessons §4.2).
    pub fn root(&self) -> Option<Cow<'_, Path>> {
        self.repo.as_ref().map(|r| strip_verbatim(r.root()))
    }

    /// Mirrors `vcs_branch_info`: HEAD branch (`None` when detached), for the workbench's
    /// `Branch: <name>` label.
    pub fn vcs_branch_info(&self) -> EngineResult<ide_vcs::BranchInfo> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.branch_info().map_err(err)
    }

    /// The branch label the shell shows: HEAD name, or `detached` — the same fallback the V4
    /// shell used, matching the reference UI's behaviour for detached HEAD. Empty when no
    /// project is open.
    pub fn branch_label(&self) -> String {
        self.vcs_branch_info()
            .ok()
            .map(|b| b.head.unwrap_or_else(|| "detached".into()))
            .unwrap_or_default()
    }

    /// Mirrors `fs_read_dir`: one directory listing for the project tree. `excludes` is empty —
    /// the reference passes the IDE's exclude settings, which the scaffold has none of.
    pub fn fs_read_dir(&self, dir: &Path) -> EngineResult<Vec<ide_vfs::FileEntry>> {
        ide_vfs::read_dir(dir, &[]).map_err(err)
    }

    /// Mirrors `recent_projects`: newest first, as stored.
    pub fn recent_projects(&self) -> Vec<RecentProject> {
        self.recents.list()
    }

    /// Mirrors `remove_recent_project`.
    pub fn remove_recent_project(&self, path: &Path) -> EngineResult<()> {
        self.recents.remove(path).map_err(err)
    }
}

/// Resolves the shell's config directory: a non-empty `GITRUNE_RECENTS_DIR` wins (tests /
/// acceptance point it at a temp dir); otherwise `dirs::config_dir()/dev.gitrune.rune` — on
/// Windows `%APPDATA%\dev.gitrune.rune`, never the reference product's `dev.gitrune.app`
/// directory (lessons §4.13).
pub fn recents_dir_from_env() -> PathBuf {
    if let Ok(dir) = std::env::var("GITRUNE_RECENTS_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("dev.gitrune.rune")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_verbatim_only_touches_extended_prefix() {
        assert_eq!(strip_verbatim(Path::new(r"\\?\C:\a\b")).as_ref(), Path::new(r"C:\a\b"));
        assert_eq!(strip_verbatim(Path::new(r"C:\a\b")).as_ref(), Path::new(r"C:\a\b"));
        assert_eq!(strip_verbatim(Path::new(r"\\server\share")).as_ref(), Path::new(r"\\server\share"));
        assert_eq!(strip_verbatim(Path::new("/x/y")).as_ref(), Path::new("/x/y"));
    }
}
