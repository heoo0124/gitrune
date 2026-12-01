// @author: yangtaiwei
//! Menus, dialogs and the credential prompt.
//!
//! These are `impl App` blocks; the state itself lives in `app`.

use rune::TextEdit;

use opencode_code_view::diff::DiffDocState;

use crate::app::{App, Tab};

impl App {
    /// Switches the sidebar's tab, reading the log the first time it is shown.
    ///
    /// The log is read lazily: a commit walk costs more than a `git status`, and most visits to
    /// this window never open it.
    pub fn show_tab(&mut self, tab: Tab) {
        self.tab = tab;
        if tab == Tab::Log && self.log_entries.is_empty() {
            self.reload_log();
        }
        if tab == Tab::Shelf {
            self.reload_shelves();
        }
        if tab == Tab::GitHub && self.gh.is_none() {
            self.reload_pull_requests();
            // With gh known to serve this project, the log can show the branch's checks.
            self.reload_branch_checks();
        }
    }

    pub fn toggle_history(&mut self) {
        self.history_open = !self.history_open;
    }

    /// Restores a message from the history, as picking one in IDEA's popup does.
    pub fn use_history(&mut self, index: usize) {
        if let Some(message) = self.history.get(index).cloned() {
            self.message = TextEdit::new(&message);
            self.history_open = false;
        }
    }

    pub fn open_menu(&mut self, point: rune::PointerPress) {
        self.menu = Some(point);
    }

    pub fn clear_menu(&mut self) {
        self.menu = None;
    }

    pub fn open_log_menu(&mut self, point: rune::PointerPress) {
        self.log_menu = Some(point);
    }

    pub fn clear_log_menu(&mut self) {
        self.log_menu = None;
    }

    /// Opens the name dialog for `purpose`, replacing any other.
    pub fn open_name_dialog(&mut self, purpose: crate::views::dialog::Purpose) {
        self.branch_menu_open = false;
        // A rename starts from the current name, so the field is not empty.
        let dialog = match purpose {
            crate::views::dialog::Purpose::RenameBranch => {
                let current = self.current_branch();
                crate::views::dialog::NameDialog::with_text(purpose, &current)
            }
            crate::views::dialog::Purpose::Reword => {
                // The message being edited, so a typo fix is an edit rather than a retype.
                let current = self.log_entries.get(self.log_selected).map(|e| e.message.clone()).unwrap_or_default();
                crate::views::dialog::NameDialog::with_text(purpose, &current)
            }
            crate::views::dialog::Purpose::RenameFile => {
                // A rename starts from the current name, so the user edits rather than retypes.
                let current =
                    self.tree_selected.as_deref().and_then(|rel| rel.rsplit('/').next()).unwrap_or("").to_string();
                crate::views::dialog::NameDialog::with_text(purpose, &current)
            }
            _ => crate::views::dialog::NameDialog::new(purpose),
        };
        self.name_dialog = Some(dialog);
        self.focused_dialog = false;
    }

    pub fn cancel_name_dialog(&mut self) {
        self.name_dialog = None;
        self.focused_dialog = false;
    }

