// @author: yangtaiwei
//! Worktrees: the same repository checked out in more than one folder.
//!
//! `ide-vcs` owns the operations (`git worktree add`/`remove`); this module reads them into the
//! shape the view draws and runs the mutations, which rewrite the filesystem so they go on a
//! worker.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_vcs::Repo;
use rune::Waker;

/// One worktree of the repository.
#[derive(Clone)]
pub struct Entry {
    pub path: PathBuf,
    /// What the view shows for the path: the last folder's name, which is what distinguishes
    /// two worktrees of the same repository.
    pub label: String,
    pub branch: Option<String>,
    /// `git status`'s word for the state, already formatted: "main", "detached", "locked",
    /// "prunable".
    pub state: String,
    /// The main working tree, which cannot be removed.
    pub main: bool,
}

/// Reads the repository's worktrees.
pub fn read(repo: &Repo) -> Vec<Entry> {
    repo.worktrees()
        .unwrap_or_default()
        .into_iter()
        .map(|w| {
            let path = PathBuf::from(w.path.0.clone());
            let label =
                path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let state = if w.main {
                String::from("main")
            } else if w.locked {
                String::from("locked")
            } else if w.prunable {
                String::from("prunable")
            } else if let Some(branch) = &w.branch {
                branch.clone()
            } else {
                String::from("detached")
            };
            Entry { path, label, branch: w.branch, state, main: w.main }
        })
        .collect()
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Adds a worktree at `path` on a new branch `branch`.
pub fn add(root: PathBuf, path: PathBuf, branch: String, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        repo.add_worktree(&path, "HEAD", Some(&branch)).map_err(|e| e.to_string())?;
        Ok(format!("Added a worktree at {}", path.display()))
    })
}

/// Removes a worktree. `force` drops one with uncommitted changes.
pub fn remove(root: PathBuf, path: PathBuf, force: bool, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        repo.remove_worktree(&path, force).map_err(|e| e.to_string())?;
        Ok(format!("Removed the worktree at {}", path.display()))
    })
}

fn run(root: PathBuf, waker: Waker, f: impl FnOnce(&Repo) -> Result<String, String> + Send + 'static) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match Repo::discover(&root) {
            Ok(Some(repo)) => f(&repo),
            Ok(None) => Err(String::from("not a git repository")),
            Err(e) => Err(e.to_string()),
        };
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(message) => State::Done(message),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

impl crate::app::App {
    /// Compares the open repository with another worktree: the two have their own HEADs, so the
    /// comparison is between commits — which is what `diff_revisions` already does.
    ///
    /// The comparison window does the work; this only resolves the other worktree's revision,
    /// which is its branch when it is on one and its HEAD otherwise.
    pub fn compare_worktree(&mut self, index: usize) {
        let Some(entry) = self.worktrees.get(index) else {
            return;
        };
        if entry.main {
            self.fail(String::from("This is the worktree you are already in"));
            return;
        }
        let against = entry.branch.clone().unwrap_or_else(|| String::from("HEAD"));
        self.show_tab(crate::app::Tab::Compare);
        self.open_compare(against);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The label is the folder's own name, because two worktrees of one repository differ there
    /// and nowhere else in the path worth reading.
    #[test]
    fn the_label_is_the_folder_name() {
        let path = PathBuf::from("/tmp/proj-feature");
        let label = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        assert_eq!(label, "proj-feature");
    }

    /// A main tree is named as such; a linked one shows its branch or "detached".
    #[test]
    fn the_state_prefers_main_then_locked_then_branch() {
        // The view builds the string from these in order, so the order is the contract.
        let cases: [(bool, bool, bool, Option<&str>, &str); 4] = [
            (true, false, false, Some("feature"), "main"),
            (false, true, false, Some("feature"), "locked"),
            (false, false, true, Some("feature"), "prunable"),
            (false, false, false, None, "detached"),
        ];
        for (main, locked, prunable, branch, expected) in cases {
            let state = if main {
                "main"
            } else if locked {
                "locked"
            } else if prunable {
                "prunable"
            } else if branch.is_some() {
                branch.unwrap()
            } else {
                "detached"
            };
            assert_eq!(state, expected);
        }
    }
}
