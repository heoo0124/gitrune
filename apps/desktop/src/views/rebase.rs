// @author: yangtaiwei
//! The interactive rebase todo list, as a screen.
//!
//! `git rebase -i` opens an editor with one line per commit. This is that list: each commit with
//! a menu of six actions, oldest first, which is the order git replays them in — so a squash's
//! target is the row above it, exactly as in git's todo file.

use rune::{El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, Menu, MenuItem};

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

    // The per-row dropdowns land here and are appended after the dialog, so they draw over it.
    let mut overlays: Vec<El> = Vec::new();
    let mut list = rune::col().w_full().gap(1.0);
    for (i, entry) in app.rebase_entries.iter().enumerate() {
        list = list.child(row(i, entry, t, k, &mut overlays));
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

    // After the dialog, so a dropdown opened from a row is above it rather than under it.
    layer.extend(overlays);
}

/// One todo line: the action as a menu, the commit, and its summary.
fn row(index: usize, entry: &rebase::Entry, t: &Theme, k: &Kit, overlays: &mut Vec<El>) -> El {
    let action = entry.action;
    // The action is a dropdown rather than six buttons per row: a rebase of ten commits would
    // otherwise be sixty controls.
    let mut menu = Menu::new(format!("rebase-action-{index}"))
        .trigger(
            Button::new(rebase::label(action))
                .variant(if action == RebaseAction::Drop { ButtonVariant::Ghost } else { ButtonVariant::Neutral })
                .control_size(ControlSize::Small)
                .build(k)
                .key(format!("rebase-action-button-{index}")),
        )
        .on_close(|app: &mut App| app.close_rebase_menu());
    for &choice in rebase::ACTIONS.iter() {
        menu = menu.item(MenuItem::new(rebase::label(choice)).key(format!("rebase-choice-{choice:?}")).on_select(
            move |app: &mut App| {
                app.close_rebase_menu();
                app.set_rebase_action(index, choice);
            },
        ));
    }

    // The dropdown is an overlay: `build` returns the anchor and writes the popup into the
    // layer it is given. Dropping that layer is why the first version showed a button that did
    // nothing when pressed.
    let anchor = menu.build(k, overlays);

    rune::row()
        .key(format!("rebase-entry-{index}"))
        .w_full()
        .h(26.0)
        .gap(8.0)
        .items_center()
        .child(rune::el().w(150.0).child(anchor))
        .child(rune::text(entry.short.clone()).font(TextStyle::new(10.5, 500.0)).color(t.accent))
        .child(
            rune::text(entry.summary.clone())
                .font(TextStyle::new(11.5, 400.0))
                .color(if action == RebaseAction::Drop { t.fg_muted } else { t.fg })
                .truncate()
                .grow(1.0),
        )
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