    /// Runs the dialog's action with the typed name.
    ///
    /// A blank name is refused at the field rather than by git, so the reason is where the user
    /// is looking.
    pub fn accept_name_dialog(&mut self, waker: rune::Waker) {
        use crate::views::dialog::Purpose;
        let Some(dialog) = &self.name_dialog else {
            return;
        };
        let value = dialog.value();
        let purpose = dialog.purpose;
        if value.is_empty() {
            if let Some(d) = self.name_dialog.as_mut() {
                d.error = Some(String::from("Specify a name"));
            }
            return;
        }
        self.name_dialog = None;
        match purpose {
            Purpose::NewBranch => self.new_branch(value, waker),
            Purpose::NewTag => self.create_tag(value),
            Purpose::RenameBranch => self.rename_branch(value),
            Purpose::NewFile => self.new_file(&value),
            Purpose::NewFolder => self.new_folder(&value),
            Purpose::RenameFile => self.rename_tree_entry(&value),
            Purpose::NewWorktree => self.add_worktree(&value),
            Purpose::Reword => self.commit_reword(),
            Purpose::CompareWith => self.open_compare(value),
            Purpose::BrowseRevision => self.open_revision(value),
            Purpose::MoveChangelist => {
                // The dialog carries a name; the file records an id, so the name is resolved
                // against the lists that exist rather than turned into a new id.
                let wanted = value.trim().to_lowercase();
                let id = self
                    .changelists
                    .lists
                    .iter()
                    .find(|l| l.name.to_lowercase() == wanted)
                    .map(|l| l.id.clone());
                match (id, self.changes.get(self.selected).map(|c| c.rel.clone())) {
                    (Some(id), Some(rel)) => self.move_to_changelist(rel, id),
                    (None, _) => self.fail(format!("No changelist called {value}")),
                    (_, None) => self.fail(String::from("No changed file is focused")),
                }
            }
            Purpose::StashBranch => {
                // The stash the menu was opened on; the dialog only carries the branch name.
                let index = self.stash_focus.unwrap_or(0);
                self.run_stash_as(index, crate::stashes::Action::Branch, Some(value));
            }
        }
    }

    /// Moves a waiting credential question into the dialog. Called from `poll`.
    pub fn poll_credentials(&mut self) -> bool {
        if self.credential_prompt.is_some() {
            return false;
        }
        let Some(pending) = self.credentials.as_ref().and_then(|c| c.take()) else {
            return false;
        };
        self.credential_answer = TextEdit::new("");
        self.credential_prompt = Some(pending);
        true
    }

    /// Sends the typed answer back to `git`; `None` cancels the command.
    pub fn answer_credential(&mut self, submit: bool, remember: bool) {
        let Some(pending) = self.credential_prompt.take() else {
            return;
        };
        self.focused_credential = false;
        let value = std::mem::take(&mut self.credential_answer.text);
        let answer = submit.then(|| value.trim().to_string()).filter(|v| !v.is_empty());
        if let Some(prompter) = &self.credentials {
            prompter.answer(pending.id, answer, remember);
        }
    }

    /// Opens or closes the command palette, starting from an empty filter each time.
    pub fn toggle_palette(&mut self) {
        if self.palette.is_some() {
            self.close_palette();
        } else {
            self.palette = Some(crate::views::palette::State::new());
            self.focused_palette = false;
        }
    }

    pub fn close_palette(&mut self) {
        self.palette = None;
        self.focused_palette = false;
    }

    /// A new filter resets the highlight to the first row, so Return runs what is at the top.
    pub fn palette_filter_changed(&mut self) {
        if let Some(p) = &mut self.palette {
            p.selected = 0;
        }
    }

    /// The palette's row moves with the arrows.
    pub fn move_palette(&mut self, delta: isize) {
        let Some(p) = &self.palette else {
            return;
        };
        let count = crate::commands::search(&p.value()).len();
        if count == 0 {
            return;
        }
        let next = (p.selected as isize + delta).clamp(0, count as isize - 1) as usize;
        if let Some(p) = &mut self.palette {
            p.selected = next;
        }
    }

    /// Runs the highlighted command and closes the palette.
    pub fn run_palette_selected(&mut self, waker: rune::Waker) {
        let Some(p) = &self.palette else {
            return;
        };
        let matches = crate::commands::search(&p.value());
        let Some(command) = matches.get(p.selected).copied() else {
            return;
        };
        self.close_palette();
        self.run_command(command.id, waker);
    }

    /// Runs one command by id, from a row's press.
    pub fn run_palette_command(&mut self, id: crate::commands::Id, waker: rune::Waker) {
        self.close_palette();
        self.run_command(id, waker);
    }

