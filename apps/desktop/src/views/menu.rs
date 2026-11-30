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
        }));

    menu.build(k, layer)
}

/// Builds the menu for the row under the pointer, or nothing when it is closed.
///
/// The two actions that need a window this shell does not have yet — jumping to the source
/// file and showing a file's diff in an editor — are left out rather than shown dead: the
/// shell has no editor to open.
pub fn layer(_app: &App, _t: &Theme, k: &Kit, point: Option<PointerPress>) -> Vec<El> {
    let Some(point) = point else {
        return Vec::new();
    };
    // `Menu::at` positions a secondary-press menu; `Menu::new(...).trigger(...)` alone is a
    // dropdown, so the point is carried on the menu itself.
    let menu = Menu::new("changes-menu")
        .trigger(rune::el())
        .open(true)
        .at(point.x, point.y)
        .on_close(|app: &mut App| app.clear_menu())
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
