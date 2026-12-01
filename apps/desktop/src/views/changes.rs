// @author: yangtaiwei
//! The change list: IDEA's Local Changes, drawn from the rows `groups` builds.
//!
//! Every line is either a group heading, a folder heading (with Group by Directory) or a file,
//! each indented by its depth. Folding a heading is a click on it.

use rune::{Cursor, El, PointerPress, ScrollSpec, Tx};
use rune_kit::{Checkbox, Kit};

use crate::app::App;
use crate::groups::{self, FoldKey, Group, Row};
use crate::theme::Theme;
use crate::ui::{Metrics, ty};

/// The row heights this view draws at: the density the settings ask for.
fn row_metrics(app: &App) -> Metrics {
    Metrics::for_settings(app.settings.as_ref())
}

/// IDEA's Git tool window tabs: Local Changes and Log.
pub fn tab_bar(app: &App, t: &Theme) -> El {
    let mut bar =
        rune::row().w_full().h(Metrics::for_settings(app.settings.as_ref()).tabs_h).px(4.0).gap(2.0).fill(t.bg_elev);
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
                .child(rune::text(tab.label()).font(if active { ty::SECTION } else { ty::CAPTION }).color(if active {
                    t.fg_strong
                } else {
                    t.fg_muted
                })),
        );
    }
    bar
}

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let header = crate::ui::section_header("", None, t);

    let mut body = rune::col().w_full().py(2.0);
    if app.changes.is_empty() {
        body = body.child(empty_row(app, t));
    }
    for (i, row) in app.rows().iter().enumerate() {
        body = body.child(match row {
            Row::Group { group, count, folded } => group_heading(app, t, k, *group, *count, *folded),
            Row::Dir { group, path, label, depth, count, folded } => {
                dir_heading(app, t, *group, path, label, *depth, *count, *folded)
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

fn empty_row(app: &App, t: &Theme) -> El {
    rune::row()
        .w_full()
        .h(row_metrics(app).row_h)
        .px(12.0)
        .items_center()
        .child(rune::text("No local changes").font(ty::BODY).color(t.fg_muted))
}

/// The disclosure triangle. IDEA points right when folded and down when open.
fn arrow(folded: bool, t: &Theme) -> El {
    rune::text(if folded { "▸" } else { "▾" }).font(ty::CHIP).color(t.fg_muted)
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
        .h(row_metrics(app).header_h)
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
        .child(rune::text(group.label()).font(ty::SECTION).color(t.fg_secondary))
        .child(rune::text(count.to_string()).font(ty::META).color(t.fg_muted))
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

fn dir_heading(
    app: &App,
    t: &Theme,
    group: Group,
    path: &str,
    label: &str,
    depth: usize,
    count: usize,
    folded: bool,
) -> El {
    let key = FoldKey::Dir(group, path.to_string());
    rune::row()
        .key(format!("dir-{group:?}-{path}"))
        .w_full()
        .h(row_metrics(app).row_h)
        .pl(crate::ui::indent(depth))
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press(move |app: &mut App| app.toggle(key.clone()))
        .child(arrow(folded, t))
        .child(rune::text(label.to_string()).font(ty::BODY_STRONG).color(t.fg_secondary))
        .child(rune::text(count.to_string()).font(ty::META).color(t.fg_muted))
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
        .h(row_metrics(app).row_h)
        .pl(crate::ui::indent(depth))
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
        .child(rune::text(mark.to_string()).font(ty::SECTION).color(t.mark_color(mark)))
        .child(rune::text(name).font(if focused { ty::BODY_STRONG } else { ty::BODY }).color(if picked {
            t.fg_strong
        } else {
            t.fg
        }))
        .child(rune::text(dir).font(ty::CAPTION).color(t.fg_muted))
}
