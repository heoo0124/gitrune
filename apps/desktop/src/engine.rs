//! Synchronous engine facade for the desktop shell.
//!
//! This is the only module that uses the engine crates (`ide_vcs`, `ide_vfs`,
//! `ide_workspace`). It is plain blocking Rust with no UI types and no `rune` dependency:
//! every fallible method returns [`EngineResult`], carrying the engine's error as a
//! plain message (`IdeError::to_string()`). [`Engine`] holds at most one open project
//! (a git repository) and records it in the recent-projects file on every successful
//! [`Engine::open`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Current wall clock in epoch milliseconds, used as the anchor for the `Date` log filter's
/// relative "last N days" bounds. Not injectable on purpose: the tests only use the two
/// saturated ends of the range (`since_days` far in the past / far larger than the repo's age),
/// so they never depend on a fixture's exact commit timestamps.
fn now_epoch_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

/// Result of an engine call; the error is the engine's message rendered as a `String`.
pub type EngineResult<T> = Result<T, String>;

/// The open project: its repository root and the shared repository handle.
struct Project {
    root: PathBuf,
    repo: Arc<ide_vcs::Repo>,
}

/// Parameters for [`Engine::log_filtered`]: the Log-filters row of the reference product.
#[derive(Debug, Clone, Default)]
pub struct LogFilter {
    /// `Filter by message` needle; empty means no text filter.
    pub text: String,
    /// `.*` — `text` is a regular expression.
    pub regex: bool,
    /// `Cc` — `text` matches case-sensitively.
    pub match_case: bool,
    /// Selected branch in the `Branch` dropdown; empty = all branches (HEAD).
    pub branch: String,
    /// Selected author in the `User` dropdown; empty = everyone.
    pub author: String,
    /// `Date` dropdown, lower bound: keep commits whose committer time is at least
    /// `now - since_days * 86400s` ("last N days"). `None` = `Any time`.
    pub since_days: Option<i64>,
    /// `Date` dropdown, upper bound: keep commits whose committer time is older than
    /// `now - until_days * 86400s`. `Some(0)` therefore means "everything up to now"
    /// (i.e. today and earlier); `None` = no upper bound.
    pub until_days: Option<i64>,
    /// Rows to skip (paging).
    pub skip: u32,
    /// Row cap; `0` means "no limit", matching `ide_vcs::LogQuery`'s own semantics.
    pub limit: u32,
}

/// The synchronous engine facade: one optional open project plus the directory holding
/// `recent.json`.
pub struct Engine {
    project: Option<Project>,
    recents_dir: PathBuf,
}

impl Engine {
    /// Creates an engine whose recent-projects file lives in `recents_dir`. Does not touch disk.
    pub fn new(recents_dir: PathBuf) -> Self {
        Self { project: None, recents_dir }
    }

    /// Directory holding `recent.json`.
    pub fn recents_dir(&self) -> &Path {
        &self.recents_dir
    }

    // ---- welcome screen ----

    /// Recently opened projects, newest first. Re-read from disk on every call; a missing
    /// file yields an empty list.
    pub fn recent_projects(&self) -> Vec<ide_workspace::RecentProject> {
        ide_workspace::RecentProjects::load(&self.recents_dir).list()
    }

    // ---- open ----

    /// Opens the git repository containing `path` (a file resolves to its parent directory).
    /// Fails when `path` is not inside a git repository. A failing recent-projects write is
    /// ignored. Replaces any previously open project.
    pub fn open(&mut self, path: &Path) -> EngineResult<()> {
        let Some(repo) = ide_vcs::Repo::discover(path).map_err(|e| e.to_string())? else {
            return Err(format!("不是 git 仓库：{}", path.display()));
        };
        let root = repo.root().to_path_buf();
        let branch = repo.head().ok().and_then(|(b, _)| b);
        self.project = Some(Project { root: root.clone(), repo: Arc::new(repo) });
        let _ = ide_workspace::RecentProjects::load(&self.recents_dir).touch(&root, branch);
        Ok(())
    }

    /// Whether a project is currently open.
    pub fn is_open(&self) -> bool {
        self.project.is_some()
    }

    /// Root directory of the open project, if any.
    pub fn root(&self) -> Option<&Path> {
        self.project.as_ref().map(|p| p.root.as_path())
    }

    fn project(&self) -> EngineResult<&Project> {
        self.project.as_ref().ok_or_else(|| "没有打开的项目".to_string())
    }

    // ---- read ----

    /// Current branch, HEAD commit and upstream tracking of the open project.
    pub fn branch_info(&self) -> EngineResult<ide_vcs::BranchInfo> {
        self.project()?.repo.branch_info().map_err(|e| e.to_string())
    }

    /// Working-tree and index changes: `rel_path` is repository-relative, `path` absolute.
    pub fn status(&self) -> EngineResult<Vec<ide_vcs::FileStatus>> {
        self.project()?.repo.status().map_err(|e| e.to_string())
    }

    /// Unified diff of `rel_path` (repository-relative): index↔worktree when `staged` is
    /// false, HEAD↔index when true.
    pub fn diff_unified(&self, rel_path: &str, staged: bool) -> EngineResult<String> {
        let p = self.project()?;
        p.repo.diff_text(&p.root.join(rel_path), staged, encoding_rs::UTF_8).map_err(|e| e.to_string())
    }

    /// Commit history of the open project, newest first, up to `limit` commits.
    pub fn log(&self, limit: u32) -> EngineResult<Vec<ide_vcs::Commit>> {
        let p = self.project()?;
        let mut q = ide_vcs::LogQuery::default();
        q.limit = limit;
        p.repo.log(&q).map_err(|e| e.to_string())
    }

    // ---- log panel (V4 gap S1a: docs/v4-gap.md §2.1) ----

    /// Branch rows for the Log `Branches` tree (local + remote, current flagged).
    pub fn branches(&self) -> EngineResult<Vec<ide_vcs::Branch>> {
        self.project()?.repo.branches().map_err(|e| e.to_string())
    }

    /// Reference names pointing at commit ids (`HEAD`, `main`, `origin/main`, `tag: <name>`)
    /// — the badges in the commit graph. `ide_vcs::Repo::log_refs` returns the short label,
    /// not the `refs/heads/...` full name.
    pub fn log_refs(&self) -> EngineResult<std::collections::BTreeMap<String, String>> {
        self.project()?.repo.log_refs().map_err(|e| e.to_string())
    }

    /// Distinct author names for the Log `User` filter dropdown.
    pub fn log_users(&self) -> EngineResult<Vec<String>> {
        self.project()?.repo.log_users().map_err(|e| e.to_string())
    }

    /// A commit's changed files (Log › Changed files subtree).
    pub fn commit_files(&self, commit: &str) -> EngineResult<Vec<ide_vcs::ChangedFile>> {
        self.project()?.repo.commit_files(commit).map_err(|e| e.to_string())
    }

    /// Full message, containing branches and signature state for the commit-detail pane.
    pub fn log_details(&self, revision: &str) -> EngineResult<ide_vcs::LogDetails> {
        self.project()?.repo.log_details(revision).map_err(|e| e.to_string())
    }

    /// Commit history with the Log-filters row applied; mirrors what `ide_vcs::LogQuery`
    /// supports without inventing new semantics. A default [`LogFilter`] (`limit == 0`)
    /// means "no cap", which is `LogQuery`'s own convention, so it returns the whole
    /// history rather than nothing.
    pub fn log_filtered(&self, filter: &LogFilter) -> EngineResult<Vec<ide_vcs::Commit>> {
        let p = self.project()?;
        let mut q = ide_vcs::LogQuery::default();
        q.text = (!filter.text.is_empty()).then(|| filter.text.clone());
        q.text_regex = filter.regex;
        q.text_match_case = filter.match_case;
        q.branch = (!filter.branch.is_empty()).then(|| filter.branch.clone());
        q.author = (!filter.author.is_empty()).then(|| filter.author.clone());
        // `Date` dropdown: "last N days" bounds, computed from the wall clock here so the UI can
        // stay unit-free. `since_ms`/`until_ms` are epoch milliseconds and `ide_vcs` filters with
        // `time >= since && time < until`; the `Date` button installs only `since_days`, and
        // `until_days = Some(0)` is available as the "up to now" upper bound.
        let now_ms = now_epoch_ms();
        q.since_ms = filter.since_days.map(|d| now_ms - d as f64 * 86_400_000.0);
        q.until_ms = filter.until_days.map(|d| now_ms - d as f64 * 86_400_000.0);
        q.skip = filter.skip;
        q.limit = filter.limit;
        p.repo.log(&q).map_err(|e| e.to_string())
    }

    /// Create (and optionally check out) a branch; used by the Branches tree `New Branch…`.
    pub fn create_branch(&self, name: &str, start: Option<&str>, checkout: bool) -> EngineResult<()> {
        self.project()?.repo.create_branch(name, start, checkout).map_err(|e| e.to_string())
    }

