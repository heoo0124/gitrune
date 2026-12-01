// @author: yangtaiwei
//! The branch picker and the checkout behind it.
//!
//! These are `impl App` blocks; the state itself lives in `app`.

use crate::app::App;

impl App {
    /// The checked-out branch's name, or `HEAD` when detached.
    pub fn current_branch(&self) -> String {
        self.branches.iter().find(|b| b.current).map_or_else(|| String::from("HEAD"), |b| b.name.clone())
    }

    pub fn toggle_branch_menu(&mut self) {
        if !self.branch_menu_open {
            // Re-read on open: a commit, push or history operation may have moved things.
            if let Some(open) = &self.open {
                self.branches = crate::branches::read(&open.repo);
                self.shelves = crate::shelf::read(&open.root);
                self.merging = crate::merge::in_progress(&open.repo);
            }
        }
        self.branch_menu_open = !self.branch_menu_open;
    }

    /// Checks a branch out on a worker, then drops the menu.
    pub fn switch_branch(&mut self, name: String, waker: rune::Waker) {
        self.branch_menu_open = false;
        if self.checkout.is_some() {
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        self.checkout = Some(crate::branches::checkout(open.root.clone(), name.clone(), waker));
        self.notice = Some(format!("Checking out {name}…"));
        self.error = None;
    }

    /// Creates a branch at `HEAD` and checks it out.
    pub fn new_branch(&mut self, name: String, waker: rune::Waker) {
        self.branch_menu_open = false;
        if self.checkout.is_some() || name.trim().is_empty() {
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        self.checkout = Some(crate::branches::create(open.root.clone(), name.clone(), waker));
        self.notice = Some(format!("Creating {name}…"));
        self.error = None;
    }

    /// Collects a finished checkout. Called from `poll`.
    pub fn poll_checkout(&mut self) -> bool {
        let Some(shared) = &self.checkout else {
            return false;
        };
        let state = shared.lock().unwrap_or_else(|p| p.into_inner());
        match &*state {
            crate::branches::State::Running => false,
            crate::branches::State::Done(message) => {
                let message = message.clone();
                drop(state);
                self.notice = Some(message);
                self.error = None;
                self.checkout = None;
                // A checkout rewrites the working tree: everything below is stale.
                self.refresh();
                if let Some(open) = &self.open {
                    self.branches = crate::branches::read(&open.repo);
                    self.shelves = crate::shelf::read(&open.root);
                    self.merging = crate::merge::in_progress(&open.repo);
                }
                self.reload_log();
                true
            }
            crate::branches::State::Failed(e) => {
                let e = e.clone();
                drop(state);
                self.error = Some(e);
                self.notice = None;
                self.checkout = None;
                true
            }
        }
    }

    pub fn is_checking_out(&self) -> bool {
        self.checkout.is_some()
    }

    /// Renames the checked-out branch, on the calling thread: it touches one ref.
    pub fn rename_branch(&mut self, to: String) {
        let Some(open) = &self.open else {
            return;
        };
        let from = self.current_branch();
        match open.repo.rename_branch(&from, &to) {
            Ok(()) => {
                self.notice = Some(format!("Renamed {from} to {to}"));
                self.error = None;
                self.refresh();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Deletes a local branch. `force` is git's `-D`: it drops unmerged commits.
    pub fn delete_branch(&mut self, name: String, force: bool) {
        let Some(open) = &self.open else {
            return;
        };
        if name == self.current_branch() {
            self.error = Some(String::from("Cannot delete the branch that is checked out"));
            return;
        }
        match open.repo.delete_branch(&name, force) {
            Ok(()) => {
                self.notice = Some(format!("Deleted {name}"));
                self.error = None;
                self.refresh();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}
