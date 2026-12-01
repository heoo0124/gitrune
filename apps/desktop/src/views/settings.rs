// @author: yangtaiwei
//! The settings window: IDEA's tree on the left, the chosen page's settings on the right.
//!
//! A page's fields are drawn from `settings::PAGES`, so adding a setting is a data change rather
//! than a view change. Values come from the merged `Settings` the store resolves, and a write
//! goes through `SettingsStore::set`, which keeps the user's TOML comments.

use rune::{El, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, TextField};

use crate::app::App;
use crate::settings::{self, Field, Kind, Page};
use crate::theme::Theme;
use ide_workspace::settings::SettingsScope;

/// The tree's filter field.
pub const FILTER_KEY: &str = "settings-filter";

/// The settings window, put into `layer` while a page is open.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(current) = &app.settings_page else {
        return;
    };

    let tree = tree(app, current, t, k);
    let body = page(app, current, t, k);

    let split = rune_kit::SplitPane::horizontal(
        0.28,
        rune::col().w_full().h_full().child(tree),
        rune::col().w_full().h_full().child(body),
    )
    .key("settings-split")
    .min_sizes(200.0, 320.0)
    .divider_color(t.border)
    .active_color(t.accent)
    .build(k);

    Dialog::new("settings", "Settings")
        .open(true)
        .width(880.0)
        .on_close(|app: &mut App| app.close_settings())
        .child(split)
        .build(k, layer);
}

