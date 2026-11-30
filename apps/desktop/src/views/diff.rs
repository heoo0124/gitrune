// @author: yangtaiwei
//! The diff pane: the selected file's unified diff, drawn by `opencode-code-view`'s viewer.

use opencode_code_view::diff::DiffViewer;
use opencode_ui::palette::pal;
use rune::{El, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    if app.changes.is_empty() {
        return empty("No changes to show", t);
    }
    if app.changes.get(app.selected).is_none() {
        return empty("No changes to show", t);
    }
    if app.current_diff().files().is_empty() {
        return empty("This file has no textual diff", t);
    }
    let _ = k;

    // The viewer brings its own scroll container and palette. Its dark palette is close enough
    // to GitRune's that the panes read as one surface.
    let p = pal(true);
    // `current_diff` follows the focused row's side of the index, so a `Staged Changes` row
    // shows HEAD↔index while the same file's `Unstaged Changes` row shows index↔worktree.
    DiffViewer::new("diff", |app: &App| app.current_diff(), |app: &mut App| app.current_diff_mut())
        .sticky_headers(false)
        .whole(true)
        .build(app, p)
}

fn empty(message: &str, t: &Theme) -> El {
    rune::col()
        .w_full()
        .h_full()
        .center()
        .fill(t.bg_app)
        .child(rune::text(message.to_string()).font(TextStyle::new(12.0, 400.0)).color(t.fg_muted))
}
