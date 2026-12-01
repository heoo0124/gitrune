// @author: yangtaiwei
//! The blame view: a file's lines with the commit that last changed each, grouped into runs.
//!
//! IDEA draws this in an editor's gutter. This shell has no editor, so the file is a list: the
//! run's commit on the left of each block, the lines on the right — the same reading, in the same
//! order, without a text view to put it beside.

use rune::{El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;

/// How wide the commit column is.
pub const GUTTER_W: f32 = 220.0;
const LINE_H: f32 = 18.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let Some(path) = &app.blame_path else {
        return crate::ui::empty("Select a file, then Blame", t);
    };

    let header = rune::row()
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(rune::text(format!("Blame — {path}")).font(crate::ui::ty::SECTION).color(t.fg_strong).grow(1.0))
        .child(
            Button::new("Close")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.close_blame())
                .build(k)
                .key("blame-close"),
        );

    if app.blame_lines.is_empty() {
        // A file with an uncommitted line has no blame for it yet, and an empty list is also
        // what a read in flight looks like; the status bar says which.
        return rune::col().w_full().h_full().child(header).child(crate::ui::empty("Reading blame…", t));
    }

    let runs = crate::blame::runs(&app.blame_lines);
    let mut list = rune::col().w_full().py(4.0);
    let mut line_no = 1u32;
    for (i, run) in runs.iter().enumerate() {
        let first = run.start;
        for offset in 0..run.lines {
            let index = (first + offset - 1) as usize;
            let Some(line) = app.blame_lines.get(index) else {
                continue;
            };
            // Only the run's first line carries the commit: repeating it per line is the noise
            // every blame gutter exists to avoid.
            let gutter = if offset == 0 {
                rune::col()
                    .w(GUTTER_W)
                    .gap(0.0)
                    .child(
                        rune::text(run.commit.chars().take(8).collect::<String>())
                            .font(TextStyle::new(10.5, 500.0))
                            .color(t.accent),
                    )
                    .child(
                        rune::text(format!("{} {}", run.author, run.day))
                            .font(TextStyle::new(10.0, 400.0))
                            .color(t.fg_muted)
                            .truncate(),
                    )
            } else {
                rune::col().w(GUTTER_W)
            };

            list = list.child(
                rune::row()
                    .key(format!("blame-line-{line_no}"))
                    .w_full()
                    .h(LINE_H)
                    .px(8.0)
                    .gap(8.0)
                    .items_center()
                    // A faint rule between runs, so a block change is visible without reading.
                    .border_sides(if offset == 0 && i > 0 { [1.0, 0.0, 0.0, 0.0] } else { [0.0; 4] }, t.border)
                    .child(
                        rune::text(format!("{line_no:>4}")).font(TextStyle::new(10.0, 400.0)).color(t.fg_faint).w(30.0),
                    )
                    .child(gutter)
                    .child(
                        rune::text(line.text.clone())
                            .font(TextStyle::new(11.5, 400.0))
                            .color(t.fg)
                            .truncate()
                            .grow(1.0),
                    ),
            );
            line_no += 1;
        }
    }

    rune::col()
        .w_full()
        .h_full()
        .child(header)
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list))
}

#[cfg(test)]
mod tests {
    use crate::blame::{Line, runs};

    fn line(commit: &str) -> Line {
        Line {
            text: String::from("x"),
            commit: commit.to_string(),
            author: String::from("a"),
            summary: String::new(),
            day: String::new(),
        }
    }

    /// The view draws one row per line and only the run's first row carries the commit, so the
    /// number of rows is the number of lines — a run's length must not shrink the list.
    #[test]
    fn every_line_is_a_row() {
        let lines = vec![line("1"), line("1"), line("1"), line("2")];
        let runs = runs(&lines);
        let rows: u32 = runs.iter().map(|r| r.lines).sum();
        assert_eq!(rows, lines.len() as u32, "a run covers its lines, it does not replace them");
    }

    /// The line numbers the view draws are the file's, counting from one, across runs.
    #[test]
    fn line_numbers_count_across_runs() {
        let lines = vec![line("1"), line("2"), line("2")];
        let runs = runs(&lines);
        let mut expected = 1;
        for run in runs {
            assert_eq!(run.start, expected);
            expected += run.lines;
        }
        assert_eq!(expected, 4, "three lines end at four");
    }
}
