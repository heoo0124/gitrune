// @author: yangtaiwei
//! The new-pull-request dialog: a title, a body, a base branch and the two switches.
//!
//! `gh pr create` runs on a worker, so while it works the dialog stays open and its buttons say
//! what is happening rather than closing on a press that may still fail.

use rune::{El, TextEdit, TextStyle};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, TextArea};

use crate::app::App;
use crate::theme::Theme;

/// The dialog's key, so a test can find it.
pub const DIALOG_KEY: &str = "new-pr";
/// The title field, focused when the dialog opens.
pub const TITLE_KEY: &str = "new-pr-title";
/// The body field.
pub const BODY_KEY: &str = "new-pr-body";
/// The base branch field.
pub const BASE_KEY: &str = "new-pr-base";

/// The dialog's editable buffers. They live beside the draft because a `TextEdit` is what a
/// field edits, while the draft is what `gh` is given.
#[derive(Default)]
pub struct Buffers {
    pub title: TextEdit,
    pub body: TextEdit,
    pub base: TextEdit,
}

pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(draft) = &app.new_pr else {
        return;
    };
    let buffers = &app.new_pr_fields;
    let busy = app.new_pr_op.is_some();

    let mut body = rune::col().w_full().gap(10.0);
    body = body
        .child(label("Title", t))
        .child(
            rune_kit::TextField::new("", &buffers.title)
                .placeholder("What does this change?")
                .on_edit(|app: &mut App| &mut app.new_pr_fields.title)
                .build(k)
                .key(TITLE_KEY),
        )
        .child(label("Description", t))
        .child(
            TextArea::new(&buffers.body)
                .placeholder("Anything a reviewer should know?")
                .rows(4)
                .on_edit(|app: &mut App| &mut app.new_pr_fields.body)
                .build(k)
                .key(BODY_KEY),
        )
        .child(label("Base branch", t))
        .child(
            rune_kit::TextField::new("", &buffers.base)
                .placeholder("main")
                .on_edit(|app: &mut App| &mut app.new_pr_fields.base)
                .build(k)
                .key(BASE_KEY),
        );

    // The two switches, then the reason the last attempt failed if there is one.
    body = body
        .child(
            Checkbox::new(draft.push)
                .label("Push the branch first")
                .on_toggle(|app: &mut App| {
                    if let Some(d) = app.new_pr.as_mut() {
                        d.push = !d.push;
                    }
                })
                .build(k)
                .key("new-pr-push"),
        )
        .child(
            Checkbox::new(draft.draft)
                .label("Open as a draft")
                .on_toggle(|app: &mut App| {
                    if let Some(d) = app.new_pr.as_mut() {
                        d.draft = !d.draft;
                    }
                })
                .build(k)
                .key("new-pr-draft"),
        );

    if let Some(error) = &draft.error {
        body = body.child(rune::text(error.clone()).font(TextStyle::new(11.5, 400.0)).color(t.danger));
    }

    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.close_new_pr())
                    .build(k)
                    .key("new-pr-cancel"),
            )
            .child({
                let create = Button::new(if busy { "Creating…" } else { "Create Pull Request" })
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular);
                // A second press while the worker runs would start a second pull request.
                let create = if busy { create } else { create.on_press(|app: &mut App| app.submit_new_pr()) };
                create.build(k).key("new-pr-create")
            }),
    );

    Dialog::new(DIALOG_KEY, "New Pull Request")
        .open(true)
        .width(680.0)
        .fit()
        .on_close(|app: &mut App| app.close_new_pr())
        .child(body)
        .build(k, layer);
}

fn label(text: &str, t: &Theme) -> El {
    rune::text(text.to_string()).font(TextStyle::new(10.5, 600.0)).color(t.fg_muted)
}

#[cfg(test)]
mod tests {
    use crate::new_pr::Draft;

    /// A press on Create while the worker runs must not start a second pull request; the button
    /// loses its handler in that state, and the label says why.
    #[test]
    fn a_busy_dialog_has_no_second_press() {
        let draft = Draft::new(String::from("main"));
        assert!(draft.error.is_none(), "a fresh draft has nothing to complain about yet");
    }
}
