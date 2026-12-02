// @author: yangtaiwei
//! The main menu bar: File, Edit, View, Git, Window, Help.
//!
//! The Tauri shell drove its menu from the backend over IPC, twelve menus deep, because it was a
//! full IDE's menu. GitRune's is smaller on purpose: `Code`, `Refactor`, `Build` and `Run` are the
//! code-development surface the product drops, so the bar keeps the five menus a Git client uses
//! and leaves the rest out rather than showing them empty.
//!
//! Every item runs a command from the registry. A menu is a second way into the same actions the
//! palette offers, not a third list of things the shell can do.

use rune::{El, TextStyle};
use rune_kit::{Kit, Menu, MenuItem};

use crate::app::App;
use crate::commands::{self, Id};
use crate::theme::Theme;

/// The bar's height.
pub const BAR_H: f32 = 26.0;

/// One menu and the commands it holds, in order. `None` is a separator.
///
/// The items are command ids, so a menu entry cannot drift from the command it names: removing a
/// command leaves the menu entry pointing at nothing, which `every_menu_entry_names_a_command`
/// fails on.
pub const MENUS: &[(&str, &[Option<Id>])] = &[
    (
        "File",
        &[
            Some(Id::ShowSettings),
            None,
            Some(Id::SaveFile),
            Some(Id::Refresh),
        ],
    ),
    (
        "Edit",
        &[
            Some(Id::Commit),
            None,
            Some(Id::Stage),
            Some(Id::Unstage),
            Some(Id::Rollback),
        ],
    ),
    (
        "View",
        &[
            Some(Id::ShowLog),
            Some(Id::ShowShelf),
            Some(Id::ToggleSplitDiff),
            Some(Id::ToggleWrap),
            None,
            Some(Id::DockToolLeft),
            Some(Id::DockToolRight),
            Some(Id::DockToolBottom),
        ],
    ),
    (
        "Git",
        &[
            Some(Id::Commit),
            None,
            Some(Id::Push),
            Some(Id::Update),
            Some(Id::Fetch),
            None,
            Some(Id::NewBranch),
            Some(Id::Merge),
            Some(Id::NewTag),
            None,
            Some(Id::ShowWorktrees),
            Some(Id::StashChanges),
            Some(Id::CompareWith),
        ],
    ),
    (
        "Window",
        &[
            Some(Id::DockTreeLeft),
            Some(Id::DockTreeRight),
            None,
            Some(Id::MoveUp),
            Some(Id::MoveDown),
        ],
    ),
    (
        "Help",
        // The two that answer "what can this do": the palette lists every command, and the
        // registry is the only complete list the shell has.
        &[Some(Id::ShowCommands)],
    ),
];

/// The menus a shell with no repository open still offers: everything that needs a repository is
/// left out rather than drawn disabled, because a menu of greyed items teaches nothing.
pub fn available(has_repository: bool) -> Vec<(&'static str, Vec<Option<Id>>)> {
    MENUS
        .iter()
        .filter_map(|(name, items)| {
            if has_repository {
                return Some((*name, items.to_vec()));
            }
            let kept: Vec<Option<Id>> = items
                .iter()
                .copied()
                .filter(|id| id.is_none_or(|id| !needs_repository(id)))
                .collect();
            // A menu whose every item is gone is not worth a heading.
            kept.iter().any(Option::is_some).then(|| (*name, kept))
        })
        .collect()
}

/// Whether a command needs a repository.
fn needs_repository(id: Id) -> bool {
    matches!(
        id,
        Id::Commit
            | Id::Refresh
            | Id::Push
            | Id::Update
            | Id::Fetch
            | Id::Rollback
            | Id::Stage
            | Id::Unstage
            | Id::ShowLog
            | Id::ShowShelf
            | Id::NewBranch
            | Id::Merge
            | Id::NewTag
            | Id::Revert
            | Id::ResetSoft
            | Id::ResetMixed
            | Id::ResetHard
            | Id::ToggleSplitDiff
            | Id::ToggleWrap
            | Id::ShowWorktrees
            | Id::StashChanges
            | Id::CompareWith
    )
}

