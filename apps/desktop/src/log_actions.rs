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
        let (text, author, branch, range) = (
            self.log_fields.text.text.trim().to_string(),
            self.log_fields.author.text.trim().to_string(),
            self.log_fields.branch.text.trim().to_string(),
            self.log_fields.range.text.trim().to_string(),
        );
        self.log_filter.text = text;
        self.log_filter.author = author;
        self.log_filter.branch = branch;
        self.log_filter.range = range;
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

    /// Opens the reword dialog on the focused commit.
    pub fn open_reword(&mut self) {
        let Some(entry) = self.log_entries.get(self.log_selected) else {
            return;
        };
        self.reword_target = Some(entry.id.clone());
        // The dialog is the shell's one name dialog, which fills its field from the commit being
        // edited; `commit_reword` is what the dialog's OK calls.
        self.open_name_dialog(crate::views::dialog::Purpose::Reword);
    }

    pub fn close_reword(&mut self) {
        self.reword_target = None;
        self.focused_reword = false;
    }

    /// Rewrites the focused commit's message. HEAD keeps its tree; what moves is the commit.
    pub fn commit_reword(&mut self) {
        let (Some(open), Some(target)) = (&self.open, self.reword_target.clone()) else {
            return;
        };
        let message = self.reword_text.text.clone();
        if message.trim().is_empty() {
            self.fail(String::from("A commit needs a message"));
            return;
        }
        match open.repo.reword(&target, &message) {
            Ok(change) => {
                self.head_change = Some(change);
                self.close_reword();
                self.say(String::from("Reworded the commit"));
                self.reload_log();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Undoes the last reword or undo: HEAD goes back to where it was, local changes kept.
    pub fn restore_head(&mut self) {
        let (Some(open), Some(change)) = (&self.open, self.head_change.clone()) else {
            return;
        };
        match open.repo.restore_head(&change.before, &change.after) {
            Ok(()) => {
                self.head_change = None;
                self.say(String::from("Put HEAD back"));
                self.reload_log();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    /// Undoes a commit: its changes come back to the working tree and HEAD moves to its parent.
    pub fn undo_commit(&mut self) {
        let (Some(open), Some(entry)) = (&self.open, self.log_entries.get(self.log_selected)) else {
            return;
        };
        let id = entry.id.clone();
        match open.repo.undo_commit(&id) {
            Ok(message) => {
                self.say(message);
                self.reload_log();
            }
            Err(e) => self.fail(e.to_string()),
        }
    }
}

#[cfg(test)]
mod reword_tests {
    /// A reword against a real repository: this is the part a scripted click cannot check, and
    /// `ide-vcs` is what does the work.
    #[test]
    fn a_reword_changes_the_message_and_moves_head() {
        let dir = std::env::temp_dir().join(format!("gitrune-reword-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&dir)
                .env("GIT_AUTHOR_NAME", "T")
                .env("GIT_AUTHOR_EMAIL", "t@t.co")
                .env("GIT_COMMITTER_NAME", "T")
                .env("GIT_COMMITTER_EMAIL", "t@t.co")
                .output()
                .expect("git runs")
        };
        assert!(run(&["init", "-q", "-b", "main"]).status.success());
        std::fs::write(dir.join("f.txt"), "a").expect("write");
        assert!(run(&["add", "."]).status.success());
        assert!(run(&["commit", "-qm", "typo subjekt"]).status.success());

        let repo = ide_vcs::Repo::discover(&dir).expect("discover").expect("a repository");
        let (head, _branch) = repo.head().expect("head");
        let head = head.expect("a commit");
        let change = repo.reword(&head, "typo fixed").expect("reword");
        assert_ne!(change.before, change.after, "the commit is a new one");

        let log = repo.log(&ide_vcs::LogQuery { limit: 1, ..Default::default() }).expect("log");
        assert_eq!(log[0].summary, "typo fixed");
        assert_eq!(log[0].message.trim(), "typo fixed");

        // The same HEAD can be put back, which is what the shell's undo offers.
        repo.restore_head(&change.before, &change.after).expect("restore");
        let log = repo.log(&ide_vcs::LogQuery { limit: 1, ..Default::default() }).expect("log");
        assert_eq!(log[0].summary, "typo subjekt");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
