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
pub fn start(root: PathBuf, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        // `on_output` is a `Fn`, so the lines collect behind a lock.
        let lines = Mutex::new(Vec::<String>::new());
        let outcome = match Repo::discover(&root) {
            Ok(Some(repo)) => {
                let cancel = ide_core::CancellationToken::new();
                match repo.push(false, true, &cancel, &|line| {
                    lines.lock().unwrap_or_else(|p| p.into_inner()).push(line);
                }) {
                    Ok(()) => Ok(summary(&lines.lock().unwrap_or_else(|p| p.into_inner()))),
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
fn summary(lines: &[String]) -> String {
    lines.iter().rev().map(|l| l.trim()).find(|l| !l.is_empty()).map_or_else(|| String::from("Pushed"), str::to_string)
}
