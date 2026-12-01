// @author: yangtaiwei
//! The one background operation the shell can be running.
//!
//! Every operation that rewrites the working tree or talks to the network runs on a worker and
//! reports back through a shared slot. Before this module the app held five separate options
//! (`push`, `checkout`, `merge`, `history_op`, `shelf_op`), which could all be `Some` at once —
//! a state that cannot mean anything, since two of them would fight over the index.
//!
//! This is one enum whose variants carry only what is valid for them, following the explicit
//! state machine rule `opencode-rune` states in its AGENTS.md: no encoded state in combinations
//! of flags, one transition, and the caller runs the effects.

use rune::Waker;

use crate::branches;
use crate::history_ops;
use crate::merge;
use crate::push;
use crate::shelf;

/// What the shell is doing in the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Push,
    Pull,
    Fetch,
    Checkout,
    Merge,
    /// Cherry-pick, revert or reset: all three go through `history_ops`.
    History,
    Shelve,
    /// Reading a file's blame, which walks history per line.
    Blame,
}

impl Kind {
    /// The word the status bar shows while it runs.
    pub fn running(self) -> &'static str {
        match self {
            Kind::Push => "Pushing…",
            Kind::Pull => "Updating…",
            Kind::Fetch => "Fetching…",
            Kind::Checkout => "Checking out…",
            Kind::Merge => "Merging…",
            Kind::History => "Rewriting history…",
            Kind::Shelve => "Shelving…",
            Kind::Blame => "Reading blame…",
        }
    }

    /// Whether two operations can run at the same time. None can: every one of them either
    /// rewrites the working tree or the index, and two would race.
    pub fn conflicts_with(self, other: Kind) -> bool {
        let _ = (self, other);
        true
    }
}

/// The shell's background state.
pub enum Ops {
    /// Nothing is running.
    Idle,
    /// One operation is in flight; the slot it reports through is owned by the module that
    /// started it.
    Running { kind: Kind, slot: Slot },
}

/// The shared slot a worker writes its outcome into.
#[derive(Clone)]
pub enum Slot {
    Network(push::Shared),
    Branch(branches::Shared),
    Merge(merge::Shared),
    History(history_ops::Shared),
    Shelf(shelf::Shared),
    Worktree(crate::worktrees::Shared),
    InProgress(crate::in_progress::Shared),
    Stash(crate::stashes::Shared),
    Blame(crate::blame::Shared),
    Rebase(crate::rebase::Shared),
    Checkout(crate::github::CheckoutShared),
    Compare(crate::compare::Shared),
    Revision(crate::revisions::Shared),
    BranchChecks(crate::github::BranchChecksShared),
}

/// What a finished operation did, for the caller to apply to its own state.
pub enum Finished {
    /// A word for the status bar.
    Done(String),
    /// Blame lines, which the caller keeps rather than a word about them.
    Lines(Vec<crate::blame::Line>),
    /// A comparison, which the view draws.
    Compared(Box<crate::compare::Comparison>),
    /// A revision's entries, which the browser draws.
    Revision(Vec<crate::revisions::Entry>),
    /// The current branch's pull request checks: number, passing, total.
    BranchChecks(Option<(u32, usize, usize)>),
    Failed(String),
}

impl Ops {
    pub fn idle() -> Self {
        Ops::Idle
    }

    pub fn running(kind: Kind, slot: Slot) -> Self {
        Ops::Running { kind, slot }
    }

    /// The kind in flight, if any.
    pub fn kind(&self) -> Option<Kind> {
        match self {
            Ops::Idle => None,
            Ops::Running { kind, .. } => Some(*kind),
        }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, Ops::Idle)
    }

    /// Whether an operation of `kind` can start now. All of them conflict, so this is really "is
    /// anything else running", but naming the kind keeps the call site readable and lets a future
    /// kind that does not conflict answer differently.
    pub fn can_start(&self, kind: Kind) -> bool {
        match self {
            Ops::Idle => true,
            Ops::Running { kind: running, .. } => !running.conflicts_with(kind),
        }
    }

    /// Reads the slot. `Some(Finished)` once the worker is done, and the state returns to idle;
    /// `None` while it is still running.
    pub fn poll(&mut self) -> Option<Finished> {
        let Ops::Running { slot, .. } = self else {
            return None;
        };
        let finished = match slot {
            Slot::Network(shared) => poll_network(shared),
            Slot::Branch(shared) => poll_branch(shared),
            Slot::Merge(shared) => poll_merge(shared),
            Slot::History(shared) => poll_history(shared),
            Slot::Shelf(shared) => poll_shelf(shared),
            Slot::Worktree(shared) => poll_worktree(shared),
            Slot::InProgress(shared) => poll_in_progress(shared),
            Slot::Stash(shared) => poll_stash(shared),
            Slot::Blame(shared) => poll_blame(shared),
            Slot::Rebase(shared) => poll_rebase(shared),
            Slot::Checkout(shared) => poll_pr_checkout(shared),
            Slot::Compare(shared) => poll_compare(shared),
            Slot::Revision(shared) => poll_revision(shared),
            Slot::BranchChecks(shared) => poll_branch_checks(shared),
        };
        if finished.is_some() {
            *self = Ops::Idle;
        }
        finished
    }
}

