// @author: yangtaiwei
//! Merging a branch into the checked-out one, and settling the conflicts it leaves.
//!
//! `ide-vcs`'s `merge` stashes local changes, runs `git merge`, and on conflict leaves the
//! repository mid-merge with `branch_info().operation == Some("merge")`. That is a state the
//! shell shows rather than an error: the change list already marks conflicted files with `!`.
//!
//! Resolution without an editor is IDEA's "Accept Yours" / "Accept Theirs": `conflict_versions`
//! returns git's three stages, and writing one of them to the working file then staging it marks
//! the conflict settled, which is exactly what git asks for.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ide_vcs::Repo;
use rune::Waker;

/// Which side of a conflict to keep.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// git's stage 2: the branch being merged into.
    Ours,
    /// git's stage 3: the branch being merged.
    Theirs,
}

impl Side {
    pub fn label(self) -> &'static str {
        match self {
            Side::Ours => "Accept Yours",
            Side::Theirs => "Accept Theirs",
        }
    }
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Merges `branch` on a worker: it writes the working tree and can stop on a conflict.
pub fn merge(root: PathBuf, branch: String, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match Repo::discover(&root) {
            Ok(Some(repo)) => repo
                .merge(&branch)
                .map(|()| format!("Merged {branch}"))
                // A conflict is not a failure of the merge: the repository is mid-merge and the
                // change list shows what is left, so the message says so instead of "error".
                .unwrap_or_else(|e| {
                    let text = e.to_string();
                    if text.to_ascii_lowercase().contains("conflict") {
                        format!("Merged {branch} with conflicts: {text}")
                    } else {
                        text
                    }
                }),
            Ok(None) => String::from("not a git repository"),
            Err(e) => e.to_string(),
        };
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        // `merge` reports a conflict in its message; either way the tree has to be re-read.
        *guard = State::Done(outcome);
        drop(guard);
        waker();
    });
    shared
}

/// Writes one side of a conflict into the file and stages it, which is git's way of saying the
/// conflict is settled.
///
/// This is what the Tauri shell's merge view does with its editor: the chosen stage's text
/// becomes the file, and staging it clears the conflict from the index.
pub fn accept(root: &Path, rel: &str, side: Side) -> Result<String, String> {
    let repo = Repo::discover(root).map_err(|e| e.to_string())?.ok_or("not a git repository")?;
    let path = root.join(rel);
    let (_, ours, theirs) = repo.conflict_versions(&path, encoding_rs::UTF_8).map_err(|e| e.to_string())?;
    let text = match side {
        Side::Ours => ours,
        Side::Theirs => theirs,
    };
    // A missing side means the file was deleted on that branch; taking it means deleting the
    // file, which `git rm` records.
    match text {
        Some(text) => {
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            repo.stage(std::slice::from_ref(&path)).map_err(|e| e.to_string())?;
        }
        None => {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            repo.stage(std::slice::from_ref(&path)).map_err(|e| e.to_string())?;
        }
    }
    Ok(format!("{} on {rel}", side.label()))
}

/// Whether the repository is midway through a merge.
pub fn in_progress(repo: &Repo) -> bool {
    repo.branch_info().ok().and_then(|b| b.operation).is_some_and(|op| op == "merge")
}

/// The files git reports as conflicted, which the change list already lists with `!`.
pub fn conflicted(repo: &Repo) -> Vec<PathBuf> {
    repo.status()
        .unwrap_or_default()
        .into_iter()
        .filter(|f| matches!(f.unstaged, Some(ide_vcs::ChangeKind::Conflicted)))
        .map(|f| PathBuf::from(f.rel_path))
        .collect()
}
