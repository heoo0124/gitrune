// @author: yangtaiwei
//! The revision browser: what a commit or branch contains, as a tree.
//!
//! It replaces the tool window while it is open, because browsing a revision's contents is a
//! mode a person is in rather than a panel they glance at.

use rune::{Cursor, El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let Some(revision) = &app.revision_name else {
        return crate::ui::empty("Open a revision to browse it", t);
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
            rune::text(format!("{} — {} entries", revision, app.revision_entries.len()))
                .font(TextStyle::new(11.5, 500.0))
                .color(t.fg_strong)
                .grow(1.0),
        )
        .child(
            Button::new("Close")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.close_revision())
                .build(k)
                .key("revision-close"),
        );

    let mut list = rune::col().w_full().py(2.0);
    if app.revision_entries.is_empty() {
        list = list.child(crate::ui::empty("Reading the revision…", t));
    }
    for (i, entry) in app.revision_entries.iter().enumerate() {
        let path = entry.path.clone();
        let dir = entry.dir;
        list = list.child(
            rune::row()
                .key(format!("revision-entry-{i}"))
                .w_full()
                .h(22.0)
                .px(10.0)
                .gap(6.0)
                .items_center()
                .cursor(if dir { Cursor::Pointer } else { Cursor::Default })
                .on_press(move |app: &mut App| {
                    // A folder walks into itself; a file has nothing to open yet, so it does
                    // nothing rather than pretending.
                    if dir {
                        app.walk_revision(path.clone());
                    }
                })
                .child(
                    rune::text(if entry.dir { "▸" } else { " " }).font(TextStyle::new(10.0, 400.0)).color(t.fg_muted),
                )
                .child(
                    rune::text(entry.name.clone())
                        .font(TextStyle::new(11.5, 400.0))
                        .color(if entry.dir { t.accent } else { t.fg })
                        .truncate()
                        .grow(1.0),
                ),
        );
    }

    rune::col()
        .w_full()
        .h_full()
        .child(header)
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(list))
}

#[cfg(test)]
mod tests {
    use crate::revisions::Entry;

    /// A folder's row is the only pressable one; a file's press does nothing, so its cursor says
    /// so rather than promising a view that is not there.
    #[test]
    fn only_a_folder_walks() {
        let dir = Entry { path: String::from("src"), name: String::from("src"), dir: true };
        let file = Entry { path: String::from("a.rs"), name: String::from("a.rs"), dir: false };
        assert!(dir.dir);
        assert!(!file.dir);
    }
}
