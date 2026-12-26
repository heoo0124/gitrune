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
    /// W4: the document registry mirroring `ide_host::ops::doc` (`Documents` per window; this
    /// shell has one window). `NullSink` because there is no event bus here: the UI polls
    /// [`Engine::doc_snapshot`] after every change, exactly like `doc_snapshot` (commands/doc.rs:70).
    documents: Option<std::sync::Arc<ide_workspace::Documents>>,
    /// The fallback decoding applied to the registry (settings.files/editor.encodings), so a
    /// settings change re-applies the same way `set_file_defaults` does (ops/project.rs:67).
    doc_defaults: std::sync::Mutex<Option<ide_workspace::FileDefaults>>,
}

/// The language detector `ide-host`'s `documents()` uses without a language registry: extension
/// only — enough for the editor's syntax highlighting (project.rs:208-224, verbatim).
fn detect_language_by_extension(path: &Path, _first: Option<&str>) -> ide_core::LanguageId {
    ide_core::LanguageId(path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase())
}

impl Engine {
    /// Binds the facade to `config_dir` (the caller resolves env override + platform default;
    /// see [`recents_dir_from_env`]).
    pub fn new(config_dir: PathBuf) -> Self {
        let recents = RecentProjects::load(&config_dir);
        Self { config_dir, recents, repo: None, documents: None, doc_defaults: std::sync::Mutex::new(None) }
    }

    /// The document registry of the current project (commands/doc.rs's host-side `Documents`):
    /// created lazily per open project with `ide-host`'s extension-only language detection and a
    /// `NullSink` (no IPC event bus in this shell — the UI polls snapshots, NOTE in coverage).
    pub fn documents(&mut self) -> std::sync::Arc<ide_workspace::Documents> {
        use std::sync::Arc;
        if self.documents.is_none() {
            let docs = Arc::new(ide_workspace::Documents::new(
                Arc::new(ide_core::NullSink),
                Box::new(detect_language_by_extension),
            ));
            self.documents = Some(docs);
        }
        let docs = self.documents.clone().expect("just created");
        // Settings-derived defaults (encoding fallbacks, new-file line separator, EditorConfig):
        // re-applied whenever the effective settings changed (ops/project.rs:67,138).
        let defaults = ide_workspace::FileDefaults::from_settings(
            &self.settings_get_global(),
            self.repo.as_ref().map(|r| r.root()),
        );
        let mut guard = self.doc_defaults.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref() != Some(&defaults) {
            docs.set_file_defaults(defaults.clone());
            *guard = Some(defaults);
        }
        docs
    }

    // ---- W4: the doc_* command face (src-tauri/src/commands/doc.rs) -----------------
    // One window, so the `window: Window` parameter of every Tauri command maps to this shell's
    // single registry; everything else is command-for-command.

    /// Mirrors `doc_open` (doc.rs:16): opens (or re-references) the document at `path` and
    /// returns the full `DocumentInfo` — text, version, language, encoding, line ending,
    /// read-only/dirty/large flags. Reference async + non-blocking: the shell calls it off the
    /// UI thread when a file opens (rune AGENTS: no file IO in the frame loop).
    pub fn doc_open(&mut self, path: &Path) -> EngineResult<ide_workspace::DocumentInfo> {
        self.documents().open(path).map_err(err)
    }

    /// Mirrors `doc_close` (doc.rs:22): drops one editor reference; the buffer stays alive while
    /// another pane references the same path (Documents ref-counting).
    pub fn doc_close(&mut self, doc: ide_core::DocId) -> EngineResult<()> {
        self.documents().close(doc);
        Ok(())
    }

    /// Mirrors `doc_save` (doc.rs:52): writes the document with its original encoding, BOM and
    /// line ending (a clean document is not rewritten); clears the dirty flag.
    pub fn doc_save(&mut self, doc: ide_core::DocId) -> EngineResult<()> {
        self.documents().save(doc).map_err(err)
    }

    /// Mirrors `doc_save_all` (doc.rs:58): saves every dirty document, first error reported
    /// after all were tried.
    pub fn doc_save_all(&mut self) -> EngineResult<()> {
        self.documents().save_all().map_err(err)
    }

    /// Mirrors `doc_edit` (doc.rs:32) for the whole-text case: replaces the buffer (minimal diff
    /// on the backend rope, `replace_all` — the same text the CodeMirror view holds after the
    /// user's change set is applied there). Deviation declared: the reference ships a
    /// `ChangeSet`; a rune `TextEdit` only exposes whole-text replace + caret byte ranges, and
    /// `Documents::replace_all` applies the same minimal diff, so rope versions and dirty
    /// tracking stay exact (`apply_edits`/`edit` remain available for fine-grained patches).
    pub fn doc_edit_text(&mut self, doc: ide_core::DocId, text: &str) -> EngineResult<u32> {
        self.documents().replace_all(doc, text).map_err(err)
    }

    /// Mirrors `doc_snapshot` (doc.rs:70): the resync read after every change (also the source
    /// of the status-bar EOL/encoding/size flags).
    pub fn doc_snapshot(&mut self, doc: ide_core::DocId) -> EngineResult<ide_workspace::DocumentInfo> {
        self.documents().snapshot(doc).map_err(err)
    }

