// @author: yangtaiwei
//! The change list: one row per changed file, with an inclusion checkbox, the change mark and
//! the path, as IDEA's Local Changes shows them.

use rune::{Cursor, El, ScrollSpec, TextStyle, Tx};
use rune_kit::{Checkbox, Kit};

use crate::app::App;
use crate::theme::Theme;

const ROW_H: f32 = 24.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let title = rune::row()
        .w_full()
        .h(30.0)
        .px(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(rune::text("Changes").font(TextStyle::new(11.5, 600.0)).color(t.fg_secondary));

    let mut list = rune::col().w_full().grow(1.0).min_h(0.0).py(4.0);

    if app.changes.is_empty() {
        list = list.child(
            rune::row()
                .w_full()
                .h(ROW_H)
                .px(12.0)
                .items_center()
                .child(rune::text("No local changes").font(TextStyle::new(12.0, 400.0)).color(t.fg_muted)),
        );
    }

    for (i, change) in app.changes.iter().enumerate() {
        // The focused row is the one the diff shows; every picked row is highlighted, as IDEA
        // marks a multi-selection.
        let focused = i == app.selected;
        let picked = app.is_selected(i);
        let (rel, mark, included) = (change.rel.clone(), change.mark, change.included);
        // `repos()`-style path split so the file name stands out from its folders, as IDEA does.
        let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
        let dir = rel.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();

        list =
            list.child(
                rune::row()
                    .key(format!("row-{i}"))
                    .w_full()
                    .h(ROW_H)
                    .px(8.0)
                    .gap(6.0)
                    .items_center()
                    .fill(if picked { t.bg_selected } else { t.bg_elev })
                    .cursor(Cursor::Pointer)
                    .on_press_tx(move |app: &mut App, tx: &mut Tx| {
                        let mods = tx.mods();
                        app.click(i, mods.shift, mods.cmd);
                    })
                    .child(Checkbox::new(included).on_toggle(move |app: &mut App| app.toggle_included(i)).build(k))
                    .child(rune::text(mark.to_string()).font(TextStyle::new(11.5, 600.0)).color(t.mark_color(mark)))
                    .child(
                        rune::text(name)
                            .font(TextStyle::new(12.0, if focused { 500.0 } else { 400.0 }))
                            .color(if picked { t.fg_strong } else { t.fg }),
                    )
                    .child(rune::text(dir).font(TextStyle::new(11.5, 400.0)).color(t.fg_muted)),
            );
    }

    rune::col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.bg_elev)
        .child(title)
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(list))
}
