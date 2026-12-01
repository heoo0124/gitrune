// @author: yangtaiwei
//! Comparing the branch with another revision: IDEA's "Changes Between".
//!
//! The comparison is against the **merge base**, not the tip: showing every commit the other
//! branch has made since it forked would be noise, and the merge base is what git itself would
//! merge against. That is the whole reason `merge_base` exists as a separate call.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rune::Waker;

/// One changed file of the comparison.
#[derive(Clone)]
pub struct File {
    /// Repository-relative path.
    pub path: String,
    /// `A`, `M`, `D`, `R` — the letter the change list uses.
    pub mark: &'static str,
    pub added: u32,
    pub deleted: u32,
}

/// The comparison, once read.
#[derive(Clone)]
pub struct Comparison {
    /// The revision compared with, as the user named it.
    pub against: String,
    /// The merge base the files were diffed from.
    pub base: String,
    pub files: Vec<File>,
}

pub enum State {
    Running,
    Done(Comparison),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Reads the comparison on a worker: it walks both revisions.
pub fn run(root: PathBuf, against: String, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = build(&root, &against);
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(comparison) => State::Done(comparison),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

/// The comparison itself, separated from the thread so it can be tested against a real
/// repository without a window.
pub fn build(root: &Path, against: &str) -> Result<Comparison, String> {
    let repo = ide_vcs::Repo::discover(root)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("not a git repository"))?;
    // The merge base is where the two diverged; a comparison from HEAD would show the other
    // branch's whole history since the fork as "ours to undo".
    let base = repo.merge_base("HEAD", against).map_err(|e| e.to_string())?;
    let from = base.clone().unwrap_or_else(|| String::from("HEAD"));
    let changed = repo.diff_revisions(&from, against).map_err(|e| e.to_string())?;
    let stats = repo.diff_numstat(&from, against, &[]).unwrap_or_default();
    let files = changed
        .into_iter()
        .map(|file| {
            let stat = stats.iter().find(|s| s.path == file.path);
            File {
                mark: mark(file.kind),
                path: file.path,
                added: stat.map_or(0, |s| s.added),
                deleted: stat.map_or(0, |s| s.removed),
            }
        })
        .collect();
    Ok(Comparison {
        against: against.to_string(),
        base: base.map_or_else(|| String::from("HEAD"), |b| b.chars().take(8).collect()),
        files,
    })
}

/// The patch of one file between two revisions.
pub fn patch(repo: &ide_vcs::Repo, root: &Path, base: &str, against: &str, path: &str) -> String {
    let file = root.join(path);
    let before = repo.file_at(&file, Some(base), encoding_rs::UTF_8).ok().flatten().unwrap_or_default();
    let after = repo.file_at(&file, Some(against), encoding_rs::UTF_8).ok().flatten().unwrap_or_default();
    if before.is_empty() && after.is_empty() {
        return String::new();
    }
    let hunks: Vec<usize> = (0..ide_vcs::diff_hunks(&before, &after).len()).collect();
    ide_vcs::build_partial_patch(path, &before, &after, &hunks)
}

/// The letter IDEA's change list would draw.
fn mark(kind: ide_vcs::ChangeKind) -> &'static str {
    match kind {
        ide_vcs::ChangeKind::Added => "A",
        ide_vcs::ChangeKind::Deleted => "D",
        ide_vcs::ChangeKind::Renamed => "R",
        _ => "M",
    }
}

impl crate::app::App {
    /// Opens the comparison against `against`.
    pub fn open_compare(&mut self, against: String) {
        let Some(open) = &self.open else {
            return;
        };
        if against.trim().is_empty() {
            self.fail(String::from("Name a branch or revision to compare with"));
            return;
        }
        if !self.ops.can_start(crate::ops::Kind::History) {
            return;
        }
        let slot = crate::ops::Slot::Compare(crate::compare::run(
            open.root.clone(),
            against.trim().to_string(),
            crate::waker(),
        ));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::History, slot);
        self.say(format!("Comparing with {}", against.trim()));
    }

    /// Focuses one file of the comparison and reads its diff.
    pub fn select_compare_file(&mut self, index: usize) {
        self.compare_selected = index;
        let (Some(open), Some(comparison)) = (&self.open, &self.comparison) else {
            return;
        };
        let Some(file) = comparison.files.get(index) else {
            return;
        };
        // The patch is built from the two revisions' contents, the same way a pull request's is:
        // ide-vcs has no call that returns a patch between two revisions, and `file_at` is what
        // it has.
        let patch = crate::compare::patch(&open.repo, &open.root, &comparison.base, &comparison.against, &file.path);
        let files = rune_kit::diff::parse(&patch);
        self.compare_diff = opencode_code_view::diff::DiffDocState::new(files);
    }

    pub fn close_compare(&mut self) {
        self.comparison = None;
        self.compare_selected = 0;
        self.compare_diff = opencode_code_view::diff::DiffDocState::new(Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A comparison is against the merge base, not the other branch's tip: this is the one
    /// decision in the module that changes what the user sees, and it is worth a real repository.
    #[test]
    fn the_comparison_starts_at_the_merge_base() {
        let dir = std::env::temp_dir().join(format!("gitrune-compare-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&dir)
                .env("GIT_AUTHOR_NAME", "T")
                .env("GIT_AUTHOR_EMAIL", "t@t.co")
                .env("GIT_COMMITTER_NAME", "T")
                .env("GIT_COMMITTER_EMAIL", "t@t.co")
                .output()
                .expect("git runs")
        };
        assert!(run(&["init", "-q", "-b", "main"]).status.success());
        std::fs::write(dir.join("a.txt"), "one\n").expect("write");
        assert!(run(&["add", "."]).status.success());
        assert!(run(&["commit", "-qm", "base"]).status.success());

        // This branch adds b.txt.
        assert!(run(&["checkout", "-q", "-b", "mine"]).status.success());
        std::fs::write(dir.join("b.txt"), "mine\n").expect("write");
        assert!(run(&["add", "."]).status.success());
        assert!(run(&["commit", "-qm", "mine"]).status.success());

        // The other branch adds c.txt from the same base.
        assert!(run(&["checkout", "-q", "main"]).status.success());
        std::fs::write(dir.join("c.txt"), "theirs\n").expect("write");
        assert!(run(&["add", "."]).status.success());
        assert!(run(&["commit", "-qm", "theirs"]).status.success());
        assert!(run(&["checkout", "-q", "mine"]).status.success());

        let comparison = build(&dir, "main").expect("build the comparison");
        // Against the merge base, the other branch's one new file is what differs; the branch's
        // own b.txt is not part of it.
        let paths: Vec<&str> = comparison.files.iter().map(|f| f.path.as_str()).collect();
        assert!(paths.contains(&"c.txt"), "the other branch's file is compared: {paths:?}");
        assert!(!paths.contains(&"b.txt"), "our own file is not a difference: {paths:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every change kind gets the letter the change list uses, and a plain modification is `M`
    /// rather than something invented.
    #[test]
    fn the_marks_are_the_change_list_s_letters() {
        assert_eq!(mark(ide_vcs::ChangeKind::Added), "A");
        assert_eq!(mark(ide_vcs::ChangeKind::Deleted), "D");
        assert_eq!(mark(ide_vcs::ChangeKind::Renamed), "R");
        assert_eq!(mark(ide_vcs::ChangeKind::Modified), "M");
    }
}
