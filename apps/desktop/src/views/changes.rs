// @author: yangtaiwei
//! The change list: IDEA's Local Changes, drawn from the rows `groups` builds.
//!
//! Every line is either a group heading, a folder heading (with Group by Directory) or a file,
//! each indented by its depth. Folding a heading is a click on it.

use rune::{Cursor, El, PointerPress, ScrollSpec, TextStyle, Tx};
use rune_kit::{Checkbox, Kit};

use crate::app::App;
use crate::groups::{self, FoldKey, Group, Row};
use crate::theme::Theme;

const ROW_H: f32 = 24.0;
const GROUP_H: f32 = 26.0;
/// How far each nesting level indents its heading.
const INDENT: f32 = 14.0;

/// IDEA's Git tool window tabs: Local Changes and Log.
pub fn tab_bar(app: &App, t: &Theme) -> El {
    let mut bar = rune::row().w_full().h(28.0).px(4.0).gap(2.0).fill(t.bg_elev);
    for tab in crate::app::Tab::ALL {
        let active = app.tab == tab;
        bar = bar.child(
            rune::row()
                .key(format!("tab-{}", tab.label().replace(' ', "-")))
                .h(22.0)
                .px(9.0)
                .items_center()
                .radius(3.0)
                .fill(if active { t.bg_popup } else { t.bg_elev })
                .cursor(Cursor::Pointer)
                .on_press(move |app: &mut App| app.show_tab(tab))
                .child(
                    rune::text(tab.label())
                        .font(TextStyle::new(11.5, if active { 600.0 } else { 400.0 }))
                        .color(if active { t.fg_strong } else { t.fg_muted }),
                ),
        );
    }
    bar
}

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let header = rune::row().w_full().h(GROUP_H).px(12.0).items_center().border_sides([0.0, 0.0, 1.0, 0.0], t.border);

    let mut body = rune::col().w_full().py(2.0);
    if app.changes.is_empty() {
        body = body.child(empty_row(t));
    }
    for (i, row) in app.rows().iter().enumerate() {
        body = body.child(match row {
            Row::Group { group, count, folded } => group_heading(app, t, k, *group, *count, *folded),
            Row::Dir { group, path, label, depth, count, folded } => {
                dir_heading(t, *group, path, label, *depth, *count, *folded)
            }
            Row::File { index, depth, staged } => file_row(app, t, k, i, *index, *depth, *staged),
        });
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

/// The disclosure triangle. IDEA points right when folded and down when open.
fn arrow(folded: bool, t: &Theme) -> El {
    rune::text(if folded { "▸" } else { "▾" }).font(TextStyle::new(10.0, 400.0)).color(t.fg_muted)
}

fn group_heading(app: &App, t: &Theme, k: &Kit, group: Group, count: usize, folded: bool) -> El {
    // The group's checkbox reflects every file it holds, and sets them all.
    let members: Vec<usize> = app
        .rows()
        .into_iter()
        .filter_map(|r| match r {
            Row::File { index, .. } => Some(index),
            _ => None,
        })
        .filter(|&i| in_group(app, i, group))
        .collect();
    let all_included = !members.is_empty() && members.iter().all(|&i| app.changes[i].included);
    let key = FoldKey::Group(group);

    rune::row()
        .key(format!("group-{group:?}"))
        .w_full()
        .h(GROUP_H)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut App| app.toggle(key.clone()))
        .child(arrow(folded, t))
        .child(
            Checkbox::new(all_included)
                .on_toggle(move |app: &mut App| app.set_included(&members, !all_included))
                .build(k),
        )
        .child(rune::text(group.label()).font(TextStyle::new(11.5, 600.0)).color(t.fg_secondary))
        .child(rune::text(count.to_string()).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted))
}

/// Whether a change is listed under `group`, for the heading's checkbox.
fn in_group(app: &App, index: usize, group: Group) -> bool {
    let Some(change) = app.changes.get(index) else {
        return false;
    };
    match group {
        Group::Conflicts => change.mark == '!',
        Group::Unversioned => change.mark == '?',
        Group::Changes => change.mark != '!' && change.mark != '?' && !app.options.by_staging,
        Group::Staged => app.options.by_staging && change.staged,
        Group::Unstaged => app.options.by_staging && change.unstaged,
    }
}

fn dir_heading(t: &Theme, group: Group, path: &str, label: &str, depth: usize, count: usize, folded: bool) -> El {
    let key = FoldKey::Dir(group, path.to_string());
    rune::row()
        .key(format!("dir-{group:?}-{path}"))
        .w_full()
        .h(ROW_H)
        .pl(8.0 + depth as f32 * INDENT)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut App| app.toggle(key.clone()))
        .child(arrow(folded, t))
        .child(rune::text(label.to_string()).font(TextStyle::new(12.0, 500.0)).color(t.fg_secondary))
        .child(rune::text(count.to_string()).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted))
}

fn file_row(app: &App, t: &Theme, k: &Kit, row_no: usize, i: usize, depth: usize, staged: Option<bool>) -> El {
    let change = &app.changes[i];
    let focused = i == app.selected;
    let picked = app.is_selected(i);
    let (rel, mark, included) = (change.rel.clone(), change.mark, change.included);
    let (name, dir) = groups::split_path(&rel);

    rune::row()
        .key(format!("row-{i}-{row_no}"))
        .w_full()
        .h(ROW_H)
        .pl(8.0 + depth as f32 * INDENT)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .fill(if picked { t.bg_selected } else { t.bg_elev })
        .cursor(Cursor::Pointer)
        .on_press_tx(move |app: &mut App, tx: &mut Tx| {
            let mods = tx.mods();
            app.click(i, mods.shift, mods.cmd);
            app.diff_side = staged;
        })
        .on_secondary_press(move |app: &mut App, p: PointerPress, _tx: &mut Tx| {
            app.click(i, false, false);
            app.diff_side = staged;
            app.open_menu(p);
        })
        .child(rune::el().w(12.0))
        .child(Checkbox::new(included).on_toggle(move |app: &mut App| app.toggle_included(i)).build(k))
        .child(rune::text(mark.to_string()).font(TextStyle::new(11.5, 600.0)).color(t.mark_color(mark)))
        .child(rune::text(name).font(TextStyle::new(12.0, if focused { 500.0 } else { 400.0 })).color(if picked {
            t.fg_strong
        } else {
            t.fg
        }))
        .child(rune::text(dir).font(TextStyle::new(11.5, 400.0)).color(t.fg_muted))
}
