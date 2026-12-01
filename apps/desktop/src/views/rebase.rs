// @author: yangtaiwei
//! The interactive rebase todo list, as a screen.
//!
//! `git rebase -i` opens an editor with one line per commit. This is that list: each commit with
//! a menu of six actions, oldest first, which is the order git replays them in — so a squash's
//! target is the row above it, exactly as in git's todo file.

use rune::{El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit};

use crate::app::App;
use crate::rebase::{self, RebaseAction};
use crate::theme::Theme;

/// The dialog's key, so a test can find it.
pub const DIALOG_KEY: &str = "rebase";

pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    if app.rebase_base.is_none() {
        return;
    }

    let mut body = rune::col().w_full().gap(6.0).child(
        rune::text(format!(
            "{} commit{} above {}",
            app.rebase_entries.len(),
            if app.rebase_entries.len() == 1 { "" } else { "s" },
            app.rebase_base.as_deref().unwrap_or("the root")
        ))
        .font(TextStyle::new(11.5, 400.0))
        .color(t.fg_muted),
    );

    let mut list = rune::col().w_full().gap(1.0);
    for (i, entry) in app.rebase_entries.iter().enumerate() {
        list = list.child(row(app, i, entry, t, k));
    }
    body = body.child(rune::el().w_full().max_h(340.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list));

    // The problems git would refuse, said before the press rather than after.
    let problems = rebase::problems(&app.rebase_entries);
    if !problems.is_empty() {
        body = body.child(rune::text(problems.join("; ")).font(TextStyle::new(11.5, 400.0)).color(t.danger));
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
                    .on_press(|app: &mut App| app.close_rebase())
                    .build(k)
                    .key("rebase-cancel"),
            )
            .child(
                Button::new("Start Rebase")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.run_rebase())
                    .build(k)
                    .key("rebase-start"),
            ),
    );

    Dialog::new(DIALOG_KEY, "Interactive Rebase")
        .open(true)
        .width(680.0)
        .fit()
        .on_close(|app: &mut App| app.close_rebase())
        .child(body)
        .build(k, layer);
}

/// One todo line: the action, the commit, and its summary.
///
/// The action is a button that steps through the six choices rather than a dropdown. The
/// dropdown was tried first and could not be made to open from inside the dialog — a menu
/// anchored to a row needs a press point the dialog's layer does not give it — and a control
/// that does not open is worse than a control that cycles. Six presses reach any choice, and the
/// current one is always visible.
fn row(_app: &App, index: usize, entry: &rebase::Entry, t: &Theme, k: &Kit) -> El {
    let action = entry.action;
    rune::row()
        .key(format!("rebase-entry-{index}"))
        .w_full()
        .h(26.0)
        .gap(8.0)
        .items_center()
        .child(
            Button::new(rebase::label(action))
                .variant(if action == RebaseAction::Drop { ButtonVariant::Ghost } else { ButtonVariant::Neutral })
                .control_size(ControlSize::Small)
                .on_press(move |app: &mut App| app.cycle_rebase_action(index))
                .build(k)
                .key(format!("rebase-action-{index}")),
        )
        .child(rune::text(entry.short.clone()).font(TextStyle::new(10.5, 500.0)).color(t.accent))
        .child(
            rune::text(entry.summary.clone())
                .font(TextStyle::new(11.5, 400.0))
                .color(if action == RebaseAction::Drop { t.fg_muted } else { t.fg })
                .truncate()
                .grow(1.0),
        )
        .child(rune::text(entry.word().to_string()).font(TextStyle::new(10.0, 400.0)).color(t.fg_faint))
}

#[cfg(test)]
mod tests {
    use crate::rebase::{ACTIONS, label};

    /// Six actions, six different words: a menu whose entries read alike is a menu a person
    /// cannot choose from.
    #[test]
    fn the_menu_offers_every_action_once() {
        let labels: Vec<&str> = ACTIONS.iter().map(|&a| label(a)).collect();
        let unique: std::collections::HashSet<&&str> = labels.iter().collect();
        assert_eq!(labels.len(), unique.len());
        assert_eq!(labels.len(), 6);
    }
}