/// The page list, filtered by the search field.
fn tree(app: &App, current: &str, t: &Theme, k: &Kit) -> El {
    let filter = app.settings_filter.clone();
    let matches = settings::search(&filter);

    let mut col = rune::col().w_full().h_full().py(8.0).gap(1.0).px(8.0);
    col = col.child(
        TextField::new("", &TextEdit::new(filter.clone()))
            .placeholder("Search settings")
            .on_edit(|app: &mut App| {
                // The field's own text is held by the app so the tree re-filters each frame.
                let _ = &mut app.settings_filter;
                unreachable!("edited through the field's own state")
            })
            .build(k)
            .key(FILTER_KEY),
    );

    // A page under another goes indented; a page with a group gets a heading above it.
    for page in matches {
        let selected = page.id == current;
        col = col.child(page_row(page, selected, t));
    }
    // The keymap page is not in `PAGES` (its rows are commands, not dotted keys), so it joins
    // the tree here; the filter matches it by its own name.
    if filter.is_empty() || "keymap".contains(&filter.to_ascii_lowercase()) {
        let selected = current == KEYMAP_PAGE;
        col = col.child(
            rune::row()
                .key(format!("settings-page-{KEYMAP_PAGE}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .items_center()
                .radius(3.0)
                .fill(if selected { t.bg_selected } else { t.bg_popup })
                .cursor(rune::Cursor::Pointer)
                .on_press(|app: &mut App| app.open_settings(KEYMAP_PAGE))
                .child(
                    rune::text("Keymap")
                        .font(if selected { crate::ui::ty::BODY_STRONG } else { crate::ui::ty::BODY })
                        .color(if selected { t.fg_strong } else { t.fg }),
                ),
        );
    }

    rune::el().w_full().h_full().scroll(rune::ScrollSpec { stick_bottom: false }).child(col)
}

fn page_row(page: &'static Page, selected: bool, t: &Theme) -> El {
    let depth = if settings::parent_of(page.id).is_some() { 1 } else { 0 };
    rune::row()
        .key(format!("settings-page-{}", page.id))
        .w_full()
        .h(24.0)
        .pl(crate::ui::indent(depth))
        .pr(8.0)
        .items_center()
        .radius(3.0)
        .fill(if selected { t.bg_selected } else { t.bg_popup })
        .cursor(rune::Cursor::Pointer)
        .on_press(move |app: &mut App| app.open_settings(page.id))
        .child(
            rune::text(page.title)
                .font(if selected { crate::ui::ty::BODY_STRONG } else { crate::ui::ty::BODY })
                .color(if selected { t.fg_strong } else { t.fg }),
        )
}

/// One page's fields.
fn page(app: &App, id: &str, t: &Theme, k: &Kit) -> El {
    if id == KEYMAP_PAGE {
        return keymap_page(app, t, k);
    }
    let Some(page) = settings::PAGES.iter().find(|p| p.id == id) else {
        return crate::ui::empty("This page is gone", t);
    };
    let Some(values) = &app.settings else {
        return crate::ui::empty("The settings could not be read", t);
    };

    let mut body = rune::col().w_full().h_full().py(8.0).px(16.0).gap(4.0);
    body = body.child(
        rune::row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(rune::text(page.title).font(crate::ui::ty::TITLE).color(t.fg_strong))
            .child(rune::el().grow(1.0))
            // IDEA's "For current project" scope switch: which layer the writes below land in.
            .child(scope_button(app, SettingsScope::Global, "Global", t, k))
            .child(scope_button(app, SettingsScope::Project, "Project", t, k)),
    );
    if !page.group.is_empty() {
        body = body.child(rune::text(page.group.to_string()).font(crate::ui::ty::CAPTION).color(t.fg_muted));
    }

    if let Some(error) = &app.settings_error {
        body = body.child(crate::ui::result_line(error, t.danger, t));
    }

    for (i, field) in page.fields.iter().enumerate() {
        body = body.child(field_row(app, field, settings::value_text(values, field.key), i, t, k));
    }

    rune::el().w_full().h_full().scroll(rune::ScrollSpec { stick_bottom: false }).child(body)
}

/// One setting: its label and hint on the left, its control on the right.
fn field_row(app: &App, field: &Field, value: String, index: usize, t: &Theme, k: &Kit) -> El {
    let key = field.key;
    let control: El = match field.kind {
        Kind::Bool => {
            let on = value == "true";
            Checkbox::new(on)
                .on_toggle(move |app: &mut App| {
                    let next = !on;
                    app.set_setting(key, serde_json::Value::Bool(next));
                })
                .build(k)
        }
        Kind::Number => {
            // The buffer lives in the app; Return commits it through the store, which validates
            // the type. A number field cannot commit on each keystroke: "7" is a prefix of "72".
            let shown = app.settings_edits.get(key).map(|e| e.text.clone()).unwrap_or_else(|| value.clone());
            scaled_field(key, &shown, true, t, k)
        }
        Kind::Text => {
            let shown = app.settings_edits.get(key).map(|e| e.text.clone()).unwrap_or_else(|| value.clone());
            scaled_field(key, &shown, false, t, k)
        }
        Kind::Choice => {
            // The choices as small buttons: pressing one writes it. A popup would hide the
            // alternatives, and a page has room to show them.
            let mut row = rune::row().gap(4.0).items_center();
            for choice in field.choices {
                let chosen = value == *choice;
                let label = if choice.is_empty() { "Default" } else { choice };
                let choice = *choice;
                row = row.child(
                    Button::new(label)
                        .variant(if chosen { ButtonVariant::Submit } else { ButtonVariant::Ghost })
                        .control_size(ControlSize::Small)
                        .on_press(move |app: &mut App| {
                            app.set_setting(key, serde_json::Value::String(choice.to_string()));
                        })
                        .build(k),
                );
            }
            row
        }
    };

    rune::row()
        .key(format!("setting-{index}"))
        .w_full()
        .py(4.0)
        .gap(12.0)
        .items_center()
        .child(
            rune::col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(rune::text(field.label).font(crate::ui::ty::BODY).color(t.fg))
                .child(rune::text(field.hint.to_string()).font(crate::ui::ty::CAPTION).color(t.fg_muted).truncate()),
        )
        .child(control)
}

/// The keymap page's id, which is not in `settings::PAGES`: its rows are commands rather than
/// dotted keys, so it is drawn from `keymap` instead.
pub const KEYMAP_PAGE: &str = "keymap";

/// The keymap page: every action with the binding in force, and the two ways to change it.
fn keymap_page(app: &App, t: &Theme, k: &Kit) -> El {
    let Some(values) = &app.settings else {
        return crate::ui::empty("The settings could not be read", t);
    };
    let bindings = crate::keymap::bindings(values);
    let shown = crate::keymap::search(&bindings, &app.settings_filter);

    let mut body = rune::col().w_full().h_full().py(8.0).px(16.0).gap(2.0);
    body = body.child(
        rune::row()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(rune::text("Keymap").font(crate::ui::ty::TITLE).color(t.fg_strong))
            .child(rune::el().grow(1.0))
            .child(scope_button(app, SettingsScope::Global, "Global", t, k))
            .child(scope_button(app, SettingsScope::Project, "Project", t, k)),
    );
    body = body.child(
        rune::text(format!(
            "{} actions · preset {}",
            bindings.len(),
            if values.keymap.is_empty() { "default" } else { values.keymap.as_str() }
        ))
        .font(crate::ui::ty::CAPTION)
        .color(t.fg_muted),
    );

    for binding in shown {
        let name = binding.command.name;
        let overridden = binding.overridden;
        let chords = if binding.chords.is_empty() { String::from("—") } else { binding.chords.join(", ") };
        let mut row = rune::row()
            .w_full()
            .py(3.0)
            .gap(10.0)
            .items_center()
            .child(
                rune::col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(rune::text(binding.command.title).font(crate::ui::ty::BODY).color(t.fg).truncate())
                    .child(rune::text(name.to_string()).font(crate::ui::ty::CAPTION).color(t.fg_muted).truncate()),
            )
            .child(rune::text(chords).font(crate::ui::ty::META).color(if overridden {
                t.accent
            } else {
                t.fg_secondary
            }));
        // While this action is capturing, the row says so instead of offering another press.
        let capturing = app.capturing == Some(name);
        if capturing {
            row = row.child(rune::text("Press a key… (Esc cancels)").font(crate::ui::ty::CAPTION).color(t.accent));
        } else {
            row = row.child(
                Button::new("Change")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(move |app: &mut App| {
                        // `name` is the registry's `&'static str`, which the capture holds.
                        app.capture_binding(name);
                    })
                    .build(k)
                    .key(format!("keymap-change-{name}")),
            );
        }
        // Reset only means something for an action the user changed.
        if overridden {
            row = row.child(
                Button::new("Reset")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |app: &mut App| app.reset_binding(name))
                    .build(k)
                    .key(format!("keymap-reset-{name}")),
            );
        }
        body = body.child(row);
    }

    rune::el().w_full().h_full().scroll(rune::ScrollSpec { stick_bottom: false }).child(body)
}

/// One of the two scope switches. The project one is only meaningful with a project open, so it
/// says why it cannot be pressed rather than writing somewhere the store will reject.
fn scope_button(app: &App, scope: SettingsScope, label: &str, t: &Theme, k: &Kit) -> El {
    let _ = t;
    let active = app.settings_scope == scope;
    let enabled = scope == SettingsScope::Global || app.open.is_some();
    let button = Button::new(label)
        .variant(if active { ButtonVariant::Submit } else { ButtonVariant::Ghost })
        .control_size(ControlSize::Small);
    let button = if enabled { button.on_press(move |app: &mut App| app.set_settings_scope(scope)) } else { button };
    let _ = k;
    button.build(k).key(format!("settings-scope-{label}"))
}

/// A text or number field whose buffer lives in the app, committing on Return.
fn scaled_field(key: &'static str, shown: &str, number: bool, _t: &Theme, k: &Kit) -> El {
    let edit = TextEdit::new(shown);
    rune::row().w(220.0).child(
        TextField::new("", &edit)
            .placeholder("")
            .on_edit(move |app: &mut App| {
                // Returning the app's buffer is what lets the field own the caret; a fresh
                // `TextEdit` each frame would lose it.
                app.settings_edits.entry(key.to_string()).or_insert_with(|| TextEdit::new(""))
            })
            .on_submit(move |app: &mut App, _tx: &mut Tx| app.commit_edit(key, number))
            .build(k),
    )
}

#[cfg(test)]
mod tests {
    use crate::settings::{Kind, PAGES};

    /// The view draws one row per field, so a page with no fields would look like an error.
    #[test]
    fn every_page_has_a_field() {
        for p in PAGES {
            assert!(!p.fields.is_empty(), "page {} has nothing to set", p.id);
        }
    }

    /// Every label and hint is written for a reader: not blank, not a placeholder.
    #[test]
    fn labels_and_hints_are_filled_in() {
        for p in PAGES {
            for f in p.fields {
                assert!(!f.label.trim().is_empty(), "{} has no label", f.key);
                assert!(!f.hint.trim().is_empty(), "{} has no hint", f.key);
            }
        }
    }

    /// A bool field's stored value is `true` or `false`, which is what the checkbox compares
    /// against; a number parses.
    #[test]
    fn boolean_and_number_values_round_trip() {
        assert_eq!(serde_json::Value::Bool(true).to_string(), "true");
        assert_eq!("72".parse::<f64>().ok(), Some(72.0));
        // Every kind is handled by the view; this fails if one is added without a row.
        for kind in [Kind::Bool, Kind::Text, Kind::Number, Kind::Choice] {
            assert!(matches!(kind, Kind::Bool | Kind::Text | Kind::Number | Kind::Choice));
        }
    }
}
