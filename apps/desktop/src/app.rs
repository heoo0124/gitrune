// @author: yangtaiwei
//! The shell's state and the actions the views call.

use std::path::Path;

use opencode_code_view::data::parse_diff_entry;
use opencode_code_view::diff::DiffDocState;
use rune::TextEdit;
use rune_kit::diff::DiffMode;

use crate::git::{Change, MessageRules, Open};

/// Which tool window the sidebar shows, as IDEA's Git tool window has tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    LocalChanges,
    Log,
    Shelf,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::LocalChanges, Tab::Log, Tab::Shelf];

    pub fn label(self) -> &'static str {
        match self {
            Tab::LocalChanges => "Local Changes",
            Tab::Log => "Log",
            Tab::Shelf => "Shelf",
        }
    }
}

pub struct App {
    pub open: Option<Open>,
    /// The sidebar's tab.
    pub tab: Tab,
    /// The Log tab's commits, newest first, with their graph rows.
    pub log_entries: Vec<crate::log::Entry>,
    /// The focused commit in the Log tab.
    pub log_selected: usize,
    /// When set, the log lists only the commits that touched this repository-relative path.
    pub log_path: Option<String>,
    /// The focused commit's changes, read when the selection moves.
    pub log_details: Option<crate::log::Details>,
    /// Why the details could not be read.
    pub log_details_error: Option<String>,
    /// What the details pane reads when no commit is loaded. `DiffViewer` wants a reference, so
    /// this keeps the empty case a real document rather than an `Option`.
    pub log_empty_diff: DiffDocState,
    /// Why the log could not be read, shown in place of the table.
    pub log_error: Option<String>,
    pub changes: Vec<Change>,
    /// One parsed diff per change, in the same order.
    pub diffs: Vec<DiffDocState>,
    /// The HEAD↔index diff of the same changes, for the `Staged Changes` rows. Built in lockstep
    /// with `changes`, so `staged_diffs[i]` always exists — empty when nothing is staged.
    pub staged_diffs: Vec<DiffDocState>,
    /// The focused row: the one the diff pane shows and the keyboard moves.
    pub selected: usize,
    /// Every row the user picked. Always contains `selected`; ⇧ extends a range, ⌘ toggles.
    pub selection: std::collections::BTreeSet<usize>,
    /// Where a ⇧-click's range starts: the last row clicked without a modifier.
    pub anchor: usize,
    /// Headings the user folded: groups and, with Group by Directory, folders.
    pub folded: crate::groups::Folded,
    /// The change list's View Options.
    pub options: crate::groups::Options,
    /// Show diffs side by side rather than in one column.
    pub diff_split: bool,
    /// Wrap long diff lines to the pane rather than scrolling sideways.
    pub diff_wrap: bool,
    /// Whether the View Options menu is showing.
    pub view_menu_open: bool,
    /// Which side of the index the diff pane shows. `Some(true)` when the focused row is a
    /// `Staged Changes` row, `Some(false)` for `Unstaged Changes`, `None` for the combined view.
    pub diff_side: Option<bool>,
    /// Messages committed from this repository, newest first.
    pub history: Vec<String>,
    /// Whether the history list is open under the message field.
    pub history_open: bool,
    /// Where the change list's context menu opened, in window points.
    pub menu: crate::views::menu::Point,
    /// Where the Log's context menu opened, in window points.
    pub log_menu: crate::views::menu::Point,
    /// The running history operation, read by `poll` until it finishes.
    pub history_op: Option<crate::history_ops::Shared>,
    /// The repository's local branches, for the picker.
    pub branches: Vec<crate::branches::Entry>,
    /// Whether the branch picker is showing.
    pub branch_menu_open: bool,
    /// The running checkout, read by `poll` until it finishes.
    pub checkout: Option<crate::branches::Shared>,
    /// The running merge, read by `poll` until it finishes.
    pub merge: Option<crate::merge::Shared>,
    /// Whether a merge is in progress in the repository, so the panel offers Commit to finish it.
    pub merging: bool,
    /// The project's shelves, newest first.
    pub shelves: Vec<crate::shelf::Entry>,
    /// The name dialog, when one is open.
    pub name_dialog: Option<crate::views::dialog::NameDialog>,
    /// The askpass server, once `setup` has started it.
    pub credentials: Option<crate::credentials::Prompter>,
    /// The credential question git is waiting on, mirrored from the server so `poll` can open
    /// a dialog for it.
    pub credential_prompt: Option<crate::credentials::Pending>,
    /// The credential dialog's text.
    pub credential_answer: TextEdit,
    /// Whether the open credential prompt's field has taken the caret.
    pub focused_credential: bool,
    /// Whether the open dialog's field has been focused; asked once per opening.
    pub focused_dialog: bool,
    /// The running shelf operation, read by `poll` until it finishes.
    pub shelf_op: Option<crate::shelf::Shared>,
    /// The running push, read by `poll` until it finishes.
    pub push: Option<crate::push::Shared>,
    pub message: TextEdit,
    pub amend: bool,
    /// Set while a commit runs, so the button cannot be pressed twice.
    pub busy: bool,
    /// A failed commit's error, shown under the message field.
    pub error: Option<String>,
    /// A commit that went through, shown until the next edit.
    pub notice: Option<String>,
    pub rules: MessageRules,
    /// Whether the message field has taken focus; asking stops once it has.
    pub focused_message: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            open: None,
            tab: Tab::LocalChanges,
            log_entries: Vec::new(),
            log_selected: 0,
            log_path: None,
            log_details: None,
            log_details_error: None,
            log_empty_diff: DiffDocState::new(Vec::new()),
            log_error: None,
            changes: Vec::new(),
            diffs: Vec::new(),
            staged_diffs: Vec::new(),
            selected: 0,
            selection: std::collections::BTreeSet::new(),
            anchor: 0,
            folded: crate::groups::default_folded(),
            options: crate::groups::Options::default(),
            diff_split: false,
            diff_wrap: true,
            view_menu_open: false,
            diff_side: None,
            history: Vec::new(),
            history_open: false,
            menu: None,
            log_menu: None,
            history_op: None,
            branches: Vec::new(),
            branch_menu_open: false,
            checkout: None,
            merge: None,
            merging: false,
            shelves: Vec::new(),
            name_dialog: None,
            credentials: None,
            credential_prompt: None,
            credential_answer: TextEdit::new(""),
            focused_credential: false,
            focused_dialog: false,
            shelf_op: None,
            push: None,
            message: TextEdit::new(""),
            amend: false,
            busy: false,
            error: None,
            notice: None,
            rules: MessageRules::default(),
            focused_message: false,
        }
    }
}

