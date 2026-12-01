// @author: yangtaiwei
//! Pushing the current branch, off the UI thread.
//!
//! `ide-vcs`'s `push` is synchronous and talks to the network, so it runs on a worker that
//! wakes the window when it finishes. The worker opens its own `Repo`: the shell's handle is
//! not `Send` (it caches a `gix::Repository`), and re-discovering the repository is both
//! cheaper than sharing it and the only sound option.
//!
//! Credentials are `git`'s own: no askpass server is started, so an HTTPS remote is answered
//! by the configured credential helper (macOS Keychain, `credential.helper`, a token in the
//! URL). When none can answer, the error git prints is what the panel shows. A prompt UI would
//! be the next step; this shell has no dialog to put it in yet.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_vcs::Repo;
use rune::Waker;

/// Which network action a worker runs.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Push,
    /// Update Project: pull the upstream, fast-forwarding when it can.
    Pull,
    /// Fetch every remote, pruning deleted branches.
    Fetch,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Push => "Pushed",
            Action::Pull => "Updated",
            Action::Fetch => "Fetched",
        }
    }

    /// The present-participle the panel shows while the worker runs.
    pub fn running(self) -> &'static str {
        match self {
            Action::Push => "Pushing…",
            Action::Pull => "Updating…",
            Action::Fetch => "Fetching…",
        }
    }
}

/// How far a push got.
pub enum State {
    Running,
    /// The branch went up; the summary git printed, if any.
    Done(String),
    Failed(String),
}

/// What the panel reads on each frame.
pub type Shared = Arc<Mutex<State>>;

/// Starts pushing `root`'s current branch on a worker thread.
///
/// `set_upstream` is on so a branch pushed for the first time records its upstream, which is
/// what makes the next push a plain `git push`.
pub fn start(root: PathBuf, action: Action, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        // `on_output` is a `Fn`, so the lines collect behind a lock.
        let lines = Mutex::new(Vec::<String>::new());
        let outcome = match Repo::discover(&root) {
            Ok(Some(repo)) => {
                let cancel = ide_core::CancellationToken::new();
                let collect = |line: String| {
                    lines.lock().unwrap_or_else(|p| p.into_inner()).push(line);
                };
                let result = match action {
                    // A pull keeps the working tree: `ide-vcs` stashes local changes around it.
                    Action::Pull => repo.pull(false, &cancel, &collect),
                    Action::Fetch => repo.fetch(&cancel, &collect),
                    Action::Push => repo.push(false, true, &cancel, &collect),
                };
                match result {
                    Ok(()) => Ok(summary(&lines.lock().unwrap_or_else(|p| p.into_inner()), action)),
                    Err(e) => Err(e.to_string()),
                }
            }
            Ok(None) => Err(String::from("not a git repository")),
            Err(e) => Err(e.to_string()),
        };
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(summary) => State::Done(summary),
            Err(e) => State::Failed(e),
        };
        // The window is idle by now, so it has to be told there is something to draw.
        waker();
    });
    shared
}

/// The last line git wrote, which is where `git push` puts its summary ("To …", "branch →"), or a
/// plain "Pushed" when it said nothing.
fn summary(lines: &[String], action: Action) -> String {
    lines
        .iter()
        .rev()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .map_or_else(|| action.label().to_string(), str::to_string)
}

/// Pushes one tag to `remote`, on the same worker slot the branch pushes use.
pub fn push_tag(root: PathBuf, tag: String, remote: String, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let lines = Mutex::new(Vec::<String>::new());
        let outcome = match Repo::discover(&root) {
            Ok(Some(repo)) => {
                let cancel = ide_core::CancellationToken::new();
                let collect = |line: String| {
                    lines.lock().unwrap_or_else(|p| p.into_inner()).push(line);
                };
                repo.push_tag(&tag, &remote, &cancel, &collect)
                    .map(|()| format!("Pushed the tag {tag} to {remote}"))
                    .map_err(|e| e.to_string())
            }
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
