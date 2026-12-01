// @author: yangtaiwei
//! The repository's stashes: git's own saved change lists, beside IDEA's shelves.
//!
//! IDEA calls these shelves and keeps them as patches under the project; git calls them stashes
//! and keeps them in the repository. A user who has stashed from a terminal expects to see them
//! here, and the two are shown in one tab because they answer the same question — "where did that
//! work go?" — which is what `vcs.git.combineStashAndShelf` decides.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rune::Waker;

/// One stash.
#[derive(Clone)]
pub struct Entry {
    /// The position in git's list; `0` is the newest, which is the one applied first.
    pub index: u32,
    pub message: String,
    /// The day it was made, as the list shows it.
    pub day: String,
}

/// Reads the stashes.
pub fn read(repo: &ide_vcs::Repo) -> Vec<Entry> {
    repo.stashes()
        .unwrap_or_default()
        .into_iter()
        .map(|s| Entry { index: s.index, message: s.message, day: crate::github::day_of(&day_of_ms(s.time_ms)) })
        .collect()
}

/// A stash's time as an ISO date, so it reads the same way a pull request's does.
fn day_of_ms(ms: f64) -> String {
    if ms <= 0.0 {
        return String::new();
    }
    let secs = (ms / 1000.0) as i64;
    let (year, month, day) = civil(secs);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The civil date of a Unix second, without pulling in a date library for one field.
fn civil(secs: i64) -> (i64, u32, u32) {
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// What to do with a stash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Restore it and drop it from the list.
    Pop,
    /// Restore it and keep it.
    Apply,
    Drop,
    /// Make a branch at the commit it was stashed on, apply it there, and drop it: the answer
    /// when the working tree has moved on too far for a plain apply.
    Branch,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Pop => "Pop",
            Action::Apply => "Apply",
            Action::Drop => "Drop",
            Action::Branch => "Branch…",
        }
    }

    fn done_label(self) -> &'static str {
        match self {
            Action::Pop => "Popped the stash",
            Action::Apply => "Applied the stash",
            Action::Drop => "Dropped the stash",
            Action::Branch => "Branched the stash",
        }
    }
}

/// Runs one action on a worker: all of them touch the working tree.
pub fn run(root: PathBuf, index: u32, what: Action, branch: Option<String>, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match ide_vcs::Repo::discover(&root) {
            Ok(Some(repo)) => {
                let result = match what {
                    Action::Pop => repo.stash_apply(index, true, false),
                    Action::Apply => repo.stash_apply(index, false, false),
                    Action::Drop => repo.stash_drop(index),
                    Action::Branch => match branch.as_deref() {
                        Some(name) if !name.trim().is_empty() => repo.stash_branch(index, name.trim()),
                        _ => Err(ide_core::IdeError::invalid("name the branch first")),
                    },
                };
                result.map(|()| what.done_label().to_string()).map_err(|e| e.to_string())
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

/// Stashes the working tree: IDEA's "Shelve Changes" when the setting says the two share a tab.
pub fn push(root: PathBuf, message: Option<String>, include_untracked: bool, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match ide_vcs::Repo::discover(&root) {
            Ok(Some(repo)) => repo
                .stash_push(message.as_deref(), include_untracked, false)
                .map(|()| String::from("Stashed the changes"))
                .map_err(|e| e.to_string()),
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
    /// Stashes everything changed, including untracked files, which is what a person means by
    /// "put this aside" — an untracked file left behind would still be in the way.
    pub fn stash_changes(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::Shelve) {
            return;
        }
        let slot = crate::ops::Slot::Stash(crate::stashes::push(open.root.clone(), None, true, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Shelve, slot);
        self.say(String::from("Stashing…"));
    }

    /// Reads the stashes beside the shelves.
    pub fn reload_stashes(&mut self) {
        self.stashes = match &self.open {
            Some(open) => crate::stashes::read(&open.repo),
            None => Vec::new(),
        };
    }

    /// Pops, applies or drops a stash, on a worker.
    pub fn run_stash(&mut self, index: u32, what: crate::stashes::Action) {
        self.run_stash_as(index, what, None);
    }

    /// The same, with a branch name for the Branch action.
    pub fn run_stash_as(&mut self, index: u32, what: crate::stashes::Action, branch: Option<String>) {
        let Some(open) = &self.open else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::Shelve) {
            return;
        }
        let slot = crate::ops::Slot::Stash(crate::stashes::run(open.root.clone(), index, what, branch, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Shelve, slot);
        self.say(format!("{}…", what.label()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The date arithmetic is the one part of this module with no other way to check it, and a
    /// wrong day in a stash list is the kind of thing nobody notices until it matters.
    #[test]
    fn a_unix_second_has_the_civil_date_people_expect() {
        // The epoch, and a leap day, which is where a naive implementation breaks.
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(1_709_164_800), (2024, 2, 29));
        // Checked against `date -u -r 1796428800`: 2026-12-05.
        assert_eq!(civil(1_796_428_800), (2026, 12, 5));
    }

    /// A stash with no time (git may not give one) shows no day rather than 1970.
    #[test]
    fn a_missing_time_shows_no_day() {
        assert_eq!(day_of_ms(0.0), "");
        assert_eq!(day_of_ms(-1.0), "");
    }

    /// Each action is labelled once, and the three mean different things: pop removes the stash,
    /// apply keeps it.
    #[test]
    fn the_actions_are_distinct() {
        let mut seen = std::collections::HashSet::new();
        for action in [Action::Pop, Action::Apply, Action::Drop] {
            assert!(seen.insert(action.label()), "duplicate label {}", action.label());
        }
        // Pop removes the stash and Apply keeps it; their labels must say which.
        assert_ne!(Action::Pop.label(), Action::Apply.label());
        assert_eq!(Action::Pop.done_label(), "Popped the stash");
        assert_eq!(Action::Apply.done_label(), "Applied the stash");
    }
}