    /// Delete a branch; used by the Branches tree `Delete Branch`.
    pub fn delete_branch(&self, name: &str, force: bool) -> EngineResult<()> {
        self.project()?.repo.delete_branch(name, force).map_err(|e| e.to_string())
    }

    /// Check out a branch (`Navigate Log to Selected Branch` / double-click).
    pub fn checkout_branch(&self, branch: &str) -> EngineResult<()> {
        self.project()?.repo.checkout(branch, false).map_err(|e| e.to_string())
    }

    /// The empty tree: git's own "no files at all" revision. A root commit has no parent, so
    /// `<sha>^` does not resolve (it is an error, not an empty side) — [`Engine::diff_rev_files`]
    /// accepts this constant (and `""`) for a side that must mean "the file did not exist",
    /// which yields the all-added / all-deleted diff the reference product's `Show Diff` shows.
    pub const EMPTY_TREE: &'static str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

    /// Text of `rel_path` (repository-relative) at `rev`: `None` when the file does not exist
    /// there — the missing side of a commit's file diff (added file at the parent, deleted file
    /// at the commit). `rev` is any revision git understands (`HEAD`, `HEAD~2`, a tag, a full or
    /// short commit id); a revision that does not resolve is an `Err` (see
    /// [`Engine::diff_rev_files`] for the empty-tree marker). Unchanged bytes, not the working
    /// file: an uncommitted edit never shows up here.
    pub fn file_at_rev(&self, rel_path: &str, rev: &str) -> EngineResult<Option<String>> {
        let p = self.project()?;
        p.repo.file_at(&p.root.join(rel_path), Some(rev), encoding_rs::UTF_8).map_err(|e| e.to_string())
    }

    /// Line hunks of `rel_path` between two revisions — the `Show Diff` payload for one changed
    /// file of a commit (`from_rev` is normally its first parent, `to_rev` the commit itself).
    /// Each side is read with [`Engine::file_at_rev`], so the markers `""` and
    /// [`Engine::EMPTY_TREE`] mean "no such file on that side" without asking git: for a root
    /// commit (empty `Commit::parents`) callers pass `from_rev = Engine::EMPTY_TREE` and get an
    /// all-[`ide_vcs::HunkKind::Added`] hunk set; a deleted file's `to_rev` works the same way in
    /// reverse. Any other revision that fails to resolve is an `Err`. Both sides being absent (a
    /// path never in either tree) gives no hunks.
    pub fn diff_rev_files(&self, rel_path: &str, from_rev: &str, to_rev: &str) -> EngineResult<Vec<ide_vcs::LineHunk>> {
        let old = self.rev_side(rel_path, from_rev)?;
        let new = self.rev_side(rel_path, to_rev)?;
        Ok(ide_vcs::diff_hunks(old.as_deref().unwrap_or(""), new.as_deref().unwrap_or("")))
    }

    /// One side of [`Engine::diff_rev_files`]: the empty marker revisions short-circuit to
    /// `None`, everything else goes through git.
    fn rev_side(&self, rel_path: &str, rev: &str) -> EngineResult<Option<String>> {
        if rev.is_empty() || rev == Self::EMPTY_TREE {
            return Ok(None);
        }
        self.file_at_rev(rel_path, rev)
    }

    /// Tag names, sorted; for the Log `Branches` tree's `Tags` group (the graph badges come from
    /// [`Engine::log_refs`], which labels them `tag: <name>`).
    pub fn tags(&self) -> EngineResult<Vec<String>> {
        self.project()?.repo.tags().map_err(|e| e.to_string())
    }

    /// Lists one directory level (`abs_dir`, absolute), directories first.
    pub fn read_dir(&self, abs_dir: &Path) -> EngineResult<Vec<ide_vfs::FileEntry>> {
        self.project()?;
        ide_vfs::read_dir(abs_dir, &[]).map_err(|e| e.to_string())
    }

    /// Loads a text file with encoding/BOM/binary detection.
    pub fn load_text(&self, abs: &Path) -> EngineResult<ide_vfs::LoadedText> {
        self.project()?;
        ide_vfs::load_text(abs).map_err(|e| e.to_string())
    }

    // ---- write ----

    /// Atomically writes `text` to `abs` in `encoding` (e.g. `"utf-8"`). Returns the new mtime.
    pub fn save_text(&self, abs: &Path, text: &str, encoding: &str, has_bom: bool) -> EngineResult<f64> {
        self.project()?;
        ide_vfs::save_text(abs, text, encoding, has_bom).map_err(|e| e.to_string())
    }

    /// Stages the given absolute paths.
    pub fn stage(&self, abs_paths: &[PathBuf]) -> EngineResult<()> {
        self.project()?.repo.stage(abs_paths).map_err(|e| e.to_string())
    }

    /// Unstages the given absolute paths.
    pub fn unstage(&self, abs_paths: &[PathBuf]) -> EngineResult<()> {
        self.project()?.repo.unstage(abs_paths).map_err(|e| e.to_string())
    }

    /// Commits the index and returns the new HEAD commit id. An empty message is rejected.
    pub fn commit(&self, message: &str) -> EngineResult<String> {
        self.project()?.repo.commit(message, false, false).map_err(|e| e.to_string())
    }

    /// Discard working-tree changes of the given repository-relative paths
    /// (`Repo::discard`; restores tracked files from the index/HEAD).
    pub fn discard(&self, rel_paths: &[PathBuf]) -> EngineResult<()> {
        self.project()?.repo.discard(rel_paths).map_err(|e| e.to_string())
    }

    /// Per-line blame of `abs` (repository file). `text` is the in-memory buffer when the
    /// editor has unsaved edits (None blames the file on disk); `revision` None = HEAD.
    pub fn blame(
        &self,
        abs: &Path,
        text: Option<&str>,
        revision: Option<&str>,
    ) -> EngineResult<Vec<ide_vcs::BlameLine>> {
        let p = self.project()?;
        p.repo.blame(abs, text, revision, encoding_rs::UTF_8).map_err(|e| e.to_string())
    }

    // ---- remotes / worktrees (T-207) ----

    /// Fetches all remotes (pruning deleted branches). Progress lines are ignored here.
    pub fn fetch(&self) -> EngineResult<()> {
        let p = self.project()?;
        let cancel = ide_core::CancellationToken::new();
        p.repo.fetch(&cancel, &|_line| {}).map_err(|e| e.to_string())
    }

    /// Pulls the current branch's upstream (merge, fast-forward when possible).
    pub fn pull(&self, rebase: bool) -> EngineResult<()> {
        let p = self.project()?;
        let cancel = ide_core::CancellationToken::new();
        p.repo.pull(rebase, &cancel, &|_line| {}).map_err(|e| e.to_string())
    }

    /// Pushes the current branch to its upstream (recording upstream when `set_upstream`).
    pub fn push(&self, force_with_lease: bool, set_upstream: bool) -> EngineResult<()> {
        let p = self.project()?;
        let cancel = ide_core::CancellationToken::new();
        p.repo.push(force_with_lease, set_upstream, &cancel, &|_line| {}).map_err(|e| e.to_string())
    }

    /// Working trees of the open repository, main first: `(path, short branch or None, is_main)`.
    pub fn worktrees(&self) -> EngineResult<Vec<(std::path::PathBuf, Option<String>, bool)>> {
        let p = self.project()?;
        let list = p.repo.worktrees().map_err(|e| e.to_string())?;
        Ok(list.into_iter().map(|w| (w.path.into_path_buf(), w.branch, w.main)).collect())
    }

    // ---- stashes (T-303) ----

    /// Stash entries of the open repository, newest first.
    pub fn stashes(&self) -> EngineResult<Vec<ide_vcs::Stash>> {
        self.project()?.repo.stashes().map_err(|e| e.to_string())
    }

    /// Pushes the working tree into a new stash entry (`git stash push`).
    pub fn stash_push(&self, message: Option<&str>, include_untracked: bool) -> EngineResult<()> {
        self.project()?.repo.stash_push(message, include_untracked, false).map_err(|e| e.to_string())
    }

    /// Applies stash `index` (0 = newest); `pop` drops it afterwards.
    pub fn stash_apply(&self, index: u32, pop: bool) -> EngineResult<()> {
        self.project()?.repo.stash_apply(index, pop, false).map_err(|e| e.to_string())
    }

    /// Drops stash `index` without applying it.
    pub fn stash_drop(&self, index: u32) -> EngineResult<()> {
        self.project()?.repo.stash_drop(index).map_err(|e| e.to_string())
    }

    // ---- changelists (T-304) ----

    /// `<repo>/.gitrune/changelists.json`: where IDE-side change lists live.
    fn changelist_file(&self) -> EngineResult<PathBuf> {
        Ok(self.project()?.root.join(".gitrune").join("changelists.json"))
    }

