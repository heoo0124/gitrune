// @author: yangtaiwei
//! The Log tab: reading commits, their details and a file's history.
//!
//! These are `impl App` blocks; the state itself lives in `app`.

use opencode_code_view::diff::DiffDocState;

use crate::app::{App, Tab};

impl App {
    pub fn reload_log(&mut self) {
        let Some(open) = &self.open else {
            return;
        };
        match crate::log::read_filtered(&open.repo, &self.log_filter) {
            Ok(mut entries) => {
                // Version Control › "Limit history": a big repository's log is bounded, and a
                // person who set a limit expects the list to stop there rather than to be told
                // it was long. A zero means no limit.
                let limit = self.settings.as_ref().map(|s| (s.vcs.limit_history, s.vcs.history_limit as usize));
                if let Some((true, limit)) = limit
                    && limit > 0
                    && entries.len() > limit
                {
                    entries.truncate(limit);
                }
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

    pub fn move_commit(&mut self, delta: isize) {
        if self.log_entries.is_empty() {
            return;
        }
        let last = self.log_entries.len() - 1;
        let next = (self.log_selected as isize + delta).clamp(0, last as isize) as usize;
        self.select_commit(next);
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

    /// Shows the history of one file: IDEA's "Show History" on a change row.
    ///
    /// The log keeps the file filter until the header's clear control is used, so following a
    /// file's past does not require re-opening it between commits.
    pub fn show_file_history(&mut self, rel: String) {
        self.log_filter.path = rel;
        self.log_selected = 0;
        self.log_details = None;
        self.log_entries.clear();
        self.show_tab(Tab::Log);
        self.reload_log();
    }

    /// Drops the file filter, so the log lists the whole branch again.
    pub fn clear_file_history(&mut self) {
        if self.log_filter.path.trim().is_empty() {
            return;
        }
        self.log_filter.path.clear();
        self.log_selected = 0;
        self.log_details = None;
        self.log_entries.clear();
        self.reload_log();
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
                self.say(format!("Tagged {name}"));
                self.reload_log();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Copies the filter bar's fields into the filter and re-reads the log.
    ///
    /// Kept apart from the edit so a read happens on a press, not per keystroke: a log read walks
    /// the repository.
    pub fn apply_log_filter(&mut self) {
        let (text, author, branch) = (
            self.log_fields.text.text.trim().to_string(),
            self.log_fields.author.text.trim().to_string(),
            self.log_fields.branch.text.trim().to_string(),
        );
        self.log_filter.text = text;
        self.log_filter.author = author;
        self.log_filter.branch = branch;
        self.reload_log();
    }

    /// Clears every filter, including the file whose history was being shown.
    pub fn clear_log_filter(&mut self) {
        self.log_filter = crate::log::Filter::default();
        self.log_fields = crate::views::log::FilterFields::default();
        self.reload_log();
    }

    /// Deletes a tag, asking nothing: the caller confirms, as IDEA does before it removes a ref.
    ///
    /// It returns a value that can restore the tag, and this shell keeps it in hand for the same
    /// session — a deleted tag that was not meant is the kind of mistake one wants back.
    pub fn delete_tag(&mut self, name: String) {
        let Some(open) = &self.open else {
            return;
        };
        match open.repo.delete_tag(&name) {
            Ok(deleted) => {
                self.last_deleted_tag = Some(deleted);
                self.say(format!("Deleted the tag {name}"));
                self.reload_log();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Puts back the tag deleted last, message and all.
    pub fn restore_tag(&mut self) {
        let (Some(open), Some(deleted)) = (&self.open, self.last_deleted_tag.take()) else {
            return;
        };
        match open.repo.restore_tag(&deleted) {
            Ok(()) => {
                self.say(String::from("Put the tag back"));
                self.reload_log();
            }
            Err(e) => {
                self.last_deleted_tag = Some(deleted);
                self.fail(e.to_string());
            }
        }
    }

    /// Pushes a tag to the remote the branch tracks, or `origin`.
    pub fn push_tag(&mut self, name: String, waker: rune::Waker) {
        let Some(open) = &self.open else {
            return;
        };
        let remote = self
            .branches
            .iter()
            .find(|b| b.current)
            .and_then(|b| b.upstream.clone())
            .and_then(|u| u.split('/').next().map(str::to_string))
            .unwrap_or_else(|| String::from("origin"));
        if !self.ops.can_start(crate::ops::Kind::Push) {
            return;
        }
        // A tag push is a network operation like any other, so it goes on the same worker slot.
        let root = open.root.clone();
        let tag = name.clone();
        let slot = crate::ops::Slot::Network(crate::push::push_tag(root, tag.clone(), remote, waker));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Push, slot);
        self.say(format!("Pushing the tag {tag}…"));
    }
}
