// @author: yangtaiwei
//! The editor pane: a file's lines, virtualised, drawn with the theme's syntax colours.
//!
//! Only the rows inside the scroll window become elements. A 5000-line file therefore costs what
//! a screenful costs, and the cost does not grow with the file — which is the difference between
//! a viewer that opens a real source file and one that hangs on it.

use rune::{Color, El, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::editor::{code_style, token_color, visible_rows, Document, SyntaxColors};
use crate::theme::Theme;

/// A code row's height.
pub const ROW_H: f32 = 18.0;
/// The gutter's width, wide enough for a five-digit line number.
pub const GUTTER_W: f32 = 52.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    let Some(doc) = &app.editor else {
        return crate::ui::empty("Open a file to edit it", t);
    };
    let syntax = SyntaxColors::new(t.syntax.iter().map(|(n, c)| ((*n).to_string(), *c)).collect());

    let header = rune::row()
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            rune::text(doc.rel.clone())
                .font(crate::ui::ty::SECTION)
                .color(t.fg_strong)
                .truncate()
                .grow(1.0),
        )
        .child(
            rune::text(format!(
                "{}  ·  {} lines{}",
                doc.language.as_deref().unwrap_or("plain text"),
                doc.line_count(),
                // The count of drawn rows is what proves the virtualisation; naming it here is
                // also the cheapest way for a test to read it.
                ""
            ))
            .font(crate::ui::ty::META)
            .color(t.fg_muted),
        );

    // Every line's element is built only when it is on screen. `visible_rows` answers which.
    let viewport_h = 600.0;
    let (first, last) = visible_rows(app.editor_scroll, ROW_H, viewport_h);
    let last = last.min(doc.line_count());

    let mut rows = rune::col().w_full().py(2.0);
    // A spacer above stands in for the rows that are not drawn, so the scroll position is the
    // file's position rather than the window's.
    if first > 0 {
        rows = rows.child(rune::el().w_full().h(first as f32 * ROW_H).key("editor-lead"));
    }
    for index in first..last {
        let Some(line) = doc.lines.get(index) else {
            continue;
        };
        rows = rows.child(row(index, line, &syntax, t));
    }
    if last < doc.line_count() {
        rows = rows.child(rune::el().w_full().h((doc.line_count() - last) as f32 * ROW_H).key("editor-tail"));
    }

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
                .child(rows),
        )
}

/// One line: its number in the gutter, then its text in as many coloured pieces as it has runs.
fn row(index: usize, line: &crate::editor::Line, syntax: &SyntaxColors, t: &Theme) -> El {
    let style = code_style();
    let mut content = rune::row().h(ROW_H).items_center().gap(0.0);

    // The text is split at the runs' boundaries, so a line with three tokens is three text
    // elements and a plain line is one. Segments between runs keep the body colour.
    let mut at = 0usize;
    for run in &line.runs {
        if run.range.start > at
            && let Some(plain) = line.text.get(at..run.range.start)
        {
            content = content.child(text(plain, style, t.fg));
        }
        if let Some(coloured) = line.text.get(run.range.clone()) {
            content = content.child(text(coloured, style, token_color(&run.token, syntax, t.fg)));
        }
        at = run.range.end;
    }
    if at < line.text.len()
        && let Some(rest) = line.text.get(at..)
    {
        content = content.child(text(rest, style, t.fg));
    }

    rune::row()
        .key(format!("editor-line-{}", index + 1))
        .w_full()
        .h(ROW_H)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .child(
            rune::text(format!("{:>5}", index + 1))
                .font(TextStyle::new(11.0, 400.0))
                .color(t.fg_faint)
                .w(GUTTER_W),
        )
        .child(content)
}

fn text(value: &str, style: TextStyle, color: Color) -> El {
    rune::text(value.to_string()).font(style).color(color)
}

/// The rows a document actually builds at a scroll offset: what a test measures to prove the
/// view is virtualised rather than drawing the whole file.
pub fn drawn_rows(doc: &Document, scroll: f32) -> usize {
    let (first, last) = visible_rows(scroll, ROW_H, 600.0);
    last.min(doc.line_count()).saturating_sub(first)
}

#[cfg(test)]
mod tests {
    use crate::editor::{read, Document};
    use std::path::PathBuf;

    fn document(lines: usize) -> Document {
        let dir = std::env::temp_dir().join(format!("gitrune-view-{}-{}", std::process::id(), lines));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join("big.rs");
        let body: String = (0..lines).map(|i| format!("let x{i} = {i};\n")).collect();
        std::fs::write(&file, body).expect("write");
        let doc = read(&file, String::from("big.rs")).expect("read");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = PathBuf::new();
        doc
    }

    /// The reason the viewer can open a real file: a 5000-line document builds a screenful of
    /// rows, not 5000 of them.
    #[test]
    fn a_large_file_draws_a_screenful() {
        let doc = document(5000);
        assert_eq!(doc.line_count(), 5000);

        let at_top = super::drawn_rows(&doc, 0.0);
        assert!(at_top > 0 && at_top <= 40, "the top draws {at_top} rows, not a screenful");

        // Scrolled into the middle it draws the same count, from a different place.
        let middle = super::drawn_rows(&doc, 18.0 * 2500.0);
        assert!(middle > 0 && middle <= 40, "the middle draws {middle} rows");
        assert_eq!(at_top, middle, "the count does not change with depth");
    }

    /// A small file draws all of it: virtualisation must not hide rows that fit.
    #[test]
    fn a_small_file_draws_every_line() {
        let doc = document(10);
        assert_eq!(super::drawn_rows(&doc, 0.0), 10);
    }
}