fn poll_network(shared: &push::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        push::State::Running => None,
        push::State::Done(text) => Some(Finished::Done(text.clone())),
        push::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_branch(shared: &branches::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        branches::State::Running => None,
        branches::State::Done(text) => Some(Finished::Done(text.clone())),
        branches::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_merge(shared: &merge::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        merge::State::Running => None,
        merge::State::Done(text) | merge::State::Failed(text) => Some(Finished::Done(text.clone())),
    }
}

fn poll_history(shared: &history_ops::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        history_ops::State::Running => None,
        history_ops::State::Done(text) => Some(Finished::Done(text.clone())),
        history_ops::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_branch_checks(shared: &crate::github::BranchChecksShared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::github::BranchChecksState::Running => None,
        crate::github::BranchChecksState::Done(checks) => Some(Finished::BranchChecks(*checks)),
        crate::github::BranchChecksState::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_revision(shared: &crate::revisions::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::revisions::State::Running => None,
        crate::revisions::State::Done(entries) => Some(Finished::Revision(entries.clone())),
        crate::revisions::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_compare(shared: &crate::compare::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::compare::State::Running => None,
        crate::compare::State::Done(comparison) => Some(Finished::Compared(Box::new(comparison.clone()))),
        crate::compare::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_pr_checkout(shared: &crate::github::CheckoutShared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::github::CheckoutState::Running => None,
        crate::github::CheckoutState::Done(text) => Some(Finished::Done(text.clone())),
        crate::github::CheckoutState::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_rebase(shared: &crate::rebase::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::rebase::State::Running => None,
        crate::rebase::State::Done(text) => Some(Finished::Done(text.clone())),
        crate::rebase::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_blame(shared: &crate::blame::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::blame::State::Running => None,
        crate::blame::State::Done(lines) => Some(Finished::Lines(lines.clone())),
        crate::blame::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_stash(shared: &crate::stashes::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::stashes::State::Running => None,
        crate::stashes::State::Done(text) => Some(Finished::Done(text.clone())),
        crate::stashes::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_in_progress(shared: &crate::in_progress::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::in_progress::State::Running => None,
        crate::in_progress::State::Done(text) => Some(Finished::Done(text.clone())),
        crate::in_progress::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_worktree(shared: &crate::worktrees::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        crate::worktrees::State::Running => None,
        crate::worktrees::State::Done(text) => Some(Finished::Done(text.clone())),
        crate::worktrees::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

fn poll_shelf(shared: &shelf::Shared) -> Option<Finished> {
    let state = shared.lock().unwrap_or_else(|p| p.into_inner());
    match &*state {
        shelf::State::Running => None,
        shelf::State::Done(text) => Some(Finished::Done(text.clone())),
        shelf::State::Failed(e) => Some(Finished::Failed(e.clone())),
    }
}

/// A start request: what to run, and the worker's slot once it is going.
pub struct Start {
    pub kind: Kind,
    pub slot: Slot,
}

impl Ops {
    /// Starts `f` if `kind` can run, returning whether it did.
    ///
    /// The caller builds the slot; this only keeps the one-at-a-time rule in one place, so a new
    /// operation cannot forget it.
    pub fn start(&mut self, kind: Kind, f: impl FnOnce(Waker) -> Slot) -> bool {
        if !self.can_start(kind) {
            return false;
        }
        let slot = f(crate::waker());
        *self = Ops::running(kind, slot);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_shell_can_start_anything() {
        let ops = Ops::idle();
        assert!(ops.is_idle());
        assert!(ops.kind().is_none());
        for kind in [Kind::Push, Kind::Merge, Kind::Shelve] {
            assert!(ops.can_start(kind), "{kind:?} should start when idle");
        }
    }

    /// While one runs, nothing else may start: they would race over the index.
    #[test]
    fn a_running_operation_blocks_every_other() {
        let slot = Slot::Network(std::sync::Arc::new(std::sync::Mutex::new(push::State::Running)));
        let ops = Ops::running(Kind::Push, slot);
        assert_eq!(ops.kind(), Some(Kind::Push));
        assert!(!ops.can_start(Kind::Merge));
        assert!(!ops.can_start(Kind::Push));
        assert!(!ops.can_start(Kind::Shelve));
    }

    /// A worker that has not finished reports nothing, and the state stays running.
    #[test]
    fn polling_a_running_worker_changes_nothing() {
        let slot = Slot::Branch(std::sync::Arc::new(std::sync::Mutex::new(branches::State::Running)));
        let mut ops = Ops::running(Kind::Checkout, slot);
        assert!(ops.poll().is_none());
        assert_eq!(ops.kind(), Some(Kind::Checkout));
    }

    /// A finished worker reports once and the shell goes idle, so the next operation can start.
    #[test]
    fn polling_a_finished_worker_returns_to_idle() {
        let slot =
            Slot::Merge(std::sync::Arc::new(std::sync::Mutex::new(merge::State::Done(String::from("Merged feature")))));
        let mut ops = Ops::running(Kind::Merge, slot);
        match ops.poll() {
            Some(Finished::Done(text)) => assert_eq!(text, "Merged feature"),
            _ => panic!("expected a finished merge"),
        }
        assert!(ops.is_idle());
        assert!(ops.poll().is_none(), "a second poll has nothing to report");
    }

    #[test]
    fn a_failure_is_reported_as_a_failure() {
        let slot = Slot::Shelf(std::sync::Arc::new(std::sync::Mutex::new(shelf::State::Failed(String::from(
            "cannot shelve",
        )))));
        let mut ops = Ops::running(Kind::Shelve, slot);
        match ops.poll() {
            Some(Finished::Failed(e)) => assert_eq!(e, "cannot shelve"),
            _ => panic!("expected a failure"),
        }
        assert!(ops.is_idle());
    }

    #[test]
    fn every_kind_has_a_running_word() {
        for kind in [Kind::Push, Kind::Pull, Kind::Fetch, Kind::Checkout, Kind::Merge, Kind::History, Kind::Shelve] {
            let word = kind.running();
            assert!(word.ends_with('…'), "{kind:?} needs a present participle: {word}");
            assert!(!word.trim().is_empty());
        }
    }
}
