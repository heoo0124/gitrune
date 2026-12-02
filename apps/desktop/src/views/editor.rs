// @author: yangtaiwei
//! The editor pane: a file, edited through `rune-edit` and drawn by `text_input`.
//!
//! The text field is what does the work. `rune-edit` owns the text, the caret, the selection and
//! the undo history, and `rune::text_input` draws and scrolls it — it lays out only the rows on
//! screen, so a 5000-line file costs a screenful rather than 5000 rows. Rebuilding either here
//! would be a second, worse text editor.
//!
//! The syntax colours are `Mark::Color` marks on the model. `rune-edit`'s history records the
//! marks either side of every change, so typing inside a coloured document keeps its colours.

use rune::{Color, El, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::editor::{code_style, language_of, SyntaxColors};
use crate::theme::Theme;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    let Some(doc) = &app.editor else {
        return crate::ui::empty("Open a file to edit it", t);
    };

    let header = rune::row()
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            // A changed document says so where the name is, as an editor's tab does.
            rune::text(if doc.dirty { format!("{} •", doc.rel) } else { doc.rel.clone() })
                .font(crate::ui::ty::SECTION)
                .color(if doc.dirty { t.vcs_modified } else { t.fg_strong })
                .truncate()
                .grow(1.0),
        )
        .child(
            rune::text(format!(
                "{}  ·  {} lines",
                doc.language.as_deref().unwrap_or("plain text"),
                doc.line_count()
            ))
            .font(crate::ui::ty::META)
            .color(t.fg_muted),
        );

    // The field carries the model; every edit goes back into it, which is what gives the pane
    // undo, a caret and selection without any of it being written here.
    let field = rune::text_input(&doc.model, code_style())
        .key("editor-field")
        .w_full()
        .on_edit(|app: &mut App| {
            let Some(doc) = app.editor.as_mut() else {
                unreachable!("the field is only built while a document is open")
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
        .child(header)
        .child(
            rune::el()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec { stick_bottom: false })
                .child(field),
        )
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
pub fn can_colour(t: &Theme, path: &std::path::Path) -> bool {
    let _ = t;
    language_of(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::read;

    /// The colour table a document is given comes from the theme, and every name in it survives
    /// as a mark colour. This is the join between the theme and the model.
    #[test]
    fn the_theme_becomes_mark_colours() {
        let t = crate::theme::Theme::light();
        assert!(!t.syntax.is_empty(), "the theme carries a syntax table");
        let colours = colours(&t);
        // Every name in the table resolves to its colour.
        for (name, colour) in t.syntax.iter() {
            assert_eq!(
                crate::editor::token_color(name, &colours, t.fg),
                *colour,
                "{name} must resolve to its own colour"
            );
        }
    }
}
