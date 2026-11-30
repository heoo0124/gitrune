// @author: yangtaiwei
//! History operations from the Log tab: cherry-pick, revert and reset.
//!
//! All three rewrite the working tree and can stop on a conflict, so they run on a worker that
//! wakes the window when done — the same shape as `push`. Each opens its own `Repo`, because the
//! shell's handle is not `Send`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_vcs::{Repo, ResetMode};
use rune::Waker;

/// What the menu asked for.
#[derive(Clone, Copy, Debug)]
pub enum Operation {
    CherryPick,
    Revert,
    /// `git reset --soft`: move the branch, keep the changes staged.
    ResetSoft,
    /// `git reset --mixed`: move the branch, keep the changes in the working tree.
    ResetMixed,
    /// `git reset --hard`: move the branch and discard the differences.
    ResetHard,
}

impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Operation::CherryPick => "Cherry-Pick",
            Operation::Revert => "Revert Commit",
            Operation::ResetSoft => "Reset Current Branch to Here (Soft)…",
            Operation::ResetMixed => "Reset Current Branch to Here (Mixed)…",
            Operation::ResetHard => "Reset Current Branch to Here (Hard)…",
        }
    }

    /// Whether the operation throws work away, so the menu can colour it as destructive.
    pub fn is_destructive(self) -> bool {
        matches!(self, Operation::ResetHard)
    }
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Runs `op` on `commit` off the UI thread.
pub fn start(root: PathBuf, op: Operation, commit: String, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let lines = Mutex::new(Vec::<String>::new());
        let collect = |line: String| {
            lines.lock().unwrap_or_else(|p| p.into_inner()).push(line);
        };
        let cancel = ide_core::CancellationToken::new();

        let outcome = match Repo::discover(&root) {
            Ok(Some(repo)) => {
                let result = match op {
                    Operation::CherryPick => repo.cherry_pick(&[commit.clone()], &cancel, &collect),
                    Operation::Revert => repo.revert(&[commit.clone()], &cancel, &collect),
                    Operation::ResetSoft => repo.reset(&commit, ResetMode::Soft, &cancel, &collect),
                    Operation::ResetMixed => repo.reset(&commit, ResetMode::Mixed, &cancel, &collect),
                    Operation::ResetHard => repo.reset(&commit, ResetMode::Hard, &cancel, &collect),
                };
                result.map(|()| summary(&lines, op)).map_err(|e| e.to_string())
            }
            Ok(None) => Err(String::from("not a git repository")),
            Err(e) => Err(e.to_string()),
        };

        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(summary) => State::Done(summary),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

/// What to say when the operation finished: git's last line, or the operation's own name.
fn summary(lines: &Mutex<Vec<String>>, op: Operation) -> String {
    let lines = lines.lock().unwrap_or_else(|p| p.into_inner());
    lines
        .iter()
        .rev()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .map_or_else(|| format!("{} done", op.label().trim_end_matches('…')), str::to_string)
}
