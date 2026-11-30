// @author: yangtaiwei
//! The Shelf tab: the project's saved change lists, as IDEA's Shelved Changes tool window.
//!
//! A shelf is a patch kept under `.gitrune/shelf`; picking one restores it, and "Remove after
//! apply" decides whether it stays. The list is short enough to draw in full.

use rune::{Cursor, El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;

const ROW_H: f32 = 44.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    if app.shelves.is_empty() {
        return rune::col()
            .w_full()
            .h_full()
            .center()
            .child(rune::text("No shelved changes").font(TextStyle::new(12.0, 400.0)).color(t.fg_muted));
    }

    let mut list = rune::col().w_full().py(4.0);
    for (i, shelf) in app.shelves.iter().enumerate() {
        list = list.child(shelf_row(app, t, k, i, shelf));
    }

    rune::el().w_full().h_full().scroll(rune::ScrollSpec { stick_bottom: false }).child(list)
}

fn shelf_row(app: &App, t: &Theme, k: &Kit, i: usize, shelf: &crate::shelf::Entry) -> El {
    let busy = app.shelf_op.is_some();
    let files = format!("{} file{}", shelf.file_count, if shelf.file_count == 1 { "" } else { "s" });

    // Two lines, as IDEA's shelf list has: the name above, what it holds below.
    let text = rune::col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(rune::text(shelf.name.clone()).font(TextStyle::new(12.0, 500.0)).color(t.fg).truncate())
        .child(rune::text(format!("{files}  ·  {}", shelf.date)).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted));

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
