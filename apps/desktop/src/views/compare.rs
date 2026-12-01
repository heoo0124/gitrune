// @author: yangtaiwei
//! The comparison window: the files that differ between the branch and another revision, with
//! the focused file's diff beside them.
//!
//! IDEA's "Changes Between" is this: a list of files and the diff of the one you pick. The
//! comparison is against the merge base, so the list is what would land, not everything the other
//! branch has done since it forked.

use rune::{Cursor, El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let Some(comparison) = &app.comparison else {
        return crate::ui::empty("Compare with a branch to see what differs", t);
    };

    let header = rune::row()
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            rune::text(format!(
                "{} file{} versus {} (from the merge base {})",
                comparison.files.len(),
                if comparison.files.len() == 1 { "" } else { "s" },
                comparison.against,
                comparison.base
            ))
            .font(TextStyle::new(11.5, 400.0))
            .color(t.fg_secondary)
            .truncate()
            .grow(1.0),
        )
        .child(
            Button::new("Close")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.close_compare())
                .build(k)
                .key("compare-close"),
        );

    if comparison.files.is_empty() {
        return rune::col().w_full().h_full().child(header).child(crate::ui::empty("No differences", t));
    }

    let mut list = rune::col().w_full().py(2.0);
    for (i, file) in comparison.files.iter().enumerate() {
        let selected = app.compare_selected == i;
        let path = file.path.clone();
        list = list.child(
            rune::row()
                .key(format!("compare-file-{i}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .fill(crate::ui::row_fill(selected, t))
                .cursor(Cursor::Pointer)
                .on_press(move |app: &mut App| app.select_compare_file(i))
                .child(
                    rune::text(file.mark.to_string())
                        .font(TextStyle::new(11.0, 600.0))
                        .color(match file.mark {
                            "A" => t.vcs_added,
                            "D" => t.danger,
                            _ => t.vcs_modified,
                        })
                        .w(12.0),
                )
                .child(rune::text(path).font(TextStyle::new(11.5, 400.0)).color(t.fg).truncate().grow(1.0))
                .child(
                    rune::text(format!("+{} −{}", file.added, file.deleted))
                        .font(TextStyle::new(10.0, 400.0))
                        .color(t.fg_muted),
                ),
        );
    }

    let list = rune::col()
        .w(420.0)
        .h_full()
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list));

    rune::col().w_full().h_full().child(header).child(
        rune::row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(list)
            .child(crate::ui::vhairline(t))
            .child(compare_diff(app, t)),
    )
}

/// The focused file's diff, drawn by the same viewer the change list uses.
fn compare_diff(app: &App, t: &Theme) -> El {
    if app.compare_diff.files().is_empty() {
        return crate::ui::empty("Reading the diff…", t);
    }
    let p = opencode_ui::palette::pal(true);
    opencode_code_view::diff::DiffViewer::new(
        "compare-diff",
        |app: &App| &app.compare_diff,
        |app: &mut App| &mut app.compare_diff,
    )
    .whole(true)
    .build(app, p)
}

#[cfg(test)]
mod tests {
    use crate::compare::File;

    /// The file's mark decides its colour and its letter; a letter nothing recognises must still
    /// draw, which is why the fallback is the modified mark rather than a panic.
    #[test]
    fn a_file_carries_a_mark_and_counts() {
        let file = File { path: String::from("a.rs"), mark: "A", added: 3, deleted: 0 };
        assert_eq!(file.mark, "A");
        assert_eq!(file.added, 3);
    }
}
