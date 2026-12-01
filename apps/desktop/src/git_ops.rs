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
            self.error = Some(String::from("Specify commit message"));
            return false;
        }
        let problems = self.rules.problems(&message);
        if !problems.is_empty() {
            self.error = Some(problems.join("; "));
            return false;
        }
        if self.open.is_none() {
            self.error = Some(String::from("no repository"));
            return false;
        }
        let included_count = self.included_count();
        if included_count == 0 && !self.amend {
            self.error = Some(String::from("Select at least one file to commit"));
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
                self.notice = Some(format!("Committed {}", id.chars().take(7).collect::<String>()));
                self.message = TextEdit::new("");
                self.amend = false;
                self.busy = false;
                self.refresh();
                true
            }
            Err(e) => {
                self.error = Some(e);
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
        if self.push.is_some() {
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        self.push = Some(crate::push::start(open.root.clone(), action, waker));
        self.error = None;
        self.notice = Some(String::from("Pushing…"));
    }

    /// Collects the worker's outcome. Called from `poll`; true when the panel has to redraw.
    pub fn poll_push(&mut self) -> bool {
        let Some(shared) = &self.push else {
            return false;
        };
        let state = shared.lock().unwrap_or_else(|p| p.into_inner());
        match &*state {
            crate::push::State::Running => false,
            crate::push::State::Done(summary) => {
                let summary = summary.clone();
                drop(state);
                self.notice = Some(summary);
                self.error = None;
                self.push = None;
                self.refresh();
                true
            }
            crate::push::State::Failed(e) => {
                let e = e.clone();
                drop(state);
                self.error = Some(e);
                self.notice = None;
                self.push = None;
                true
            }
        }
    }

    pub fn is_pushing(&self) -> bool {
        self.push.is_some()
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
                self.notice = Some(format!("Rolled back {n} file{}", if n == 1 { "" } else { "s" }));
                self.error = None;
                self.refresh();
            }
            Err(e) => self.error = Some(e.to_string()),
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
                self.notice = Some(format!("{verb} {n} file{}", if n == 1 { "" } else { "s" }));
                self.error = None;
                self.refresh();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Runs a history operation on the focused commit, on a worker thread.
    pub fn run_history_op(&mut self, op: crate::history_ops::Operation, waker: rune::Waker) {
        if self.history_op.is_some() {
            return;
        }
        let (Some(open), Some(entry)) = (&self.open, self.log_entries.get(self.log_selected)) else {
            return;
        };
        let (root, id) = (open.root.clone(), entry.id.clone());
        self.history_op = Some(crate::history_ops::start(root, op, id, waker));
        self.error = None;
        self.notice = Some(format!("{}…", op.label().trim_end_matches('…')));
    }

    /// Collects a finished history operation. Called from `poll`.
    pub fn poll_history_op(&mut self) -> bool {
        let Some(shared) = &self.history_op else {
            return false;
        };
        let state = shared.lock().unwrap_or_else(|p| p.into_inner());
        match &*state {
            crate::history_ops::State::Running => false,
            crate::history_ops::State::Done(summary) => {
                let summary = summary.clone();
                drop(state);
                self.notice = Some(summary);
                self.error = None;
                self.history_op = None;
                // A history operation moves HEAD, so both the change list and the log are stale.
                self.refresh();
                self.reload_log();
                true
            }
            crate::history_ops::State::Failed(e) => {
                let e = e.clone();
                drop(state);
                self.error = Some(e);
                self.notice = None;
                self.history_op = None;
                true
            }
        }
    }

    /// Saves the picked files to a shelf, then reverts them from the working tree.
    pub fn shelve_selected(&mut self, waker: rune::Waker) {
        if self.shelf_op.is_some() {
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        let rows = self.selected_rows();
        let paths: Vec<std::path::PathBuf> =
            rows.iter().filter_map(|&i| self.changes.get(i)).map(|c| c.path.clone()).collect();
        if paths.is_empty() {
            return;
        }
        let (root, branch) = (open.root.clone(), self.current_branch());
        self.shelf_op = Some(crate::shelf::shelve(root, branch, paths, waker));
        self.notice = Some(String::from("Shelving…"));
        self.error = None;
    }

    pub fn unshelve(&mut self, index: usize, remove: bool, waker: rune::Waker) {
        if self.shelf_op.is_some() {
            return;
        }
        let (Some(open), Some(entry)) = (&self.open, self.shelves.get(index)) else {
            return;
        };
        let (root, id) = (open.root.clone(), entry.id.clone());
        self.shelf_op = Some(crate::shelf::unshelve(root, id, remove, waker));
        self.notice = Some(String::from("Unshelving…"));
        self.error = None;
    }

    pub fn delete_shelf(&mut self, index: usize, waker: rune::Waker) {
        if self.shelf_op.is_some() {
            return;
        }
        let (Some(open), Some(entry)) = (&self.open, self.shelves.get(index)) else {
            return;
        };
        let (root, id) = (open.root.clone(), entry.id.clone());
        self.shelf_op = Some(crate::shelf::delete(root, id, waker));
        self.error = None;
    }

    /// Collects a finished shelf operation. Called from `poll`.
    pub fn poll_shelf_op(&mut self) -> bool {
        let Some(shared) = &self.shelf_op else {
            return false;
        };
        let state = shared.lock().unwrap_or_else(|p| p.into_inner());
        match &*state {
            crate::shelf::State::Running => false,
            crate::shelf::State::Done(message) => {
                let message = message.clone();
                drop(state);
                self.notice = Some(message);
                self.error = None;
                self.shelf_op = None;
                self.refresh();
                self.reload_shelves();
                true
            }
            crate::shelf::State::Failed(e) => {
                let e = e.clone();
                drop(state);
                self.error = Some(e);
                self.notice = None;
                self.shelf_op = None;
                true
            }
        }
    }

    pub fn reload_shelves(&mut self) {
        self.shelves = self.open.as_ref().map_or_else(Vec::new, |o| crate::shelf::read(&o.root));
    }

    /// Merges a branch into the checked-out one, on a worker.
    pub fn merge_branch(&mut self, name: String, waker: rune::Waker) {
        self.branch_menu_open = false;
        if self.merge.is_some() {
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        self.merge = Some(crate::merge::merge(open.root.clone(), name.clone(), waker));
        self.notice = Some(format!("Merging {name}…"));
        self.error = None;
    }

    /// Collects a finished merge. Called from `poll`.
    pub fn poll_merge(&mut self) -> bool {
        let Some(shared) = &self.merge else {
            return false;
        };
        let state = shared.lock().unwrap_or_else(|p| p.into_inner());
        match &*state {
            crate::merge::State::Running => false,
            crate::merge::State::Done(message) | crate::merge::State::Failed(message) => {
                let message = message.clone();
                drop(state);
                self.notice = Some(message);
                self.error = None;
                self.merge = None;
                self.refresh();
                self.reload_log();
                true
            }
        }
    }

    /// Takes one side of a conflicted file and stages it.
    pub fn accept_conflict(&mut self, rel: &str, side: crate::merge::Side) {
        let Some(open) = &self.open else {
            return;
        };
        match crate::merge::accept(&open.root, rel, side) {
            Ok(message) => {
                self.notice = Some(message);
                self.error = None;
                self.refresh();
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn message_string(&self) -> String {
        self.message.text.clone()
    }
}
