// @author: yangtaiwei
//! The window's top bar: which repository is open, how many changes it has, and Refresh.

use rune::{El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;

const BAR_H: f32 = 36.0;

/// The Rollback button, so the scripted tests can press it.
pub const ROLLBACK_KEY: &str = "rollback-button";

/// The View Options button.
pub const VIEW_OPTIONS_KEY: &str = "view-options-button";

pub fn build(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) -> El {
    let summary = if app.changes.is_empty() {
        String::from("no changes")
    } else {
        format!("{} change{}", app.changes.len(), if app.changes.len() == 1 { "" } else { "s" })
    };

    rune::row()
        .w_full()
        .h(BAR_H)
        .px(12.0)
        .gap(10.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(rune::text(app.root_label()).font(TextStyle::new(12.0, 500.0)).color(t.fg_secondary))
        .child(rune::text(format!("· {summary}")).font(TextStyle::new(12.0, 400.0)).color(t.fg_muted))
        .child(rune::el().grow(1.0))
        .child(
            Button::new("Refresh")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| {
                    app.notice = None;
                    app.refresh();
                })
                .build(k),
        )
        .child(
            Button::new("Rollback…")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.rollback())
                .build(k)
                .key(ROLLBACK_KEY),
        )
        // IDEA's eye: the list's View Options.
        .child(crate::views::menu::view_options(
            app,
            k,
            Button::new("View ▾")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.view_menu_open = !app.view_menu_open)
                .build(k)
                .key(VIEW_OPTIONS_KEY),
            layer,
        ))
}
