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

/// Result of an engine call; the error is the engine's message rendered as a `String`.
pub type EngineResult<T> = Result<T, String>;

/// The open project: its repository root and the shared repository handle.
struct Project {
    root: PathBuf,
    repo: Arc<ide_vcs::Repo>,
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

    /// Per-line blame of `abs` (repository file). `text` is the in-memory buffer when the
    /// editor has unsaved edits (None blames the file on disk); `revision` None = HEAD.
    pub fn blame(&self, abs: &Path, text: Option<&str>, revision: Option<&str>) -> EngineResult<Vec<ide_vcs::BlameLine>> {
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
        Ok(list
            .into_iter()
            .map(|w| (w.path.into_path_buf(), w.branch, w.main))
            .collect())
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
        Ok(abs.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| abs.to_string_lossy().into_owned()))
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
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["log", "-1", "--format=%s"])
            .output()
            .unwrap();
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
        println!("[T-302] blame lines={:?}", lines.iter().map(|l| (l.commit.chars().take(7).collect::<String>(), l.author.clone(), l.summary.clone())).collect::<Vec<_>>());
        assert_eq!(lines.len(), 3, "one BlameLine per line: {lines:?}");
        assert_eq!(lines[0].summary, "first");
        assert_eq!(lines[1].summary, "first");
        assert_eq!(lines[2].summary, "second");
        assert_eq!(lines[0].author, "Test");
        // unsaved text passed as `current_text` is blamed too (3 lines, the new one uncommitted)
        let with_edit = engine.blame(&repo_dir.join("a.txt"), Some("one\ntwo\nthree\nfour\n"), None).unwrap();
        println!("[T-302] blame with in-memory edit: {:?}", with_edit.iter().map(|l| l.author.clone()).collect::<Vec<_>>());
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
        println!("[T-303] stashes after push: {:?}", entries.iter().map(|s| (s.index, s.message.clone())).collect::<Vec<_>>());
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(entries[0].message.contains("t303 stash"), "stash message: {:?}", entries[0].message);
        assert_eq!(std::fs::read_to_string(repo_dir.join("a.txt")).unwrap(), "one\n", "the working tree is clean after push");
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
        println!("[T-304] initial changelists: lists={:?} active={}", initial.lists.iter().map(|l| (l.id.clone(), l.name.clone())).collect::<Vec<_>>(), initial.active);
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
            .arg("-C").arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("git should spawn");
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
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
        println!("[T-305] merge_versions sides: operation={:?} reversed={} branch={:?} commit={:?} other={:?}", mv.sides.operation, mv.sides.reversed, mv.sides.branch, mv.sides.commit, mv.sides.other_branch);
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
        assert!(!engine.status().unwrap().iter().any(|c| c.rel_path == "a.txt"), "a.txt is clean after the merge commit");
    }
}
