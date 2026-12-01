// @author: yangtaiwei
//! The tool window bars: the strips IDEA puts along the window's edges, one button per tool
//! window, which reopen it after it has been closed.
//!
//! Appearance › "Show tool window bars" turns them off; a window with one tool window has little
//! use for a strip, and on a small screen the strip costs a column.

use rune::{Cursor, El, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;

/// The strip's width, in points.
pub const BAR_W: f32 = 24.0;

/// Whether the shell should draw them, from the settings.
pub fn enabled(app: &App) -> bool {
    app.settings.as_ref().is_none_or(|s| s.appearance.show_tool_window_bars)
}

/// The strip along one edge. Each button opens (or closes) one panel.
pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    let mut bar = rune::col().w(BAR_W).h_full().py(4.0).gap(2.0).items_center().fill(t.bg_elev);

    // The tree is a panel of its own; the tool window is the other.
    let tree_open = app.tree_visible;
    bar = bar.child(button("Tree", tree_open, t).key("bar-tree").on_press(|app: &mut App| app.toggle_tree_visible()));
    bar
}

/// One strip button: the panel's name, vertical, lit when the panel is open.
fn button(label: &str, open: bool, t: &Theme) -> El {
    rune::row()
        .w_full()
        .h(20.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if open { t.bg_selected } else { t.bg_elev })
        .cursor(Cursor::Pointer)
        .child(
            rune::text(label.chars().next().map(String::from).unwrap_or_default())
                .font(TextStyle::new(11.0, 600.0))
                .color(if open { t.accent } else { t.fg_muted }),
        )
}

#[cfg(test)]
mod tests {
    use crate::app::App;

    /// The strip is on unless the setting says otherwise, and with no settings at all it is on:
    /// a shell that cannot read its settings should still let a panel be reopened.
    #[test]
    fn the_bars_are_on_by_default() {
        let app = App::default();
        assert!(super::enabled(&app));
    }
}
