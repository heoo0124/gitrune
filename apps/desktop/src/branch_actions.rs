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
        self.start_checkout(crate::ops::Kind::Checkout, name.clone(), waker, |root| {
            crate::branches::checkout(root, name, crate::waker())
        });
    }

    /// Creates a branch at `HEAD` and checks it out.
    pub fn new_branch(&mut self, name: String, waker: rune::Waker) {
        self.branch_menu_open = false;
        if name.trim().is_empty() {
            return;
        }
        self.start_checkout(crate::ops::Kind::Checkout, name.clone(), waker, |root| {
            crate::branches::create(root, name, crate::waker())
        });
    }

    /// Starts a checkout-shaped operation: the worker is built from the repository root, and the
    /// shell records the one it is running.
    fn start_checkout(
        &mut self,
        kind: crate::ops::Kind,
        name: String,
        _waker: rune::Waker,
        start: impl FnOnce(std::path::PathBuf) -> crate::branches::Shared,
    ) {
        let Some(root) = self.open.as_ref().map(|o| o.root.clone()) else {
            return;
        };
        if !self.ops.can_start(kind) {
            return;
        }
        let slot = crate::ops::Slot::Branch(start(root));
        self.ops = crate::ops::Ops::running(kind, slot);
        self.say(format!("{} {name}…", kind.running().trim_end_matches('…')));
    }

    /// Renames the checked-out branch, on the calling thread: it touches one ref.
    pub fn rename_branch(&mut self, to: String) {
        let Some(open) = &self.open else {
            return;
        };
        let from = self.current_branch();
        match open.repo.rename_branch(&from, &to) {
            Ok(()) => {
                self.say(format!("Renamed {from} to {to}"));
                self.refresh();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Deletes a local branch. `force` is git's `-D`: it drops unmerged commits.
    pub fn delete_branch(&mut self, name: String, force: bool) {
        let Some(open) = &self.open else {
            return;
        };
        if name == self.current_branch() {
            self.fail(String::from("Cannot delete the branch that is checked out"));
            return;
        }
        match open.repo.delete_branch(&name, force) {
            Ok(()) => {
                self.say(format!("Deleted {name}"));
                self.refresh();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }
}
