// @author: yangtaiwei
//! The change list: IDEA's Local Changes, as a flat list of group headings and file rows.
//!
//! The groups are `Changes`, `Unversioned Files` and `Merge Conflicts`, in that order after
//! conflicts, which IDEA puts first. Unversioned Files starts folded, as IDEA leaves it.

use rune::{Cursor, El, PointerPress, ScrollSpec, TextStyle, Tx};
use rune_kit::{Checkbox, Kit};

use crate::app::App;
use crate::groups::{self, Group};
use crate::theme::Theme;

const ROW_H: f32 = 24.0;
const GROUP_H: f32 = 26.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let header = rune::row()
        .w_full()
        .h(GROUP_H)
        .px(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(rune::text("Changes").font(TextStyle::new(11.5, 600.0)).color(t.fg_secondary));

    let mut body = rune::col().w_full().py(2.0);

    if app.changes.is_empty() {
        body = body.child(empty_row(t));
    }

    for group in Group::ORDER {
        let rows = groups::rows_of(&app.changes, group);
        if rows.is_empty() {
            continue;
        }
        let folded = app.folded_groups.contains(&group);
        body =
            body.child(group_heading(app, t, k, group, rows.len(), folded)).child(file_rows(app, t, k, &rows, folded));
    }

    rune::col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.bg_elev)
        .child(header)
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(body))
}

fn empty_row(t: &Theme) -> El {
    rune::row()
        .w_full()
        .h(ROW_H)
        .px(12.0)
        .items_center()
        .child(rune::text("No local changes").font(TextStyle::new(12.0, 400.0)).color(t.fg_muted))
}

/// A group heading: the disclosure arrow, the name and its count. Clicking folds the group.
fn group_heading(app: &App, t: &Theme, k: &Kit, group: Group, count: usize, folded: bool) -> El {
    let arrow = if folded { "▸" } else { "▾" };
    let all_included = groups::rows_of(&app.changes, group).iter().all(|&i| app.changes[i].included);
    let rows = groups::rows_of(&app.changes, group);

    rune::row()
        .key(format!("group-{group:?}"))
        .w_full()
        .h(GROUP_H)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut App| app.toggle_group(group))
        .child(rune::text(arrow).font(TextStyle::new(10.0, 400.0)).color(t.fg_muted))
        .child(
            Checkbox::new(all_included)
                .on_toggle(move |app: &mut App| app.set_group_included(&rows, !all_included))
                .build(k),
        )
        .child(rune::text(group.label()).font(TextStyle::new(11.5, 600.0)).color(t.fg_secondary))
        .child(rune::text(count.to_string()).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted))
}

fn file_rows(app: &App, t: &Theme, k: &Kit, rows: &[usize], folded: bool) -> El {
    let mut col = rune::col().w_full();
    if folded {
        return col;
    }
    for &i in rows {
        col = col.child(file_row(app, t, k, i));
    }
    col
}

fn file_row(app: &App, t: &Theme, k: &Kit, i: usize) -> El {
    let change = &app.changes[i];
    let focused = i == app.selected;
    let picked = app.is_selected(i);
    let (rel, mark, included) = (change.rel.clone(), change.mark, change.included);
    let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
    let dir = rel.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();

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
        // The secondary press picks the row under it and opens the menu there, as IDEA does.
        .on_secondary_press(move |app: &mut App, p: PointerPress, _tx: &mut Tx| {
            app.click(i, false, false);
            app.open_menu(p);
        })
        // The checkbox is indented under the group's, so the tree reads as a hierarchy.
        .child(rune::el().w(14.0))
        .child(Checkbox::new(included).on_toggle(move |app: &mut App| app.toggle_included(i)).build(k))
        .child(rune::text(mark.to_string()).font(TextStyle::new(11.5, 600.0)).color(t.mark_color(mark)))
        .child(rune::text(name).font(TextStyle::new(12.0, if focused { 500.0 } else { 400.0 })).color(if picked {
            t.fg_strong
        } else {
            t.fg
        }))
        .child(rune::text(dir).font(TextStyle::new(11.5, 400.0)).color(t.fg_muted))
}
