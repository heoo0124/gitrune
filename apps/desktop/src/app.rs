// @author: yangtaiwei
//! The shell's state and the actions the views call.

use std::path::Path;

use opencode_code_view::data::parse_diff_entry;
use opencode_code_view::diff::DiffDocState;
use rune::TextEdit;

use crate::git::{Change, MessageRules, Open};

pub struct App {
    pub open: Option<Open>,
    pub changes: Vec<Change>,
    /// One parsed diff per change, in the same order.
    pub diffs: Vec<DiffDocState>,
    pub selected: usize,
    pub message: TextEdit,
    pub amend: bool,
    /// Set while a commit runs, so the button cannot be pressed twice.
    pub busy: bool,
    /// A failed commit's error, shown under the message field.
    pub error: Option<String>,
    /// A commit that went through, shown until the next edit.
    pub notice: Option<String>,
    pub rules: MessageRules,
    /// Whether the message field has been focused; done once, on the first frame.
    pub focused_message: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            open: None,
            changes: Vec::new(),
            diffs: Vec::new(),
            selected: 0,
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
        app.refresh();
        app
    }

    pub fn root_label(&self) -> String {
        self.open.as_ref().map(|o| o.root.display().to_string()).unwrap_or_else(|| String::from("no repository"))
    }

    /// Re-reads the status, keeping the selection on the same file when it is still changed.
    pub fn refresh(&mut self) {
        let Some(open) = &self.open else {
            self.changes.clear();
            self.diffs.clear();
            return;
        };
        let previous = self.changes.get(self.selected).map(|c| c.rel.clone());
        let changes = open.changes();
        self.diffs = changes.iter().map(|c| diff_state(open, c)).collect();
        self.selected = previous
            .and_then(|rel| changes.iter().position(|c| c.rel == rel))
            .unwrap_or_else(|| self.selected.min(changes.len().saturating_sub(1)));
        self.changes = changes;
    }

    pub fn select(&mut self, i: usize) {
        self.selected = i;
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.changes.is_empty() {
            return;
        }
        let last = self.changes.len() - 1;
        let next = (self.selected as isize + delta).clamp(0, last as isize) as usize;
        self.selected = next;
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

    /// Runs the commit: stages the included files, commits, then refreshes.
    pub fn commit(&mut self) {
        if self.busy {
            return;
        }
        let message = self.message_string();
        if message.trim().is_empty() && !self.amend {
            self.error = Some(String::from("Specify commit message"));
            return;
        }
        let problems = self.rules.problems(&message);
        if !problems.is_empty() {
            self.error = Some(problems.join("; "));
            return;
        }
        if self.open.is_none() {
            self.error = Some(String::from("no repository"));
            return;
        }
        let included_count = self.included_count();
        if included_count == 0 && !self.amend {
            self.error = Some(String::from("Select at least one file to commit"));
            return;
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
                self.notice = Some(format!("Committed {}", id.chars().take(7).collect::<String>()));
                self.message = TextEdit::new("");
                self.amend = false;
                self.busy = false;
                self.refresh();
            }
            Err(e) => {
                self.error = Some(e);
                self.busy = false;
            }
        }
    }
}

/// Parses one file's unified diff into the shape `DiffViewer` takes.
///
/// `ide-vcs` already prints git's own patch format (`--src-prefix=a/ --dst-prefix=b/`), which
/// is exactly what the viewer's parser reads, so nothing is translated here.
fn diff_state(open: &Open, change: &Change) -> DiffDocState {
    let patch = open.diff_of(change);
    if patch.trim().is_empty() {
        return DiffDocState::new(Vec::new());
    }
    let entry = serde_json::json!([{ "file": change.rel, "status": "modified", "patch": patch }]);
    let files: Vec<_> = entry.as_array().unwrap().iter().filter_map(parse_diff_entry).collect();
    DiffDocState::new(files)
}