    /// Loads the project's change-list state (defaults to one "Changes" list when absent).
    pub fn changelists(&self) -> EngineResult<ide_vcs::ChangelistState> {
        Ok(ide_vcs::changelists::load(&self.changelist_file()?))
    }

    /// Persists the change-list state; also keeps `.gitrune/` out of version control.
    pub fn save_changelists(&self, state: &ide_vcs::ChangelistState) -> EngineResult<()> {
        let dir = self.project()?.root.join(".gitrune");
        let _ = ide_vcs::changelists::ensure_ignored(&dir, &["/shelf/", "/changelists.json"]);
        ide_vcs::changelists::save(&dir.join("changelists.json"), state).map_err(|e| e.to_string())
    }

    /// The repository-relative path of a changed file's absolute `path` (for change-list keys).
    pub fn rel_path(&self, abs: &Path) -> EngineResult<String> {
        let root = &self.project()?.root;
        Ok(abs
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| abs.to_string_lossy().into_owned()))
    }

    // ---- operations / conflicts (T-305) ----

    /// The git operation in progress (`merge`, `rebase`, …) or None when the repository is clean.
    pub fn operation(&self) -> EngineResult<Option<String>> {
        self.project()?.repo.operation().map_err(|e| e.to_string())
    }

    /// Merges `branch` into HEAD. On conflicts the error is returned and the repository is
    /// left mid-merge (operation() == Some("merge")).
    pub fn merge_branch(&self, branch: &str) -> EngineResult<()> {
        self.project()?.repo.merge(branch).map_err(|e| e.to_string())
    }

    /// Rebases the current branch onto `onto`. On conflicts the error is returned and the
    /// repository is left mid-rebase.
    pub fn rebase_onto(&self, onto: &str) -> EngineResult<()> {
        self.project()?.repo.rebase(onto).map_err(|e| e.to_string())
    }

    /// Concludes the operation in progress (merge --continue / rebase --continue / …).
    pub fn continue_operation(&self) -> EngineResult<()> {
        let cancel = ide_core::CancellationToken::new();
        self.project()?.repo.continue_operation(&cancel, &|_line| {}).map_err(|e| e.to_string())
    }

    /// Aborts the operation in progress (merge --abort / rebase --abort / …).
    pub fn abort_operation(&self) -> EngineResult<()> {
        let cancel = ide_core::CancellationToken::new();
        self.project()?.repo.abort_operation(&cancel, &|_line| {}).map_err(|e| e.to_string())
    }

    /// Skips the current commit of a rebase/cherry-pick/revert (not valid for a merge).
    pub fn skip_operation(&self) -> EngineResult<()> {
        let cancel = ide_core::CancellationToken::new();
        self.project()?.repo.skip_operation(&cancel, &|_line| {}).map_err(|e| e.to_string())
    }

    /// The conflict versions of `abs` (base, ours, theirs) as git's stages: `(Option<String>, Option<String>, Option<String>)`.
    pub fn conflict_versions(&self, abs: &Path) -> EngineResult<(Option<String>, Option<String>, Option<String>)> {
        self.project()?.repo.conflict_versions(abs, encoding_rs::UTF_8).map_err(|e| e.to_string())
    }

    /// The user-side merge versions of `abs`: `MergeVersions { base, ours, theirs, sides, merged }`
    /// (`ours` is the user's side — sides are swapped during a rebase by ide-vcs).
    pub fn merge_versions(&self, abs: &Path) -> EngineResult<ide_vcs::MergeVersions> {
        self.project()?.repo.merge_versions(abs, encoding_rs::UTF_8).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ide_vcs::ChangeKind;
    use ide_vfs::EntryKind;

    /// Runs `git` in `dir` with an explicit identity; panics with stderr on failure.
    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .output()
            .expect("git should spawn");
        assert!(
            out.status.success(),
            "git {:?} failed ({})\nstdout: {}\nstderr: {}",
            args,
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// Creates a fresh repository on `main` with a repository-local identity, so the
    /// engine's own `git commit` never depends on the machine's global git config.
    fn init_repo(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["config", "user.name", "Test"]);
        git(dir, &["config", "user.email", "test@example.com"]);
        git(dir, &["config", "commit.gpgsign", "false"]);
    }

    fn write_file(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    fn canonical(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap()
    }

    /// Canonical base for a tempdir. On macOS `tempfile::tempdir()` hands out paths under
    /// `/var/...`, a symlink to `/private/var/...`. `ide_vcs::Repo` roots are absolute and
    /// lexically cleaned but symlinks are NOT resolved, so tests build their directories on
    /// the canonical base to make the engine root and `std::fs::canonicalize` agree.
    fn base(tmp: &tempfile::TempDir) -> PathBuf {
        canonical(tmp.path())
    }

    #[test]
    fn recents_empty_then_open_and_touch() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let plain = base_dir.join("not-a-repo");
        let repo_dir = base_dir.join("repo");
        std::fs::create_dir_all(&plain).unwrap();
        init_repo(&repo_dir);

        let mut engine = Engine::new(recents.clone());
        assert_eq!(engine.recents_dir(), recents.as_path());
        assert!(engine.recent_projects().is_empty());
        assert!(!engine.is_open());
        assert_eq!(engine.root(), None);

        assert!(engine.open(&plain).is_err());
        assert!(!engine.is_open());
        assert!(engine.recent_projects().is_empty());

        // The recents directory does not exist yet: open creates it through the touch write.
        assert!(!recents.exists());
        engine.open(&repo_dir).unwrap();
        assert!(engine.is_open());
        let root = canonical(&repo_dir);
        assert_eq!(engine.root(), Some(root.as_path()));

        let recents_list = engine.recent_projects();
        assert_eq!(recents_list.len(), 1);
        assert_eq!(recents_list[0].path, root);
        assert_eq!(recents_list[0].name, "repo");
    }

    #[test]
    fn status_stage_commit_log_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        let root = canonical(&repo_dir);

        let mut engine = Engine::new(recents);
        engine.open(&repo_dir).unwrap();
        assert_eq!(engine.root(), Some(root.as_path()));

        let abs = root.join("a.txt");
        write_file(&abs, "one\n");

        let st = engine.status().unwrap();
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rel_path, "a.txt");
        assert_eq!(st[0].unstaged, Some(ChangeKind::Untracked));
        assert_eq!(st[0].staged, None);
        assert_eq!(st[0].path, abs);

        engine.stage(std::slice::from_ref(&abs)).unwrap();
        let st = engine.status().unwrap();
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rel_path, "a.txt");
        assert_eq!(st[0].staged, Some(ChangeKind::Added));
        assert_eq!(st[0].unstaged, None);

        let id = engine.commit("first commit").unwrap();
        assert_eq!(id.len(), 40);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));

        let log = engine.log(10).unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].summary, "first commit");
        assert_eq!(log[0].id, id);

        assert!(engine.status().unwrap().is_empty());

        let info = engine.branch_info().unwrap();
        assert_eq!(info.head_commit, Some(id.clone()));
        assert_eq!(info.head, Some("main".to_string()));

        // Independent evidence: the real git CLI sees the same commit.
        let out =
            std::process::Command::new("git").arg("-C").arg(&root).args(["log", "-1", "--format=%s"]).output().unwrap();
        assert!(out.status.success());
        assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "first commit");
    }

    #[test]
    fn modified_diff_save_text() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        let root = canonical(&repo_dir);

        let mut engine = Engine::new(recents);
        engine.open(&repo_dir).unwrap();

        let abs = root.join("a.txt");
        write_file(&abs, "one\n");
        engine.stage(std::slice::from_ref(&abs)).unwrap();
        engine.commit("initial").unwrap();

        write_file(&abs, "one\ntwo\n");
        let st = engine.status().unwrap();
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rel_path, "a.txt");
        assert_eq!(st[0].unstaged, Some(ChangeKind::Modified));
        assert_eq!(st[0].staged, None);

        let diff = engine.diff_unified("a.txt", false).unwrap();
        assert!(diff.contains("a.txt"), "diff: {diff}");
        assert!(diff.contains("+two"), "diff: {diff}");
        assert!(diff.lines().any(|l| l.starts_with("--- ")), "diff: {diff}");
        assert!(diff.lines().any(|l| l.starts_with("+++ ")), "diff: {diff}");

        let loaded = engine.load_text(&abs).unwrap();
        assert_eq!(loaded.text, "one\ntwo\n");
        assert!(!loaded.binary);

        let mtime = engine.save_text(&abs, "one\nthree\n", "utf-8", false).unwrap();
        assert!(mtime > 0.0);
        assert_eq!(std::fs::read_to_string(&abs).unwrap(), "one\nthree\n");

        let diff = engine.diff_unified("a.txt", false).unwrap();
        assert!(diff.contains("+three"), "diff: {diff}");
        assert!(!diff.contains("+two"), "diff: {diff}");
    }

    #[test]
    fn unstage_works() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        let root = canonical(&repo_dir);

        let mut engine = Engine::new(recents);
        engine.open(&repo_dir).unwrap();

        let abs = root.join("a.txt");
        write_file(&abs, "one\n");
        engine.stage(std::slice::from_ref(&abs)).unwrap();
        let staged = engine.status().unwrap();
        assert_eq!(staged.len(), 1);
        assert_eq!(staged[0].staged, Some(ChangeKind::Added));

        engine.unstage(std::slice::from_ref(&abs)).unwrap();
        let st = engine.status().unwrap();
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rel_path, "a.txt");
        assert_eq!(st[0].staged, None);
        assert_eq!(st[0].unstaged, Some(ChangeKind::Untracked));
    }

    #[test]
    fn read_dir_lists_entries_dirs_first() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        let root = canonical(&repo_dir);

        let mut engine = Engine::new(recents);
        engine.open(&repo_dir).unwrap();

        write_file(&root.join("sub").join("x.txt"), "x\n");
        write_file(&root.join("z.txt"), "z\n");

        let entries = engine.read_dir(&root).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"sub"), "names: {names:?}");
        assert!(names.contains(&"z.txt"), "names: {names:?}");

        // Observed behaviour: ide_vfs::read_dir does not filter out `.git`; it is listed
        // (hidden, kind Dir) and sorts before `sub`, so `sub` is the first non-hidden entry.
        assert_eq!(names, vec![".git", "sub", "z.txt"], "names: {names:?}");
        assert_eq!(entries[0].name, ".git");
        assert_eq!(entries[0].kind, EntryKind::Dir);
        assert!(entries[0].hidden);

        // Directories first, then files.
        let first_file = entries.iter().position(|e| e.kind == EntryKind::File).unwrap();
        assert!(entries[..first_file].iter().all(|e| e.kind == EntryKind::Dir));
        assert!(entries[first_file..].iter().all(|e| e.kind == EntryKind::File));
        let files: Vec<&str> = entries[first_file..].iter().map(|e| e.name.as_str()).collect();
        assert_eq!(files, vec!["z.txt"]);
    }

    #[test]
    fn engine_and_repo_are_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Engine>();
        assert_send_sync::<Arc<ide_vcs::Repo>>();

        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        let mut engine = Engine::new(recents);
        engine.open(&repo_dir).unwrap();

        let handle = std::thread::spawn({
            let e = Arc::new(std::sync::Mutex::new(engine));
            move || {
                let g = e.lock().unwrap();
                g.status().map(|v| v.len())
            }
        });
        let count = handle.join().unwrap().unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn open_replaces_previous_project() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let recents = base_dir.join("recents");
        let repo_a = base_dir.join("repo-a");
        let repo_b = base_dir.join("repo-b");
        init_repo(&repo_a);
        init_repo(&repo_b);
        write_file(&repo_a.join("only-a.txt"), "a\n");
        write_file(&repo_b.join("only-b.txt"), "b\n");

        let root_a = canonical(&repo_a);
        let root_b = canonical(&repo_b);
        let mut engine = Engine::new(recents);

        engine.open(&repo_a).unwrap();
        assert_eq!(engine.root(), Some(root_a.as_path()));
        let st = engine.status().unwrap();
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rel_path, "only-a.txt");

        engine.open(&repo_b).unwrap();
        assert_eq!(engine.root(), Some(root_b.as_path()));
        let st = engine.status().unwrap();
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].rel_path, "only-b.txt");
        assert_eq!(st[0].unstaged, Some(ChangeKind::Untracked));
        assert_eq!(st[0].path, root_b.join("only-b.txt"));
    }

    #[test]
    fn worktrees_lists_the_main_working_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "a\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "init"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let wt = engine.worktrees().unwrap();
        assert!(!wt.is_empty(), "at least the main worktree");
        println!("[T-207] worktrees: {wt:?}");
        assert!(wt[0].2, "first worktree is the main one: {wt:?}");
        assert_eq!(canonical(&wt[0].0), canonical(&repo_dir));
        assert_eq!(wt[0].1.as_deref(), Some("main"));
    }

    #[test]
    fn fetch_pull_push_work_against_a_local_bare_remote() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let remote_dir = base_dir.join("remote.git");
        std::fs::create_dir_all(&remote_dir).unwrap();
        git(&remote_dir, &["init", "-q", "--bare", "-b", "main"]);
        let work = base_dir.join("work");
        init_repo(&work);
        write_file(&work.join("a.txt"), "one\n");
        git(&work, &["add", "-A"]);
        git(&work, &["commit", "-q", "-m", "init"]);
        git(&work, &["remote", "add", "origin", remote_dir.to_str().unwrap()]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&work).unwrap();
        engine.push(false, true).expect("push -u origin main");
        // a second clone pushes another commit; the first fetches + pulls it
        let other = base_dir.join("other");
        git(&base_dir, &["clone", "-q", remote_dir.to_str().unwrap(), other.to_str().unwrap()]);
        git(&other, &["config", "user.name", "Test"]);
        git(&other, &["config", "user.email", "test@example.com"]);
        write_file(&other.join("b.txt"), "two\n");
        git(&other, &["add", "-A"]);
        git(&other, &["commit", "-q", "-m", "second"]);
        git(&other, &["push", "-q", "origin", "main"]);
        engine.fetch().expect("fetch");
        engine.pull(false).expect("pull");
        assert!(work.join("b.txt").is_file(), "pull fast-forwarded b.txt into the working tree");
        println!("[T-207] fetch+pull brought b.txt: {:?}", std::fs::read_to_string(work.join("b.txt")));
    }

    #[test]
    fn blame_attributes_each_line_to_its_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "one\ntwo\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "first"]);
        write_file(&repo_dir.join("a.txt"), "one\ntwo\nthree\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "second"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let lines = engine.blame(&repo_dir.join("a.txt"), None, None).unwrap();
        println!(
            "[T-302] blame lines={:?}",
            lines
                .iter()
                .map(|l| (l.commit.chars().take(7).collect::<String>(), l.author.clone(), l.summary.clone()))
                .collect::<Vec<_>>()
        );
        assert_eq!(lines.len(), 3, "one BlameLine per line: {lines:?}");
        assert_eq!(lines[0].summary, "first");
        assert_eq!(lines[1].summary, "first");
        assert_eq!(lines[2].summary, "second");
        assert_eq!(lines[0].author, "Test");
        // unsaved text passed as `current_text` is blamed too (3 lines, the new one uncommitted)
        let with_edit = engine.blame(&repo_dir.join("a.txt"), Some("one\ntwo\nthree\nfour\n"), None).unwrap();
        println!(
            "[T-302] blame with in-memory edit: {:?}",
            with_edit.iter().map(|l| l.author.clone()).collect::<Vec<_>>()
        );
        assert_eq!(with_edit.len(), 4, "the in-memory buffer is blamed: {with_edit:?}");
    }

    #[test]
    fn stash_push_list_apply_and_drop_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "one\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "init"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        assert!(engine.stashes().unwrap().is_empty(), "no stashes yet");
        write_file(&repo_dir.join("a.txt"), "one\ntwo\n");
        engine.stash_push(Some("t303 stash"), true).expect("stash push");
        let entries = engine.stashes().unwrap();
        println!(
            "[T-303] stashes after push: {:?}",
            entries.iter().map(|s| (s.index, s.message.clone())).collect::<Vec<_>>()
        );
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(entries[0].message.contains("t303 stash"), "stash message: {:?}", entries[0].message);
        assert_eq!(
            std::fs::read_to_string(repo_dir.join("a.txt")).unwrap(),
            "one\n",
            "the working tree is clean after push"
        );
        engine.stash_apply(0, false).expect("apply");
        assert_eq!(std::fs::read_to_string(repo_dir.join("a.txt")).unwrap(), "one\ntwo\n", "apply restored the edit");
        assert_eq!(engine.stashes().unwrap().len(), 1, "apply keeps the entry");
        // re-stash the restored edit, then drop
        engine.stash_push(Some("second"), true).expect("stash push again");
        assert_eq!(engine.stashes().unwrap().len(), 2);
        engine.stash_drop(0).expect("drop newest");
        let left = engine.stashes().unwrap();
        println!("[T-303] after drop: {:?}", left.iter().map(|s| (s.index, s.message.clone())).collect::<Vec<_>>());
        assert_eq!(left.len(), 1, "{left:?}");
    }

    #[test]
    fn changelists_default_then_save_and_load_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "a\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "init"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let initial = engine.changelists().unwrap();
        println!(
            "[T-304] initial changelists: lists={:?} active={}",
            initial.lists.iter().map(|l| (l.id.clone(), l.name.clone())).collect::<Vec<_>>(),
            initial.active
        );
        assert_eq!(initial.lists.len(), 1, "one default list");
        assert_eq!(initial.active, ide_vcs::changelists::DEFAULT_ID);
        assert_eq!(initial.lists[0].name, ide_vcs::changelists::DEFAULT_NAME);
        let mut state = initial.clone();
        state.lists.push(ide_vcs::Changelist { id: "cl-2".into(), name: "Feature".into(), comment: String::new() });
        state.files.insert("a.txt".into(), "cl-2".into());
        state.active = "cl-2".into();
        engine.save_changelists(&state).unwrap();
        let file = repo_dir.join(".gitrune").join("changelists.json");
        assert!(file.is_file(), "changelists.json written at {}", file.display());
        let loaded = engine.changelists().unwrap();
        assert_eq!(loaded.lists.len(), 2, "{loaded:?}");
        assert_eq!(loaded.active, "cl-2");
        assert_eq!(loaded.files.get("a.txt").map(String::as_str), Some("cl-2"));
        let ignored = std::fs::read_to_string(repo_dir.join(".gitrune").join(".gitignore")).unwrap_or_default();
        println!("[T-304] .gitrune/.gitignore: {ignored:?}");
        assert!(ignored.contains("changelists.json"), "changelists.json is ignored: {ignored:?}");
        assert_eq!(engine.rel_path(&repo_dir.join("a.txt")).unwrap(), "a.txt");
    }

    /// Runs git and returns (success, stdout, stderr) without panicking.
    fn git_try(dir: &Path, args: &[&str]) -> (bool, String, String) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("git should spawn");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn merge_conflict_reports_operation_and_conflict_versions_then_continue_finishes_it() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "base\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "base"]);
        // branch `feature` changes a.txt one way; main changes it another
        git(&repo_dir, &["checkout", "-q", "-b", "feature"]);
        write_file(&repo_dir.join("a.txt"), "feature\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "feature edit"]);
        git(&repo_dir, &["checkout", "-q", "main"]);
        write_file(&repo_dir.join("a.txt"), "main\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "main edit"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        assert_eq!(engine.operation().unwrap(), None, "clean repository");
        let result = engine.merge_branch("feature");
        println!("[T-305] merge result={:?} operation={:?}", result.as_ref().map(|_| "Ok"), engine.operation());
        assert!(result.is_err(), "a conflicting merge fails");
        assert_eq!(engine.operation().unwrap().as_deref(), Some("merge"), "mid-merge operation");
        let status = engine.status().unwrap();
        let conflict = status.iter().find(|c| c.rel_path == "a.txt").expect("a.txt listed");
        println!("[T-305] a.txt status: staged={:?} unstaged={:?}", conflict.staged, conflict.unstaged);
        assert_eq!(conflict.unstaged, Some(ide_vcs::ChangeKind::Conflicted), "a.txt is conflicted");
        let versions = engine.conflict_versions(&repo_dir.join("a.txt")).unwrap();
        println!("[T-305] conflict_versions: base={:?} ours={:?} theirs={:?}", versions.0, versions.1, versions.2);
        assert_eq!(versions.0.as_deref(), Some("base\n"), "base stage 1");
        assert_eq!(versions.1.as_deref(), Some("main\n"), "ours stage 2");
        assert_eq!(versions.2.as_deref(), Some("feature\n"), "theirs stage 3");
        let mv = engine.merge_versions(&repo_dir.join("a.txt")).unwrap();
        println!(
            "[T-305] merge_versions sides: operation={:?} reversed={} branch={:?} commit={:?} other={:?}",
            mv.sides.operation, mv.sides.reversed, mv.sides.branch, mv.sides.commit, mv.sides.other_branch
        );
        assert_eq!(mv.sides.operation.as_deref(), Some("merge"));
        assert_eq!(mv.ours.as_deref(), Some("main\n"), "user side = ours");
        // resolve: write ours and stage, then continue the merge
        write_file(&repo_dir.join("a.txt"), "main\n");
        git(&repo_dir, &["add", "a.txt"]);
        engine.continue_operation().expect("merge --continue after staging the resolution");
        assert_eq!(engine.operation().unwrap(), None, "the merge concluded");
        let (ok, log, _) = git_try(&repo_dir, &["log", "--format=%s", "-1"]);
        println!("[T-305] after continue: ok={ok} head={log:?}");
        assert!(ok, "git log works after the merge commit");
        assert!(log.contains("Merge"), "a merge commit is HEAD: {log:?}");
        assert!(
            !engine.status().unwrap().iter().any(|c| c.rel_path == "a.txt"),
            "a.txt is clean after the merge commit"
        );
    }

    // ---- V4 gap S1a: Log data API (docs/v4-gap.md §2.1) ----

    /// A repository with two commits by two different authors, so the Log filters have
    /// something to discriminate between: summaries `alpha commit` and `beta commit`.
    fn two_commit_repo(dir: &Path) {
        init_repo(dir);
        write_file(&dir.join("a.txt"), "one\n");
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", "alpha commit"]);
        write_file(&dir.join("b.txt"), "two\n");
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", "beta commit"]);
    }

    #[test]
    fn branches_lists_current_local_and_none_open() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let mut engine = Engine::new(base_dir.join("recents"));

        // No project open: every Log data call fails instead of returning an empty list.
        assert!(engine.branches().is_err(), "branches without an open project");
        assert!(engine.log_refs().is_err(), "log_refs without an open project");
        assert!(engine.log_users().is_err(), "log_users without an open project");
        assert!(engine.log_filtered(&LogFilter::default()).is_err(), "log_filtered without an open project");
        assert!(engine.commit_files("HEAD").is_err(), "commit_files without an open project");
        assert!(engine.log_details("HEAD").is_err(), "log_details without an open project");
        assert!(engine.create_branch("x", None, false).is_err(), "create_branch without an open project");
        assert!(engine.delete_branch("x", false).is_err(), "delete_branch without an open project");
        assert!(engine.checkout_branch("x").is_err(), "checkout_branch without an open project");

        // GitRune's own repository: at least one branch and exactly one of them is current.
        // Another worker may commit or switch branches here while the suite runs, so only
        // per-call invariants are asserted (never anything cross-call about this repo).
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        engine.open(&own).expect("open the gitrune repository");
        let head = engine.branch_info().unwrap().head;
        let branches = engine.branches().unwrap();
        println!(
            "[S1a] gitrune branches: {:?}",
            branches.iter().map(|b| (b.name.clone(), b.remote, b.current)).collect::<Vec<_>>()
        );
        assert!(!branches.is_empty(), "the gitrune repository has branches");
        let current: Vec<&str> = branches.iter().filter(|b| b.current).map(|b| b.name.as_str()).collect();
        println!("[S1a] gitrune current rows: {current:?} head={head:?}");
        match head {
            // Attached HEAD: exactly one row matches it and it is the local one.
            Some(name) => {
                assert_eq!(current, vec![name.as_str()], "current row == HEAD branch");
                assert!(branches.iter().any(|b| b.current && !b.remote), "the current branch is local");
            }
            // Detached HEAD: `refs::branches` compares against `head_name()`, so no row is current.
            None => assert!(current.is_empty(), "detached HEAD marks no branch: {current:?}"),
        }
        for b in &branches {
            assert_eq!(b.name.is_empty(), b.commit.is_empty(), "every row carries its tip id: {b:?}");
        }

        // A throwaway repository: the only branch is `main` and it is current.
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents-2"));
        engine.open(&repo_dir).unwrap();
        let branches = engine.branches().unwrap();
        println!(
            "[S1a] fresh repo branches: {:?}",
            branches.iter().map(|b| (b.name.clone(), b.remote, b.current)).collect::<Vec<_>>()
        );
        assert_eq!(branches.len(), 1, "{branches:?}");
        assert_eq!(branches[0].name, "main");
        assert!(branches[0].current, "main is checked out");
        assert!(!branches[0].remote);
        assert!(
            engine.log_users().unwrap().contains(&"Test <test@example.com>".to_string()),
            "log_users lists the committer"
        );
    }

    #[test]
    fn log_filtered_text_matches_summary() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();

        // A default filter has no cap (`LogQuery.limit == 0` means unlimited) and returns
        // the whole history, newest first.
        let all = engine.log_filtered(&LogFilter::default()).unwrap();
        println!("[S1a] default filter: {:?}", all.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert_eq!(all.len(), 2, "default filter returns every commit: {all:?}");
        assert_eq!(all[0].summary, "beta commit");
        assert_eq!(all[1].summary, "alpha commit");

        // The `Filter by message` needle matches one of the two summaries, case-insensitively.
        let f = LogFilter { text: "Alpha".into(), ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        println!("[S1a] text=Alpha (ignore case): {:?}", hits.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].summary, "alpha commit");
        assert_eq!(hits[0].id, all[1].id);

        // `Cc` (match case) excludes the differently-cased needle.
        let f = LogFilter { text: "Alpha".into(), match_case: true, ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        println!("[S1a] text=Alpha (match case): {hits:?}");
        assert!(hits.is_empty(), "case-sensitive Alpha matches nothing: {hits:?}");

        // `.*` (regex) finds both commits through an alternation.
        let f = LogFilter { text: "alpha|beta".into(), regex: true, ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        println!("[S1a] regex alpha|beta: {:?}", hits.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert_eq!(hits.len(), 2, "regex alternation: {hits:?}");

        // The User dropdown's needle, and paging through `skip`.
        let f = LogFilter { author: "test@example.com".into(), ..Default::default() };
        assert_eq!(engine.log_filtered(&f).unwrap().len(), 2, "author filter keeps both commits");
        let f = LogFilter { author: "nobody".into(), ..Default::default() };
        assert!(engine.log_filtered(&f).unwrap().is_empty(), "an unknown author matches nothing");
        let f = LogFilter { skip: 1, limit: 1, ..Default::default() };
        let page = engine.log_filtered(&f).unwrap();
        println!("[S1a] skip=1 limit=1: {:?}", page.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert_eq!(page.len(), 1, "{page:?}");
        assert_eq!(page[0].summary, "alpha commit", "skip pages over the filtered result");

        // The Branch dropdown: `feature` holds one commit that `main` does not.
        git(&repo_dir, &["checkout", "-q", "-b", "feature"]);
        write_file(&repo_dir.join("c.txt"), "three\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "gamma commit"]);
        git(&repo_dir, &["checkout", "-q", "main"]);
        let f = LogFilter { branch: "main".into(), ..Default::default() };
        let on_main = engine.log_filtered(&f).unwrap();
        println!("[S1a] branch=main: {:?}", on_main.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert!(on_main.iter().all(|c| c.summary != "gamma commit"), "main excludes the feature commit: {on_main:?}");
        assert_eq!(on_main.len(), 2, "{on_main:?}");
        let f = LogFilter { branch: "feature".into(), ..Default::default() };
        let on_feature = engine.log_filtered(&f).unwrap();
        println!("[S1a] branch=feature: {:?}", on_feature.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert_eq!(on_feature.len(), 3, "feature sees its own commit plus history: {on_feature:?}");
        assert_eq!(on_feature[0].summary, "gamma commit");
    }

    /// V4 S13: the `Date` dropdown's two bounds. Only saturated values are asserted so the test
    /// never depends on the fixture's commit timestamps (`now` is read inside `log_filtered`).
    #[test]
    fn log_filtered_date_bounds() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let all = engine.log_filtered(&LogFilter::default()).unwrap();
        assert_eq!(all.len(), 2, "fixture has two commits: {all:?}");

        // Lower bound "last 0 days" == since now: the commits were made seconds earlier, so
        // `time >= now_ms` keeps nothing.
        let f = LogFilter { since_days: Some(0), ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        println!("[S13] since_days=0: {hits:?}");
        assert!(hits.is_empty(), "since=now keeps nothing: {hits:?}");

        // Lower bound far in the past keeps the whole history.
        let f = LogFilter { since_days: Some(100_000), ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        println!("[S13] since_days=100000: {:?}", hits.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        assert_eq!(hits.len(), 2, "since=1992 keeps every commit: {hits:?}");

        // Upper bound "until 0 days ago" == up to now: still the whole history (`time < now`).
        let f = LogFilter { until_days: Some(0), ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        assert_eq!(hits.len(), 2, "until=now keeps every commit: {hits:?}");

        // Upper bound far in the past keeps nothing, and the two bounds intersect as an empty
        // window (`time >= now && time < now`) — airtight regardless of clock resolution.
        let f = LogFilter { until_days: Some(100_000), ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        assert!(hits.is_empty(), "until=1992 keeps nothing: {hits:?}");
        let f = LogFilter { since_days: Some(0), until_days: Some(0), ..Default::default() };
        assert!(engine.log_filtered(&f).unwrap().is_empty(), "an empty window has no rows");

        // The window the UI actually installs for "Today"/"Last 30 days" keeps the fresh rows.
        let f = LogFilter { since_days: Some(1), until_days: Some(0), ..Default::default() };
        assert_eq!(engine.log_filtered(&f).unwrap().len(), 2, "last day keeps the fresh commits");

        // A date bound combines with the other filters instead of replacing them.
        let f = LogFilter { since_days: Some(100_000), text: "beta".into(), ..Default::default() };
        let hits = engine.log_filtered(&f).unwrap();
        assert_eq!(hits.len(), 1, "date + text intersect: {hits:?}");
        assert_eq!(hits[0].summary, "beta commit");

        // Neither bound set is the untouched behaviour.
        let f = LogFilter { since_days: None, until_days: None, ..Default::default() };
        assert_eq!(engine.log_filtered(&f).unwrap().len(), 2, "None bounds are no bounds");
    }

    #[test]
    fn commit_files_and_details_for_head() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let head = engine.branch_info().unwrap().head_commit.clone().expect("HEAD commit");

        // The Log › Changed files subtree of HEAD: `beta commit` added b.txt only.
        let files = engine.commit_files(&head).unwrap();
        println!("[S1a] commit_files(HEAD): {files:?}");
        assert!(!files.is_empty(), "HEAD changed a file: {files:?}");
        assert_eq!(files.len(), 1, "{files:?}");
        assert_eq!(files[0].path, "b.txt");
        assert_eq!(files[0].kind, ChangeKind::Added);
        assert_eq!(files[0].old_path, None);

        // The root commit lists everything it added.
        let root = engine.log(50).unwrap().last().unwrap().id.clone();
        let files = engine.commit_files(&root).unwrap();
        println!("[S1a] commit_files(root): {files:?}");
        assert_eq!(files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), vec!["a.txt"], "{files:?}");

        // An unknown revision is an error, not an empty list.
        assert!(engine.commit_files("deadbeefdeadbeefdeadbeefdeadbeefdeadbeef").is_err(), "unknown revision errors");

        // The commit-detail pane: full message plus signature state.
        let details = engine.log_details(&head).unwrap();
        println!(
            "[S1a] log_details(HEAD): message={:?} branches={:?} signature={:?}",
            details.message, details.containing_branches, details.signature
        );
        assert!(details.message.contains("beta commit"), "message: {:?}", details.message);
        assert_eq!(details.signature, "N", "unsigned commit reports git's N: {:?}", details.signature);
        assert!(
            details.containing_branches.contains(&"main".to_string()),
            "containing branches: {:?}",
            details.containing_branches
        );
        assert!(!details.key.contains("beta commit"), "key stays a key: {:?}", details.key);

        // A revision resolves by name too, and the detached/short form works.
        let by_name = engine.log_details("HEAD~1").unwrap();
        println!("[S1a] log_details(HEAD~1): message={:?}", by_name.message);
        assert!(by_name.message.contains("alpha commit"), "message: {:?}", by_name.message);

        // Branch operations used by the Branches tree context menu.
        engine.create_branch("release", Some(&head), false).expect("create_branch");
        let names = engine.branches().unwrap().into_iter().map(|b| b.name).collect::<Vec<_>>();
        println!("[S1a] branches after create: {names:?}");
        assert!(names.contains(&"release".to_string()), "{names:?}");
        assert_eq!(engine.branch_info().unwrap().head.as_deref(), Some("main"), "checkout:false stays put");

        engine.checkout_branch("release").expect("checkout_branch");
        assert_eq!(engine.branch_info().unwrap().head.as_deref(), Some("release"), "checked out release");
        assert_eq!(
            engine.branch_info().unwrap().head_commit.as_deref(),
            Some(head.as_str()),
            "release points at the old HEAD"
        );

        engine.checkout_branch("main").expect("back to main");
        engine.delete_branch("release", false).expect("delete_branch");
        let names = engine.branches().unwrap().into_iter().map(|b| b.name).collect::<Vec<_>>();
        println!("[S1a] branches after delete: {names:?}");
        assert!(!names.contains(&"release".to_string()), "{names:?}");
        // Deleting it again fails: the error is the engine's message, not a panic.
        assert!(engine.delete_branch("release", false).is_err(), "deleting a missing branch errors");
    }

    #[test]
    fn log_refs_contains_head_branch() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let head = engine.branch_info().unwrap().head_commit.clone().expect("HEAD commit");

        // The graph badges: `log_refs` maps a short ref label to the commit id it points at.
        let refs = engine.log_refs().unwrap();
        println!("[S1a] log_refs: {refs:?}");
        assert!(refs.values().any(|id| *id == head), "some ref points at HEAD: {refs:?}");
        assert_eq!(refs.get("main"), Some(&head), "main is at HEAD: {refs:?}");
        assert_eq!(refs.get("HEAD"), Some(&head), "HEAD is present: {refs:?}");

        // A tag gets the `tag: <name>` label, and refs track a new commit.
        git(&repo_dir, &["tag", "v1"]);
        let refs = engine.log_refs().unwrap();
        println!("[S1a] log_refs after tag: {refs:?}");
        assert_eq!(refs.get("tag: v1"), Some(&head), "tag label: {refs:?}");
        write_file(&repo_dir.join("c.txt"), "three\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "gamma commit"]);
        let new_head = engine.branch_info().unwrap().head_commit.unwrap();
        let refs = engine.log_refs().unwrap();
        assert_eq!(refs.get("main"), Some(&new_head), "main follows the new commit: {refs:?}");
        assert_eq!(refs.get("tag: v1"), Some(&head), "the tag stays behind: {refs:?}");

        // `Commit.refs` carries the same labels for the graph rows.
        let log = engine.log_filtered(&LogFilter::default()).unwrap();
        println!(
            "[S1a] commit refs: {:?}",
            log.iter().map(|c| (c.short_id.clone(), c.refs.clone())).collect::<Vec<_>>()
        );
        assert!(log[0].refs.iter().any(|r| r == "main" || r == "HEAD"), "HEAD row refs: {:?}", log[0].refs);
        assert_eq!(log[0].id, new_head);
        assert_eq!(log.len(), 3, "default filter is uncapped: {log:?}");
    }

    // ---- V4 gap S1a′: commit file diff + tags (docs/v4-gap.md §2.1 points 1 and 4) ----

    /// The `kind` of every hunk, collapsed for compact assertions.
    fn hunk_kinds(hunks: &[ide_vcs::LineHunk]) -> Vec<ide_vcs::HunkKind> {
        hunks.iter().map(|h| h.kind).collect()
    }

    /// One hunk as `(kind, start, lines, old_start, old_lines)` — the shape the diff pane reads.
    fn hunk_shape(hunk: &ide_vcs::LineHunk) -> (ide_vcs::HunkKind, u32, u32, u32, u32) {
        (hunk.kind, hunk.start, hunk.lines, hunk.old_start, hunk.old_lines)
    }

    #[test]
    fn file_at_rev_reads_committed_text() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "one\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "alpha commit"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let v1 = engine.branch_info().unwrap().head_commit.clone().expect("first commit id");
        write_file(&repo_dir.join("b.txt"), "two\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "beta commit"]);

        // HEAD is the newest committed text; the older commit id still reads its own version.
        println!("[S1a'] file_at_rev(a.txt, HEAD) = {:?}", engine.file_at_rev("a.txt", "HEAD"));
        assert_eq!(
            engine.file_at_rev("a.txt", "HEAD").unwrap().as_deref(),
            Some("one\n"),
            "HEAD after the beta commit"
        );
        assert_eq!(engine.file_at_rev("a.txt", &v1).unwrap().as_deref(), Some("one\n"), "explicit commit id");
        assert_eq!(engine.file_at_rev("a.txt", "HEAD~1").unwrap().as_deref(), Some("one\n"), "relative revision");
        assert_eq!(engine.file_at_rev("b.txt", "HEAD").unwrap().as_deref(), Some("two\n"), "file of the newest commit");

        // An uncommitted edit is invisible: this reads the commit's tree, not the working file
        // (which is exactly what a commit-diff side must show).
        write_file(&repo_dir.join("b.txt"), "dirty\n");
        assert_eq!(
            engine.file_at_rev("b.txt", "HEAD").unwrap().as_deref(),
            Some("two\n"),
            "worktree edits never leak in"
        );

        // Absent at that revision is `None`, not an error: `b.txt` does not exist in the root
        // commit, `a.txt` never existed at all after deletion, and a directory is not a blob.
        assert_eq!(engine.file_at_rev("b.txt", &v1).unwrap(), None, "the added side of a commit diff");
        assert_eq!(engine.file_at_rev("no-such-file.txt", "HEAD").unwrap(), None, "unknown path");
        assert_eq!(engine.file_at_rev("src", "HEAD").unwrap(), None, "a directory is not a file");

        // Revisions git cannot resolve are errors carrying the engine's own message (measured:
        // `NotFound: unknown revision …`), so a root commit's `<sha>^` is an Err — the reason
        // `diff_rev_files` defines an explicit empty side instead.
        for bad in ["deadbeefdeadbeefdeadbeefdeadbeefdeadbeef", "not-a-rev", "", &format!("{v1}^")] {
            let err = engine.file_at_rev("a.txt", bad).expect_err("`{bad}` is no revision");
            println!("[S1a'] file_at_rev(_, {bad:?}) = {err:?}");
            assert!(err.contains("revision"), "the message names the revision: {err:?}");
        }
        // A path outside the repository is rejected too (never a read of another directory).
        let escape = engine.file_at_rev("../escape.txt", "HEAD").expect_err("outside the repository");
        println!("[S1a'] outside = {escape:?}");
        assert!(escape.contains("outside the repository"), "{escape:?}");
        // No project open: same failure mode as every other Log call.
        assert!(Engine::new(base_dir.join("recents-2")).file_at_rev("a.txt", "HEAD").is_err(), "no project errors");
    }

    #[test]
    fn diff_rev_files_added_modified_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("base.txt"), "shared\nkeep me\n");
        write_file(&repo_dir.join("gone.txt"), "doomed\n");
        write_file(&repo_dir.join("src/nested.txt"), "l1\nl2\nl3\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "base"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let before = engine.branch_info().unwrap().head_commit.clone().expect("base commit");
        // One commit with all three kinds, as the Log › Changed files rows arrive them.
        write_file(&repo_dir.join("base.txt"), "shared\nchanged me\n");
        write_file(&repo_dir.join("new.txt"), "brand new\nsecond line\n");
        std::fs::remove_file(repo_dir.join("gone.txt")).unwrap();
        write_file(&repo_dir.join("src/nested.txt"), "l1\ntouched\nl3\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "mixed"]);
        let after = engine.branch_info().unwrap().head_commit.clone().expect("mixed commit");
        let files = engine.commit_files(&after).unwrap();
        println!("[S1a'] commit_files(mixed) = {files:?}");
        assert_eq!(
            files.iter().map(|f| (f.path.as_str(), f.kind)).collect::<Vec<_>>(),
            vec![
                ("base.txt", ide_vcs::ChangeKind::Modified),
                ("gone.txt", ide_vcs::ChangeKind::Deleted),
                ("new.txt", ide_vcs::ChangeKind::Added),
                ("src/nested.txt", ide_vcs::ChangeKind::Modified),
            ],
            "{files:?}"
        );

        // Added: nothing on the old side, one Added hunk over both new lines.
        let added = engine.diff_rev_files("new.txt", &before, &after).unwrap();
        println!("[S1a'] new.txt = {added:?}");
        assert_eq!(hunk_kinds(&added), vec![ide_vcs::HunkKind::Added], "a new file is all-added: {added:?}");
        assert_eq!(hunk_shape(&added[0]), (ide_vcs::HunkKind::Added, 0, 2, 0, 0), "{added:?}");
        assert_eq!(added[0].old_text, "", "nothing to roll back to: {added:?}");

        // Modified: the hunk's `old_text` is the replaced line, for the two-pane / rollback view.
        let modified = engine.diff_rev_files("base.txt", &before, &after).unwrap();
        println!("[S1a'] base.txt = {modified:?}");
        assert_eq!(hunk_shape(&modified[0]), (ide_vcs::HunkKind::Modified, 1, 1, 1, 1), "{modified:?}");
        assert_eq!(modified[0].old_text, "keep me\n", "old side text of the hunk: {modified:?}");

        // Deleted: absent at `after`, so that side reads empty and every line is a deletion.
        let deleted = engine.diff_rev_files("gone.txt", &before, &after).unwrap();
        println!("[S1a'] gone.txt = {deleted:?}");
        assert_eq!(hunk_shape(&deleted[0]), (ide_vcs::HunkKind::Deleted, 0, 0, 0, 1), "all-deleted: {deleted:?}");
        assert_eq!(deleted[0].old_text, "doomed\n", "{deleted:?}");
        // The marker says "no such file" without asking git — same hunks, so a caller may use
        // it for either side of any commit's diff (and must use it for a root commit).
        let via_marker = engine.diff_rev_files("gone.txt", &before, Engine::EMPTY_TREE).unwrap();
        assert_eq!(
            via_marker.iter().map(hunk_shape).collect::<Vec<_>>(),
            deleted.iter().map(hunk_shape).collect::<Vec<_>>(),
            "EMPTY_TREE on the new side equals the absent file (`LineHunk` has no `PartialEq`)"
        );
        // The marker works as the old side too: the whole file reads as newly added.
        let all_added = engine.diff_rev_files("base.txt", Engine::EMPTY_TREE, &after).unwrap();
        println!("[S1a'] base.txt from marker = {all_added:?}");
        assert_eq!(
            all_added.iter().map(hunk_shape).collect::<Vec<_>>(),
            vec![(ide_vcs::HunkKind::Added, 0, 2, 0, 0)],
            "marker on the old side is the all-added view: {all_added:?}"
        );

        // Two hunks in one file stay two hunks (context is per edit, not merged), in order.
        write_file(&repo_dir.join("src/nested.txt"), "l1\ntouched\nl3\ntail\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "nested again"]);
        let nested_after = engine.branch_info().unwrap().head_commit.expect("nested commit");
        let nested = engine.diff_rev_files("src/nested.txt", &before, &nested_after).unwrap();
        println!("[S1a'] src/nested.txt = {nested:?}");
        assert_eq!(
            nested.iter().map(hunk_shape).collect::<Vec<_>>(),
            vec![(ide_vcs::HunkKind::Modified, 1, 1, 1, 1), (ide_vcs::HunkKind::Added, 3, 1, 3, 0),],
            "modify then append: {nested:?}"
        );
        assert_eq!(nested[0].old_text, "l2\n", "the nested old side keeps its own line: {nested:?}");

        // Absent on both sides (a path no revision has) is no hunks, not an error; a bad
        // revision on either side is the engine's error.
        assert!(
            engine.diff_rev_files("never-existed.txt", &before, &after).unwrap().is_empty(),
            "no such file anywhere"
        );
        assert!(engine.diff_rev_files("base.txt", "not-a-rev", &after).is_err(), "bad from-revision");
        assert!(engine.diff_rev_files("base.txt", &before, "not-a-rev").is_err(), "bad to-revision");
        assert!(
            Engine::new(base_dir.join("recents-2")).diff_rev_files("base.txt", &before, &after).is_err(),
            "no project errors"
        );
    }

    #[test]
    fn root_commit_diff_is_all_added() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let log = engine.log(50).unwrap();
        let head = log[0].id.clone();
        let root = log.last().unwrap().id.clone();
        // Independent evidence that there is no parent revision to name.
        assert!(root != head, "two commits");
        assert!(
            log.last().unwrap().parents.is_empty(),
            "`Commit::parents` is empty for the root: {:?}",
            log.last().unwrap()
        );
        let (ok, out, _) = git_try(&repo_dir, &["rev-parse", &format!("{root}^")]);
        println!("[S1a'] git rev-parse root^ ok={ok} out={out:?}");
        assert!(!ok, "git itself cannot resolve the root commit's parent");

        // The contract, in both accepted spellings of the empty side.
        for empty in [Engine::EMPTY_TREE, ""] {
            let hunks = engine.diff_rev_files("a.txt", empty, &root).unwrap();
            println!("[S1a'] root diff via {empty:?} = {hunks:?}");
            assert_eq!(
                hunks.iter().map(hunk_shape).collect::<Vec<_>>(),
                vec![(ide_vcs::HunkKind::Added, 0, 1, 0, 0)],
                "all-added for the empty marker {empty:?}"
            );
            assert_eq!(hunks[0].old_text, "", "no old text: {hunks:?}");
            // The opposite direction is the all-deleted view of the same single line.
            let removed = engine.diff_rev_files("a.txt", &root, empty).unwrap();
            assert_eq!(
                removed.iter().map(hunk_shape).collect::<Vec<_>>(),
                vec![(ide_vcs::HunkKind::Deleted, 0, 0, 0, 1)],
                "all-deleted for the empty marker {empty:?}: {removed:?}"
            );
            // A file the root commit does not contain stays empty on both sides.
            assert!(engine.diff_rev_files("b.txt", empty, &root).unwrap().is_empty(), "b.txt arrives later: {empty:?}");
        }
        // `commit_files` (S1a) lists the root commit as all-added, and the diff of every listed
        // path under this contract agrees with it — the invariant the Changed-files tree needs.
        let root_files = engine.commit_files(&root).unwrap();
        assert_eq!(
            root_files.iter().map(|f| (f.path.as_str(), f.kind)).collect::<Vec<_>>(),
            vec![("a.txt", ide_vcs::ChangeKind::Added)],
            "{root_files:?}"
        );
        // And naming the parent instead of the marker fails loudly rather than showing nothing.
        assert!(
            engine.diff_rev_files("a.txt", &format!("{root}^"), &root).is_err(),
            "`<root>^` errors: use the marker"
        );
        // The non-root commit keeps the ordinary two-revision diff (b.txt added in commit 2).
        assert_eq!(
            hunk_kinds(&engine.diff_rev_files("b.txt", &root, &head).unwrap()),
            vec![ide_vcs::HunkKind::Added],
            "second commit adds b.txt"
        );
    }

    #[test]
    fn tags_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        two_commit_repo(&repo_dir);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();
        let head = engine.branch_info().unwrap().head_commit.clone().expect("HEAD commit");

        // Nothing tagged: empty list, not an error.
        let empty = engine.tags().unwrap();
        println!("[S1a'] tags before = {empty:?}");
        assert!(empty.is_empty(), "a repository without tags: {empty:?}");

        git(&repo_dir, &["tag", "v9"]);
        git(&repo_dir, &["tag", "-a", "v10", "-m", "annotated"]);
        let tags = engine.tags().unwrap();
        println!("[S1a'] tags after = {tags:?}");
        // Both flavours listed; `ide_vcs::Repo::tags` sorts, so `v10` precedes `v9`.
        assert_eq!(tags, vec!["v10".to_string(), "v9".to_string()], "sorted tag names: {tags:?}");

        // The `Tags` group only labels rows, so cross-check the two consumers of the same names:
        // the graph badge (`log_refs`) and a tag as a revision of the diff pane.
        let refs = engine.log_refs().unwrap();
        assert_eq!(refs.get("tag: v9"), Some(&head), "badge for the tagged commit: {refs:?}");
        assert_eq!(
            engine.file_at_rev("b.txt", "v9").unwrap().as_deref(),
            Some("two\n"),
            "lightweight tag as a revision"
        );
        assert_eq!(
            engine.file_at_rev("b.txt", "v10").unwrap().as_deref(),
            Some("two\n"),
            "annotated tag peels to its commit"
        );
        assert_eq!(
            engine.file_at_rev("a.txt", "v10").unwrap().as_deref(),
            Some("one\n"),
            "the earlier file at the tagged commit"
        );
        assert_eq!(
            hunk_kinds(&engine.diff_rev_files("b.txt", "v10^", "v10").unwrap()),
            vec![ide_vcs::HunkKind::Added],
            "a tag pair diffs like two commit ids"
        );

        // A deleted tag leaves the list; `git tag -d` is the reference product's Delete Tag.
        git(&repo_dir, &["tag", "-d", "v9"]);
        let tags = engine.tags().unwrap();
        println!("[S1a'] tags after delete = {tags:?}");
        assert_eq!(tags, vec!["v10".to_string()], "{tags:?}");
        assert!(!engine.log_refs().unwrap().contains_key("tag: v9"), "the badge goes away too");
        assert!(Engine::new(base_dir.join("recents-2")).tags().is_err(), "no project errors");
    }

    // ---- V4 gap S8b: Engine::discard (Rollback… wrapper) ----

    #[test]
    fn discard_restores_working_tree_from_index() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = base(&tmp);
        let repo_dir = base_dir.join("repo");
        init_repo(&repo_dir);
        write_file(&repo_dir.join("a.txt"), "one\n");
        git(&repo_dir, &["add", "-A"]);
        git(&repo_dir, &["commit", "-q", "-m", "alpha"]);
        let mut engine = Engine::new(base_dir.join("recents"));
        engine.open(&repo_dir).unwrap();

        // Modify on disk, then discard the absolute path back to the index/HEAD copy.
        write_file(&repo_dir.join("a.txt"), "one\nTWO\nthree\n");
        assert_eq!(engine.status().unwrap()[0].rel_path, "a.txt");
        engine.discard(&[repo_dir.join("a.txt")]).unwrap();
        println!(
            "[S8b] discard(a.txt): status={:?} disk={:?}",
            engine.status().unwrap(),
            std::fs::read_to_string(repo_dir.join("a.txt")).unwrap()
        );
        assert!(engine.status().unwrap().is_empty(), "the change is gone from status");
        assert_eq!(std::fs::read_to_string(repo_dir.join("a.txt")).unwrap(), "one\n", "disk restored");

        // Staged changes survive a discard (restore --worktree rolls back to the index).
        write_file(&repo_dir.join("a.txt"), "one\nstaged\n");
        engine.stage(&[repo_dir.join("a.txt")]).unwrap();
        write_file(&repo_dir.join("a.txt"), "one\nstaged\nand more\n");
        engine.discard(&[repo_dir.join("a.txt")]).unwrap();
        assert_eq!(std::fs::read_to_string(repo_dir.join("a.txt")).unwrap(), "one\nstaged\n", "index kept");

        // No project open → the facade error, never a panic.
        assert!(Engine::new(base_dir.join("recents-2")).discard(&[PathBuf::from("a.txt")]).is_err());
    }
}