    /// Records a completed operation: the panel's notice slot and the history.
    pub fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        // The centre keeps everything; whether it also shows in the status bar is what
        // Settings › Notifications › "Show balloons" decides. Off, the result is still recorded
        // and still in the status bar's own line — it just does not raise a banner.
        let balloons = self.settings.as_ref().is_none_or(|s| s.notifications.balloons);
        self.centre.info(text.clone());
        if balloons {
            self.notice = Some(text);
        }
        self.error = None;
    }

    /// Records a failure. It stays in the history even after the next success.
    pub fn fail(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.centre.error(text.clone());
        self.error = Some(text);
        self.notice = None;
    }

    /// Collects the background operation, applying what its kind means for the rest of the state.
    ///
    /// One entry point rather than one per operation: whichever finished, the shell re-reads what
    /// that operation could have changed.
    pub fn poll_ops(&mut self) -> bool {
        let Some(kind) = self.ops.kind() else {
            return false;
        };
        let Some(finished) = self.ops.poll() else {
            return false;
        };
        match finished {
            crate::ops::Finished::Done(text) => self.say(text),
            // A blame read carries the lines themselves; there is nothing to say about them, and
            // the view draws them once they are here.
            crate::ops::Finished::Lines(lines) => {
                self.blame_lines = lines;
                return true;
            }
            crate::ops::Finished::BranchChecks(checks) => {
                self.branch_checks = checks;
                return true;
            }
            crate::ops::Finished::Revision(entries) => {
                self.revision_entries = entries;
                return true;
            }
            crate::ops::Finished::Compared(comparison) => {
                self.comparison = Some(*comparison);
                self.compare_selected = 0;
                self.say(String::from("Compared"));
                return true;
            }
            crate::ops::Finished::Failed(e) => self.fail(e),
        }
        // Every operation here touches either the working tree or HEAD, so everything that reads
        // them is stale: the change list, the tree, the branches, the shelves and the log.
        match kind {
            crate::ops::Kind::Push
            | crate::ops::Kind::Pull
            | crate::ops::Kind::Fetch
            | crate::ops::Kind::Checkout
            | crate::ops::Kind::Merge
            | crate::ops::Kind::History => {
                self.refresh();
                self.load_tree();
                self.reload_log();
                self.reload_shelves();
                // Aborting or continuing changes what git is in the middle of, which is what the
                // banner reads.
                self.read_in_progress();
            }
            // A blame read changes nothing, so nothing is stale after it.
            crate::ops::Kind::Blame => {}
            // Shelving only moves working-tree changes onto the shelf and back.
            crate::ops::Kind::Shelve => {
                self.refresh();
                self.load_tree();
                self.reload_shelves();
            }
        }
        true
    }

    /// Records the open repository as trusted and re-reads what the restriction was hiding.
    pub fn trust_project(&mut self, trusted: bool) {
        let (Some(store), Some(open)) = (&self.trust_store, &self.open) else {
            return;
        };
        let root = open.root.clone();
        let decision = if trusted { crate::trust::Trust::Trusted } else { crate::trust::Trust::Restricted };
        match store.set(&root, decision) {
            Ok(trust) => {
                self.trust = trust;
                self.say(format!("This project is now {}", trust.label()));
                self.refresh();
            }
            Err(e) => self.fail(e),
        }
    }

    /// Whether an operation may run on the open repository.
    pub fn may(&self, op: crate::trust::Op) -> bool {
        self.trust.allows(op)
    }

    pub fn close_welcome(&mut self) {
        self.welcome = false;
    }

    /// Opens a recent project. The shell re-discovers the repository rather than trusting the
    /// remembered path, which may have moved or stopped being a repository.
    pub fn open_recent(&mut self, path: String) {
        let root = std::path::PathBuf::from(&path);
        match crate::git::Open::discover(&root) {
            Some(open) => {
                self.open = Some(open);
                self.welcome = false;
                self.selected = 0;
                self.selection.clear();
                self.refresh();
                self.load_tree();
                self.reload_log();
                self.read_trust();
                self.say(format!("Opened {path}"));
            }
            None => self.fail(format!("{path} is not a git repository")),
        }
    }

    /// Reads the trust decision for the open repository.
    pub fn read_trust(&mut self) {
        let (Some(store), Some(open)) = (&self.trust_store, &self.open) else {
            return;
        };
        self.trust = store.get(&open.root);
    }

    /// Reads the current branch's pull request checks, when `gh` can serve the project.
    ///
    /// It runs only when the GitHub window has been opened at least once: a log must not shell
    /// out to `gh` for every repository, and a project with no GitHub remote must not pay for a
    /// check it cannot use.
    pub fn reload_branch_checks(&mut self) {
        let Some(crate::github::Ready::Available { .. }) = &self.gh else {
            return;
        };
        let Some(open) = &self.open else {
            return;
        };
        let branch = self.current_branch();
        if branch.is_empty() || !self.ops.is_idle() {
            return;
        }
        let slot = crate::ops::Slot::BranchChecks(crate::github::start_branch_checks(
            open.root.clone(),
            branch,
            crate::waker(),
        ));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Push, slot);
    }

    /// Reads whether `gh` can serve this project, and the list behind the current filter.
    pub fn reload_pull_requests(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        let root = open.root.clone();
        self.gh = Some(crate::github::ready(&root));
        if !matches!(self.gh, Some(crate::github::Ready::Available { .. })) {
            self.pull_requests.clear();
            return;
        }
        match crate::github::list(&root, self.pr_filter) {
            Ok(rows) => {
                self.pull_requests = rows;
                self.pr_error = None;
            }
            Err(e) => {
                self.pull_requests.clear();
                self.pr_error = Some(e);
            }
        }
    }

    pub fn set_pr_filter(&mut self, filter: crate::github::Filter) {
        self.pr_filter = filter;
        self.reload_pull_requests();
    }

    /// Focuses a pull request and reads its details.
    pub fn select_pr(&mut self, number: u32) {
        let Some(open) = &self.open else {
            return;
        };
        let root = open.root.clone();
        self.pr_selected = Some(number);
        self.pr_details = None;
        self.pr_details_error = None;
        match crate::github::details(&root, number) {
            Ok(details) => self.pr_details = Some(details),
            Err(e) => self.pr_details_error = Some(e),
        }
    }

    pub fn close_pr(&mut self) {
        self.pr_selected = None;
        self.pr_details = None;
        self.pr_details_error = None;
    }

    /// Reads the focused pull request's diff and shows it in the pane.
    pub fn open_pr_diff(&mut self) {
        let (Some(open), Some(details), Some(number)) = (&self.open, &self.pr_details, self.pr_selected) else {
            return;
        };
        let Some(crate::github::Ready::Available { repo, .. }) = &self.gh else {
            return;
        };
        let root = open.root.clone();
        let (repo, head, base, base_ref) =
            (repo.clone(), details.head_oid.clone(), details.base_oid.clone(), details.base_ref.clone());
        match crate::github::diff(&root, number, &head, &base, &base_ref, &repo) {
            Ok(patch) => {
                // The patch already carries each file's own header (`diff --git a/… b/…`), so it
                // goes through the multi-file parser rather than being wrapped in one entry.
                let files = rune_kit::diff::parse(&patch);
                let mut doc = DiffDocState::new(files);
                // A review reads the lines, so the hunks start expanded: collapsed, the rows are
                // one fold marker per file and a line comment has nowhere to anchor.
                doc.set_expand_mode(opencode_code_view::fold::ExpandMode::Expand);
                self.pr_diff = doc;
                self.pr_diff_open = true;
                self.pr_error = None;
                // The diff draws the comments already on the pull request, so they are read
                // when it opens rather than on the first press.
                self.reload_line_comments();
            }
            Err(e) => self.pr_error = Some(e),
        }
    }

    pub fn close_pr_diff(&mut self) {
        self.pr_diff_open = false;
    }

    /// Opens the review dialog for the focused pull request.
    pub fn open_review(&mut self) {
        let (Some(details), Some(number)) = (&self.pr_details, self.pr_selected) else {
            return;
        };
        let title = details.title.clone();
        self.review = Some(crate::views::review::State::new(number, title));
        self.focused_review = false;
    }

    pub fn close_review(&mut self) {
        self.review = None;
        self.focused_review = false;
    }

    /// Submits the dialog's review. A refusal lands under the field, where the words are.
    pub fn submit_review(&mut self, kind: crate::github::ReviewKind) {
        let Some(state) = &self.review else {
            return;
        };
        let Some(open) = &self.open else {
            return;
        };
        let (number, body) = (state.number, state.text());
        if body.is_empty() && !kind.allows_empty() {
            if let Some(r) = self.review.as_mut() {
                r.error = Some(String::from("Write a review comment first"));
            }
            return;
        }
        match crate::github::review(&open.root, number, kind, &body) {
            Ok(()) => {
                let number = number;
                self.close_review();
                self.say(format!("{} on #{number}", kind.label()));
                // The review changes the merge box, so what was read is stale.
                self.select_pr(number);
            }
            Err(e) => {
                if let Some(r) = self.review.as_mut() {
                    r.error = Some(e);
                }
            }
        }
    }

    /// Reads the focused pull request's line comments, for the diff to draw.
    pub fn reload_line_comments(&mut self) {
        let (Some(open), Some(number)) = (&self.open, self.pr_selected) else {
            return;
        };
        let root = open.root.clone();
        match crate::github::line_comments(&root, number) {
            Ok(rows) => self.pr_line_comments = rows,
            Err(e) => self.pr_error = Some(e),
        }
    }

    /// Opens the comment box on one diff line.
    pub fn start_comment(&mut self, path: String, line: u32, side: String) {
        self.comment_target = Some((path, line, side));
        self.comment_text = rune::TextEdit::new("");
    }

    pub fn cancel_comment(&mut self) {
        self.comment_target = None;
    }

    /// Posts the comment box's text to the line it is anchored to.
    pub fn post_comment(&mut self) {
        let (Some((path, line, side)), Some(number)) = (self.comment_target.clone(), self.pr_selected) else {
            return;
        };
        let (Some(open), Some(details)) = (&self.open, &self.pr_details) else {
            return;
        };
        let body = self.comment_text.text.trim().to_string();
        if body.is_empty() {
            self.pr_error = Some(String::from("The comment is empty"));
            return;
        }
        let (root, commit) = (open.root.clone(), details.head_oid.clone());
        match crate::github::add_line_comment(&root, number, &path, line, &side, &commit, &body) {
            Ok(()) => {
                self.comment_target = None;
                self.comment_text = rune::TextEdit::new("");
                self.say(format!("Commented on {path}:{line}"));
                self.reload_line_comments();
            }
            Err(e) => self.pr_error = Some(e),
        }
    }

    /// Opens the new-pull-request dialog with the base branch filled in.
    pub fn open_new_pr(&mut self) {
        // The base is the remote's default when the tool window knows it, else the current
        // branch's own base, else "main": the first guess is usually right.
        let base = self
            .pr_details
            .as_ref()
            .map(|d| d.base_ref.clone())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| String::from("main"));
        self.new_pr_fields = crate::views::new_pr::Buffers { base: rune::TextEdit::new(&base), ..Default::default() };
        self.new_pr = Some(crate::new_pr::Draft::new(base));
        self.focused_new_pr = false;
    }

    pub fn close_new_pr(&mut self) {
        self.new_pr = None;
        self.focused_new_pr = false;
    }

    /// Copies the dialog's fields into the draft it will hand to `gh`.
    ///
    /// The fields edit `TextEdit` buffers and the draft is what `gh` is given; they are separate
    /// so a press can read one consistent snapshot, and this is the one place they meet.
    fn sync_new_pr_fields(&mut self) {
        let (title, body, base) = (
            self.new_pr_fields.title.text.trim().to_string(),
            self.new_pr_fields.body.text.clone(),
            self.new_pr_fields.base.text.trim().to_string(),
        );
        if let Some(draft) = self.new_pr.as_mut() {
            draft.title = title;
            draft.body = body;
            draft.base = base;
        }
    }

    /// Starts creating the pull request, or reports what the dialog is missing.
    pub fn submit_new_pr(&mut self) {
        self.sync_new_pr_fields();
        let Some(draft) = &self.new_pr else {
            return;
        };
        if let Some(problem) = draft.problems() {
            if let Some(d) = self.new_pr.as_mut() {
                d.error = Some(problem);
            }
            return;
        }
        let Some(open) = &self.open else {
            return;
        };
        if self.new_pr_op.is_some() {
            return;
        }
        let root = open.root.clone();
        let request = crate::new_pr::DraftRequest::from(draft);
        self.new_pr_op = Some(crate::new_pr::start(root, request, crate::waker()));
    }

    /// Collects a finished creation. Called from `poll`.
    pub fn poll_new_pr(&mut self) -> bool {
        let Some(shared) = &self.new_pr_op else {
            return false;
        };
        let state = shared.lock().unwrap_or_else(|p| p.into_inner());
        match &*state {
            crate::new_pr::State::Running => false,
            crate::new_pr::State::Done(url) => {
                let url = url.clone();
                drop(state);
                self.new_pr_op = None;
                self.close_new_pr();
                self.say(if url.is_empty() { String::from("Pull request created") } else { format!("Created {url}") });
                // The list is what the shell shows next, so it is re-read.
                self.gh = None;
                self.reload_pull_requests();
                true
            }
            crate::new_pr::State::Failed(e) => {
                let e = e.clone();
                drop(state);
                self.new_pr_op = None;
                if let Some(d) = self.new_pr.as_mut() {
                    d.error = Some(e);
                }
                true
            }
        }
    }

    /// Moves the tool window to `side` and remembers it.
    pub fn dock_tool(&mut self, side: crate::dock::Side) {
        self.dock.tool = side;
        self.save_dock();
    }

    /// Moves the project tree to `side` and remembers it.
    pub fn dock_tree(&mut self, side: crate::dock::Side) {
        self.dock.tree = side;
        self.save_dock();
    }

    fn save_dock(&mut self) {
        if let Some(store) = &self.dock_store
            && let Err(e) = store.set(self.dock)
        {
            self.fail(e);
        }
        self.say(format!("Tree {}, tool window {}", self.dock.tree.label(), self.dock.tool.label()));
    }

    /// Reads whether git is in the middle of something, which the banner shows.
    ///
    /// `ide-vcs` has had `operation` all along and nothing called it, so a conflicted merge was a
    /// state the window never named.
    pub fn read_in_progress(&mut self) {
        self.in_progress = self
            .open
            .as_ref()
            .and_then(|open| open.repo.operation().ok().flatten())
            .and_then(|name| crate::in_progress::Kind::from_git(&name));
    }

    /// Aborts the operation in progress, or continues it, or skips to its next step.
    pub fn run_in_progress(&mut self, what: crate::in_progress::Action) {
        let Some(open) = &self.open else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::Merge) {
            return;
        }
        let slot = crate::ops::Slot::InProgress(crate::in_progress::run(open.root.clone(), what, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Merge, slot);
        self.say(format!("{}…", what.label()));
    }

    /// Checks the focused pull request out, which moves the working tree onto its branch.
    pub fn checkout_pull_request(&mut self) {
        let (Some(open), Some(number)) = (&self.open, self.pr_selected) else {
            return;
        };
        if !self.may(crate::trust::Op::Write) {
            self.fail(String::from("Trust this project before checking out: a checkout runs hooks"));
            return;
        }
        if !self.ops.can_start(crate::ops::Kind::Checkout) {
            return;
        }
        let slot = crate::ops::Slot::Checkout(crate::github::checkout(open.root.clone(), number, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Checkout, slot);
        self.say(format!("Checking out #{number}…"));
    }
}
