// @author: yangtaiwei
//! Branches in the shell: which one is checked out, and switching or creating one.
//!
//! A checkout rewrites the working tree and can refuse (local changes, a diverged remote), so it
//! runs on a worker like the other rewriting operations.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_vcs::{CheckoutOptions, Repo};
use rune::Waker;

/// One branch, for the picker.
#[derive(Clone)]
pub struct Entry {
    pub name: String,
    /// `Some(upstream)` on a local branch that tracks a remote.
    pub upstream: Option<String>,
    pub current: bool,
    /// How far ahead and behind the upstream this branch is.
    pub ahead: u32,
    pub behind: u32,
}

/// The branches of one repository, locals first.
pub fn read(repo: &Repo) -> Vec<Entry> {
    let mut branches: Vec<Entry> = repo
        .branches()
        .unwrap_or_default()
        .into_iter()
        .filter(|b| !b.remote)
        .map(|b| Entry { name: b.name, upstream: b.upstream, current: b.current, ahead: b.ahead, behind: b.behind })
        .collect();
    branches.sort_by(|a, b| b.current.cmp(&a.current).then_with(|| a.name.cmp(&b.name)));
    branches
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Checks `name` out on a worker thread.
pub fn checkout(root: PathBuf, name: String, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        repo.checkout_with(&name, false, &CheckoutOptions::default())
            .map(|_| format!("Checked out {name}"))
            .map_err(|e| e.to_string())
    })
}

/// Creates `name` at `HEAD` and checks it out.
pub fn create(root: PathBuf, name: String, waker: Waker) -> Shared {
    run(root, waker, move |repo| {
        repo.create_branch(&name, None, true)
            .map(|()| format!("Created and checked out {name}"))
            .map_err(|e| e.to_string())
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
