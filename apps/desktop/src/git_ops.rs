// @author: yangtaiwei
//! Operations that write the repository or touch the network.
//!
//! These are `impl App` blocks; the state itself lives in `app`.

use rune::TextEdit;

use crate::app::App;

impl App {
    /// Runs the commit: stages the included files, commits, then refreshes.
    pub fn commit(&mut self) -> bool {
        if self.busy {
            return false;
        }
        let message = self.message_string();
        if message.trim().is_empty() && !self.amend {
            self.fail(String::from("Specify commit message"));
            return false;
        }
        let problems = self.rules.problems(&message);
        if !problems.is_empty() {
            self.fail(problems.join("; "));
            return false;
        }
        if self.open.is_none() {
            self.fail(String::from("no repository"));
            return false;
        }
        let included_count = self.included_count();
        if included_count == 0 && !self.amend {
            self.fail(String::from("Select at least one file to commit"));
            return false;
        }
        self.busy = true;
        self.error = None;
        // `ide-vcs` shells out to `git` synchronously; the commit is quick enough that the
        // window does not freeze in practice, and a worker thread would need the state shared.
        // Resolved after `busy` is set so the borrow of `self.changes` does not overlap it.
        let open = self.open.as_ref().expect("checked above");
        let selected = self.included();
        match open.commit(&selected, &message, self.amend) {
            Ok(id) => {
                if let Some(open) = &self.open {
                    crate::history::remember(&open.root, &message);
                    self.history = crate::history::load(&open.root);
                }
                self.say(format!("Committed {}", id.chars().take(7).collect::<String>()));
                self.message = TextEdit::new("");
                self.amend = false;
                self.busy = false;
                self.refresh();
                true
            }
            Err(e) => {
                self.fail(e);
                self.busy = false;
                false
            }
        }
    }

    /// Commit and then push: the panel's second button.
    ///
    /// The commit runs here because it is quick and its errors belong at the message field; the
    /// push goes to a worker because it talks to the network.
    pub fn commit_and_push(&mut self, waker: rune::Waker) {
        if !self.commit() {
            return;
        }
        self.start_network(crate::push::Action::Push, waker);
    }

    /// Pushes the current branch without committing: IDEA's Push action.
    pub fn push_only(&mut self, waker: rune::Waker) {
        self.start_network(crate::push::Action::Push, waker);
    }

    /// Update Project: pulls the upstream, keeping local changes.
    pub fn pull(&mut self, waker: rune::Waker) {
        self.start_network(crate::push::Action::Pull, waker);
    }

    /// Fetch every remote without touching the working tree.
    pub fn fetch(&mut self, waker: rune::Waker) {
        self.start_network(crate::push::Action::Fetch, waker);
    }

    fn start_network(&mut self, action: crate::push::Action, waker: rune::Waker) {
        let kind = match action {
            crate::push::Action::Push => crate::ops::Kind::Push,
            crate::push::Action::Pull => crate::ops::Kind::Pull,
            crate::push::Action::Fetch => crate::ops::Kind::Fetch,
        };
        let Some(root) = self.open.as_ref().map(|o| o.root.clone()) else {
            return;
        };
        if !self.ops.can_start(kind) {
            return;
        }
        let slot = crate::ops::Slot::Network(crate::push::start(root, action, waker));
        self.ops = crate::ops::Ops::running(kind, slot);
        self.say(String::from(kind.running()));
    }

    pub fn is_pushing(&self) -> bool {
        self.ops.kind().is_some()
    }

