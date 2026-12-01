// @author: yangtaiwei
//! Menus, dialogs and the credential prompt.
//!
//! These are `impl App` blocks; the state itself lives in `app`.

use rune::TextEdit;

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
}
