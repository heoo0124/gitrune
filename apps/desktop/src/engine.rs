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
        self.vcs_branch_info().ok().map(|b| b.head.unwrap_or_else(|| "detached".into())).unwrap_or_default()
    }

    /// Mirrors `fs_read_dir`: one directory listing for the project tree. `excludes` is empty —
    /// the reference passes the IDE's exclude settings, which the scaffold has none of.
    pub fn fs_read_dir(&self, dir: &Path) -> EngineResult<Vec<ide_vfs::FileEntry>> {
        ide_vfs::read_dir(dir, &[]).map_err(err)
    }

    /// Mirrors `fs_create_file` (commands/fs.rs:50 → `ide_host::ops::fs::create_file`, which
    /// delegates to `ide_vfs::create_file`): creates an empty file exclusively (an existing path
    /// fails with `AlreadyExists`, never truncating).
    pub fn fs_create_file(&self, path: &Path) -> EngineResult<()> {
        ide_vfs::create_file(path).map_err(err)
    }

    /// Mirrors `fs_create_dir` (fs.rs:62 — that command calls `ide_vfs::create_dir` directly):
    /// creates the directory plus missing parents; `AlreadyExists` when present.
    pub fn fs_create_dir(&self, path: &Path) -> EngineResult<()> {
        ide_vfs::create_dir(path).map_err(err)
    }

    /// Mirrors `fs_rename` (fs.rs:68 → ops::fs::rename → `ide_vfs::rename`): renames/moves,
    /// refusing to overwrite an existing target (case-only renames allowed).
    pub fn fs_rename(&self, from: &Path, to: &Path) -> EngineResult<()> {
        ide_vfs::rename(from, to).map_err(err)
    }

    /// Mirrors `fs_delete` (fs.rs:83 → ops::fs::delete → `ide_vfs::delete`): moves to the OS
    /// trash, deleting permanently when the trash is unavailable (the reference's wording:
    /// "Items are moved to the Trash.").
    pub fn fs_delete(&self, path: &Path) -> EngineResult<()> {
        ide_vfs::delete(path).map_err(err)
    }

    /// Mirrors `fs_copy` (fs.rs:89 → `ide_vfs::copy`): copies a file, symlink or directory tree,
    /// refusing to overwrite the destination.
    pub fn fs_copy(&self, from: &Path, to: &Path) -> EngineResult<()> {
        ide_vfs::copy(from, to).map_err(err)
    }

    /// Mirrors `fs_read_text` (fs.rs:97 → ops::fs::read_text): text without opening a document
    /// (the shell has no editor yet — W4 owns documents, so the unsaved-buffer preference of the
    /// reference's `read_text` cannot apply here; NOTE).
    pub fn fs_read_text(&self, path: &Path) -> EngineResult<String> {
        ide_vfs::load_text(path).map(|loaded| loaded.text).map_err(err)
    }

    /// Mirrors `fs_entry_kind` (fs.rs:10): what a path is (`File` / `Dir` / `Symlink`).
    pub fn fs_entry_kind(&self, path: &Path) -> EngineResult<ide_vfs::EntryKind> {
        let meta = std::fs::symlink_metadata(path).map_err(err)?;
        Ok(if meta.file_type().is_symlink() {
            ide_vfs::EntryKind::Symlink
        } else if meta.is_dir() {
            ide_vfs::EntryKind::Dir
        } else {
            ide_vfs::EntryKind::File
        })
    }

    /// Mirrors `vcs_status` (commands/vcs.rs:15 → ops::vcs::vcs_status): every work-tree change
    /// of the opened repository, the source of the tree's VCS colours.
    pub fn vcs_status(&self) -> EngineResult<Vec<ide_vcs::FileStatus>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.status().map_err(err)
    }

    /// Mirrors `vcs_blame` (vcs.rs:70): per-line blame of a file (no current buffer yet — the
    /// editor is W4 — so `current_text` is None, like opening a clean file).
    pub fn vcs_blame(&self, path: &Path) -> EngineResult<Vec<ide_vcs::BlameLine>> {
        let encoding: ide_vcs::TextEncoding = encoding_rs::UTF_8.into();
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.blame(path, None, None, encoding).map_err(err)
    }

    /// Mirrors `vcs_stage` (vcs.rs:203): `git add` for the given paths — the engine owns the
    /// index, so the CLI wrapper is the only route (AGENTS.md).
    pub fn vcs_stage(&self, paths: &[PathBuf]) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.stage(paths).map_err(err)
    }

    /// Mirrors `vcs_unstage` (vcs.rs:220).
    pub fn vcs_unstage(&self, paths: &[PathBuf]) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.unstage(paths).map_err(err)
    }

    /// Mirrors `vcs_discard` (vcs.rs:232) — Git › Rollback….
    pub fn vcs_discard(&self, paths: &[PathBuf]) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.discard(paths).map_err(err)
    }

    /// Mirrors `vcs_add_to_ignore` (vcs.rs:209): appends literal ignore rules for `paths` to
    /// `.gitignore` or `.git/info/exclude`.
    pub fn vcs_add_to_ignore(
        &self,
        paths: &[PathBuf],
        destination: ide_vcs::IgnoreDestination,
    ) -> EngineResult<Vec<PathBuf>> {
        ide_vcs::add_to_ignore(paths, destination).map_err(err)
    }

    /// Whether the opened project sits in a git repository (`ProjectInfo.isGit`, gating the Git
    /// submenu — contextMenu.ts:318).
    pub fn is_git(&self) -> bool {
        self.repo.is_some()
    }

    /// Mirrors `recent_projects`: newest first, as stored.
    pub fn recent_projects(&self) -> Vec<RecentProject> {
        self.recents.list()
    }

    /// Mirrors the `close_project` command (`src-tauri/src/commands/app.rs`): drops the current
    /// repository; recents stay (the reference keeps the project in the recent list).
    pub fn close_project(&mut self) {
        self.repo = None;
    }

    /// Mirrors `vcs_branches` (commands/vcs.rs): every local and remote-tracking branch.
    pub fn vcs_branches(&self) -> EngineResult<Vec<ide_vcs::Branch>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.branches().map_err(err)
    }

    /// Mirrors `vcs_tags`: tag names, newest first as the engine lists them.
    pub fn vcs_tags(&self) -> EngineResult<Vec<String>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.tags().map_err(err)
    }

    /// Mirrors `vcs_checkout` (repo, branch, create): switches HEAD. Blocking — the shell runs
    /// it on a background thread like the reference's command does.
    pub fn vcs_checkout(&self, branch: &str, create: bool) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.checkout(branch, create).map_err(err)
    }

    /// Mirrors `vcs_create_branch`: creates `name` at `start` (None = HEAD), optionally checking
    /// it out.
    pub fn vcs_create_branch(&self, name: &str, start: Option<&str>, checkout: bool) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.create_branch(name, start, checkout).map_err(err)
    }

    /// Mirrors `vcs_rename_branch`.
    pub fn vcs_rename_branch(&self, from: &str, to: &str) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.rename_branch(from, to).map_err(err)
    }

    /// Mirrors `vcs_delete_branch`.
    pub fn vcs_delete_branch(&self, branch: &str, force: bool) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.delete_branch(branch, force).map_err(err)
    }

    /// The reference has no bare `vcs_fetch` command: Fetch runs through `vcs_remote` with
    /// `RemoteOp::Fetch` (commands/vcs.rs). This facade method is that operation, streaming git's
    /// progress lines to `on_output`. Blocking — call off the UI thread.
    pub fn vcs_fetch(&self, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.fetch(&cancel, on_output).map_err(err)
    }

    /// Update Project / Pull…: `vcs_remote` with `RemoteOp::Pull { rebase }` (the reference's
    /// vcs.update runs pull with the configured strategy; this slice pulls, merge-style).
    pub fn vcs_update(&self, rebase: bool, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.pull(rebase, &cancel, on_output).map_err(err)
    }

    /// Push…: `vcs_remote` with `RemoteOp::Push`. Blocking — call off the UI thread.
    pub fn vcs_push(&self, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.push(false, false, &cancel, on_output).map_err(err)
    }

    /// Mirrors `remove_recent_project`.
    pub fn remove_recent_project(&self, path: &Path) -> EngineResult<()> {
        self.recents.remove(path).map_err(err)
    }

    /// Mirrors `recent_project_groups` (crates/ide-workspace/src/recent.rs; groups live beside
    /// recents in this shell's own config dir — never `dev.gitrune.app`, lessons §4.13).
    pub fn recent_project_groups(&self) -> Vec<ide_workspace::RecentProjectGroup> {
        self.recents.groups()
    }

    /// Mirrors `set_recent_project_groups`; returns the backend's normalised copy (trimmed
    /// unique names, one group per path), which the UI adopts (recent.ts:201-207).
    pub fn set_recent_project_groups(
        &self,
        groups: Vec<ide_workspace::RecentProjectGroup>,
    ) -> EngineResult<Vec<ide_workspace::RecentProjectGroup>> {
        self.recents.set_groups(groups).map_err(err)
    }

    /// Mirrors `app_info`'s home directory (the reference asks Tauri's `homeDir()`; recent.ts:52).
    pub fn home_dir(&self) -> Option<PathBuf> {
        dirs::home_dir()
    }

    /// The directory the log file lives in — the target of the gear menu's
    /// "Show Log in Explorer" (`app_log_location`, commands/window.rs:298). The reference's
    /// `tracing_appender` writes under the app log dir; this shell mirrors the location as
    /// `<config dir>/logs` (created lazily so Explorer always has something to open).
    pub fn app_log_dir(&self) -> PathBuf {
        self.config_dir.join("logs")
    }

    /// Mirrors `settings_set("global", key, value)` (crates/ide-workspace SettingsStore), and
    /// returns the new effective settings.
    pub fn settings_set(&self, key: &str, value: serde_json::Value) -> EngineResult<ide_core::settings::Settings> {
        let store = ide_workspace::SettingsStore::load(&self.config_dir, self.repo.as_ref().map(|r| r.root()));
        store.set(ide_workspace::SettingsScope::Global, key, value).map_err(err)
    }

    /// The effective global settings (Customize page initial values).
    pub fn settings_get_global(&self) -> ide_core::settings::Settings {
        ide_workspace::SettingsStore::load(&self.config_dir, self.repo.as_ref().map(|r| r.root())).effective()
    }

    /// Mirrors `vcs_clone`: runs git clone for `url` into `dest` (depth = shallow). Blocking —
    /// call it off the UI thread (the welcome clone row spawns a thread and parks the outcome).
    /// Progress lines arrive at `on_output` verbatim from git.
    pub fn vcs_clone(
        &self,
        url: &str,
        dest: &Path,
        depth: Option<u32>,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let cancel = ide_core::CancellationToken::new();
        ide_vcs::clone(url, dest, depth, &cancel, on_output).map_err(err)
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