    /// Rollback: discards the working-tree changes of the selected rows.
    ///
    /// `ide-vcs` restores tracked files from the index and deletes untracked ones; the caller
    /// confirms first, as IDEA does before throwing work away.
    pub fn rollback(&mut self) {
        let rows = self.selected_rows();
        if rows.is_empty() {
            return;
        }
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let paths: Vec<std::path::PathBuf> =
            rows.iter().filter_map(|&i| self.changes.get(i)).map(|c| c.path.clone()).collect();
        match open.repo.discard(&paths) {
            Ok(()) => {
                let n = paths.len();
                self.say(format!("Rolled back {n} file{}", if n == 1 { "" } else { "s" }));
                self.refresh();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Stages the picked rows, as IDEA's "Add to VCS"/stage does.
    ///
    /// A row already staged and edited again has both sides; staging it again moves the
    /// working-tree part into the index.
    pub fn stage_selected(&mut self) {
        self.apply_to_selected("Staged", |repo, paths| repo.stage(paths));
    }

    /// Unstages the picked rows: the index goes back to HEAD, the working tree is untouched.
    pub fn unstage_selected(&mut self) {
        self.apply_to_selected("Unstaged", |repo, paths| repo.unstage(paths));
    }

    fn apply_to_selected(
        &mut self,
        verb: &str,
        f: impl Fn(&ide_vcs::Repo, &[std::path::PathBuf]) -> ide_core::IdeResult<()>,
    ) {
        let rows = self.selected_rows();
        if rows.is_empty() {
            return;
        }
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let paths: Vec<std::path::PathBuf> =
            rows.iter().filter_map(|&i| self.changes.get(i)).map(|c| c.path.clone()).collect();
        match f(&open.repo, &paths) {
            Ok(()) => {
                let n = paths.len();
                self.say(format!("{verb} {n} file{}", if n == 1 { "" } else { "s" }));
                self.refresh();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Runs a history operation on the focused commit, on a worker thread.
    pub fn run_history_op(&mut self, op: crate::history_ops::Operation, waker: rune::Waker) {
        let (Some(root), Some(id)) =
            (self.open.as_ref().map(|o| o.root.clone()), self.log_entries.get(self.log_selected).map(|e| e.id.clone()))
        else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::History) {
            return;
        }
        let slot = crate::ops::Slot::History(crate::history_ops::start(root, op, id, waker));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::History, slot);
        self.say(format!("{}…", op.label().trim_end_matches('…')));
    }

    /// Saves the picked files to a shelf, then reverts them from the working tree.
    pub fn shelve_selected(&mut self, waker: rune::Waker) {
        let Some(root) = self.open.as_ref().map(|o| o.root.clone()) else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::Shelve) {
            return;
        }
        let rows = self.selected_rows();
        let paths: Vec<std::path::PathBuf> =
            rows.iter().filter_map(|&i| self.changes.get(i)).map(|c| c.path.clone()).collect();
        if paths.is_empty() {
            return;
        }
        let branch = self.current_branch();
        let slot = crate::ops::Slot::Shelf(crate::shelf::shelve(root, branch, paths, waker));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Shelve, slot);
        self.say(String::from(crate::ops::Kind::Shelve.running()));
    }

    pub fn unshelve(&mut self, index: usize, remove: bool, waker: rune::Waker) {
        let (Some(root), Some(id)) =
            (self.open.as_ref().map(|o| o.root.clone()), self.shelves.get(index).map(|e| e.id.clone()))
        else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::Shelve) {
            return;
        }
        let slot = crate::ops::Slot::Shelf(crate::shelf::unshelve(root, id, remove, waker));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Shelve, slot);
        self.say(String::from(crate::ops::Kind::Shelve.running()));
    }

    pub fn delete_shelf(&mut self, index: usize, waker: rune::Waker) {
        if !self.ops.can_start(crate::ops::Kind::Shelve) {
            return;
        }
        let (Some(root), Some(id)) =
            (self.open.as_ref().map(|o| o.root.clone()), self.shelves.get(index).map(|e| e.id.clone()))
        else {
            return;
        };
        let slot = crate::ops::Slot::Shelf(crate::shelf::delete(root, id, waker));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Shelve, slot);
        self.say(String::from(crate::ops::Kind::Shelve.running()));
    }

    pub fn reload_shelves(&mut self) {
        self.shelves = self.open.as_ref().map_or_else(Vec::new, |o| crate::shelf::read(&o.root));
    }

    /// Merges a branch into the checked-out one, on a worker.
    pub fn merge_branch(&mut self, name: String, waker: rune::Waker) {
        self.branch_menu_open = false;
        let Some(root) = self.open.as_ref().map(|o| o.root.clone()) else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::Merge) {
            return;
        }
        let slot = crate::ops::Slot::Merge(crate::merge::merge(root, name.clone(), waker));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Merge, slot);
        self.say(format!("Merging {name}…"));
    }

    /// Takes one side of a conflicted file and stages it.
    pub fn accept_conflict(&mut self, rel: &str, side: crate::merge::Side) {
        let Some(open) = &self.open else {
            return;
        };
        match crate::merge::accept(&open.root, rel, side) {
            Ok(message) => {
                self.say(message);
                self.refresh();
            }
            Err(e) => self.fail(e),
        }
    }

    pub fn message_string(&self) -> String {
        self.message.text.clone()
    }
}
