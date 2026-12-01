// @author: yangtaiwei
//! The Shelf tab: the project's saved change lists, as IDEA's Shelved Changes tool window.
//!
//! A shelf is a patch kept under `.gitrune/shelf`; picking one restores it, and "Remove after
//! apply" decides whether it stays. The list is short enough to draw in full.

use rune::{Cursor, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;
use crate::ui::ty;

const ROW_H: f32 = 44.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    if app.shelves.is_empty() && app.stashes.is_empty() {
        return rune::col()
            .w_full()
            .h_full()
            .center()
            .child(rune::text("No shelved changes and no stashes").font(ty::BODY).color(t.fg_muted));
    }

    let mut list = rune::col().w_full().py(4.0);
    for (i, shelf) in app.shelves.iter().enumerate() {
        list = list.child(shelf_row(app, t, k, i, shelf));
    }
    // The stashes come after the shelves: a shelf is the shell's own, a stash is git's, and the
    // order says which came from where without a heading per kind.
    for (i, stash) in app.stashes.iter().enumerate() {
        list = list.child(stash_row(app, t, k, i, stash));
    }

    rune::el().w_full().h_full().scroll(rune::ScrollSpec { stick_bottom: false }).child(list)
}

/// One stash: its message, its day and the three things that can be done with it.
fn stash_row(app: &App, t: &Theme, k: &Kit, i: usize, stash: &crate::stashes::Entry) -> El {
    let busy = !app.ops.is_idle();
    let index = stash.index;
    let mut row = rune::row()
        .key(format!("stash-{i}"))
        .w_full()
        .min_h(ROW_H)
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            rune::col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(rune::text(stash.message.clone()).font(ty::BODY).color(t.fg).truncate())
                .child(rune::text(format!("stash@{{{index}}}  {}", stash.day)).font(ty::META).color(t.fg_muted)),
        );
    if !busy {
        row = row
            .child(
                Button::new("Pop")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(move |app: &mut App| app.run_stash(index, crate::stashes::Action::Pop))
                    .build(k)
                    .key(format!("stash-pop-{i}")),
            )
            .child(
                Button::new("Apply")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |app: &mut App| app.run_stash(index, crate::stashes::Action::Apply))
                    .build(k)
                    .key(format!("stash-apply-{i}")),
            )
            .child(
                Button::new("Drop")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |app: &mut App| app.run_stash(index, crate::stashes::Action::Drop))
                    .build(k)
                    .key(format!("stash-drop-{i}")),
            )
            // A branch from the stash is the answer when the working tree has moved on too far
            // for a plain apply, so it sits with the other two rather than behind a menu.
            .child(
                Button::new("Branch…")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |app: &mut App| {
                        // The dialog carries only the branch name, so which stash it is opened
                        // for is remembered here.
                        app.stash_focus = Some(index);
                        app.open_name_dialog(crate::views::dialog::Purpose::StashBranch);
                    })
                    .build(k)
                    .key(format!("stash-branch-{i}")),
            );
    }
    row
}

fn shelf_row(app: &App, t: &Theme, k: &Kit, i: usize, shelf: &crate::shelf::Entry) -> El {
    let busy = !app.ops.is_idle();
    let files = format!("{} file{}", shelf.file_count, if shelf.file_count == 1 { "" } else { "s" });

    // Two lines, as IDEA's shelf list has: the name above, what it holds below.
    let text = rune::col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(rune::text(shelf.name.clone()).font(ty::BODY_STRONG).color(t.fg).truncate())
        .child(rune::text(format!("{files}  ·  {}", shelf.date)).font(ty::META).color(t.fg_muted));

    let apply = Button::new("Apply")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(move |app: &mut App| {
            // Apply and remove: the common case, and the one IDEA's dialog defaults to.
            app.unshelve(i, true, crate::waker())
        })
        .build(k)
        .key(format!("shelf-apply-{i}"));
    let drop_it = Button::new("Delete")
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(move |app: &mut App| app.delete_shelf(i, crate::waker()))
        .build(k)
        .key(format!("shelf-delete-{i}"));

    rune::row()
        .key(format!("shelf-{i}"))
        .w_full()
        .h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .cursor(Cursor::Default)
        .child(text)
        // A running operation disables both presses by leaving them out: a second apply would
        // race the first on the working tree.
        .children(if busy { Vec::new() } else { vec![drop_it, apply] })
}
