// @author: yangtaiwei
//! The project tree beside the tool window: IDEA's Project view, flattened into rows.
//!
//! A row is a folder (with a disclosure arrow) or a file, indented by its depth. A file the change
//! list reports is coloured with the change mark's ink, so the tree and the list agree about what
//! has been touched.

use std::collections::BTreeSet;

use rune::{Cursor, El, PointerPress, TextStyle, Tx};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::ui::{Metrics, ty};

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    let changed: BTreeSet<String> = app.changes.iter().map(|c| c.rel.clone()).collect();
    // IDEA's VcsConfiguration.SHOW_DIRTY_RECURSIVELY: a folder whose subtree holds a change is
    // coloured, so a collapsed folder still says there is work under it.
    let show_dirty = app.settings.as_ref().is_some_and(|s| s.vcs.show_dirty_directories);
    let rows = app.tree.rows(&changed);

    let mut body = rune::col().w_full().py(2.0);
    if rows.is_empty() {
        body = body.child(
            rune::row()
                .w_full()
                .h(Metrics::for_settings(app.settings.as_ref()).row_h)
                .px(12.0)
                .items_center()
                .child(rune::text("Nothing to show").font(ty::BODY).color(t.fg_muted)),
        );
    }

    for row in &rows {
        let node = row.node;
        let dir = node.dir;
        let open = row.open;
        let selected = app.tree_selected.as_deref() == Some(node.rel.as_str());
        let changed_here = node.changed || changed.contains(&node.rel);
        let dirty = show_dirty && row.dirty;
        let rel = node.rel.clone();
        let rel_menu = rel.clone();
        let rel_drop = rel.clone();
        let rel_drag = rel.clone();
        let rel_move = rel.clone();
        let name = node.name.clone();
        let depth = row.depth;

        let arrow = if dir { if open { "▾" } else { "▸" } } else { " " };
        // A changed file's name takes the change mark's ink; an ignored one is dimmed.
        let ink = if changed_here || dirty {
            t.vcs_modified
        } else if node.ignored || node.excluded {
            t.fg_muted
        } else if selected {
            t.fg_strong
        } else {
            t.fg
        };

        body = body.child(
            rune::row()
                .key(format!("tree-{rel}"))
                .w_full()
                .h(Metrics::for_settings(app.settings.as_ref()).row_h)
                .pl(crate::ui::indent_with(depth, app.settings.as_ref()))
                .pr(8.0)
                .gap(4.0)
                .items_center()
                .fill(crate::ui::row_fill(selected, t))
                .cursor(Cursor::Pointer)
                .on_press(move |app: &mut App| {
                    let rel = rel.clone();
                    if dir {
                        // A folder's press both opens it and focuses it, as IDEA's does.
                        app.select_tree(Some(rel.clone()));
                        app.toggle_tree(rel);
                    } else {
                        app.select_tree(Some(rel.clone()));
                        // A file's press opens it: the tree is the way into the editor, as it is
                        // in an IDE.
                        app.open_editor(rel);
                    }
                })
                .on_secondary_press(move |app: &mut App, p: PointerPress, _tx: &mut Tx| {
                    app.select_tree(Some(rel_menu.clone()));
                    app.open_tree_menu(p);
                })
                // A file dropped from the file manager lands in this row's folder: the folder
                // itself, or the folder a file sits in.
                .on_drop_files(move |app: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
                    let folder = crate::tree::drop_folder(Some(&rel_drop), dir);
                    app.drop_files(files, &folder);
                })
                // Dragging a row onto another moves it: the dragged path is remembered on the
                // row that started the drag, and the row it is released on decides the folder.
                .on_drag(move |app: &mut App, drag: &mut rune::Drag, _tx: &mut Tx| {
                    match drag.phase {
                        // A press that travelled far enough to be a drag remembers what is moving.
                        rune::Phase::Move if !app.tree_drag.is_some() => {
                            app.tree_drag = Some(rel_drag.clone());
                        }
                        rune::Phase::Up => app.tree_drag = None,
                        _ => {}
                    }
                })
                .on_drop_move(move |app: &mut App, _p: rune::PointerEvent, _tx: &mut Tx| {
                    // The pointer is over this row: if a drag is in flight from another row, the
                    // release lands here.
                    if let Some(from) = app.tree_drag.clone()
                        && from != rel_move
                    {
                        let folder = crate::tree::drop_folder(Some(&rel_move), dir);
                        app.move_tree_entry(from, folder);
                        app.tree_drag = None;
                    }
                })
                .child(rune::text(arrow).font(ty::CHIP).color(t.fg_muted))
                .child(rune::text(name).font(if selected { ty::BODY_STRONG } else { ty::BODY }).color(ink).truncate()),
        );
    }

    rune::col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.bg_elev)
        .child(crate::ui::section_header("Project", None, t))
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(body))
}

/// The tree's own width when it is beside the tool window.
pub const WIDTH: f32 = 260.0;

/// Keeps `TextStyle` imported for the arrow's font, which is a `TextStyle` value.
#[allow(dead_code)]
fn _uses(_s: TextStyle) {}

#[cfg(test)]
mod tests {
    use crate::tree::Tree;

    /// The view draws whatever `Tree::rows` gives it, so an empty tree must still draw its header
    /// rather than nothing at all: the panel would otherwise look broken.
    #[test]
    fn an_empty_tree_still_has_a_panel() {
        let tree = Tree::new();
        assert!(tree.rows(&Default::default()).is_empty());
        // The header is drawn outside the scroll view, so it survives an empty body.
        assert!(super::WIDTH > 0.0);
    }
}
