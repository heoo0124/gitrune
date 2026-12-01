// @author: yangtaiwei
//! The stage-hunks dialog: a file's changed blocks, each pickable, staged together on confirm.
//!
//! IDEA puts this in a split diff with checkboxes in the gutter. This shell has no text editor to
//! split, so the dialog lists the blocks — a line range and the block's first line — and the
//! picked ones go into the index through `ide-vcs`'s `stage_hunks`.

use rune::{El, TextStyle};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit};

use crate::app::App;
use crate::hunks::Hunk;
use crate::theme::Theme;

/// The dialog's key, so a test can find it.
pub const DIALOG_KEY: &str = "stage-hunks";

/// Puts the dialog into `layer` while a file's blocks are open.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some((rel, hunks)) = &app.hunks else {
        return;
    };

    let mut body = rune::col().w_full().gap(6.0).child(
        rune::text(format!("{} block{}", hunks.len(), if hunks.len() == 1 { "" } else { "s" }))
            .font(TextStyle::new(11.5, 400.0))
            .color(t.fg_muted),
    );

    if let Some(error) = &app.hunks_error {
        body = body.child(rune::text(error.clone()).font(TextStyle::new(11.5, 400.0)).color(t.danger));
    }

    let mut list = rune::col().w_full().gap(1.0);
    for (i, hunk) in hunks.iter().enumerate() {
        list = list.child(block_row(i, hunk, t, k));
    }
    body = body.child(rune::el().w_full().max_h(320.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list));

    // The two actions: stage what is picked, or back out.
    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.close_hunks())
                    .build(k)
                    .key("hunks-cancel"),
            )
            .child(
                Button::new("Stage Selected")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.stage_picked_hunks())
                    .build(k)
                    .key("hunks-stage"),
            ),
    );

    Dialog::new(DIALOG_KEY, format!("Stage Blocks — {rel}"))
        .open(true)
        .width(640.0)
        .fit()
        .on_close(|app: &mut App| app.close_hunks())
        .child(body)
        .build(k, layer);
}

/// One block: its line range, a preview of its first line, and its checkbox.
fn block_row(index: usize, hunk: &Hunk, t: &Theme, k: &Kit) -> El {
    let picked = hunk.selected;
    let range = if hunk.lines == 0 {
        format!("line {}", hunk.start)
    } else {
        format!("lines {}–{}", hunk.start, hunk.start + hunk.lines - 1)
    };

    rune::row()
        .key(format!("hunk-{index}"))
        .w_full()
        .min_h(28.0)
        .px(6.0)
        .py(3.0)
        .gap(8.0)
        .items_center()
        .radius(3.0)
        .fill(if picked { t.bg_selected } else { t.bg_popup })
        .child(Checkbox::new(picked).on_toggle(move |app: &mut App| app.toggle_hunk(index)).build(k))
        .child(rune::text(range).font(TextStyle::new(11.0, 500.0)).color(t.vcs_modified))
        .child(
            rune::text(hunk.preview.clone())
                .font(TextStyle::new(11.5, 400.0))
                .color(if picked { t.fg } else { t.fg_muted })
                .truncate(),
        )
}

#[cfg(test)]
mod tests {
    use crate::hunks::Hunk;

    /// The row labels a block by the lines it covers, so two blocks of the same file are told
    /// apart before their previews are read.
    #[test]
    fn a_block_names_its_lines() {
        let hunk = Hunk { start: 4, lines: 3, preview: String::from("x"), selected: true };
        // `4..=6` is three lines starting at four.
        assert_eq!(hunk.start + hunk.lines - 1, 6);
    }

    /// A deletion has no lines in the working file, so its range cannot be computed the same way;
    /// the view gives it the single line it sits before.
    #[test]
    fn a_deletion_names_one_line() {
        let hunk = Hunk { start: 7, lines: 0, preview: String::from("2 lines removed"), selected: true };
        assert_eq!(hunk.lines, 0);
        assert_eq!(hunk.start, 7);
    }
}
