// @author: yangtaiwei
//! The editor pane: a tab strip over the file that is in front.
//!
//! The text field is what does the work. `rune-edit` owns the text, the caret, the selection and
//! the undo history, and `rune::text_input` draws and scrolls it — it lays out only the rows on
//! screen, so a 5000-line file costs a screenful rather than 5000 rows.
//!
//! **The field's key carries the tab's index.** Rune keys element state, and the text field's
//! state is the model it was built with; reusing one key across two documents would leave the
//! second showing the first one's text. Each tab therefore gets its own field, and switching
//! builds the one belonging to the document that came forward.

use rune::{Color, El, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::editor::{code_style, language_of, SyntaxColors};
use crate::theme::Theme;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    if app.tabs.is_empty() {
        return crate::ui::empty("Open a file to edit it", t);
    }
    let Some(doc) = app.tabs.active() else {
        return crate::ui::empty("Open a file to edit it", t);
    };

    let strip = tab_strip(app, t);
    let status = rune::row()
        .w_full()
        .h(22.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(
            rune::text(format!(
                "{}  ·  {} lines{}",
                doc.language.as_deref().unwrap_or("plain text"),
                doc.line_count(),
                if doc.dirty { "  ·  unsaved" } else { "" }
            ))
            .font(crate::ui::ty::META)
            .color(if doc.dirty { t.vcs_modified } else { t.fg_muted }),
        );

    // The key holds the tab index so each document gets its own field, and with it its own model.
    let key = format!("editor-field-{}", app.tabs.active_index());
    let field = rune::text_input(&doc.model, code_style())
        .key(key)
        .w_full()
        .on_edit(|app: &mut App| {
            let Some(doc) = app.tabs.active_mut() else {
                unreachable!("the field is only built while a document is in front")
            };
            if !doc.dirty {
                doc.dirty = true;
            }
            &mut doc.model
        });

    rune::col()
        .w_full()
        .h_full()
        .fill(t.bg_app)
        .child(strip)
        .child(
            rune::el()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec { stick_bottom: false })
                .child(field),
        )
        .child(status)
}

/// The tab strip: one tab per open document, the front one lit, a changed one marked.
fn tab_strip(app: &App, t: &Theme) -> El {
    let mut strip = rune::row()
        .w_full()
        .h(28.0)
        .px(4.0)
        .gap(2.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border);

    for (index, doc) in app.tabs.all().iter().enumerate() {
        let active = index == app.tabs.active_index();
        let dirty = doc.dirty;
        let name = doc.rel.rsplit('/').next().unwrap_or(&doc.rel).to_string();
        strip = strip.child(
            rune::row()
                .key(format!("editor-tab-{index}"))
                .h(22.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(3.0)
                .fill(if active { t.bg_popup } else { t.bg_elev })
                .cursor(rune::Cursor::Pointer)
                .on_press(move |app: &mut App| app.select_tab(index))
                .child(
                    // A changed tab keeps its name and gains a mark, so the strip does not
                    // reflow every time a character is typed.
                    rune::text(if dirty { format!("{name} •") } else { name })
                        .font(if active { crate::ui::ty::SECTION } else { crate::ui::ty::CAPTION })
                        .color(if dirty {
                            t.vcs_modified
                        } else if active {
                            t.fg_strong
                        } else {
                            t.fg_muted
                        }),
                )
                .child(
                    rune::row()
                        .key(format!("editor-tab-close-{index}"))
                        .w(14.0)
                        .h(14.0)
                        .items_center()
                        .justify_center()
                        .radius(3.0)
                        .cursor(rune::Cursor::Pointer)
                        .on_press(move |app: &mut App| app.close_tab(index))
                        .child(rune::text("×").font(TextStyle::new(11.0, 400.0)).color(t.fg_muted)),
                ),
        );
    }
    strip
}

/// The syntax colours of a theme as the model's marks need them.
pub fn colours(t: &Theme) -> SyntaxColors {
    SyntaxColors::new(t.syntax.iter().map(|(name, colour)| ((*name).to_string(), *colour)).collect())
}

/// A file's body colour: the colour unmarked text draws in.
pub fn body(t: &Theme) -> Color {
    t.fg
}

/// Whether the document can be coloured at all: a file whose extension has no lexer keeps the
/// body colour, which is honest rather than a guess at a grammar.
pub fn can_colour(path: &std::path::Path) -> bool {
    language_of(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colour table a document is given comes from the theme, and every name in it survives
    /// as a mark colour. This is the join between the theme and the model.
    #[test]
    fn the_theme_becomes_mark_colours() {
        let t = crate::theme::Theme::light();
        assert!(!t.syntax.is_empty(), "the theme carries a syntax table");
        let colours = colours(&t);
        for (name, colour) in t.syntax.iter() {
            assert_eq!(
                crate::editor::token_color(name, &colours, t.fg),
                *colour,
                "{name} must resolve to its own colour"
            );
        }
    }

    /// A tab's name is the file's own name, not its path: a strip of three paths would not fit
    /// and would not tell three files apart any better.
    #[test]
    fn a_tab_shows_the_file_name() {
        let rel = "src/app/main.rs";
        assert_eq!(rel.rsplit('/').next(), Some("main.rs"));
        let flat = "README.md";
        assert_eq!(flat.rsplit('/').next(), Some("README.md"));
    }
}
