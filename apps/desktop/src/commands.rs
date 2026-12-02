// @author: yangtaiwei
//! The command registry: every action the shell can run, with its id, title and shortcut.
//!
//! Before this, `on_key` was one match and the toolbar built its own buttons, so an action's
//! shortcut, its name and its button were three separate facts that could drift. A command
//! gives them one home: a shortcut looks up the command, the command palette lists it, and a
//! toolbar button can be built from it.
//!
//! This is the shape IDEA's action system has, and the one the plan's phase A needs before the
//! settings pages and the GitHub surface (about 35,000 more lines) are worth building.

use rune::Waker;

use crate::app::{App, Tab};

/// What a command does. It is a plain enum rather than a closure so a command can be compared
/// and named, and so the registry is a `const`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Commit,
    FocusMessage,
    Refresh,
    Push,
    Update,
    Fetch,
    Rollback,
    Stage,
    Unstage,
    ShowHistory,
    Shelve,
    StageHunk,
    DeleteBranch,
    RenameBranch,
    NewBranch,
    NewTag,
    Merge,
    CherryPick,
    Revert,
    ResetSoft,
    ResetMixed,
    ResetHard,
    ToggleByDirectory,
    ToggleByStaging,
    ToggleSplitDiff,
    ToggleWrap,
    ShowLocalChanges,
    ShowLog,
    ShowShelf,
    MoveDown,
    MoveUp,
    /// The command palette itself.
    ShowCommands,
    /// The settings window.
    ShowSettings,
    /// The worktree list.
    ShowWorktrees,
    /// The tool window on the left.
    DockToolLeft,
    /// The tool window on the right.
    DockToolRight,
    /// The tool window along the bottom.
    DockToolBottom,
    /// The project tree on the left.
    DockTreeLeft,
    /// The project tree on the right.
    DockTreeRight,
    /// Compare HEAD with a branch or revision.
    CompareWith,
    /// Browse a revision's tree.
    BrowseRevision,
    /// Write the open document back to disk.
    SaveFile,
    /// Stash every change, untracked files included.
    StashChanges,
}

/// One command's static description.
pub struct Command {
    pub id: Id,
    /// IDEA's dotted action id, so a keymap and the settings pages can name it.
    pub name: &'static str,
    pub title: &'static str,
    /// The default shortcut: a letter, or a digit, pressed with the platform's primary
    /// modifier, or a bare key name for the arrows.
    pub shortcut: Option<Shortcut>,
}

/// A default binding. Only the shapes the shell uses: a primary-modifier key, or a bare key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shortcut {
    /// ⌘ plus this character (`Key::Command`).
    Command(char),
    /// ⌘↩, which arrives as text rather than as a command key.
    CommandEnter,
    Up,
    Down,
    /// ⌘Z and ⇧⌘Z, which belong to the editor's model rather than to a command of the shell's.
    Undo,
    Redo,
}

impl Shortcut {
    /// How the palette shows it.
    pub fn label(self) -> String {
        match self {
            Shortcut::Command(c) => format!("⌘{}", c.to_ascii_uppercase()),
            Shortcut::CommandEnter => String::from("⌘↩"),
            Shortcut::Up => String::from("↑"),
            Shortcut::Down => String::from("↓"),
            Shortcut::Undo => String::from("⌘Z"),
            Shortcut::Redo => String::from("⇧⌘Z"),
        }
    }
}

