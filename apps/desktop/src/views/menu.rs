// @author: yangtaiwei
//! The change list's context menu: Show Diff, Jump to Source, Rollback and Copy Path.
//!
//! Same items IDEA's Local Changes offers on a file row. The menu opens where the
//! secondary-press landed and closes on Escape or picking an item.

use rune::{El, PointerPress, Tx};
use rune_kit::Kit;
use rune_kit::{Menu, MenuItem};

use crate::app::App;
use crate::theme::Theme;

/// Where the menu opened, in window points. `None` while it is closed.
pub type Point = Option<PointerPress>;

/// The View Options menu (the eye in IDEA's toolbar): the two grouping switches.
///
/// It is a dropdown anchored to `trigger`, so `titlebar` hands in the button it hangs from and
/// the open menu lands in `layer`.
pub fn view_options(app: &App, k: &Kit, trigger: El, layer: &mut Vec<El>) -> El {
    let menu = Menu::new("view-options")
        .trigger(trigger)
        .open(app.view_menu_open)
        .on_close(|app: &mut App| app.view_menu_open = false)
        .item(MenuItem::new("Group by Directory").checked(app.options.by_directory).on_select(|app: &mut App| {
            app.toggle_by_directory();
            app.view_menu_open = false;
        }))
        .item(MenuItem::new("Group by Staging State").checked(app.options.by_staging).on_select(|app: &mut App| {
            app.toggle_by_staging();
            app.view_menu_open = false;
        }))
        .separator()
        .item(MenuItem::new("Side-by-Side Diff").checked(app.diff_split).on_select(|app: &mut App| {
            app.toggle_diff_split();
            app.view_menu_open = false;
        }))
        .item(MenuItem::new("Wrap Lines").checked(app.diff_wrap).on_select(|app: &mut App| {
            app.toggle_diff_wrap();
            app.view_menu_open = false;
        }));

    menu.build(k, layer)
}

/// Builds the menu for the row under the pointer, or nothing when it is closed.
///
/// The two actions that need a window this shell does not have yet — jumping to the source
/// file and showing a file's diff in an editor — are left out rather than shown dead: the
/// shell has no editor to open.
pub fn layer(app: &App, _t: &Theme, k: &Kit, point: Option<PointerPress>) -> Vec<El> {
    let mut out = change_menu(app, _t, k, point);
    out.extend(log_menu(app, k, _t, app.log_menu));
    out.extend(tree_menu(app, k, _t, app.tree_menu));
    out
}

/// The project tree's menu on a row: the file operations IDEA offers there.
fn tree_menu(app: &App, k: &Kit, _t: &Theme, point: Option<PointerPress>) -> Vec<El> {
    let Some(point) = point else {
        return Vec::new();
    };
    let focused = app.tree_selected.clone();
    let has_focus = focused.is_some();

    let mut menu = Menu::new("tree-menu")
        .trigger(rune::el())
        .open(true)
        .at(point.x, point.y)
        .on_close(|app: &mut App| app.clear_tree_menu())
        .item(MenuItem::new("New File…").on_select(|app: &mut App| {
            app.clear_tree_menu();
            app.open_name_dialog(crate::views::dialog::Purpose::NewFile);
        }))
        .item(MenuItem::new("New Folder…").on_select(|app: &mut App| {
            app.clear_tree_menu();
            app.open_name_dialog(crate::views::dialog::Purpose::NewFolder);
        }));

    // The rest act on a row, so they only appear when one is focused.
    if has_focus {
        menu = menu
            .separator()
            .item(MenuItem::new("Rename…").on_select(|app: &mut App| {
                app.clear_tree_menu();
                app.open_name_dialog(crate::views::dialog::Purpose::RenameFile);
            }))
            .item(MenuItem::new("Delete").danger(true).on_select(|app: &mut App| {
                app.clear_tree_menu();
                app.delete_tree_entry();
            }))
            .item(MenuItem::new("Copy Path").on_select_tx(move |app: &mut App, tx: &mut Tx| {
                app.clear_tree_menu();
                if let Some(rel) = app.tree_selected.clone() {
                    tx.copy(rel);
                    app.say("Copied the path");
                }
            }))
            // Blame is about a file, not a folder, so it appears only for one.
            .item(MenuItem::new("Annotate (Blame)").on_select(|app: &mut App| {
                app.clear_tree_menu();
                app.open_blame();
            }));
    }

    let mut layer = Vec::new();
    let _trigger = menu.build(k, &mut layer);
    layer
}

