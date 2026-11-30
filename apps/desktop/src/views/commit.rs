// @author: yangtaiwei
//! The commit panel: the message field, Amend, the Commit button and the result line.

use rune::{El, TextStyle};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, TextArea};

use crate::app::App;
use crate::theme::Theme;

/// The message field's key. `TextArea` puts it on its wrapper and the focusable field is the
/// `input` inside; `Tx::focus_when_shown` finds that child from the wrapper's key.
pub const MESSAGE_KEY: &str = "commit-message";

/// The history toggle, so the scripted tests can open the list.
pub const HISTORY_KEY: &str = "commit-history";

/// The Commit button, so the scripted tests can press it.
pub const COMMIT_KEY: &str = "commit-button";

/// The Commit and Push button.
pub const COMMIT_AND_PUSH_KEY: &str = "commit-push-button";

/// The message under the field: one line tall, clipped rather than wrapped, so a long
/// `git push` summary cannot push the buttons out of the window.
fn result_line(text: &str, color: rune::Color) -> El {
    rune::row()
        .w_full()
        .h(20.0)
        .px(12.0)
        .items_center()
        .child(rune::text(text.to_string()).font(TextStyle::new(11.5, 400.0)).color(color).truncate())
}

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    // "Commit Message" and, at the right, the history toggle: IDEA keeps recent messages
    // behind a small control on the label row.
    let history_label =
        if app.history.is_empty() { String::from("History") } else { format!("History ({})", app.history.len()) };
    let label = rune::row()
        .w_full()
        .px(12.0)
        .pt(10.0)
        .pb(6.0)
        .items_center()
        .child(rune::text("Commit Message").font(TextStyle::new(11.5, 600.0)).color(t.fg_secondary))
        .child(rune::el().grow(1.0))
        .child(
            Button::new(history_label)
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.toggle_history())
                .build(k)
                .key(HISTORY_KEY),
        );

    // The message field. `TextArea` owns the caret and selection; the app only holds the text.
    let field = rune::col().w_full().px(12.0).child(
        TextArea::new(&app.message)
            .placeholder("Describe the change")
            .rows(4)
            .on_edit(|app: &mut App| &mut app.message)
            .build(k)
            // `autofocus` only applies inside a modal; a plain window focuses the field from
            // `poll` on its first frame instead (see `main::poll`).
            .key(MESSAGE_KEY),
    );

    // The history list, under the field while it is open.
    let history = if app.history_open && !app.history.is_empty() {
        // The list takes its own height only: an unconstrained column would grow and
        // squeeze the change list out of the sidebar.
        let mut list = rune::col().w_full().px(12.0).pb(6.0).gap(1.0);
        for (i, message) in app.history.iter().enumerate() {
            let subject = message.lines().next().unwrap_or("").to_string();
            list = list.child(
                rune::row()
                    .key(format!("history-{i}"))
                    .w_full()
                    .h(22.0)
                    .px(8.0)
                    .items_center()
                    .cursor(rune::Cursor::Pointer)
                    .on_press(move |app: &mut App| app.use_history(i))
                    .child(rune::text(subject).font(TextStyle::new(11.5, 400.0)).color(t.fg_secondary)),
            );
        }
        list
    } else {
        rune::col().w_full()
    };

    let amend = Checkbox::new(app.amend).label("Amend").on_toggle(|app: &mut App| app.amend = !app.amend).build(k);

    let commit = Button::new("Commit")
        .variant(ButtonVariant::Submit)
        .control_size(ControlSize::Regular)
        .on_press(|app: &mut App| {
            app.commit();
        })
        .build(k)
        .key(COMMIT_KEY);

    // IDEA offers a split button here: the main press commits, the arrow picks "Commit and
    // Push…". A second button beside it keeps both one press away without a popup.
    let commit_and_push = Button::new(if app.is_pushing() { "Pushing…" } else { "Commit and Push…" })
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .on_press(|app: &mut App| app.commit_and_push(crate::waker()))
        .build(k)
        .key(COMMIT_AND_PUSH_KEY);

    let actions = rune::row()
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .items_center()
        .child(amend)
        .child(rune::el().grow(1.0))
        .child(commit_and_push)
        .child(commit);

    let mut col = rune::col()
        .w_full()
        .fill(t.bg_elev)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(label)
        .child(field)
        .child(history);

    // The result line sits above the buttons: an error in the warning colour, a commit in the
    // muted one, so a successful commit does not shout. It keeps one line's height and clips:
    // `git push` can print a long summary, and the panel must not grow to fit it.
    if let Some(error) = &app.error {
        col = col.child(result_line(error, t.danger));
    } else if let Some(notice) = &app.notice {
        col = col.child(result_line(notice, t.fg_muted));
    }

    col.child(actions)
}