impl App {
    pub fn open_repository(path: &Path) -> Self {
        let mut app = App { open: Open::discover(path), ..App::default() };
        if let Some(open) = &app.open {
            app.history = crate::history::load(&open.root);
        }
        app.refresh();
        app
    }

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
    }

    pub fn reload_shelves(&mut self) {
        self.shelves = self.open.as_ref().map_or_else(Vec::new, |o| crate::shelf::read(&o.root));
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

    pub fn reload_log(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        match crate::log::read_filtered(&open.repo, self.log_path.as_deref()) {
            Ok(entries) => {
                self.log_selected = self.log_selected.min(entries.len().saturating_sub(1));
                self.log_entries = entries;
                self.log_error = None;
                self.load_details();
            }
            Err(e) => {
                self.log_entries.clear();
                self.log_error = Some(e);
            }
        }
    }

    /// Focuses a commit and reads its changes.
    ///
    /// A commit's patch costs one `git show`, and it is only read for the row the user is on, so
    /// moving the selection reloads it.
    pub fn select_commit(&mut self, i: usize) {
        if self.log_selected == i && self.log_details.is_some() {
            return;
        }
        self.log_selected = i;
        self.load_details();
    }

    fn load_details(&mut self) {
        self.log_details = None;
        self.log_details_error = None;
        let (Some(open), Some(entry)) = (&self.open, self.log_entries.get(self.log_selected)) else {
            return;
        };
        let id = entry.id.clone();
        match crate::log::details(&open.repo, &id) {
            Ok(details) => self.log_details = Some(details),
            Err(e) => self.log_details_error = Some(e),
        }
    }

    /// The focused commit's diff, or an empty document while it is being read.
    pub fn commit_diff(&self) -> &DiffDocState {
        self.log_details.as_ref().map_or(&self.log_empty_diff, |d| &d.diff)
    }

    pub fn commit_diff_mut(&mut self) -> &mut DiffDocState {
        if self.log_details.is_some() {
            return &mut self.log_details.as_mut().expect("checked").diff;
        }
        &mut self.log_empty_diff
    }

    pub fn move_commit(&mut self, delta: isize) {
        if self.log_entries.is_empty() {
            return;
        }
        let last = self.log_entries.len() - 1;
        let next = (self.log_selected as isize + delta).clamp(0, last as isize) as usize;
        self.select_commit(next);
    }

    pub fn root_label(&self) -> String {
        self.open.as_ref().map(|o| o.root.display().to_string()).unwrap_or_else(|| String::from("no repository"))
    }

    /// Re-reads the status, keeping the selection on the same file when it is still changed.
    pub fn refresh(&mut self) {
        let Some(open) = &self.open else {
            self.changes.clear();
            self.diffs.clear();
            self.staged_diffs.clear();
            return;
        };
        let previous = self.changes.get(self.selected).map(|c| c.rel.clone());
        let changes = open.changes();
        let (split, wrap) = (self.diff_split, self.diff_wrap);
        self.diffs = changes.iter().map(|c| diff_state(open, c, false, split, wrap)).collect();
        if self.diffs.is_empty() {
            // `DiffViewer` wants a reference to a document, and the view indexes by the focused
            // row; one empty document keeps that index valid with no changes at all.
            self.diffs.push(DiffDocState::new(Vec::new()));
        }
        // Only ask git for the staged side when there is one; an unstaged file gets an empty
        // document rather than a wasted `git diff --cached`.
        self.staged_diffs = changes
            .iter()
            .map(|c| if c.staged { diff_state(open, c, true, split, wrap) } else { DiffDocState::new(Vec::new()) })
            .collect();
        if self.staged_diffs.is_empty() {
            self.staged_diffs.push(DiffDocState::new(Vec::new()));
        }
        self.selected = previous
            .and_then(|rel| changes.iter().position(|c| c.rel == rel))
            .unwrap_or_else(|| self.selected.min(changes.len().saturating_sub(1)));
        self.changes = changes;
        self.branches = crate::branches::read(&open.repo);
        self.shelves = crate::shelf::read(&open.root);
        self.merging = crate::merge::in_progress(&open.repo);
        // Rows moved as files changed; keep the focus on a row that still exists.
        self.selection.clear();
        if !self.changes.is_empty() {
            self.selection.insert(self.selected);
            self.anchor = self.selected;
        }
    }

    /// A row click: plain replaces the selection, ⇧ takes the range from the anchor, ⌘ toggles
    /// the one row, as IDEA's change list does.
    pub fn click(&mut self, i: usize, shift: bool, cmd: bool) {
        if shift {
            let (from, to) = (self.anchor.min(i), self.anchor.max(i));
            self.selection = (from..=to).collect();
        } else if cmd {
            if !self.selection.remove(&i) {
                self.selection.insert(i);
            }
            self.anchor = i;
        } else {
            self.selection.clear();
            self.selection.insert(i);
            self.anchor = i;
        }
        self.selected = i;
    }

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

    /// Shows the history of one file: IDEA's "Show History" on a change row.
    ///
    /// The log keeps the file filter until the header's clear control is used, so following a
    /// file's past does not require re-opening it between commits.
    pub fn show_file_history(&mut self, rel: String) {
        self.log_path = Some(rel);
        self.log_selected = 0;
        self.log_details = None;
        self.log_entries.clear();
        self.show_tab(Tab::Log);
        self.reload_log();
    }

    /// Drops the file filter, so the log lists the whole branch again.
    pub fn clear_file_history(&mut self) {
        if self.log_path.is_none() {
            return;
        }
        self.log_path = None;
        self.log_selected = 0;
        self.log_details = None;
        self.log_entries.clear();
        self.reload_log();
    }

    /// A conflicted row, for the menu to know whether to offer the accept items.
    pub fn focused_conflict(&self) -> Option<String> {
        self.changes.get(self.selected).filter(|c| c.mark == '!').map(|c| c.rel.clone())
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

    /// Tags the focused commit, or `HEAD` when the Log has none.
    ///
    /// `ide-vcs` runs `git tag`, which is local and quick, so it runs here rather than on a
    /// worker like the operations that write the working tree.
    pub fn create_tag(&mut self, name: String) {
        let (Some(open), Some(entry)) = (&self.open, self.log_entries.get(self.log_selected)) else {
            return;
        };
        let id = entry.id.clone();
        match open.repo.create_tag(&name, &id, None, false) {
            Ok(()) => {
                self.notice = Some(format!("Tagged {name}"));
                self.error = None;
                self.reload_log();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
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

    /// Opens the name dialog for `purpose`, replacing any other.
    pub fn open_name_dialog(&mut self, purpose: crate::views::dialog::Purpose) {
        self.branch_menu_open = false;
        // A rename starts from the current name, so the field is not empty.
        let dialog = match purpose {
            crate::views::dialog::Purpose::RenameBranch => {
                let current = self.current_branch();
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
        }
    }

    pub fn open_log_menu(&mut self, point: rune::PointerPress) {
        self.log_menu = Some(point);
    }

    pub fn clear_log_menu(&mut self) {
        self.log_menu = None;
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

    pub fn open_menu(&mut self, point: rune::PointerPress) {
        self.menu = Some(point);
    }

    pub fn clear_menu(&mut self) {
        self.menu = None;
    }

    /// Selects every changed file, as IDEA's Select All does.
    pub fn select_all(&mut self) {
        self.selection = (0..self.changes.len()).collect();
    }

    /// The selected files' absolute paths, one per line, for the menu's Copy Path.
    pub fn selected_paths_text(&self) -> String {
        self.selected_rows()
            .iter()
            .filter_map(|&i| self.changes.get(i))
            .map(|c| c.path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n")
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

    /// Folds or unfolds a heading: a group, or a folder when Group by Directory is on.
    pub fn toggle(&mut self, key: crate::groups::FoldKey) {
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
    }

    /// A group heading's checkbox: sets every file of the group to `included`.
    pub fn set_included(&mut self, rows: &[usize], included: bool) {
        for &i in rows {
            if let Some(change) = self.changes.get_mut(i) {
                change.included = included;
            }
        }
    }

    /// Switches every diff between one column and side by side.
    ///
    /// `DiffDocState` carries the mode itself, so the documents are walked rather than the
    /// viewer being configured per frame.
    pub fn toggle_diff_split(&mut self) {
        self.diff_split = !self.diff_split;
        self.apply_diff_options();
    }

    pub fn toggle_diff_wrap(&mut self) {
        self.diff_wrap = !self.diff_wrap;
        self.apply_diff_options();
    }

    fn apply_diff_options(&mut self) {
        let mode = if self.diff_split { DiffMode::Split } else { DiffMode::Unified };
        for doc in self.diffs.iter_mut().chain(self.staged_diffs.iter_mut()) {
            doc.set_mode(mode);
            doc.set_wrap(self.diff_wrap);
        }
        if let Some(details) = &mut self.log_details {
            details.diff.set_mode(mode);
            details.diff.set_wrap(self.diff_wrap);
        }
    }

    /// The rows the View Options menu toggles.
    pub fn toggle_by_directory(&mut self) {
        self.options.by_directory = !self.options.by_directory;
        // Folder folds belong to the old shape; start the new one unfolded.
        self.folded.retain(|k| matches!(k, crate::groups::FoldKey::Group(_)));
    }

    pub fn toggle_by_staging(&mut self) {
        self.options.by_staging = !self.options.by_staging;
        self.folded.retain(|k| matches!(k, crate::groups::FoldKey::Group(_)));
    }

    /// The list's rows, built fresh from the state the view draws.
    pub fn rows(&self) -> Vec<crate::groups::Row> {
        crate::groups::rows(&self.changes, self.options, &self.folded)
    }

    pub fn is_selected(&self, i: usize) -> bool {
        self.selection.contains(&i)
    }

    /// Every row the user picked, in list order.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.selection.iter().copied().filter(|&i| i < self.changes.len()).collect()
    }

    /// Keyboard movement collapses the selection to the row it lands on, as a plain click does.
    pub fn move_selection(&mut self, delta: isize) {
        if self.changes.is_empty() {
            return;
        }
        let last = self.changes.len() - 1;
        let next = (self.selected as isize + delta).clamp(0, last as isize) as usize;
        self.click(next, false, false);
    }

    pub fn toggle_included(&mut self, i: usize) {
        if let Some(change) = self.changes.get_mut(i) {
            change.included = !change.included;
        }
    }

    /// The rows the next commit carries.
    pub fn included(&self) -> Vec<&Change> {
        self.changes.iter().filter(|c| c.included).collect()
    }

    pub fn included_count(&self) -> usize {
        self.changes.iter().filter(|c| c.included).count()
    }

    pub fn message_string(&self) -> String {
        self.message.text.clone()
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

    /// Which list of documents the pane reads: the staged side, or the working-tree side.
    fn side_diffs(&self) -> &[DiffDocState] {
        if self.diff_side == Some(true) { &self.staged_diffs } else { &self.diffs }
    }

    fn side_diffs_mut(&mut self) -> &mut [DiffDocState] {
        if self.diff_side == Some(true) { &mut self.staged_diffs } else { &mut self.diffs }
    }

    /// The diff the pane shows. Both document lists are kept non-empty (see `refresh`), so the
    /// focused row always has an entry.
    pub fn current_diff(&self) -> &DiffDocState {
        let i = self.selected.min(self.side_diffs().len() - 1);
        &self.side_diffs()[i]
    }

    /// The mutable handle `DiffViewer` needs for its own scroll and selection state.
    pub fn current_diff_mut(&mut self) -> &mut DiffDocState {
        let i = self.selected.min(self.side_diffs_mut().len() - 1);
        &mut self.side_diffs_mut()[i]
    }

    pub fn is_pushing(&self) -> bool {
        self.push.is_some()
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
}

/// Parses one file's unified diff into the shape `DiffViewer` takes.
///
/// `ide-vcs` already prints git's own patch format (`--src-prefix=a/ --dst-prefix=b/`), which
/// is exactly what the viewer's parser reads, so nothing is translated here.
fn diff_state(open: &Open, change: &Change, staged: bool, split: bool, wrap: bool) -> DiffDocState {
    let patch = open.diff_of(change, staged);
    if patch.trim().is_empty() {
        return DiffDocState::new(Vec::new());
    }
    let entry = serde_json::json!([{ "file": change.rel, "status": "modified", "patch": patch }]);
    let files: Vec<_> = entry.as_array().unwrap().iter().filter_map(parse_diff_entry).collect();
    let mut doc = DiffDocState::new(files);
    doc.set_mode(if split { DiffMode::Split } else { DiffMode::Unified });
    doc.set_wrap(wrap);
    doc
}
