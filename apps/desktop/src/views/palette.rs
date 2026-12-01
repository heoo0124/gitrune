// @author: yangtaiwei
//! The command palette: ⌘⇧P, IDEA's searchable list of every action.
//!
//! It reads `commands::search`, so a command that exists is listed without the palette knowing
//! about it. The filter is a plain substring: the list is small enough (30-odd) that ranking by
//! fuzzy match would add a mode without adding reach.

use rune::{El, TextEdit, TextStyle};
use rune_kit::{Dialog, Kit, TextField};

use crate::app::App;
use crate::commands;
use crate::theme::Theme;

/// The palette's field, focused when it opens.
pub const FILTER_KEY: &str = "palette-filter";

/// The palette's state, held by the app while it is open.
pub struct State {
    pub filter: TextEdit,
    /// The row the arrows are on.
    pub selected: usize,
}

impl State {
    pub fn new() -> Self {
        Self { filter: TextEdit::new(""), selected: 0 }
    }

    pub fn value(&self) -> String {
        self.filter.text.clone()
    }
}

/// Puts the palette into `layer` while it is open.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(state) = &app.palette else {
        return;
    };
    let filter = state.value();
    let matches = commands::search(&filter);

    // The field, then one row per command that matches.
    let mut body = rune::col().w_full().gap(6.0).child(
        TextField::new("", &state.filter)
            .placeholder("Type a command")
            .on_edit(|app: &mut App| {
                app.palette_filter_changed();
                match app.palette.as_mut() {
                    Some(p) => &mut p.filter,
                    None => unreachable!("the palette is open"),
                }
            })
            .build(k)
            .key(FILTER_KEY),
    );

    let mut list = rune::col().w_full().gap(1.0);
    if matches.is_empty() {
        list = list.child(
            rune::row()
                .w_full()
                .h(24.0)
                .px(8.0)
                .items_center()
                .child(rune::text("No matching commands").font(TextStyle::new(11.5, 400.0)).color(t.fg_muted)),
        );
    }
    for (i, command) in matches.iter().enumerate() {
        let selected = i == state.selected;
        let id = command.id;
        let shortcut = command.shortcut.map(|s| s.label()).unwrap_or_default();
        list = list.child(
            rune::row()
                .key(format!("palette-{i}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .radius(3.0)
                .fill(if selected { t.bg_selected } else { t.bg_popup })
                .cursor(rune::Cursor::Pointer)
                .on_press(move |app: &mut App| app.run_palette_command(id, crate::waker()))
                .child(
                    rune::text(command.title)
                        .font(TextStyle::new(12.0, if selected { 500.0 } else { 400.0 }))
                        .color(if selected { t.fg_strong } else { t.fg })
                        .grow(1.0),
                )
                .child(rune::text(shortcut).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted)),
        );
    }
    body = body.child(rune::el().w_full().max_h(320.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list));

    Dialog::new("palette", "Commands")
        .open(true)
        .width(520.0)
        .fit()
        .on_close(|app: &mut App| app.close_palette())
        .child(body)
        .build(k, layer);
}
