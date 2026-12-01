// @author: yangtaiwei
//! A one-field dialog: IDEA's "New Branch", "Rename" and the other prompts that need a name.
//!
//! `rune_kit::Dialog` owns the modal surface, the scrim, focus and Escape; this module supplies
//! the field, an OK/Cancel pair and the state behind them.

use rune::{El, TextEdit};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, TextField};

use crate::app::App;
use crate::theme::Theme;
use crate::ui::ty;

/// What the dialog is asking for. Each purpose names its title and what OK does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    NewBranch,
    NewTag,
    /// Renames the branch the picker is on; the field starts with its current name.
    RenameBranch,
    /// A new file in the project tree.
    NewFile,
    /// A new folder in the project tree.
    NewFolder,
    /// Renames the tree's focused entry; the field starts with its current name.
    RenameFile,
    /// A new worktree folder, beside the repository.
    NewWorktree,
    /// A branch made from the focused stash.
    StashBranch,
    /// A new message for the focused commit.
    Reword,
    /// The branch or revision to compare HEAD with.
    CompareWith,
    /// The revision to browse.
    BrowseRevision,
    /// The changelist a changed file moves into, by name.
    MoveChangelist,
}

impl Purpose {
    pub fn title(self) -> &'static str {
        match self {
            Purpose::NewBranch => "New Branch",
            Purpose::NewTag => "New Tag",
            Purpose::RenameBranch => "Rename Branch",
            Purpose::NewFile => "New File",
            Purpose::NewFolder => "New Folder",
            Purpose::RenameFile => "Rename",
            Purpose::NewWorktree => "New Worktree",
            Purpose::StashBranch => "Branch from Stash",
            Purpose::Reword => "Edit Commit Message",
            Purpose::CompareWith => "Compare With",
            Purpose::BrowseRevision => "Browse Revision",
            Purpose::MoveChangelist => "Move to Changelist",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Purpose::NewBranch => "Branch name",
            Purpose::NewTag => "Tag name",
            Purpose::RenameBranch => "New name",
            Purpose::NewFile => "File name",
            Purpose::NewFolder => "Folder name",
            Purpose::RenameFile => "New name",
            Purpose::NewWorktree => "Folder name",
            Purpose::StashBranch => "Branch name",
            Purpose::Reword => "Commit message",
            Purpose::CompareWith => "Branch or revision",
            Purpose::BrowseRevision => "Revision",
            Purpose::MoveChangelist => "List name",
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Purpose::NewBranch => "feature/my-branch",
            Purpose::NewTag => "v1.0.0",
            Purpose::RenameBranch => "feature/renamed",
            Purpose::NewFile => "notes.md",
            Purpose::NewFolder => "docs",
            Purpose::RenameFile => "renamed.txt",
            Purpose::NewWorktree => "project-feature",
            Purpose::StashBranch => "feature/from-stash",
            Purpose::Reword => "Fix the typo in the subject",
            Purpose::CompareWith => "origin/main",
            Purpose::BrowseRevision => "HEAD~1",
            Purpose::MoveChangelist => "Feature",
        }
    }

    pub fn ok(self) -> &'static str {
        match self {
            Purpose::NewBranch => "Create",
            Purpose::NewTag
            | Purpose::NewBranch
            | Purpose::NewFile
            | Purpose::NewFolder
            | Purpose::NewWorktree
            | Purpose::StashBranch
            | Purpose::Reword
            | Purpose::CompareWith
            | Purpose::BrowseRevision => "Create",
            Purpose::MoveChangelist => "Move",
            Purpose::RenameBranch | Purpose::RenameFile => "Rename",
            // A comparison is opened, not created; the button says what happens.
            Purpose::CompareWith | Purpose::BrowseRevision => "Open",
        }
    }
}

/// The field that actually takes focus: `TextField` puts the key on its wrapper and the
/// focusable element is the `input` inside, as the commit message field is. `poll` focuses this
/// path once the dialog's first layout exists.
pub const FOCUS_KEY: &str = "name-dialog-field";

/// The dialog's state: what it asks, the text so far, and the reason OK was refused.
pub struct NameDialog {
    pub purpose: Purpose,
    pub text: TextEdit,
    pub error: Option<String>,
}

impl NameDialog {
    pub fn new(purpose: Purpose) -> Self {
        Self { purpose, text: TextEdit::new(""), error: None }
    }

    /// Starts the field with `text` already in it, for a rename.
    pub fn with_text(purpose: Purpose, text: &str) -> Self {
        Self { purpose, text: TextEdit::new(text), error: None }
    }

    pub fn value(&self) -> String {
        self.text.text.trim().to_string()
    }
}

/// The credential prompt's field, focused the same way the name dialog's is.
pub const CREDENTIAL_FOCUS_KEY: &str = "credential-field";

/// Puts the dialogs into `layer`: the credential prompt first, then a name dialog, so a question
/// git is blocked on is never hidden behind another.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    credential(app, t, k, layer);
    name(app, t, k, layer);
}

/// The dialog `git` is blocked on: an HTTPS user name, password or host-key confirmation.
fn credential(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(pending) = &app.credential_prompt else {
        return;
    };
    let _ = t;
    // A prompt ends with its colon and the URL git is asking about; the dialog's title says what
    // to do and the description carries git's own words.
    let title = if pending.secret { "Authentication Required" } else { "Credentials Required" };

    let mut body = rune::col().w_full().gap(10.0).child(
        TextField::new("", &app.credential_answer)
            .placeholder(if pending.secret { "Password" } else { "User name" })
            .on_edit(|app: &mut App| &mut app.credential_answer)
            .build(k)
            .key(CREDENTIAL_FOCUS_KEY),
    );
    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.answer_credential(false, false))
                    .build(k)
                    .key("credential-cancel"),
            )
            .child(
                Button::new("OK")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.answer_credential(true, true))
                    .build(k)
                    .key("credential-ok"),
            ),
    );

    Dialog::new("credentials", title)
        .open(true)
        .width(460.0)
        .fit()
        .on_close(|app: &mut App| app.answer_credential(false, false))
        .description(pending.prompt.clone())
        .child(body)
        .build(k, layer);
}

fn name(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(dialog) = &app.name_dialog else {
        return;
    };
    let _ = t;

    let field = TextField::new(dialog.purpose.label(), &dialog.text)
        .placeholder(dialog.purpose.placeholder())
        .on_edit(|app: &mut App| match app.name_dialog.as_mut() {
            Some(d) => &mut d.text,
            None => unreachable!("the dialog is open"),
        })
        .build(k)
        .key("name-dialog-field");

    let mut body = rune::col().w_full().gap(10.0).child(field);
    if let Some(error) = &dialog.error {
        body = body.child(rune::text(error.clone()).font(ty::CAPTION).color(t.danger));
    }
    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.cancel_name_dialog())
                    .build(k)
                    .key("name-dialog-cancel"),
            )
            .child(
                Button::new(dialog.purpose.ok())
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.accept_name_dialog(crate::waker()))
                    .build(k)
                    .key("name-dialog-ok"),
            ),
    );

    Dialog::new("name-dialog", dialog.purpose.title())
        .open(true)
        .width(420.0)
        .fit()
        .on_close(|app: &mut App| app.cancel_name_dialog())
        .child(body)
        .build(k, layer);
}