/// The Log tab's menu on a commit: the history operations IDEA offers there.
fn log_menu(app: &App, k: &Kit, _t: &Theme, point: Option<PointerPress>) -> Vec<El> {
    let Some(point) = point else {
        return Vec::new();
    };
    let Some(entry) = app.log_entries.get(app.log_selected) else {
        return Vec::new();
    };
    let full = entry.id.clone();
    let subject = entry.summary.clone();

    let mut menu = Menu::new("log-menu")
        .trigger(rune::el())
        .open(true)
        .at(point.x, point.y)
        .on_close(|app: &mut App| app.clear_log_menu())
        .item(MenuItem::new("Copy Commit Hash").on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.clear_log_menu();
            tx.copy(full.clone());
            app.notice = Some(String::from("Copied the commit hash"));
        }))
        .item(MenuItem::new("Copy Commit Message").on_select_tx(move |app: &mut App, tx: &mut Tx| {
            app.clear_log_menu();
            tx.copy(subject.clone());
            app.notice = Some(String::from("Copied the commit message"));
        }))
        .item(MenuItem::new("New Tag…").on_select(|app: &mut App| {
            app.clear_log_menu();
            app.open_name_dialog(crate::views::dialog::Purpose::NewTag);
        }));

    // The tags on this commit: each can be pushed or deleted, which is what IDEA's menu offers
    // on a decorated row.
    for tag in tags_on(app, entry) {
        let push = tag.clone();
        let delete = tag.clone();
        menu = menu
            .item(MenuItem::new(format!("Push Tag {tag}…")).on_select(move |app: &mut App| {
                app.clear_log_menu();
                app.push_tag(push.clone(), crate::waker());
            }))
            .item(MenuItem::new(format!("Delete Tag {tag}")).danger(true).on_select(move |app: &mut App| {
                app.clear_log_menu();
                app.delete_tag(delete.clone());
            }));
    }
    if app.last_deleted_tag.is_some() {
        menu = menu.item(MenuItem::new("Put the Tag Back").on_select(|app: &mut App| {
            app.clear_log_menu();
            app.restore_tag();
        }));
    }

    menu = menu
        .separator()
        .item(MenuItem::new("Cherry-Pick").on_select(|app: &mut App| {
            app.clear_log_menu();
            app.run_history_op(crate::history_ops::Operation::CherryPick, crate::waker());
        }))
        .item(MenuItem::new("Revert Commit").on_select(|app: &mut App| {
            app.clear_log_menu();
            app.run_history_op(crate::history_ops::Operation::Revert, crate::waker());
        }))
        // The two that change a commit rather than add one: its message, and its existence.
        .item(MenuItem::new("Edit Message…").on_select(|app: &mut App| {
            app.clear_log_menu();
            app.open_reword();
        }))
        .item(MenuItem::new("Undo Commit").danger(true).on_select(|app: &mut App| {
            app.clear_log_menu();
            app.undo_commit();
        }))
        // Interactive rebase starts from the focused commit and walks back towards HEAD, which
        // is the selection IDEA's log makes for it.
        .item(MenuItem::new("Interactively Rebase from Here…").on_select(|app: &mut App| {
            app.clear_log_menu();
            let count = app.log_selected;
            if count == 0 {
                app.fail(String::from("Select a commit below HEAD to rebase from"));
            } else {
                app.open_rebase(count);
            }
        }));
    if app.head_change.is_some() {
        menu = menu.item(MenuItem::new("Put HEAD Back").on_select(|app: &mut App| {
            app.clear_log_menu();
            app.restore_head();
        }));
    }
    menu = menu.separator();

    // Reset has three modes; the destructive one is coloured, as IDEA does.
    for op in [
        crate::history_ops::Operation::ResetSoft,
        crate::history_ops::Operation::ResetMixed,
        crate::history_ops::Operation::ResetHard,
    ] {
        menu = menu.item(MenuItem::new(op.label()).danger(op.is_destructive()).on_select(move |app: &mut App| {
            app.clear_log_menu();
            app.run_history_op(op, crate::waker());
        }));
    }

    let mut layer = Vec::new();
    let _trigger = menu.build(k, &mut layer);
    layer
}

/// The tags a commit carries, as their plain names.
///
/// `Entry.refs` holds branches and tags together and a tag's marker has already been stripped by
/// the time it reaches the row, so the list is taken from the repository instead: it is one call,
/// and guessing which chip is a tag from its name would offer to push a branch as a tag.
fn tags_on(app: &App, entry: &crate::log::Entry) -> Vec<String> {
    let Some(open) = &app.open else {
        return Vec::new();
    };
    let Ok(tags) = open.repo.tags() else {
        return Vec::new();
    };
    let refs = open.repo.log_refs().unwrap_or_default();
    tags.into_iter()
        .filter(|tag| {
            refs.get(&format!("tag: {tag}")).map(|id| id == &entry.id).unwrap_or(false)
                || refs.get(&format!("refs/tags/{tag}")).map(|id| id == &entry.id).unwrap_or(false)
        })
        .collect()
}

