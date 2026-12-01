// @author: yangtaiwei
//! The review dialog: approve, request changes or comment on a pull request.
//!
//! `gh pr review` needs a body for two of the three; GitHub itself refuses an empty comment, and
//! the backend refuses it before running anything, so the dialog says which are allowed to be
//! empty rather than letting a press fail.

use rune::{El, TextEdit, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, TextArea};

use crate::app::App;
use crate::theme::Theme;

/// The dialog's key, so a test can find it.
pub const DIALOG_KEY: &str = "review";
/// The body field, focused when the dialog opens.
pub const BODY_KEY: &str = "review-body";

/// The review's state while the dialog is open.
pub struct State {
    pub number: u32,
    pub title: String,
    pub body: TextEdit,
    /// Why the last submission failed, shown under the field.
    pub error: Option<String>,
}

impl State {
    pub fn new(number: u32, title: String) -> Self {
        Self { number, title, body: TextEdit::new(""), error: None }
    }

    pub fn text(&self) -> String {
        self.body.text.trim().to_string()
    }
}

/// Puts the dialog into `layer` while it is open.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(state) = &app.review else {
        return;
    };

    let mut body = rune::col().w_full().gap(8.0).child(
        TextArea::new(&state.body)
            .placeholder("What did you find?")
            .rows(5)
            .on_edit(|app: &mut App| match app.review.as_mut() {
                Some(r) => &mut r.body,
                None => unreachable!("the dialog is open"),
            })
            .build(k)
            .key(BODY_KEY),
    );
    if let Some(error) = &state.error {
        body = body.child(rune::text(error.clone()).font(TextStyle::new(11.5, 400.0)).color(t.danger));
    }

    // The three events, each with its own press. Approve may be empty; the other two cannot.
    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.close_review())
                    .build(k)
                    .key("review-cancel"),
            )
            .child(
                Button::new("Comment")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.submit_review(crate::github::ReviewKind::Comment))
                    .build(k)
                    .key("review-comment"),
            )
            .child(
                Button::new("Request changes")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.submit_review(crate::github::ReviewKind::RequestChanges))
                    .build(k)
                    .key("review-request-changes"),
            )
            .child(
                Button::new("Approve")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.submit_review(crate::github::ReviewKind::Approve))
                    .build(k)
                    .key("review-approve"),
            ),
    );

    Dialog::new(DIALOG_KEY, format!("Review #{} — {}", state.number, state.title))
        .open(true)
        .width(640.0)
        .fit()
        .on_close(|app: &mut App| app.close_review())
        .child(body)
        .build(k, layer);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An approval may be submitted with no words; the other two may not, and the dialog leaves
    /// that to the backend rather than pre-checking it — the buttons are all pressable and the
    /// failure lands under the field.
    #[test]
    fn only_an_approval_may_be_empty() {
        use crate::github::ReviewKind;
        assert!(ReviewKind::Approve.allows_empty());
        assert!(!ReviewKind::RequestChanges.allows_empty());
        assert!(!ReviewKind::Comment.allows_empty());
    }

    /// A body of spaces is empty: trimming is what decides, so a stray space cannot make an
    /// empty review look like a written one.
    #[test]
    fn a_body_of_spaces_is_empty() {
        let mut state = State::new(1, String::from("t"));
        state.body = TextEdit::new("   \n\t ");
        assert_eq!(state.text(), "");
    }
}
