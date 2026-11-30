// @author: yangtaiwei
//! Shelved changes (IDEA's stash): a patch saved under `.gitrune/shelf` and reverted from the
//! working tree, restored later with a 3-way merge when it no longer applies cleanly.
//!
//! `ide-vcs` owns the storage and the merge; this module only names a shelf, hands the paths
//! over, and runs everything on a worker because each operation writes the working tree.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ide_core::project_dir;
use ide_vcs::Repo;
use rune::Waker;

/// Where shelves live for a project: `.gitrune/shelf`.
pub fn dir(root: &Path) -> PathBuf {
    project_dir::path(root, "shelf")
}

/// One saved shelf, for the list.
#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// `YYYY-MM-DD HH:MM`, in UTC like the log's dates.
    pub date: String,
    pub file_count: usize,
}

/// Reads the shelves of `root`.
pub fn read(root: &Path) -> Vec<Entry> {
    ide_vcs::shelf::list(&dir(root))
        .unwrap_or_default()
        .into_iter()
        .map(|s| Entry { id: s.id, name: s.name, date: crate::log::format_time(s.time_ms), file_count: s.files.len() })
        .collect()
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Saves `paths` as a shelf named after the branch and the time, then reverts them.
///
/// IDEA asks for the name in a dialog; this shell has none, so the branch and the minute say
/// what the shelf is and the list shows the file count.
pub fn shelve(root: PathBuf, branch: String, paths: Vec<PathBuf>, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        let name = format!("{branch} at {}", stamp());
        let shelf = repo.shelve(&dir(repo.root()), &name, &paths).map_err(|e| e.to_string())?;
        let n = shelf.files.len();
        Ok(format!("Shelved {n} file{} as \u{201c}{}\u{201d}", plural(n), shelf.name))
    })
}

/// Applies a shelf back; `remove` drops it once applied.
pub fn unshelve(root: PathBuf, id: String, remove: bool, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        repo.unshelve(&dir(repo.root()), &id, remove).map_err(|e| e.to_string())?;
        Ok(String::from(if remove { "Unshelved and removed" } else { "Unshelved" }))
    })
}

/// Deletes a shelf without applying it.
pub fn delete(root: PathBuf, id: String, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        ide_vcs::shelf::delete(&dir(repo.root()), &id).map_err(|e| e.to_string())?;
        Ok(String::from("Deleted the shelf"))
    })
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// `HH:MM` in UTC, matching the log's dates so a shelf reads like a commit row.
fn stamp() -> String {
    crate::log::format_time(crate::log::now_ms())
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