    /// Mirrors `doc_set_line_ending` (doc.rs:98): the status-bar Line Separator widget's change
    /// path (document.ts keeps the text; the next save writes with the new ending, dirty set).
    pub fn doc_set_line_ending(&mut self, doc: ide_core::DocId, le: ide_text::LineEnding) -> EngineResult<()> {
        self.documents().set_line_ending(doc, le).map_err(err)
    }

    /// Mirrors `doc_set_encoding` (doc.rs:86): "Reload with Encoding" / "Convert to Encoding";
    /// returns the new encoding label.
    pub fn doc_set_encoding(&mut self, doc: ide_core::DocId, encoding: &str, reload: bool) -> EngineResult<String> {
        self.documents().set_encoding(doc, encoding, reload).map_err(err)
    }

    /// Mirrors `fs_set_writable` (fs.rs:76): Toggle Read-only Attribute — sets the file's
    /// writable bit and the open document's read-only state; returns the resulting read-only flag.
    pub fn fs_set_writable(&mut self, path: &Path, writable: bool) -> EngineResult<bool> {
        self.documents().set_writable(path, writable).map_err(err)
    }

    /// Mirrors `doc_sync_from_disk` (doc.rs:64) through the settings gate exactly like the
    /// reference (`if settings.files.syncOnFocus { documents.sync_from_disk() }`).
    pub fn doc_sync_from_disk(&mut self) -> EngineResult<()> {
        let sync = self.settings_get_global().files.sync_on_focus;
        let docs = self.documents();
        if sync {
            docs.sync_from_disk();
        }
        Ok(())
    }

    /// Current text of an open document without a full snapshot (`doc_edit_peers` path parity;
    /// commands/doc.rs has no bare getter, so the UI reaches it through `doc_snapshot`).
    pub fn doc_is_dirty(&mut self, doc: ide_core::DocId) -> EngineResult<bool> {
        self.documents().is_dirty(doc).map_err(err)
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
        // New project = new host Project: the document registry starts fresh (per-window
        // Documents, ops/project.rs:55-67), defaults re-derived on next `documents()`.
        self.documents = None;
        *self.doc_defaults.lock().unwrap_or_else(|e| e.into_inner()) = None;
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

    /// True when a LOCAL branch `name` exists (the branch list is cached; the overwrite arm
    /// re-checks right before the recreate so a stale list can't silently delete).
    pub fn vcs_branch_exists(&self, name: &str) -> bool {
        self.vcs_branches().map(|list| list.iter().any(|b| !b.remote && b.name == name)).unwrap_or(false)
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

    /// W8: deletes a branch AND returns the restore payload (the reference's
    /// `vcs_delete_branch` returns `DeletedBranch`, branchOps.ts:334 — Restore/View Commits
    /// / Delete Tracked Branch all read it).
    pub fn vcs_delete_branch_info(&self, branch: &str) -> EngineResult<ide_vcs::DeletedBranch> {
        self.vcs_delete_branch_restorable(branch)
    }

    /// Mirrors `vcs_fetch` with the caller's cancellation token (the reference's `vcs_remote`
    /// carries a `RequestId` the Cancel action cancels through `cancel_request`, ops.ts:138-143).
    pub fn vcs_fetch_cancellable(
        &self,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.fetch(cancel, on_output).map_err(err)
    }

    /// Update Project / Pull…: `vcs_remote` with `RemoteOp::Pull { rebase }` (the reference's
    /// vcs.update runs pull with the configured strategy; this slice pulls, merge-style).
    pub fn vcs_update(&self, rebase: bool, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.pull(rebase, &cancel, on_output).map_err(err)
    }

    /// `vcs_remote` with `RemoteOp::Pull { rebase }`, cancellable through `cancel`.
    pub fn vcs_update_cancellable(
        &self,
        rebase: bool,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.pull(rebase, cancel, on_output).map_err(err)
    }

    /// Push…: `vcs_remote` with `RemoteOp::Push`. Blocking — call off the UI thread.
    pub fn vcs_push(&self, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.push(false, false, &cancel, on_output).map_err(err)
    }

    /// `vcs_remote` with `RemoteOp::Push`, cancellable (the progress balloon's Cancel link).
    pub fn vcs_push_cancellable(
        &self,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.push(false, false, cancel, on_output).map_err(err)
    }

    /// `vcs_remote` with `RemoteOp::PushBranch` (vcs.rs:438, create/store.ts:383-394): pushes the
    /// local branch to `remote`/`target` and records it as upstream — the Create-PR flow's
    /// "push the head branch first" step.
    pub fn vcs_push_branch(
        &self,
        branch: &str,
        remote: &str,
        target: &str,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.push_branch_to(
            branch,
            ide_vcs::PushBranchOptions {
                target: Some(target),
                remote: Some(remote),
                set_upstream: true,
                ..Default::default()
            },
            cancel,
            on_output,
        )
        .map_err(err)
    }

    /// `vcs_remote` with `RemoteOp::DeleteBranch { branch }` (branchOps.ts:444): the balloon's
    /// "Delete Tracked Branch" action.
    pub fn vcs_delete_remote_branch(
        &self,
        branch: &str,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.delete_remote_branch(branch, cancel, on_output).map_err(err)
    }

    /// `vcs_remote` with `RemoteOp::DeleteRemoteTag { tag, remote }` (branchOps.ts:424-428).
    pub fn vcs_delete_remote_tag(
        &self,
        tag: &str,
        remote: &str,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.delete_remote_tag(tag, remote, cancel, on_output).map_err(err)
    }

    /// `delete_branch_restorable` (vcs.rs): IDEA's Restore needs the tip + upstream + whether
    /// the branch was unmerged (branchOps.ts:334-347).
    pub fn vcs_delete_branch_restorable(&self, branch: &str) -> EngineResult<ide_vcs::DeletedBranch> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.delete_branch_restorable(branch).map_err(err)
    }

    /// `restore_branch` (vcs.rs): the "Restore" action of the deleted-branch balloon.
    pub fn vcs_restore_branch(&self, deleted: &ide_vcs::DeletedBranch) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.restore_branch(deleted).map_err(err)
    }

