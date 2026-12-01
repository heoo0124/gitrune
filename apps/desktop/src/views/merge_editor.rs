// @author: yangtaiwei
//! The three-way merge editor for one conflicted file.
//!
//! `ide-vcs::merge_versions` gives the three stages and a merged text where the non-conflicting
//! changes are already applied and each conflict is still a `diff3` block. IDEA shows that as
//! three panes and lets the user pick per conflict; without a text editor this shell shows the
//! merged text read-only with a choice per conflict block, applied by writing the chosen side in
//! and staging the file.
//!
//! The blocks are found by their `<<<<<<<`/`|||||||`/`>>>>>>>` markers, which is what `git merge`
//! writes, so a block the user edits by hand still parses.

use rune::{El, TextStyle, Tx};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit};

use crate::app::App;
use crate::theme::Theme;

/// The editor's state for one file.
pub struct Editor {
    /// Repository-relative path.
    pub rel: String,
    /// The merged text, conflict blocks included.
    pub merged: String,
    pub conflicts: Vec<Conflict>,
    /// The side chosen for each conflict, in order.
    pub picks: Vec<crate::merge::Side>,
}

/// One conflict block in the merged text.
pub struct Conflict {
    /// The text between `<<<<<<<` and `=======`.
    pub ours: String,
    /// The base section, when the merge was run with `--diff3`.
    pub base: Option<String>,
    /// The text between `=======` and `>>>>>>>`.
    pub theirs: String,
}

/// Splits a merged text into its conflict blocks, in order.
///
/// The sections are delimited by git's markers: `<<<<<<<` opens, `|||||||` starts the base (only
/// with `--diff3`), `=======` starts the other side, and `>>>>>>>` closes. Tracking which
/// delimiter last appeared, rather than guessing from the content, is what makes a two-section
/// block (`<<<<<<<` … `=======` … `>>>>>>>`, no base) parse the same as a three-section one.
pub fn conflicts(merged: &str) -> Vec<Conflict> {
    let mut out = Vec::new();
    let mut lines = merged.lines();
    while let Some(line) = lines.next() {
        if !line.starts_with("<<<<<<<") {
            continue;
        }
        let (mut ours, mut base, mut theirs) = (Vec::new(), Vec::new(), Vec::new());
        let mut section = 0;
        for inner in lines.by_ref() {
            if inner.starts_with("|||||||") {
                section = 1;
                continue;
            }
            if inner.starts_with("=======") {
                section = 2;
                continue;
            }
            if inner.starts_with(">>>>>>>") {
                break;
            }
            match section {
                0 => ours.push(inner),
                1 => base.push(inner),
                _ => theirs.push(inner),
            }
        }
        out.push(Conflict {
            ours: ours.join("\n"),
            base: (!base.is_empty()).then(|| base.join("\n")),
            theirs: theirs.join("\n"),
        });
    }
    out
}