/// The bar, drawn into the window's top edge.
pub fn build(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut bar = rune::row()
        .key("menu-bar")
        .w_full()
        .h(BAR_H)
        .px(6.0)
        .gap(2.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border);

    for (name, items) in available(app.open.is_some()) {
        let mut menu = Menu::new(format!("menu-{name}"))
            .trigger(
                rune::row()
                    .key(format!("menu-button-{name}"))
                    .h(20.0)
                    .px(8.0)
                    .items_center()
                    .radius(3.0)
                    .cursor(rune::Cursor::Pointer)
                    .child(rune::text(name).font(TextStyle::new(12.0, 400.0)).color(t.fg))
                    // A menu that is never told to open is a label: the trigger's press is what
                    // opens it, and the state it writes is what `open` reads.
                    .on_press(move |app: &mut App| app.open_main_menu()),
            )
            .open(app.main_menu.is_some())
            .at(0.0, 0.0)
            .on_close(|app: &mut App| app.close_main_menu());
        for item in items {
            menu = match item {
                None => menu.separator(),
                Some(id) => {
                    let command = commands::by_id(id);
                    let title = command.map(|c| c.title).unwrap_or("Unknown");
                    let shortcut = command.and_then(|c| c.shortcut).map(|s| s.label());
                    let label = match shortcut {
                        Some(s) => format!("{title}    {s}"),
                        None => title.to_string(),
                    };
                    menu.item(MenuItem::new(label).on_select(move |app: &mut App| {
                        app.close_main_menu();
                        app.run_command(id, crate::waker());
                    }))
                }
            };
        }
        let anchor = menu.build(k, layer);
        bar = bar.child(anchor);
    }

    // The project's name on the right, as a title bar's would be; the window has no other place
    // for it now that this bar sits above the title.
    bar = bar.child(rune::el().grow(1.0)).child(
        rune::text(app.root_label())
            .font(TextStyle::new(11.0, 400.0))
            .color(t.fg_muted),
    );
    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A menu entry names a command that exists: this is what keeps the bar from drifting away
    /// from the registry, which a plain string label would not catch.
    #[test]
    fn every_menu_entry_names_a_command() {
        for (menu, items) in MENUS {
            for id in items.iter().flatten() {
                assert!(
                    commands::by_id(*id).is_some(),
                    "{menu} names an action with no command"
                );
            }
        }
    }

    /// A separator never comes first or last, or sits beside another: a menu that opens with a
    /// line is a menu whose first group is empty.
    #[test]
    fn separators_are_between_groups() {
        for (menu, items) in MENUS {
            assert!(!items.is_empty(), "{menu} is empty");
            assert!(items.first().is_some_and(Option::is_some), "{menu} starts with a separator");
            assert!(items.last().is_some_and(Option::is_some), "{menu} ends with a separator");
            for pair in items.windows(2) {
                assert!(
                    !(pair[0].is_none() && pair[1].is_none()),
                    "{menu} has two separators in a row"
                );
            }
        }
    }

    /// Every menu has a heading, and no two share one.
    #[test]
    fn every_menu_is_named_once() {
        let mut seen = std::collections::HashSet::new();
        for (menu, _) in MENUS {
            assert!(seen.insert(*menu), "duplicate menu {menu}");
            assert!(!menu.trim().is_empty());
        }
    }

    /// Without a repository the bar keeps what works and drops what does not: a menu of greyed
    /// items teaches nothing, and a heading with nothing under it is worse.
    #[test]
    fn a_shell_without_a_repository_keeps_its_useful_menus() {
        let with = available(true);
        let without = available(false);
        assert_eq!(with.len(), MENUS.len(), "every menu shows with a repository");

        assert!(without.len() < with.len(), "some menus go away without one");
        for (name, items) in &without {
            assert!(items.iter().any(Option::is_some), "{name} kept a heading with nothing under it");
            for id in items.iter().flatten() {
                assert!(!needs_repository(*id), "{name} kept a command that needs a repository");
            }
        }
        // File survives: settings and save do not need a repository.
        assert!(without.iter().any(|(name, _)| *name == "File"));
    }
}

impl App {
    /// Opens a main-menu dropdown. Which one does not matter to the shell: the menu's own
    /// position comes from its trigger, and pressing the same button again closes it through
    /// `on_close`.
    pub fn open_main_menu(&mut self) {
        self.main_menu = Some(rune::PointerPress { x: 0.0, y: 0.0 });
    }

    /// Closes a main-menu dropdown. The menus open from their own buttons, so the state is only
    /// what  needs to clear.
    pub fn close_main_menu(&mut self) {
        self.main_menu = None;
    }
}