fn change_menu(app: &App, _t: &Theme, k: &Kit, point: Option<PointerPress>) -> Vec<El> {
    let Some(point) = point else {
        return Vec::new();
    };
    // `Menu::at` positions a secondary-press menu; `Menu::new(...).trigger(...)` alone is a
    // dropdown, so the point is carried on the menu itself.
    let mut menu = Menu::new("changes-menu")
        .trigger(rune::el())
        .open(true)
        .at(point.x, point.y)
        .on_close(|app: &mut App| app.clear_menu());

    // A conflicted file offers the two sides first: git wants one of them before anything else
    // can happen.
    for item in conflict_items(app) {
        menu = menu.item(item);
    }
    if app.focused_conflict().is_some() {
        menu = menu.separator();
    }

    let menu = menu
        // A conflicted file offers the two sides first: git wants one of them before anything
        // else can happen.
        // IDEA puts the index operations first: they are what a change list is for.
        .item(MenuItem::new("Stage").on_select(|app: &mut App| {
            app.clear_menu();
            app.stage_selected();
        }))
        .item(MenuItem::new("Unstage").on_select(|app: &mut App| {
            app.clear_menu();
            app.unstage_selected();
        }))
        .item(MenuItem::new("Stage Blocks…").on_select(|app: &mut App| {
            app.clear_menu();
            app.open_hunks();
        }))
        .separator()
        .item(MenuItem::new("Show History").on_select(move |app: &mut App| {
            app.clear_menu();
            let rel = app.changes.get(app.selected).map(|c| c.rel.clone());
            if let Some(rel) = rel {
                app.show_file_history(rel);
            }
        }))
        // A changed file can be filed under another list, which is what makes changelists a
        // grouping rather than a decoration. One item per list that is not the one the file is
        // already in, so the menu never offers a move that changes nothing.
        .item(MenuItem::new("Move to Changelist…").on_select(|app: &mut App| {
            app.clear_menu();
            app.open_name_dialog(crate::views::dialog::Purpose::MoveChangelist);
        }))
        .item(MenuItem::new("Shelve Changes…").on_select(|app: &mut App| {
            app.clear_menu();
            app.shelve_selected(crate::waker());
        }))
        .item(MenuItem::new("Rollback…").danger(true).on_select(|app: &mut App| {
            app.clear_menu();
            app.rollback();
        }))
        .item(MenuItem::new("Copy Path").on_select_tx(|app: &mut App, tx: &mut Tx| {
            app.clear_menu();
            let text = app.selected_paths_text();
            if !text.is_empty() {
                let n = app.selected_rows().len();
                tx.copy(text);
                app.notice = Some(format!("Copied {n} path{}", if n == 1 { "" } else { "s" }));
            }
        }))
        .item(MenuItem::new("Select All").on_select(|app: &mut App| {
            app.clear_menu();
            app.select_all();
        }))
        .separator()
        .item(MenuItem::new("Refresh").on_select(|app: &mut App| {
            app.clear_menu();
            app.refresh();
        }));

    // `Menu::build` returns the trigger and pushes the open menu itself into `layer`, which
    // `rune_kit::root` stacks over the window.
    let mut layer = Vec::new();
    let _trigger = menu.build(k, &mut layer);
    layer
}

/// The three ways to settle a conflicted file: take one side, or open the merge editor.
fn conflict_items(app: &App) -> Vec<MenuItem> {
    let Some(rel) = app.focused_conflict() else {
        return Vec::new();
    };
    let mut out: Vec<MenuItem> = [crate::merge::Side::Ours, crate::merge::Side::Theirs]
        .into_iter()
        .map(|side| {
            let target = rel.clone();
            MenuItem::new(side.label()).key(format!("conflict-{}", side.label())).on_select(move |app: &mut App| {
                app.clear_menu();
                app.accept_conflict(&target, side);
            })
        })
        .collect();
    // The editor is for a file with more than one conflict, which is where picking one side for
    // the whole file is the wrong answer.
    out.push(MenuItem::new("Resolve in Editor…").key("conflict-editor").on_select(|app: &mut App| {
        app.clear_menu();
        app.open_merge_editor();
    }));
    out
}
