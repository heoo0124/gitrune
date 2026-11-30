// @author: yangtaiwei
//! A one-field dialog: IDEA's "New Branch", "Rename" and the other prompts that need a name.
//!
//! `rune_kit::Dialog` owns the modal surface, the scrim, focus and Escape; this module supplies
//! the field, an OK/Cancel pair and the state behind them.

use rune::{El, TextEdit, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, TextField};

use crate::app::App;
use crate::theme::Theme;

/// What the dialog is asking for. Each purpose names its title and what OK does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    NewBranch,
}

impl Purpose {
    pub fn title(self) -> &'static str {
        match self {
            Purpose::NewBranch => "New Branch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Purpose::NewBranch => "Branch name",
        }
    }

    pub fn ok(self) -> &'static str {
        match self {
            Purpose::NewBranch => "Create",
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

    pub fn value(&self) -> String {
        self.text.text.trim().to_string()
    }
}

/// Puts the dialog into `layer` while it is open.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(dialog) = &app.name_dialog else {
        return;
    };
    let _ = t;

    let field = TextField::new(dialog.purpose.label(), &dialog.text)
        .placeholder("feature/my-branch")
        .on_edit(|app: &mut App| match app.name_dialog.as_mut() {
            Some(d) => &mut d.text,
            None => unreachable!("the dialog is open"),
        })
        .build(k)
        .key("name-dialog-field");

    let mut body = rune::col().w_full().gap(10.0).child(field);
    if let Some(error) = &dialog.error {
        body = body.child(rune::text(error.clone()).font(TextStyle::new(11.5, 400.0)).color(t.danger));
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
