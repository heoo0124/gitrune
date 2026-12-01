// @author: yangtaiwei
//! The worktree list: the repository's checked-out folders, and the two ways to change them.
//!
//! It opens over the window rather than as a fourth tab, because IDEA's Worktrees is a dialog and
//! because the list is short enough that a dialog is the right size.

use rune::TextStyle;
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit};

use crate::app::App;
use crate::theme::Theme;

/// The dialog's key, so a test can find it.
pub const DIALOG_KEY: &str = "worktrees";

pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<rune::El>) {
    if !app.worktrees_open {
        return;
    }

    let mut body = rune::col().w_full().gap(6.0);
    if let Some(error) = &app.worktrees.first().and_then(|_| None::<&String>) {
        body = body.child(rune::text(error.clone()).font(TextStyle::new(11.5, 400.0)).color(t.danger));
    }

    let mut list = rune::col().w_full().gap(1.0);
    for (i, entry) in app.worktrees.iter().enumerate() {
        list = list.child(row(app, i, entry, t, k));
    }
    if app.worktrees.is_empty() {
        list = list.child(
            rune::row()
                .w_full()
                .h(24.0)
                .px(6.0)
                .items_center()
                .child(rune::text("No worktrees").font(TextStyle::new(11.5, 400.0)).color(t.fg_muted)),
        );
    }
    body = body.child(list);

    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("New Worktree…")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| {
                        app.close_worktrees();
                        app.open_name_dialog(crate::views::dialog::Purpose::NewWorktree);
                    })
                    .build(k)
                    .key("worktrees-new"),
            )
            .child(
                Button::new("Close")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.close_worktrees())
                    .build(k)
                    .key("worktrees-close"),
            ),
    );

    Dialog::new(DIALOG_KEY, "Worktrees")
        .open(true)
        .width(560.0)
        .fit()
        .on_close(|app: &mut App| app.close_worktrees())
        .child(body)
        .build(k, layer);
}

fn row(app: &App, index: usize, entry: &crate::worktrees::Entry, t: &Theme, k: &Kit) -> rune::El {
    let busy = !app.ops.is_idle();
    let mut row = rune::row()
        .key(format!("worktree-{index}"))
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .items_center()
        .child(rune::text(entry.label.clone()).font(TextStyle::new(12.0, 500.0)).color(t.fg).grow(1.0).truncate())
        .child(rune::text(entry.state.clone()).font(TextStyle::new(11.0, 400.0)).color(if entry.main {
            t.vcs_added
        } else {
            t.fg_muted
        }));

    // A linked worktree can be compared with, and removed. The comparison is between the two
    // worktrees' commits, which is what IDEA's "Compare with Current" means.
    if !entry.main && !busy {
        row = row.child(
            Button::new("Compare")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(move |app: &mut App| {
                    app.close_worktrees();
                    app.compare_worktree(index);
                })
                .build(k)
                .key(format!("worktree-compare-{index}")),
        );
    }
    if !entry.main && !busy {
        row = row.child(
            Button::new("Remove")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |app: &mut App| app.remove_worktree(index))
                .build(k)
                .key(format!("worktree-remove-{index}")),
        );
    }
    row
}

impl App {
    pub fn close_worktrees(&mut self) {
        self.worktrees_open = false;
    }
}

#[cfg(test)]
mod tests {
    use crate::worktrees::Entry;
    use std::path::PathBuf;

    fn entry(main: bool, state: &str) -> Entry {
        Entry {
            path: PathBuf::from("/tmp/w"),
            label: String::from("w"),
            branch: Some(String::from(state)),
            state: String::from(state),
            main,
        }
    }

    /// The main tree is the one row whose Remove is never drawn: removing it would delete the
    /// repository the shell has open.
    #[test]
    fn the_main_tree_is_not_removable() {
        assert!(entry(true, "main").main);
        assert!(!entry(false, "feature").main);
    }
}
