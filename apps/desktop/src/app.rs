// @author: yangtaiwei
//! The shell's state and the actions the views call.

use opencode_code_view::diff::DiffDocState;
use rune::TextEdit;

use crate::git::{Change, MessageRules, Open};

/// Which tool window the sidebar shows, as IDEA's Git tool window has tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    LocalChanges,
    Log,
    Shelf,
    GitHub,
    Blame,
    Compare,
    Revision,
}

impl Tab {
    pub const ALL: [Tab; 7] =
        [Tab::LocalChanges, Tab::Log, Tab::Shelf, Tab::GitHub, Tab::Blame, Tab::Compare, Tab::Revision];

    pub fn label(self) -> &'static str {
        match self {
            Tab::LocalChanges => "Local Changes",
            Tab::Log => "Log",
            Tab::Shelf => "Shelf",
            Tab::GitHub => "GitHub",
            Tab::Blame => "Blame",
            Tab::Compare => "Compare",
            Tab::Revision => "Revision",
        }
    }
}

/// Where the diff pane's file came from, so a press in one list does not leave the other's file
/// on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffSource {
    Changes,
    Tree,
}

pub struct App {
    pub open: Option<Open>,
    /// The sidebar's tab.
    pub tab: Tab,
    /// The Log tab's commits, newest first, with their graph rows.
    pub log_entries: Vec<crate::log::Entry>,
    /// The focused commit in the Log tab.
    pub log_selected: usize,
    /// When set, the log lists only the commits that touched this repository-relative path.
    pub log_filter: crate::log::Filter,
    /// The tag deleted last, kept so it can be put back in this session.
    pub last_deleted_tag: Option<ide_vcs::DeletedTag>,
    /// The repository's stashes, shown beside the shelves.
    pub stashes: Vec<crate::stashes::Entry>,
    /// The stash the Branch dialog was opened for.
    pub stash_focus: Option<u32>,
    /// The HEAD a reword or undo moved, so it can be put back: what `restore_head` needs.
    pub head_change: Option<ide_vcs::HeadChange>,
    /// The file whose blame is showing, and its lines.
    /// The rebase todo list, while it is open, and the commit it starts above.
    pub rebase_base: Option<String>,
    pub rebase_entries: Vec<crate::rebase::Entry>,
    /// Whether an action dropdown is open over the todo list.
    pub rebase_menu: crate::views::menu::Point,
    /// Which row's action dropdown is open.
    pub rebase_menu_row: usize,
    /// The blame view's file.
    /// The project's change lists and which file belongs to which.
    pub changelists: ide_vcs::ChangelistState,
    /// The pull request on the current branch and its passing/total check counts, for the log.
    pub branch_checks: Option<(u32, usize, usize)>,
    /// The revision the browser is showing, and its entries.
    pub revision_name: Option<String>,
    pub revision_entries: Vec<crate::revisions::Entry>,
    /// The comparison open against another revision, and the file its diff is showing.
    pub comparison: Option<crate::compare::Comparison>,
    pub compare_selected: usize,
    pub compare_diff: DiffDocState,
    /// Whether the editor is showing instead of the tool window. Opening a file turns it on;
    /// a tool window's tab turns it off, so the panel's tabs and the editor take turns.
    pub open_in_editor: bool,
    /// Whether a main-menu dropdown is open.
    pub main_menu: crate::views::menu::Point,
    /// The files open in the editor, as tabs.
    pub tabs: crate::tabs::Tabs,
    /// The blame view's file.
    pub blame_path: Option<String>,
    pub blame_lines: Vec<crate::blame::Line>,
    /// The commit whose message the reword dialog is editing, and the text being typed.
    pub reword_target: Option<String>,
    pub reword_text: TextEdit,
    /// Whether the reword field has taken the caret.
    pub focused_reword: bool,
    /// What git is in the middle of, if anything: a conflicted merge, a stopped rebase.
    pub in_progress: Option<crate::in_progress::Kind>,
    /// The filter bar's editable buffers, which are copied into `log_filter` on Search.
    pub log_fields: crate::views::log::FilterFields,
    /// The focused commit's changes, read when the selection moves.
    pub log_details: Option<crate::log::Details>,
    /// Why the details could not be read.
    pub log_details_error: Option<String>,
    /// What the details pane reads when no commit is loaded. `DiffViewer` wants a reference, so
    /// this keeps the empty case a real document rather than an `Option`.
    pub log_empty_diff: DiffDocState,
    /// Why the log could not be read, shown in place of the table.
    pub log_error: Option<String>,
    pub changes: Vec<Change>,
    /// One parsed diff per change, in the same order.
    pub diffs: Vec<DiffDocState>,
    /// The HEAD↔index diff of the same changes, for the `Staged Changes` rows. Built in lockstep
    /// with `changes`, so `staged_diffs[i]` always exists — empty when nothing is staged.
    pub staged_diffs: Vec<DiffDocState>,
    /// The focused row: the one the diff pane shows and the keyboard moves.
    pub selected: usize,
    /// Every row the user picked. Always contains `selected`; ⇧ extends a range, ⌘ toggles.
    pub selection: std::collections::BTreeSet<usize>,
    /// Where a ⇧-click's range starts: the last row clicked without a modifier.
    pub anchor: usize,
    /// Headings the user folded: groups and, with Group by Directory, folders.
    pub folded: crate::groups::Folded,
    /// The change list's View Options.
    pub options: crate::groups::Options,
    /// Show diffs side by side rather than in one column.
    pub diff_split: bool,
    /// Wrap long diff lines to the pane rather than scrolling sideways.
    pub diff_wrap: bool,
    /// Whether the View Options menu is showing.
    pub view_menu_open: bool,
    /// Which side of the index the diff pane shows. `Some(true)` when the focused row is a
    /// `Staged Changes` row, `Some(false)` for `Unstaged Changes`, `None` for the combined view.
    pub diff_side: Option<bool>,
    /// Messages committed from this repository, newest first.
    pub history: Vec<String>,
    /// Whether the history list is open under the message field.
    pub history_open: bool,
    /// Where the change list's context menu opened, in window points.
    pub menu: crate::views::menu::Point,
    /// Where the Log's context menu opened, in window points.
    pub log_menu: crate::views::menu::Point,
    /// The repository's local branches, for the picker.
    pub branches: Vec<crate::branches::Entry>,
    /// Whether the branch picker is showing.
    pub branch_menu_open: bool,
    /// Whether a merge is in progress in the repository, so the panel offers Commit to finish it.
    pub merging: bool,
    /// The project's shelves, newest first.
    pub shelves: Vec<crate::shelf::Entry>,
    /// The name dialog, when one is open.
    pub name_dialog: Option<crate::views::dialog::NameDialog>,
    /// The askpass server, once `setup` has started it.
    pub credentials: Option<crate::credentials::Prompter>,
    /// The credential question git is waiting on, mirrored from the server so `poll` can open
    /// a dialog for it.
    pub credential_prompt: Option<crate::credentials::Pending>,
    /// The credential dialog's text.
    pub credential_answer: TextEdit,
    /// Whether the open credential prompt's field has taken the caret.
    pub focused_credential: bool,
    /// Whether the open dialog's field has been focused; asked once per opening.
    pub focused_dialog: bool,
    pub message: TextEdit,
    pub amend: bool,
    /// Set while a commit runs, so the button cannot be pressed twice.
    pub busy: bool,
    /// A failed commit's error, shown under the message field.
    pub error: Option<String>,
    /// A commit that went through, shown until the next edit.
    pub notice: Option<String>,
    /// The history of results, which the status bar and its list read. `notice` and `error` stay
    /// as the panel's own two slots; everything that sets them also records here, so a result
    /// survives the next one starting.
    pub centre: crate::notifications::Centre,
    pub rules: MessageRules,
    /// Whether the message field has taken focus; asking stops once it has.
    pub focused_message: bool,
    /// The open hunk picker: the file it is for and its blocks. `None` when closed.
    pub hunks: Option<(String, Vec<crate::hunks::Hunk>)>,
    /// The command palette while it is open.
    pub palette: Option<crate::views::palette::State>,
    /// Whether the palette's field has taken the caret.
    pub focused_palette: bool,
    /// The sidebar's share of the window, set by dragging the divider.
    pub sidebar_ratio: f32,
    /// The one background operation the shell can be running, if any.
    pub ops: crate::ops::Ops,
    /// The layered settings store, once `setup` has opened it.
    pub settings_store: Option<ide_workspace::settings::SettingsStore>,
    /// The merged settings, as the settings window draws them.
    pub settings: Option<ide_core::settings::Settings>,
    /// The settings page showing, and the tree's filter.
    pub settings_page: Option<String>,
    pub settings_filter: String,
    /// Why a settings write failed.
    pub settings_error: Option<String>,
    /// Which layer a settings write goes to: the user's global file, or the project's own.
    pub settings_scope: ide_workspace::settings::SettingsScope,
    /// The action whose shortcut is being captured: the next key press becomes its binding.
    pub capturing: Option<&'static str>,
    /// Whether `gh` can serve this project, and who it is signed in as.
    pub gh: Option<crate::github::Ready>,
    /// The pull requests the filter selects.
    pub pull_requests: Vec<crate::github::Row>,
    /// The list's filter.
    pub pr_filter: crate::github::Filter,
    /// Why the list could not be read.
    pub pr_error: Option<String>,
    /// The pull request the list has focused, when one is open.
    pub pr_selected: Option<u32>,
    /// That pull request's details.
    pub pr_details: Option<crate::github::Details>,
    /// Why the details could not be read.
    pub pr_details_error: Option<String>,
    /// The pull request's diff, parsed for the viewer.
    pub pr_diff: DiffDocState,
    /// Whether the diff pane is showing the pull request rather than a working-tree file.
    pub pr_diff_open: bool,
    /// The new-pull-request dialog, while it is open.
    pub new_pr: Option<crate::new_pr::Draft>,
    /// The worker creating it, read by `poll` until it finishes.
    pub new_pr_op: Option<crate::new_pr::Shared>,
    /// Whether the new-pull-request dialog's title field has taken the caret.
    pub focused_new_pr: bool,
    /// The dialog's editable buffers.
    pub new_pr_fields: crate::views::new_pr::Buffers,
    /// The pull request's line comments, by path and line.
    pub pr_line_comments: Vec<crate::github::LineComment>,
    /// The line the comment box is open on: path, line, side.
    pub comment_target: Option<(String, u32, String)>,
    /// The comment box's text.
    pub comment_text: TextEdit,
    /// The review dialog, while it is open.
    pub review: Option<crate::views::review::State>,
    /// Whether the review dialog's field has taken the caret.
    pub focused_review: bool,
    /// The layout: which edge the tool window and the tree sit on.
    pub dock: crate::dock::Dock,
    /// The layout store, once `setup` has opened it.
    pub dock_store: Option<crate::dock::Store>,
    /// The trust store, once `setup` has opened it.
    pub trust_store: Option<crate::trust::Store>,
    /// What is known about the open repository's trust.
    pub trust: crate::trust::Trust,
    /// Whether the shell is showing the welcome screen instead of a project.
    pub welcome: bool,
    /// The recent projects, newest first.
    pub recent: Vec<(String, String)>,
    /// The repository's worktrees, read with the branches.
    pub worktrees: Vec<crate::worktrees::Entry>,
    /// Whether the worktree page is showing.
    pub worktrees_open: bool,
    /// The three-way merge editor, when a conflicted file is open in it.
    pub merge_editor: Option<crate::views::merge_editor::Editor>,
    /// Why the merge editor could not read or write the file.
    pub merge_editor_error: Option<String>,
    /// The project tree, read lazily as folders open.
    pub tree: crate::tree::Tree,
    /// Whether the project tree is showing beside the tool window.
    pub tree_visible: bool,
    /// The file the tree has focused, as a repository-relative path.
    pub tree_selected: Option<String>,
    /// The diff of the tree's focused file, read when the selection moves. Empty for a folder.
    pub tree_diff: DiffDocState,
    /// The file the diff pane is showing: `Tree` when the tree has the focus, `Changes` otherwise.
    pub diff_source: DiffSource,
    /// Where the tree's context menu opened, in window points.
    pub tree_menu: crate::views::menu::Point,
    /// The tree row being dragged, and where the pointer is over another row.
    pub tree_drag: Option<String>,
    /// The mono family the window was last set to, so `poll` only asks for a change when the
    /// setting moved (the request walks every runtime on the thread).
    pub applied_mono: String,
    /// The text fields the settings page is editing, by dotted key. `TextField` borrows a
    /// `TextEdit` from the app, so the buffer has to live here.
    pub settings_edits: std::collections::BTreeMap<String, TextEdit>,
    /// Why the hunk picker could not read the file.
    pub hunks_error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            open: None,
            tab: Tab::LocalChanges,
            log_entries: Vec::new(),
            log_selected: 0,
            log_filter: crate::log::Filter::default(),
            last_deleted_tag: None,
            stashes: Vec::new(),
            stash_focus: None,
            head_change: None,
            rebase_base: None,
            rebase_entries: Vec::new(),
            rebase_menu: None,
            rebase_menu_row: 0,
            changelists: ide_vcs::ChangelistState::initial(),
            branch_checks: None,
            revision_name: None,
            revision_entries: Vec::new(),
            comparison: None,
            compare_selected: 0,
            compare_diff: DiffDocState::new(Vec::new()),
            open_in_editor: false,
            main_menu: None,
            tabs: crate::tabs::Tabs::new(),
            blame_path: None,
            blame_lines: Vec::new(),
            reword_target: None,
            reword_text: TextEdit::new(""),
            focused_reword: false,
            in_progress: None,
            log_fields: crate::views::log::FilterFields::default(),
            log_details: None,
            log_details_error: None,
            log_empty_diff: DiffDocState::new(Vec::new()),
            log_error: None,
            changes: Vec::new(),
            diffs: Vec::new(),
            staged_diffs: Vec::new(),
            selected: 0,
            selection: std::collections::BTreeSet::new(),
            anchor: 0,
            folded: crate::groups::default_folded(),
            options: crate::groups::Options::default(),
            diff_split: false,
            diff_wrap: true,
            view_menu_open: false,
            diff_side: None,
            history: Vec::new(),
            history_open: false,
            menu: None,
            log_menu: None,
            branches: Vec::new(),
            branch_menu_open: false,
            merging: false,
            shelves: Vec::new(),
            name_dialog: None,
            credentials: None,
            credential_prompt: None,
            credential_answer: TextEdit::new(""),
            focused_credential: false,
            focused_dialog: false,
            message: TextEdit::new(""),
            amend: false,
            busy: false,
            error: None,
            notice: None,
            centre: crate::notifications::Centre::default(),
            rules: MessageRules::default(),
            focused_message: false,
            hunks: None,
            palette: None,
            focused_palette: false,
            sidebar_ratio: 0.3,
            ops: crate::ops::Ops::idle(),
            settings_store: None,
            settings: None,
            settings_page: None,
            settings_filter: String::new(),
            settings_error: None,
            settings_scope: ide_workspace::settings::SettingsScope::Global,
            capturing: None,
            gh: None,
            pull_requests: Vec::new(),
            pr_filter: crate::github::Filter::Open,
            pr_error: None,
            pr_selected: None,
            pr_details: None,
            pr_details_error: None,
            pr_diff: DiffDocState::new(Vec::new()),
            pr_diff_open: false,
            new_pr: None,
            new_pr_op: None,
            focused_new_pr: false,
            new_pr_fields: crate::views::new_pr::Buffers::default(),
            pr_line_comments: Vec::new(),
            comment_target: None,
            comment_text: TextEdit::new(""),
            review: None,
            focused_review: false,
            dock: crate::dock::Dock::default(),
            dock_store: None,
            trust_store: None,
            trust: crate::trust::Trust::Unknown,
            welcome: false,
            recent: Vec::new(),
            worktrees: Vec::new(),
            worktrees_open: false,
            merge_editor: None,
            merge_editor_error: None,
            tree: crate::tree::Tree::new(),
            tree_visible: true,
            tree_selected: None,
            tree_diff: DiffDocState::new(Vec::new()),
            diff_source: DiffSource::Changes,
            tree_menu: None,
            tree_drag: None,
            settings_edits: std::collections::BTreeMap::new(),
            applied_mono: String::new(),
            hunks_error: None,
        }
    }
}