/// Every command, in the order the palette lists them.
pub const COMMANDS: &[Command] = &[
    Command { id: Id::Commit, name: "vcs.commit", title: "Commit", shortcut: Some(Shortcut::CommandEnter) },
    Command {
        id: Id::FocusMessage,
        name: "vcs.commit.focus-message",
        title: "Focus Commit Message",
        shortcut: Some(Shortcut::Command('k')),
    },
    Command { id: Id::Refresh, name: "vcs.refresh", title: "Refresh", shortcut: Some(Shortcut::Command('r')) },
    Command { id: Id::Push, name: "vcs.push", title: "Push", shortcut: None },
    Command { id: Id::Update, name: "vcs.update", title: "Update Project", shortcut: None },
    Command { id: Id::Fetch, name: "vcs.fetch", title: "Fetch", shortcut: None },
    Command { id: Id::Rollback, name: "vcs.rollback", title: "Rollback", shortcut: None },
    Command { id: Id::Stage, name: "vcs.stage", title: "Stage", shortcut: None },
    Command { id: Id::Unstage, name: "vcs.unstage", title: "Unstage", shortcut: None },
    Command { id: Id::ShowHistory, name: "vcs.show-history", title: "Show History", shortcut: None },
    Command { id: Id::Shelve, name: "vcs.shelve", title: "Shelve Changes", shortcut: None },
    Command { id: Id::StageHunk, name: "vcs.stage-hunk", title: "Stage Hunk", shortcut: None },
    Command { id: Id::NewBranch, name: "vcs.branch.new", title: "New Branch", shortcut: None },
    Command { id: Id::RenameBranch, name: "vcs.branch.rename", title: "Rename Branch", shortcut: None },
    Command { id: Id::DeleteBranch, name: "vcs.branch.delete", title: "Delete Branch", shortcut: None },
    Command { id: Id::Merge, name: "vcs.merge", title: "Merge Branch", shortcut: None },
    Command { id: Id::NewTag, name: "vcs.tag.new", title: "New Tag", shortcut: None },
    Command { id: Id::CherryPick, name: "vcs.cherry-pick", title: "Cherry-Pick", shortcut: None },
    Command { id: Id::Revert, name: "vcs.revert", title: "Revert Commit", shortcut: None },
    Command { id: Id::ResetSoft, name: "vcs.reset.soft", title: "Reset Branch Here (Soft)", shortcut: None },
    Command { id: Id::ResetMixed, name: "vcs.reset.mixed", title: "Reset Branch Here (Mixed)", shortcut: None },
    Command { id: Id::ResetHard, name: "vcs.reset.hard", title: "Reset Branch Here (Hard)", shortcut: None },
    Command { id: Id::ToggleByDirectory, name: "vcs.group.by-directory", title: "Group by Directory", shortcut: None },
    Command { id: Id::ToggleByStaging, name: "vcs.group.by-staging", title: "Group by Staging State", shortcut: None },
    Command { id: Id::ToggleSplitDiff, name: "vcs.diff.split", title: "Side-by-Side Diff", shortcut: None },
    Command { id: Id::ToggleWrap, name: "vcs.diff.wrap", title: "Wrap Lines", shortcut: None },
    Command {
        id: Id::ShowLocalChanges,
        name: "vcs.tab.local-changes",
        title: "Local Changes",
        shortcut: Some(Shortcut::Command('1')),
    },
    Command { id: Id::ShowLog, name: "vcs.tab.log", title: "Log", shortcut: Some(Shortcut::Command('2')) },
    Command { id: Id::ShowShelf, name: "vcs.tab.shelf", title: "Shelf", shortcut: Some(Shortcut::Command('3')) },
    Command { id: Id::MoveDown, name: "vcs.list.down", title: "Next Row", shortcut: Some(Shortcut::Down) },
    Command { id: Id::MoveUp, name: "vcs.list.up", title: "Previous Row", shortcut: Some(Shortcut::Up) },
    Command {
        id: Id::ShowCommands,
        name: "workbench.show-commands",
        title: "Show All Commands",
        shortcut: Some(Shortcut::Command('p')),
    },
    Command { id: Id::ShowWorktrees, name: "vcs.worktrees", title: "Worktrees", shortcut: None },
    Command { id: Id::DockToolLeft, name: "window.dock.tool.left", title: "Dock Tool Window Left", shortcut: None },
    Command { id: Id::DockToolRight, name: "window.dock.tool.right", title: "Dock Tool Window Right", shortcut: None },
    Command {
        id: Id::DockToolBottom,
        name: "window.dock.tool.bottom",
        title: "Dock Tool Window Bottom",
        shortcut: None,
    },
    Command { id: Id::DockTreeLeft, name: "window.dock.tree.left", title: "Dock Project Tree Left", shortcut: None },
    Command { id: Id::DockTreeRight, name: "window.dock.tree.right", title: "Dock Project Tree Right", shortcut: None },
    Command { id: Id::CompareWith, name: "vcs.compare.with", title: "Compare with Branch…", shortcut: None },
    Command { id: Id::BrowseRevision, name: "vcs.revision.browse", title: "Browse Revision…", shortcut: None },
    Command { id: Id::SaveFile, name: "editor.save", title: "Save File", shortcut: Some(Shortcut::Command('s')) },
    Command { id: Id::StashChanges, name: "vcs.stash.changes", title: "Stash Changes", shortcut: None },
    Command {
        id: Id::ShowSettings,
        name: "workbench.settings",
        title: "Open Settings",
        shortcut: Some(Shortcut::Command(',')),
    },
];

