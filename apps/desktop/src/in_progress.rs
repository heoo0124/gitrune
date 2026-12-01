// @author: yangtaiwei
//! The operation the repository is in the middle of, and the ways out of it.
//!
//! A merge that conflicts, a rebase that stops, a cherry-pick that needs a decision: git leaves
//! the repository in a state with a way forward and a way back, and IDEA shows both in a banner.
//! This shell read neither — `ide-vcs::Repo::operation` existed and nothing called it — so a user
//! who hit a conflict was in a state the window did not name.
//!
//! Abort, continue and skip are all mutations and all touch the working tree, so they run on the
//! same worker slot as the other operations.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rune::Waker;

/// What git is in the middle of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    /// `git am`, which is how a patch series is applied.
    ApplyMailbox,
    Bisect,
}

impl Kind {
    /// The kind `ide-vcs` names, or `None` when the repository is at rest.
    pub fn from_git(name: &str) -> Option<Self> {
        match name {
            "merge" => Some(Kind::Merge),
            "rebase" => Some(Kind::Rebase),
            "cherry-pick" => Some(Kind::CherryPick),
            "revert" => Some(Kind::Revert),
            "am" => Some(Kind::ApplyMailbox),
            "bisect" => Some(Kind::Bisect),
            _ => None,
        }
    }

    /// The word the banner shows.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Merge => "merge",
            Kind::Rebase => "rebase",
            Kind::CherryPick => "cherry-pick",
            Kind::Revert => "revert",
            Kind::ApplyMailbox => "patch series",
            Kind::Bisect => "bisect",
        }
    }

    /// Whether there is a next step to take. A bisect has no "continue" that finishes it; the
    /// rest do.
    pub fn can_continue(self) -> bool {
        !matches!(self, Kind::Bisect)
    }

    /// Whether it can be skipped forward, which is a rebase's or a sequence's answer and not a
    /// single merge's.
    pub fn can_skip(self) -> bool {
        matches!(self, Kind::Rebase | Kind::CherryPick | Kind::Revert | Kind::ApplyMailbox)
    }

    /// Whether backing out is destructive enough to name in the label. A rebase throws away the
    /// commits it already replayed; a merge throws away the conflict resolution so far.
    pub fn abort_is_destructive(self) -> bool {
        matches!(self, Kind::Rebase | Kind::CherryPick | Kind::Revert | Kind::ApplyMailbox)
    }
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Runs one of the three ways out on a worker.
pub fn run(root: PathBuf, what: Action, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match ide_vcs::Repo::discover(&root) {
            Ok(Some(repo)) => {
                let cancel = ide_core::CancellationToken::new();
                let silent = |_: String| {};
                let result = match what {
                    Action::Abort => repo.abort_operation(&cancel, &silent),
                    Action::Continue => repo.continue_operation(&cancel, &silent),
                    Action::Skip => repo.skip_operation(&cancel, &silent),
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

/// The three ways out of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Abort,
    Continue,
    Skip,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Abort => "Abort",
            Action::Continue => "Continue",
            Action::Skip => "Skip",
        }
    }

    fn done_label(self) -> &'static str {
        match self {
            Action::Abort => "Aborted the operation",
            Action::Continue => "Continued the operation",
            Action::Skip => "Skipped to the next step",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name `ide-vcs` can report is recognised, and an unknown one is at rest rather than
    /// a guessed kind.
    #[test]
    fn every_name_git_can_report_is_known() {
        for (name, kind, label) in [
            ("merge", Kind::Merge, "merge"),
            ("rebase", Kind::Rebase, "rebase"),
            ("cherry-pick", Kind::CherryPick, "cherry-pick"),
            ("revert", Kind::Revert, "revert"),
            // `am` is git's name for a patch series; the banner uses the words a person reads.
            ("am", Kind::ApplyMailbox, "patch series"),
            ("bisect", Kind::Bisect, "bisect"),
        ] {
            assert_eq!(Kind::from_git(name), Some(kind));
            assert_eq!(kind.label(), label);
        }
        assert_eq!(Kind::from_git("nothing"), None);
    }

    /// A merge has no step to skip — skipping is a sequence's answer — and a bisect has no
    /// continue that finishes it. Offering either would be a button that does nothing.
    #[test]
    fn the_buttons_a_kind_offers() {
        assert!(!Kind::Merge.can_skip());
        assert!(Kind::Rebase.can_skip());
        assert!(Kind::CherryPick.can_skip());
        assert!(Kind::Revert.can_skip());
        assert!(Kind::ApplyMailbox.can_skip());

        assert!(Kind::Merge.can_continue());
        assert!(Kind::Rebase.can_continue());
        assert!(!Kind::Bisect.can_continue());
    }

    /// Backing out of a replay loses what it already did, so the button says so; a merge's abort
    /// only drops the resolution in progress.
    #[test]
    fn a_replay_s_abort_is_destructive() {
        assert!(Kind::Rebase.abort_is_destructive());
        assert!(Kind::CherryPick.abort_is_destructive());
        assert!(!Kind::Merge.abort_is_destructive());
        assert!(!Kind::Bisect.abort_is_destructive());
    }

    /// Each action has its own label, and the three are distinct.
    #[test]
    fn the_actions_are_labelled_once() {
        let mut seen = std::collections::HashSet::new();
        for action in [Action::Abort, Action::Continue, Action::Skip] {
            assert!(seen.insert(action.label()));
            assert!(!action.label().trim().is_empty());
        }
    }
}