/// Resolves `merged` by replacing each block with `picks[i]`'s side.
pub fn resolve(merged: &str, picks: &[crate::merge::Side]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut lines = merged.lines().peekable();
    let mut next = 0;
    while let Some(line) = lines.next() {
        if !line.starts_with("<<<<<<<") {
            out.push(line.to_string());
            continue;
        }
        let mut ours = Vec::new();
        let mut theirs = Vec::new();
        // Same delimiter tracking as `conflicts`: a base section, when present, belongs to
        // neither side and is skipped.
        let mut section = 0;
        for inner in lines.by_ref() {
            if inner.starts_with("|||||||") {
                section = 1;
                continue;
            }
            if inner.starts_with("=======") {
                section = 2;
                continue;
            }
            if inner.starts_with(">>>>>>>") {
                break;
            }
            match section {
                0 => ours.push(inner),
                1 => {}
                _ => theirs.push(inner),
            }
        }
        let side = picks.get(next).copied().unwrap_or(crate::merge::Side::Ours);
        next += 1;
        let picked: Vec<String> = match side {
            crate::merge::Side::Ours => ours.iter().map(|l| (*l).to_string()).collect(),
            crate::merge::Side::Theirs => theirs.iter().map(|l| (*l).to_string()).collect(),
        };
        out.extend(picked);
    }
    let mut text = out.join("\n");
    // `lines()` dropped the trailing newline; a text file keeps one.
    if merged.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Puts the merge editor into `layer` for the file being resolved.
pub fn layer(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some(editing) = &app.merge_editor else {
        return;
    };

    let mut body = rune::col().w_full().gap(8.0).child(
        rune::text(format!(
            "{} conflict{}",
            editing.conflicts.len(),
            if editing.conflicts.len() == 1 { "" } else { "s" }
        ))
        .font(TextStyle::new(11.5, 500.0))
        .color(t.fg_secondary),
    );
    if let Some(error) = &app.merge_editor_error {
        body = body.child(rune::text(error.clone()).font(TextStyle::new(11.5, 400.0)).color(t.danger));
    }

    // One row per conflict: the two sides as buttons, and which is chosen.
    let mut list = rune::col().w_full().gap(2.0);
    for (i, conflict) in editing.conflicts.iter().enumerate() {
        let picked = editing.picks.get(i).copied().unwrap_or(crate::merge::Side::Ours);
        let preview = conflict.ours.lines().next().unwrap_or("").to_string();
        list = list.child(
            rune::row()
                .key(format!("conflict-{i}"))
                .w_full()
                .py(3.0)
                .gap(8.0)
                .items_center()
                .child(rune::text(format!("{}", i + 1)).font(TextStyle::new(11.0, 500.0)).color(t.fg_muted))
                .child(rune::text(preview).font(TextStyle::new(11.5, 400.0)).color(t.fg).truncate().grow(1.0))
                .child(side_button(i, crate::merge::Side::Ours, picked, t, k))
                .child(side_button(i, crate::merge::Side::Theirs, picked, t, k)),
        );
    }
    body = body.child(rune::el().w_full().max_h(280.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list));

    body = body.child(
        rune::row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|app: &mut App| app.close_merge_editor())
                    .build(k)
                    .key("merge-cancel"),
            )
            .child(
                Button::new("Apply and Stage")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press_tx(|app: &mut App, _tx: &mut Tx| app.apply_merge_editor())
                    .build(k)
                    .key("merge-apply"),
            ),
    );

    Dialog::new("merge-editor", format!("Resolve — {}", editing.rel))
        .open(true)
        .width(720.0)
        .fit()
        .on_close(|app: &mut App| app.close_merge_editor())
        .child(body)
        .build(k, layer);
}

fn side_button(index: usize, side: crate::merge::Side, picked: crate::merge::Side, t: &Theme, k: &Kit) -> El {
    let chosen = picked == side;
    let _ = t;
    Button::new(side.label())
        .variant(if chosen { ButtonVariant::Submit } else { ButtonVariant::Ghost })
        .control_size(ControlSize::Small)
        .on_press(move |app: &mut App| app.pick_conflict(index, side))
        .build(k)
        .key(format!("conflict-{index}-{}", side.label().replace(' ', "-")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::Side;

    const MERGED: &str = "line1\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> other\nline3\n";

    #[test]
    fn a_block_is_found_between_its_markers() {
        let found = conflicts(MERGED);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].ours, "ours");
        assert_eq!(found[0].theirs, "theirs");
        assert!(found[0].base.is_none());
    }

    /// `diff3` adds a base section between `|||||||` and `=======`; it is kept, because a
    /// three-way view needs it to explain the conflict.
    #[test]
    fn a_diff3_block_keeps_its_base() {
        let merged = "<<<<<<< HEAD\nours\n||||||| base\noriginal\n=======\ntheirs\n>>>>>>> other\n";
        let found = conflicts(merged);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].base.as_deref(), Some("original"));
    }

    #[test]
    fn resolving_takes_the_picked_side() {
        let ours = resolve(MERGED, &[Side::Ours]);
        assert_eq!(ours, "line1\nours\nline3\n");
        let theirs = resolve(MERGED, &[Side::Theirs]);
        assert_eq!(theirs, "line1\ntheirs\nline3\n");
    }

    /// Two blocks take two picks, in order.
    #[test]
    fn each_block_takes_its_own_pick() {
        let merged = "<<<<<<< a\nA1\n=======\nB1\n>>>>>>> b\nmid\n<<<<<<< a\nA2\n=======\nB2\n>>>>>>> b\n";
        let text = resolve(merged, &[Side::Theirs, Side::Ours]);
        assert_eq!(text, "B1\nmid\nA2\n");
    }

    /// A text with no conflict is returned as it came: the editor must not corrupt a file it has
    /// nothing to say about.
    #[test]
    fn a_clean_text_is_unchanged() {
        assert_eq!(resolve("a\nb\n", &[]), "a\nb\n");
        assert!(conflicts("a\nb\n").is_empty());
    }
}