/// The command with `name`, for a keymap or a menu.
pub fn by_name(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// The command a shortcut is bound to.
/// The command with this id, for the menu bar and the tests that keep it honest.
pub fn by_id(id: Id) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

pub fn by_shortcut(shortcut: Shortcut) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.shortcut == Some(shortcut))
}

/// The commands whose title contains `needle`, case-insensitively: the palette's filter.
pub fn search(needle: &str) -> Vec<&'static Command> {
    let needle = needle.to_ascii_lowercase();
    COMMANDS.iter().filter(|c| c.title.to_ascii_lowercase().contains(&needle)).collect()
}

impl App {
    /// Runs a command.
    ///
    /// Commands that need the worker waker take it here rather than storing it, so the registry
    /// stays a `const` and the app owns the one waker.
    pub fn run_command(&mut self, id: Id, waker: Waker) {
        match id {
            Id::Commit => {
                self.commit();
            }
            Id::FocusMessage => {}
            Id::Refresh => {
                self.notice = None;
                self.refresh();
            }
            Id::Push => self.push_only(waker),
            Id::Update => self.pull(waker),
            Id::Fetch => self.fetch(waker),
            Id::Rollback => self.rollback(),
            Id::Stage => self.stage_selected(),
            Id::Unstage => self.unstage_selected(),
            Id::ShowHistory => {
                if let Some(rel) = self.changes.get(self.selected).map(|c| c.rel.clone()) {
                    self.show_file_history(rel);
                }
            }
            Id::Shelve => self.shelve_selected(waker),
            Id::StageHunk => self.open_hunks(),
            Id::NewBranch => self.open_name_dialog(crate::views::dialog::Purpose::NewBranch),
            Id::RenameBranch => self.open_name_dialog(crate::views::dialog::Purpose::RenameBranch),
            Id::DeleteBranch => {
                if let Some(other) = self.branches.iter().find(|b| !b.current).map(|b| b.name.clone()) {
                    self.delete_branch(other, true);
                }
            }
            Id::Merge => {
                if let Some(other) = self.branches.iter().find(|b| !b.current).map(|b| b.name.clone()) {
                    self.merge_branch(other, waker);
                }
            }
            Id::NewTag => self.open_name_dialog(crate::views::dialog::Purpose::NewTag),
            Id::CherryPick => self.run_history_op(crate::history_ops::Operation::CherryPick, waker),
            Id::Revert => self.run_history_op(crate::history_ops::Operation::Revert, waker),
            Id::ResetSoft => self.run_history_op(crate::history_ops::Operation::ResetSoft, waker),
            Id::ResetMixed => self.run_history_op(crate::history_ops::Operation::ResetMixed, waker),
            Id::ResetHard => self.run_history_op(crate::history_ops::Operation::ResetHard, waker),
            Id::ToggleByDirectory => self.toggle_by_directory(),
            Id::ToggleByStaging => self.toggle_by_staging(),
            Id::ToggleSplitDiff => self.toggle_diff_split(),
            Id::ToggleWrap => self.toggle_diff_wrap(),
            Id::ShowLocalChanges => self.show_tab(Tab::LocalChanges),
            Id::ShowLog => self.show_tab(Tab::Log),
            Id::ShowShelf => self.show_tab(Tab::Shelf),
            Id::MoveDown => match self.tab {
                Tab::Log => self.move_commit(1),
                Tab::LocalChanges => self.move_selection(1),
                Tab::Shelf | Tab::GitHub | Tab::Blame | Tab::Compare | Tab::Revision | Tab::Editor => {}
            },
            Id::MoveUp => match self.tab {
                Tab::Log => self.move_commit(-1),
                Tab::LocalChanges => self.move_selection(-1),
                Tab::Shelf | Tab::GitHub | Tab::Blame | Tab::Compare | Tab::Revision | Tab::Editor => {}
            },
            Id::ShowCommands => self.toggle_palette(),
            Id::ShowSettings => self.open_settings(crate::settings::PAGES[0].id),
            Id::ShowWorktrees => self.toggle_worktrees(),
            Id::DockToolLeft => self.dock_tool(crate::dock::Side::Left),
            Id::DockToolRight => self.dock_tool(crate::dock::Side::Right),
            Id::DockToolBottom => self.dock_tool(crate::dock::Side::Bottom),
            Id::DockTreeLeft => self.dock_tree(crate::dock::Side::Left),
            Id::DockTreeRight => self.dock_tree(crate::dock::Side::Right),
            Id::SaveFile => self.save_editor(),
            Id::BrowseRevision => {
                self.show_tab(crate::app::Tab::Revision);
                self.open_name_dialog(crate::views::dialog::Purpose::BrowseRevision);
            }
            Id::CompareWith => {
                self.show_tab(crate::app::Tab::Compare);
                self.open_name_dialog(crate::views::dialog::Purpose::CompareWith);
            }
            Id::StashChanges => self.stash_changes(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command has a unique dotted name: a keymap or a settings page must be able to name
    /// exactly one.
    #[test]
    fn names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in COMMANDS {
            assert!(seen.insert(c.name), "duplicate command name {}", c.name);
        }
    }

    /// And every id appears once, so `run_command` is a total function over the set.
    #[test]
    fn ids_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in COMMANDS {
            assert!(seen.insert(c.id), "duplicate command id {:?}", c.id);
        }
    }

    /// Two commands cannot own the same shortcut; the dispatcher would have to pick one.
    #[test]
    fn shortcuts_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in COMMANDS {
            if let Some(s) = c.shortcut {
                assert!(seen.insert(s), "duplicate shortcut {:?} on {}", s, c.name);
            }
        }
    }

