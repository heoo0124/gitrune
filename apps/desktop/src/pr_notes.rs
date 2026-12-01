// @author: yangtaiwei
//! Line notes for a pull request's diff: what `DiffViewer` asks the shell about a line, answered
//! from the comments already read.
//!
//! `LineNotes` has eight methods because Desktop's controller drives a whole comment workflow —
//! selection handoff, the gutter's `+`, a draft box. This shell's workflow is simpler: comments
//! are read from GitHub and drawn, and a comment is written in one box that the press on a line
//! opens. So the gesture methods are no-ops here and say so, rather than pretending to drive a
//! selection machine that does not exist.

use std::rc::Rc;

use opencode_code_view::notes::{Handoff, LineNotes, LineRange};
use opencode_ui::palette::Pal;
use rune::{El, TextStyle, Tx};
use rune_kit::diff::Side;

use crate::app::App;

/// Notes that read `App::pr_line_comments`.
pub struct PrNotes;

/// The side a `LineNotes` side means, as the shell stores it.
fn side_key(side: Side) -> &'static str {
    match side {
        Side::Old => "LEFT",
        Side::New => "RIGHT",
    }
}

impl LineNotes<App> for PrNotes {
    fn text_selection(
        &self,
        _s: &mut App,
        _viewer: &str,
        _dragging: bool,
        _selected: Option<(&str, LineRange, bool)>,
        _tx: &mut Tx,
    ) {
        // Selecting a range here does not open a comment box: the shell opens one from the line's
        // own press, which is the smaller gesture for a review of a diff.
    }

    /// Changes whenever the comments do, so the rows re-read them.
    fn version(&self, s: &App, path: &str) -> u64 {
        let count = s.pr_line_comments.iter().filter(|c| c.path == path).count();
        count as u64
    }

    fn commented(&self, s: &App, path: &str, side: Side, line: u32) -> bool {
        s.pr_line_comments.iter().any(|c| c.path == path && c.line == Some(line) && c.side == side_key(side))
    }

    fn annotations(&self, s: &App, _p: &Pal, path: &str, side: Side, line: u32) -> Vec<El> {
        s.pr_line_comments
            .iter()
            .filter(|c| c.path == path && c.line == Some(line) && c.side == side_key(side))
            .map(|c| {
                rune::row()
                    .w_full()
                    .py(3.0)
                    .px(12.0)
                    .gap(8.0)
                    .items_start()
                    .child(rune::text(c.author.clone()).font(TextStyle::new(11.0, 500.0)).color(_p.accent))
                    .child(rune::text(c.body.clone()).font(TextStyle::new(11.5, 400.0)).color(_p.text).wrap())
            })
            .collect()
    }

    /// A selection's gesture end carries nothing this shell acts on.
    fn handoff(&self, _s: &mut App, _path: &str, _h: Handoff, _tx: &mut Tx) {}

    /// The gutter's `+` opens the comment box on that line.
    fn plus(&self, s: &mut App, path: &str, side: Option<Side>, line: u32, _tx: &mut Tx) {
        let side = side.map(side_key).unwrap_or("RIGHT").to_string();
        s.start_comment(path.to_string(), line, side);
    }

    fn plus_quiet(&self, _s: &App) -> bool {
        false
    }

    fn pointer_moved(&self, _s: &mut App, _tx: &mut Tx) {}
}

/// The notes as the viewer wants them.
pub fn notes() -> Rc<dyn LineNotes<App>> {
    Rc::new(PrNotes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::LineComment;

    fn app_with(comments: Vec<LineComment>) -> App {
        let mut app = App::default();
        app.pr_line_comments = comments;
        app
    }

    fn comment(path: &str, line: u32, side: &str) -> LineComment {
        LineComment {
            path: path.into(),
            line: Some(line),
            side: side.into(),
            body: String::from("x"),
            author: String::from("a"),
        }
    }

    /// A comment is found only on its own file, line and side: a right-side comment must not
    /// appear beside the same number on the left.
    #[test]
    fn a_comment_belongs_to_one_side_of_one_line() {
        let app = app_with(vec![comment("a.rs", 10, "RIGHT")]);
        let notes = PrNotes;
        assert!(notes.commented(&app, "a.rs", Side::New, 10));
        assert!(!notes.commented(&app, "a.rs", Side::Old, 10));
        assert!(!notes.commented(&app, "b.rs", Side::New, 10));
        assert!(!notes.commented(&app, "a.rs", Side::New, 11));
    }

    /// An outdated comment (`line: None`) is not drawn on any line: GitHub no longer knows where
    /// it belongs, and guessing would put it under the wrong code.
    #[test]
    fn an_outdated_comment_is_not_placed() {
        let mut c = comment("a.rs", 1, "RIGHT");
        c.line = None;
        let app = app_with(vec![c]);
        assert!(!PrNotes.commented(&app, "a.rs", Side::New, 1));
    }

    /// Every annotation on a line is returned, in the order read: a line can carry a thread.
    #[test]
    fn a_line_can_carry_several_annotations() {
        let app = app_with(vec![comment("a.rs", 4, "RIGHT"), comment("a.rs", 4, "RIGHT")]);
        let p = opencode_ui::palette::pal(true);
        assert_eq!(PrNotes.annotations(&app, p, "a.rs", Side::New, 4).len(), 2);
        assert_eq!(PrNotes.annotations(&app, p, "a.rs", Side::New, 5).len(), 0);
    }

    /// The version moves when the comments do, which is what makes the viewer re-read them.
    #[test]
    fn the_version_follows_the_comments() {
        let empty = app_with(Vec::new());
        let one = app_with(vec![comment("a.rs", 1, "RIGHT")]);
        assert_ne!(PrNotes.version(&empty, "a.rs"), PrNotes.version(&one, "a.rs"));
    }
}