    /// `delete_tag` → the `DeletedTag` the Restore action needs (branchOps.ts:389, 404).
    pub fn vcs_delete_tag_restorable(&self, name: &str) -> EngineResult<ide_vcs::DeletedTag> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.delete_tag(name).map_err(err)
    }

    /// `restore_tag` (branchOps.ts:404).
    pub fn vcs_restore_tag(&self, deleted: &ide_vcs::DeletedTag) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.restore_tag(deleted).map_err(err)
    }

    /// `vcs_branch_info` for ahead/behind counting in the push/fetch summaries (ops.ts:214-220).
    pub fn branch_info(&self) -> EngineResult<ide_vcs::BranchInfo> {
        self.vcs_branch_info()
    }

    /// `vcs_diff_revisions(HEAD, upstream)`-shaped count for the Update result ("N files
    /// updated in M commits", ops.ts:318-360): changed files between two revs.
    pub fn updated_counts(&self, from: &str, to: &str) -> (usize, usize) {
        let files = self.vcs_diff_revisions(from, to).map(|v| v.len()).unwrap_or(0);
        let commits = self
            .vcs_log(&ide_vcs::LogQuery { range: Some(format!("{from}..{to}")), ..ide_vcs::LogQuery::default() })
            .map(|v| v.len())
            .unwrap_or(0);
        (files, commits)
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

    /// W13: mirrors `settings_set("project", key, value)` (commands/app.rs:165) — writes
    /// `<project>/.gitrune/settings.toml` (crates/ide-core project_dir), the same layered store
    /// the reference's Settings dialog uses for the "This project" scope. Errors when no project
    /// is open, like the store's `file(scope)` returning None (settings.rs:229).
    pub fn settings_set_project(
        &self,
        key: &str,
        value: serde_json::Value,
    ) -> EngineResult<ide_core::settings::Settings> {
        let root = self.repo.as_ref().map(|r| r.root()).ok_or_else(|| "no project open".to_string())?;
        let store = ide_workspace::SettingsStore::load(&self.config_dir, Some(root));
        store.set(ide_workspace::SettingsScope::Project, key, value).map_err(err)
    }

    /// The effective global settings (Customize page initial values).
    pub fn settings_get_global(&self) -> ide_core::settings::Settings {
        ide_workspace::SettingsStore::load(&self.config_dir, self.repo.as_ref().map(|r| r.root())).effective()
    }

    /// W13: mirrors `settings_get_global` (commands/app.rs:156) EXACTLY — "defaults + the global
    /// layer with no project values", the base the Settings dialog's Global scope measures its
    /// staged edits against (model/staging.ts:166-175). The existing `settings_get_global`
    /// (named after the command but reading the merged stack) stays untouched for W1-W12 callers
    /// (NOTE / declared in coverage).
    pub fn settings_global_base(&self) -> ide_core::settings::Settings {
        ide_workspace::SettingsStore::load(&self.config_dir, None).effective()
    }

    /// W13: mirrors `settings_get` (commands/app.rs:147) — the effective settings for the
    /// window's project (global settings without one): the dialog's project-scope base.
    pub fn settings_effective(&self) -> ide_core::settings::Settings {
        self.settings_get_global()
    }

    /// W13: mirrors `vcs_init` (vcs.rs:509): `git init` in `dir` — File › New Project…'s
    /// "Create Git repository" checkbox (`ide_vcs::init`, lib.rs:711).
    pub fn vcs_init(&self, dir: &Path) -> EngineResult<()> {
        ide_vcs::init(dir).map_err(err)
    }

    /// W13: mirrors `vcs_detected_git` (vcs.rs:524 → ops): the auto-detected git executable the
    /// Settings › Git field shows as its placeholder (`ide_vcs::detected_git_executable`).
    pub fn vcs_detected_git(&self) -> Option<String> {
        ide_vcs::detected_git_executable().map(|p| p.display().to_string())
    }

    /// W13: mirrors `vcs_git_version` (vcs.rs:517): `git --version` of `path` (empty = the
    /// configured / detected executable). The reference's `GitExecutableInfo{version,path}` maps
    /// to `(version, resolved path)` here (NOTE — same fields, tuple shape).
    pub fn vcs_git_version(&self, path: &str) -> EngineResult<(String, String)> {
        let p = std::path::Path::new(path);
        let (version, exe) = match ide_vcs::git_version((!path.is_empty()).then_some(p)) {
            Ok(v) => (v, p.to_path_buf()),
            Err(e) => return Err(err(e)),
        };
        Ok((version, exe.display().to_string()))
    }

    /// W13: applies `vcs.git.executable` to the engine (`ide_vcs::set_git_executable`, the
    /// reference's project-settings → git-binary wiring); empty resets to auto-detect.
    pub fn apply_git_executable(&self, path: &str) {
        ide_vcs::set_git_executable(if path.trim().is_empty() { None } else { Some(std::path::Path::new(path)) });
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

    // ---- W5 (G7/G8): the commit face — every method named after its src-tauri command -----
    // (src-tauri/src/commands/vcs.rs). Git mutations run through ide-vcs' `Repo` (AGENTS.md:
    // the engine owns the index; the shell never shells out to git itself).

    /// Mirrors `vcs_file_at` (vcs.rs:44): a file's text at a revision (`HEAD` = committed
    /// content; `None` when the path is not in that revision). Read-only (gix).
    pub fn vcs_file_at(&self, path: &Path, rev: &str) -> EngineResult<Option<String>> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.file_at(path, Some(rev), encoding_rs::UTF_8).map_err(err)
    }

    /// Mirrors `vcs_diff_hunks` (vcs.rs:475 → ops `ide_vcs::diff_hunks`): line hunks between two
    /// arbitrary texts (the hunk-staging index space of `vcs_stage_hunks`).
    pub fn vcs_diff_hunks(&self, old_text: &str, new_text: &str) -> Vec<ide_vcs::LineHunk> {
        ide_vcs::diff_hunks(old_text, new_text)
    }

    /// Mirrors `vcs_stage_hunks` (vcs.rs:483 → ops/vcs/commands.rs:819): stages only the
    /// selected hunk indices of a file's working-tree changes; indices refer to
    /// `vcs_diff_hunks(index_text, worktree_text)`. The reference decodes the current text
    /// through the project's `vcs_encoding` and loads it via `documents.load_file_as`; the
    /// shell reads the plain UTF-8 working text here (single-charset NOTE) and hands it to
    /// `Repo::stage_hunks` (ide-vcs owns the index; AGENTS.md). Blocking: run off the UI thread.
    pub fn vcs_stage_hunks(&self, path: &Path, hunks: &[u32]) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let current = self.fs_read_text(path)?;
        let selected: Vec<usize> = hunks.iter().map(|&h| h as usize).collect();
        repo.stage_hunks(path, &current, &selected, encoding_rs::UTF_8).map_err(err)
    }

    /// Mirrors `vcs_line_hunks` (vcs.rs:38 → ops): the file's current-text hunks against HEAD
    /// (or the index). Kept for the gutter/commit-dialog consumers.
    pub fn vcs_line_hunks(
        &self,
        path: &Path,
        current_text: &str,
        against_index: bool,
    ) -> EngineResult<Vec<ide_vcs::LineHunk>> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.line_hunks(path, current_text, against_index, encoding_rs::UTF_8).map_err(err)
    }

    /// Mirrors `vcs_config_get` (vcs.rs:531): `git config --get <key>`; `None` when unset.
    pub fn vcs_config_get(&self, key: &str) -> EngineResult<Option<String>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.config_get(key).map_err(err)
    }

    /// Mirrors `vcs_stashes` (vcs.rs:197): the repository's stash entries (tab counts).
    pub fn vcs_stashes(&self) -> EngineResult<Vec<ide_vcs::Stash>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.stashes().map_err(err)
    }

    // ---- W9 (G11): the stash write commands (src-tauri/src/commands/vcs.rs:399-433) ----
    // ide-host wraps these in `with_repo_recorded` local-history records ("Git stash" /
    // "Git unstash", ops/vcs/commands.rs:703,722); this shell has no local-history store —
    // NOTE in coverage; the Git CONSOLE lines come from the ops.ts runner at the shell's
    // spawn choke point (stash.rs `run_op`).

    /// Mirrors `vcs_stash_push` (vcs.rs:399-408): `git stash push -q [--include-untracked]
    /// [--keep-index] [-m <msg>]` (write.rs:1009-1021). Empty message ⇒ None so git
    /// generates the `WIP on <branch>` subject.
    pub fn vcs_stash_push(&self, message: &str, include_untracked: bool, keep_index: bool) -> EngineResult<()> {
        self.repo
            .as_ref()
            .ok_or_else(|| "no project open".to_string())?
            .stash_push(if message.is_empty() { None } else { Some(message) }, include_untracked, keep_index)
            .map_err(err)
    }

    /// Mirrors `vcs_stash_apply` (vcs.rs:412-422): branch=Some routes `git stash branch`
    /// (create + checkout at the stash base, apply with index, drop — write.rs:1033-1042);
    /// None routes `git stash pop|apply -q [--index] stash@{i}` (write.rs:1023-1031).
    pub fn vcs_stash_apply(
        &self,
        index: u32,
        pop: bool,
        reinstate_index: bool,
        branch: Option<&str>,
    ) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        match branch {
            Some(name) => repo.stash_branch(index, name),
            None => repo.stash_apply(index, pop, reinstate_index),
        }
        .map_err(err)
    }

    /// Mirrors `vcs_stash_drop` (vcs.rs:426-433): `git stash drop -q stash@{i}` without
    /// applying (write.rs:1045-1047).
    pub fn vcs_stash_drop(&self, index: u32) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.stash_drop(index).map_err(err)
    }

    /// Mirrors `vcs_log` (vcs.rs:82): one page of the log for a full `LogQuery` (the reference's
    /// `vcsLog(root, query)` — logStore.ts:890-929 assembles the same field set). Blocking: the
    /// shell runs it on a background job thread. `vcs_head_message` below is the narrow
    /// `{branch:"HEAD", limit:1}` shape the Commit panel uses for Amend (commitStore.ts:164-175).
    pub fn vcs_log(&self, query: &ide_vcs::LogQuery) -> EngineResult<Vec<ide_vcs::Commit>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.log(query).map_err(err)
    }

    /// Mirrors `vcs_log_refs` (vcs.rs:93): commit id → raw ref string (`"HEAD -> main"`,
    /// `"tag: v1"`, `"origin/main"`) for every ref the log shows; the row-badge source.
    pub fn vcs_log_refs(&self) -> EngineResult<std::collections::BTreeMap<String, String>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.log_refs().map_err(err)
    }

    /// Mirrors `vcs_log_users` (vcs.rs:103): distinct `"Name <email>"` author lines, the User
    /// filter dropdown's source.
    pub fn vcs_log_users(&self) -> EngineResult<Vec<String>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.log_users().map_err(err)
    }

    /// Mirrors `vcs_log_details` (vcs.rs:123): full message + containing branches + signature
    /// fields for one revision (the details pane's batch unit; `vcs_log_details_batch` on the
    /// Tauri side only cancels, which this single-window shell does not need — NOTE).
    pub fn vcs_log_details(&self, revision: &str) -> EngineResult<ide_vcs::LogDetails> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.log_details_cancellable(revision, &cancel).map_err(err)
    }

    /// Mirrors `vcs_commit_files` (vcs.rs:168): the files a commit changed vs its first parent
    /// (root commit vs the empty tree) — the details pane's changed-files list.
    pub fn vcs_commit_files(&self, commit: &str) -> EngineResult<Vec<ide_vcs::ChangedFile>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.commit_files(commit).map_err(err)
    }

    /// Mirrors `vcs_commits_changes` (vcs.rs:180): combined changes of several commits, oldest
    /// first (multi-selection details).
    pub fn vcs_commits_changes(&self, commits: &[String]) -> EngineResult<Vec<ide_vcs::RevisionChange>> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.commits_changes(commits).map_err(err)
    }

    /// Mirrors `vcs_merge` (vcs.rs:377): merge `branch` into HEAD (ide-vcs `Repo::merge`; local
    /// changes are stashed and restored around it). Blocking.
    pub fn vcs_merge(&self, branch: &str) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.merge(branch).map_err(err)
    }

    /// W13: mirrors `vcs_merge_with` (vcs.rs:586-594 → `ide_vcs::Repo::merge_with`, manage.rs:212):
    /// the Merge dialog's full option set (`MergeOptions{noFf,ffOnly,squash,noCommit,message}`);
    /// the arg builder `merge_args` (manage.rs:105) is the engine's, so flag exclusivity and
    /// `-m`/`--no-edit` land exactly like the reference.
    pub fn vcs_merge_with(&self, branches: &[String], options: &ide_vcs::MergeOptions) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.merge_with(branches, options).map_err(err)
    }

    /// W13: mirrors `vcs_rebase_with` (vcs.rs:599-607 → `Repo::rebase_with`, manage.rs:220):
    /// `RebaseOptions{onto,rebaseMerges,keepEmpty}` through the engine's `rebase_args`.
    pub fn vcs_rebase_with(&self, upstream: &str, options: &ide_vcs::RebaseOptions) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.rebase_with(upstream, options).map_err(err)
    }

    /// W13: mirrors `vcs_remote` with `RemoteOp::PullFrom { remote, branches, rebase, options }`
    /// (vcs.rs:191,611): the Pull… dialog's lane (`Repo::pull_from`, manage.rs:228) — streamed,
    /// cancellable.
    pub fn vcs_pull_from(
        &self,
        remote: &str,
        branches: &[String],
        rebase: bool,
        options: &ide_vcs::MergeOptions,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        self.repo
            .as_ref()
            .ok_or_else(|| "no project open".to_string())?
            .pull_from(remote, branches, rebase, options, cancel, on_output)
            .map_err(err)
    }

    /// W13: mirrors `vcs_edit_remote` (vcs.rs:617-624 → `Repo::edit_remote`, manage.rs:246):
    /// the Manage Remotes dialog's Add / Remove / Edit (rename + set-url) edits.
    pub fn vcs_edit_remote(&self, edit: &ide_vcs::RemoteEdit) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.edit_remote(edit).map_err(err)
    }

    /// W13: mirrors `vcs_remote` with `RemoteOp::ResetToUpstream` (remoteUi.tsx:59-77):
    /// `git reset --hard <upstream>` through `Repo::reset_to_upstream` (lib.rs:1288).
    pub fn vcs_reset_to_upstream(
        &self,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        self.repo
            .as_ref()
            .ok_or_else(|| "no project open".to_string())?
            .reset_to_upstream(cancel, on_output)
            .map_err(err)
    }

    /// Mirrors `vcs_rebase` (vcs.rs:388): rebase the current branch onto `onto`. Blocking.
    pub fn vcs_rebase(&self, onto: &str) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.rebase(onto).map_err(err)
    }

    /// Mirrors `vcs_operation` (vcs.rs:544) with `GitOperation::CherryPick`
    /// (ide-host ops/vcs/commands.rs:189): cherry-pick `commits` (oldest first) onto HEAD,
    /// git's lines streamed. Blocking.
    pub fn vcs_cherry_pick(&self, commits: &[String], on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.cherry_pick_with(commits, true, &cancel, on_output).map_err(err)
    }

    /// Mirrors `vcs_operation` with `GitOperation::Revert`: revert `commits` (newest first).
    pub fn vcs_revert(&self, commits: &[String], on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.revert(commits, &cancel, on_output).map_err(err)
    }

    /// Mirrors `vcs_operation` with `GitOperation::Reset`: move HEAD to `commit` (Reset Current
    /// Branch to Here).
    pub fn vcs_reset(&self, commit: &str, mode: ide_vcs::ResetMode, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        repo.reset(commit, mode, &cancel, on_output).map_err(err)
    }

    /// Mirrors `vcs_operation`'s in-progress arms: Continue / Abort / Skip the merge, rebase,
    /// cherry-pick or revert in progress (`kind`: "continue" | "abort" | "skip").
    pub fn vcs_op_run(&self, kind: &str, on_output: &dyn Fn(String)) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let cancel = ide_core::CancellationToken::new();
        match kind {
            "abort" => repo.abort_operation(&cancel, on_output),
            "skip" => repo.skip_operation(&cancel, on_output),
            _ => repo.continue_operation(&cancel, on_output),
        }
        .map_err(err)
    }

    /// Mirrors `vcs_create_tag` (vcs.rs:565): tag `name` on `commit`; annotated when `message`
    /// is given.
    pub fn vcs_create_tag(&self, name: &str, commit: &str, message: Option<&str>) -> EngineResult<()> {
        self.repo
            .as_ref()
            .ok_or_else(|| "no project open".to_string())?
            .create_tag(name, commit, message, false)
            .map_err(err)
    }

    /// Mirrors `vcs_delete_tag` (vcs.rs:330).
    pub fn vcs_delete_tag(&self, name: &str) -> EngineResult<()> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.delete_tag(name).map(|_| ()).map_err(err)
    }

    /// Resolves a revision expression through the `vcs_log` route: `Some(id)` when `rev` names a
    /// reachable commit. (No bare `vcs_rev_parse` command exists — the reference's Go to
    /// Hash/Branch/Tag dialog searches the log itself, historyActions.tsx:255-274; NOTE.)
    pub fn resolve_rev(&self, rev: &str) -> EngineResult<Option<String>> {
        let query =
            ide_vcs::LogQuery { branch: Some(rev.to_string()), limit: 1, summary_only: true, ..Default::default() };
        Ok(self.vcs_log(&query).ok().and_then(|v| v.into_iter().next().map(|c| c.id)))
    }

    // ---- W10 (G13/G14): worktrees + conflict resolution (src-tauri vcs.rs:453,628-659) ----

    /// Mirrors `vcs_worktrees` (vcs.rs:628-634): `git worktree list --porcelain` parsed by
    /// ide-vcs (manage.rs:157-208/270): the main worktree first, `main` set on it;
    /// `branch` = short name (refs/heads/ stripped), `head` = checked-out commit
    /// (`None` for a bare repository), `locked`/`prunable` from the porcelain flags.
    /// The reference's `repo: Option<PathBuf>` maps to the single opened repository (NOTE).
    pub fn vcs_worktrees(&self) -> EngineResult<Vec<ide_vcs::Worktree>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.worktrees().map_err(err)
    }

    /// Mirrors `vcs_add_worktree` (vcs.rs:638-647): `git worktree add [-b <new_branch>] --
    /// <path> <commitish>` (manage.rs:278-289). Blocking — the shell runs it off the UI thread.
    pub fn vcs_add_worktree(&self, path: &Path, commitish: &str, new_branch: Option<&str>) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let path = crate::worktree::worktree_target_path(repo.root(), path);
        repo.add_worktree(&path, commitish, new_branch).map_err(err)
    }

    /// Mirrors `vcs_remove_worktree` (vcs.rs:651-659): `git worktree remove [--force] --
    /// <path>`. ide-host's guard (ops/vcs.rs:56-58) refuses worktrees containing the open
    /// project with the tooltip's own message — mirrored shell-side in
    /// [`crate::worktree::remove_guard`]. Blocking.
    pub fn vcs_remove_worktree(&self, path: &Path, force: bool) -> EngineResult<()> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        let path = crate::worktree::worktree_target_path(repo.root(), path);
        repo.remove_worktree(&path, force).map_err(err)
    }

    /// Mirrors `vcs_conflict_versions` (vcs.rs:453-459 → `ide_vcs::Repo::merge_versions`,
    /// lib.rs:1473): the conflicted file's versions with the USER's side as `ours` (git's
    /// stage 2, swapped to stage 3 during a rebase) plus `sides` (who is on each side) and
    /// `merged` (three-way merge with diff3 blocks) — the merge editor's whole input.
    pub fn vcs_conflict_versions(&self, path: &Path) -> EngineResult<ide_vcs::MergeVersions> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.merge_versions(path, encoding_rs::UTF_8).map_err(err)
    }

    /// Mirrors `writeFileText(path, text, {save:true, exact:true})` (ops.ts:244-256) for the
    /// no-editor arm (`applyFileEdits`, :258-270): `docOpen → docEdit → docSave → docClose`.
    /// Running through the document registry keeps the shell's dirty/EOL pipeline exact and
    /// leaves an already-open file tab consistent (its reload adopts the new text).
    pub fn write_file_text(&mut self, path: &Path, text: &str) -> EngineResult<()> {
        let info = self.doc_open(path)?;
        let r = self.doc_edit_text(info.id, text).and_then(|_| self.doc_save(info.id));
        let _ = self.doc_close(info.id);
        r.map(|_| ())
    }

    /// Mirrors `vcs_diff_revisions` (vcs.rs:676): files that differ between two revisions.
    pub fn vcs_diff_revisions(&self, from: &str, to: &str) -> EngineResult<Vec<ide_vcs::ChangedFile>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.diff_revisions(from, to).map_err(err)
    }

    /// Mirrors `vcs_diff_numstat` (vcs.rs:690): added/removed lines between two revisions,
    /// limited to `paths` (empty = every file) — the details pane's `+A −R` chip.
    pub fn vcs_diff_numstat(
        &self,
        from: &str,
        to: &str,
        paths: &[String],
    ) -> EngineResult<Vec<ide_vcs::FileLineStats>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.diff_numstat(from, to, paths).map_err(err)
    }

    /// Mirrors `vcs_revision_children` (vcs.rs:145): one immutable-revision directory (names
    /// ending `/` are directories) — the Browse Repository at Revision tree.
    pub fn vcs_revision_children(&self, revision: &str, directory: &str) -> EngineResult<Vec<String>> {
        self.repo
            .as_ref()
            .ok_or_else(|| "no project open".to_string())?
            .revision_children(revision, directory)
            .map_err(err)
    }

    /// Mirrors `vcs_revision_files` (vcs.rs:157): every file of a revision (the Browse dialog's
    /// searchable full list).
    pub fn vcs_revision_files(&self, revision: &str) -> EngineResult<Vec<String>> {
        self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.revision_files(revision).map_err(err)
    }

    /// Mirrors `vcs_log` for one narrow query shape: the reference reads HEAD's
    /// message through `vcsLog(root, {branch:"HEAD", skip:0, limit:1, ...})` when Amend is
    /// ticked (commitStore.ts:164-175). `Ok(None)` on an unborn branch.
    pub fn vcs_head_message(&self) -> EngineResult<Option<String>> {
        let query = ide_vcs::LogQuery {
            branch: Some("HEAD".into()),
            path: None,
            author: None,
            text: None,
            skip: 0,
            limit: 1,
            ..Default::default()
        };
        Ok(self.vcs_log(&query).ok().and_then(|v| v.into_iter().next().map(|c| c.message)))
    }

    /// Mirrors `vcs_commit` (vcs.rs:238) exactly: `(repo, message, options)` — the shell's
    /// single project maps `repo` to the opened repository (the parameter exists for
    /// multi-root; NOTE). Returns the new HEAD commit id. Blocking: run off the UI thread.
    pub fn vcs_commit(&self, message: &str, options: &ide_vcs::CommitOptions) -> EngineResult<String> {
        self.repo
            .as_ref()
            .ok_or_else(|| "no project open".to_string())?
            .commit_with(message, options, &|_| Ok::<_, ide_core::IdeError>(encoding_rs::UTF_8))
            .map_err(err)
    }

    /// Mirrors `vcs_file_at` (vcs.rs:44) for the given repository root: `None` when the
    /// path is outside the opened repository (the reference routes per root — single-root
    /// shell, NOTE).
    pub fn check_file_at(&self, repo_root: &Path, path: &Path, rev: &str) -> EngineResult<Option<String>> {
        match self.repo.as_ref() {
            Some(r) if r.root() == repo_root => self.vcs_file_at(path, rev),
            Some(_) => Ok(None),
            None => Err("no project open".to_string()),
        }
    }

    /// Mirrors `vcs_changelists_load` (vcs.rs:816 → ops/vcs/commands.rs:1264):
    /// `<project>/.gitrune/changelists.json`, repaired to a sane state (ide-vcs' own loader —
    /// this shell reads the file through the same crate function, never its own parser).
    pub fn vcs_changelists_load(&self) -> ide_vcs::ChangelistState {
        let Some(root) = self.repo.as_ref().map(|r| r.root().to_path_buf()) else {
            return ide_vcs::ChangelistState::initial();
        };
        let file = ide_core::project_dir::path(&root, "changelists.json");
        ide_vcs::changelists::load(&file)
    }

    /// Mirrors `vcs_changelists_save` (vcs.rs:822): normalises and writes the blob (atomic
    /// `.tmp` + rename, ide-vcs). Like the reference command (ops/vcs/commands.rs:1269-1273)
    /// it first runs `keep_private`: `.gitrune/.gitignore` gets `/shelf/` + `/changelists.json`
    /// so the per-project state never shows up as an untracked change (ide-vcs' own helper).
    pub fn vcs_changelists_save(&self, changelists: &ide_vcs::ChangelistState) -> EngineResult<()> {
        let root = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?.root().to_path_buf();
        let dir = ide_core::project_dir::path(&root, "");
        let _ = ide_vcs::changelists::ensure_ignored(&dir, &["/shelf/", "/changelists.json"]);
        let file = ide_core::project_dir::path(&root, "changelists.json");
        ide_vcs::changelists::save(&file, changelists).map_err(err)
    }

    // ---- W11 (G15): the GitHub face — one method per src-tauri command (commands/github.rs) ----
    // Every method calls the SAME `ide-github` function the Tauri command calls, so argv
    // construction, JSON parsing and gh-failure classification stay in one place (the crate is
    // read-only here, H8). The Tauri commands are `async` + `spawn_blocking`; this shell runs them
    // off the UI thread through its own background inboxes (see `github::load_*`).
    // `repo: Option<PathBuf>` (multi-root projects) maps to this shell's single repository: the
    // facade ignores it and uses the opened repo's root, like `root(window, state, None)`
    // (github.rs:19-29 → `repos.primary()`).

    /// Mirrors `gh_account_repos` (github.rs:41): the repositories of the account gh is signed
    /// in to. Needs no project, and no `root()` — gh runs wherever (account.rs).
    pub fn gh_account_repos(&self) -> ide_github::GhAccountRepos {
        ide_github::account_repositories()
    }

    /// Mirrors `vcs_remotes` (vcs.rs:611) — the GitHub remotes of the connected repository
    /// (`data/repository.ts:145` calls exactly this to build its selector).
    pub fn vcs_remotes(&self) -> EngineResult<Vec<ide_vcs::Remote>> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.remotes().map_err(err)
    }

    /// Mirrors `vcs_merge_base` (vcs.rs:716): the merge base of two revisions (`create/store.ts:334`).
    pub fn vcs_merge_base(&self, a: &str, b: &str) -> EngineResult<Option<String>> {
        let repo = self.repo.as_ref().ok_or_else(|| "no project open".to_string())?;
        repo.merge_base(a, b).map_err(err)
    }

    /// Mirrors `gh_availability` (github.rs:47): whether gh is installed and signed in, and
    /// which GitHub repository the project maps to. Never errors — every failure arrives as a
    /// `GhAvailability` variant (`notInstalled` / `notLoggedIn` / `notGitHub` / `error`).
    pub fn gh_availability(&self) -> EngineResult<ide_github::GhAvailability> {
        let root = self.gh_root()?;
        Ok(ide_github::availability(&root))
    }

    /// Mirrors `gh_pr_list` (github.rs:58).
    pub fn gh_pr_list(&self, query: &ide_github::PrListQuery) -> EngineResult<Vec<ide_github::PullRequestSummary>> {
        let root = self.gh_root()?;
        ide_github::list(&root, query).map_err(err)
    }

    /// Mirrors `gh_pr_view` (github.rs:70).
    pub fn gh_pr_view(&self, number: u32) -> EngineResult<ide_github::PullRequestDetails> {
        let root = self.gh_root()?;
        ide_github::view(&root, number).map_err(err)
    }

    /// Mirrors `gh_pr_review_comments` (github.rs:82).
    pub fn gh_pr_review_comments(&self, number: u32) -> EngineResult<Vec<ide_github::PrReviewComment>> {
        let root = self.gh_root()?;
        ide_github::review_comments(&root, number).map_err(err)
    }

    /// Mirrors `gh_pr_checkout` (github.rs:94): `gh pr checkout <n>` streamed line by line.
    /// The reference emits `VcsChanged` afterwards (github.rs:112) — the shell's caller refreshes
    /// the branch widget + console from its inbox (W9 lane).
    pub fn gh_pr_checkout(
        &self,
        number: u32,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<()> {
        let root = self.gh_root()?;
        ide_github::checkout(&root, number, cancel, on_output).map_err(err)
    }

    /// Mirrors `gh_pr_create` (github.rs:119); returns the new pull request's URL.
    pub fn gh_pr_create(
        &self,
        pr: &ide_github::CreatePullRequest,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<String> {
        let root = self.gh_root()?;
        ide_github::create(&root, pr, cancel, on_output).map_err(err)
    }

    /// Mirrors `gh_pr_review` (github.rs:143).
    pub fn gh_pr_review(&self, number: u32, event: ide_github::ReviewEvent, body: &str) -> EngineResult<()> {
        let root = self.gh_root()?;
        ide_github::submit_review(&root, number, event, body).map_err(err)
    }

    /// Mirrors `gh_pr_comment` (github.rs:157).
    pub fn gh_pr_comment(&self, number: u32, body: &str) -> EngineResult<()> {
        let root = self.gh_root()?;
        ide_github::add_comment(&root, number, body).map_err(err)
    }

    /// Mirrors `gh_api` (github.rs:171): a GraphQL / REST call through `gh api`.
    pub fn gh_api(&self, request: &ide_github::GhApiRequest) -> EngineResult<String> {
        let root = self.gh_root()?;
        ide_github::api(&root, request).map_err(err)
    }

    /// Mirrors `gh_pr_prepare_diff` (github.rs:185): fetches what a local PR diff needs.
    #[allow(clippy::too_many_arguments)]
    pub fn gh_pr_prepare_diff(
        &self,
        number: u32,
        head_oid: &str,
        base_oid: &str,
        base_ref: &str,
        name_with_owner: &str,
        cancel: &ide_core::CancellationToken,
        on_output: &dyn Fn(String),
    ) -> EngineResult<ide_github::PrDiffRevisions> {
        let root = self.gh_root()?;
        ide_github::prepare_diff(&root, number, head_oid, base_oid, base_ref, name_with_owner, cancel, on_output)
            .map_err(err)
    }

    /// `gh` runs in the primary repository's root (github.rs:27 `repos.primary()`, falling back
    /// to the project root). No project → the shell's own message (the reference answers with an
    /// `unavailable` IdeError from `state.project()` instead).
    fn gh_root(&self) -> EngineResult<PathBuf> {
        self.repo.as_ref().map(|r| r.root().to_path_buf()).ok_or_else(|| "no project open".to_string())
    }
}

/// `github.createPullRequest` chord / `gh pr create` argument construction, re-exported so the
/// shell's unit tests pin the argv the reference builds (lib.rs:152 `list_args`, lib.rs:239
/// create args, lib.rs:301 `api_args`) without duplicating it.
pub use ide_github::{PrListQuery, PrStateFilter, list_args};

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