    /// The dotted names are IDEA's shape: lowercase, dot-separated, no blanks.
    #[test]
    fn names_are_dotted_ids() {
        for c in COMMANDS {
            assert!(c.name.contains('.'), "{} is not a dotted id", c.name);
            assert!(!c.name.contains('_'), "{} uses an underscore; IDEA separates with a dash", c.name);
            assert!(
                c.name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '.' || ch == '-'),
                "{} has a character IDEA's ids do not use",
                c.name
            );
        }
    }

    #[test]
    fn lookup_finds_commands() {
        assert_eq!(by_name("vcs.commit").map(|c| c.id), Some(Id::Commit));
        assert!(by_name("vcs.nope").is_none());
        assert_eq!(by_shortcut(Shortcut::Command('r')).map(|c| c.id), Some(Id::Refresh));
    }

    /// The palette's filter ignores case and matches anywhere in the title.
    #[test]
    fn search_is_case_insensitive_and_substring() {
        let found = search("branch");
        assert!(found.iter().any(|c| c.id == Id::NewBranch));
        assert_eq!(search("BRANCH").len(), found.len());
        assert!(search("zzz").is_empty());
    }

    /// Every shortcut a key event can produce has a label the palette can show.
    #[test]
    fn shortcuts_have_labels() {
        assert_eq!(Shortcut::Command('r').label(), "⌘R");
        assert_eq!(Shortcut::CommandEnter.label(), "⌘↩");
        assert_eq!(Shortcut::Down.label(), "↓");
    }
}
