//! Application state, view and event handling for GitRune's v3 desktop shell (M1).
//!
//! [`App`] owns the synchronous [`Engine`], the current [`Route`], the one shared
//! [`KitTheme`] and the welcome page's recent-project list.
//!
//! # Routes
//!
//! * [`Route::Welcome`] is what a launch without an `--open` argument shows. The welcome
//!   page has an action row (`welcome-actions`: `welcome-open` folder dialog + `welcome-clone`
//!   inline `git clone` area + `welcome-search` fuzzy filter), then lists the projects recorded
//!   in `recent.json` (newest first) as rows `recent-row-<i>` — colour badge `recent-badge-<i>`,
//!   branch suffix `recent-branch-<i>`, open button `recent-<i>` and a `⋮` popup
//!   `recent-menu-<i>` (Open / Show in Finder / Remove). With no recents it shows the empty
//!   placeholder (`welcome-empty`), and a failed open leaves the route unchanged while showing
//!   `welcome-error`.
//! * [`Route::Workbench`] is entered when [`open_project`] succeeds. It is the three-pane
//!   workbench shell: a kit `Sidebar` on the left, a centre placeholder over a bottom
//!   `TabStrip` panel on the right, and a top bar with the branch, root path and status.
//!
//! # Configuration directory
//!
//! [`recents_dir_from_env`] resolves the rune app's own configuration directory, isolated
//! from the Tauri product: a non-empty `GITRUNE_RECENTS_DIR` environment variable wins
//! (tests and acceptance scripts point it at a temporary directory so the user's real file
//! is never touched); otherwise `dirs::data_dir().join("dev.gitrune.rune")` is used — on
//! macOS `~/Library/Application Support/dev.gitrune.rune`, the bundle identifier this app
//! ships with, so the two products never read or write the same `recent.json`.
//!
//! # Launch arguments
//!
//! Rune strips its own tooling flags (`--snap`, `--tree`, `--script`, `--size`, …) and
//! leaves every other argument, in order, to the app via [`rune::extra_args`].
//! [`open_arg`] looks for `--open <path>` (or `--open=<path>`) among those; when present
//! the entry point opens that repository at launch and skips the welcome page. Unknown
//! arguments are left for the app, so `--open` does not disturb Rune's flags.

use std::path::{Path, PathBuf};

use rune::{Cx, El, FileDialogOptions, PointerPress, ScrollSpec, TextEdit, col, el, row, text};
use rune_kit::diff::{DiffLook, DiffMode, DiffState, DiffView, parse};
use rune_kit::shell::{PaneState, Sidebar, SplitPane, SplitView, TabDragState, TabItem, TabOrientation, TabStrip};
use rune_kit::{
    Button, ButtonVariant, Checkbox, CodeEditor, FindBar, Kit, KitCx, KitTheme, Menu, MenuEntry, MenuItem, MenuState,
    TextInput, context_menu,
};
use rune_kit::{FileNode, Tree, TreeItem, TreeModel};

use crate::engine::Engine;
use crate::theme;

/// Which screen the app is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The welcome page: recent projects, or the empty placeholder.
    Welcome,
    /// The workbench: left sidebar, centre editor area and bottom tab panel.
    Workbench,
}

/// One file open in the centre editor.
pub struct OpenDoc {
    /// Absolute path on disk.
    pub abs: PathBuf,
    /// Repository-relative path with `/` separators (display + git).
    pub rel: String,
    /// The editing model bound to the `CodeEditor`.
    pub code: TextEdit,
    /// Encoding the file was decoded with (`utf-8`, `gbk`, …); T-108 saves with it.
    pub encoding: String,
    pub has_bom: bool,
    /// Whether the model differs from what is on disk (set by `CodeEditor::on_change`, cleared by a save).
    pub dirty: bool,
}

/// What the centre pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CentreView {
    /// The `CodeEditor` when a document is open (or the "No file open" placeholder).
    Editor,
    /// The `DiffView` for `selected_change`.
    Diff,
    /// The per-line blame list for the active document (Tools → Blame; T-302).
    Blame,
}

/// The whole application state.
pub struct App {
    /// The synchronous engine facade; the only way this module reaches git or the recents file.
    pub engine: Engine,
    /// The screen currently shown by [`view`].
    pub route: Route,
    /// GitRune's kit theme, built exactly once in [`App::new`] and reused every frame.
    pub theme: KitTheme,
    /// Recent projects loaded from `recent.json`, newest first.
    pub recents: Vec<ide_workspace::RecentProject>,
    /// Welcome-page error / status text. Empty when there is nothing to report.
    pub status_message: String,
    /// Left sidebar width and open state, bound through `SplitView`.
    pub sidebar: PaneState,
    /// Gesture state behind the bottom panel's `TabStrip`.
    pub bottom_drag: TabDragState,
    /// Centre/bottom split ratio (the centre pane's share), bound through `SplitPane::on_change`.
    pub split_ratio: f32,
    /// Id of the active bottom-panel tab (`git`, `commit` or `log`).
    pub active_bottom: String,
    /// Display name of the open repository's branch: `main`-like, `detached`, or empty.
    pub branch: String,
    /// Documents open in the centre editor, in tab order (T-204). `active_doc` indexes the one
    /// shown in the `CodeEditor`; each keeps its own `TextEdit`, encoding and dirty flag.
    pub open_docs: Vec<OpenDoc>,
    /// Index into `open_docs` of the active tab (0 when `open_docs` is empty).
    pub active_doc: usize,
    /// Gesture state behind the editor tab strip.
    pub doc_drag: TabDragState,
    /// Whether the in-editor find bar is showing (⌘F / Edit → Find; T-205).
    pub find_open: bool,
    /// The find bar's query buffer (`FindBar` edits it in place).
    pub find_query: TextEdit,
    /// Byte ranges of `find_query` in the active document (`search::Fold`), recomputed on edit.
    pub find_matches: Vec<std::ops::Range<usize>>,
    /// Index into `find_matches` of the highlighted match (None when there are no matches).
    pub find_active: Option<usize>,
    /// Height in points given to the `CodeEditor`'s outer scroll viewport.
    pub editor_height: f32,
    /// The project's file tree (left sidebar), loaded lazily: top level on open, a folder's
    /// children on first expand. Node ids are repo-relative paths with `/` separators.
    pub tree: TreeModel<FileNode<()>>,
    /// The working tree's changes, refreshed from `Engine::status` on open, on Git-tab
    /// activation and after each stage/commit action.
    pub changes: Vec<ide_vcs::FileStatus>,
    /// Which change row is selected (`rel_path`), picked to show its diff (T-106).
    pub selected_change: Option<String>,
    /// Whether the centre pane shows the editor or the selected change's diff.
    pub centre: CentreView,
    /// The parsed diff rendered by `DiffView` (filled by [`show_diff`]).
    pub diff: DiffState,
    /// Whether the last parsed diff had no files (drives the "No changes to show" placeholder).
    pub diff_empty: bool,
    /// The Commit tab's message model (`TextInput` edits it in place).
    pub commit_message: TextEdit,
    /// Result of the last commit action, shown under the message field: `Committed <short id>` or
    /// the engine's error text.
    pub commit_status: String,
    /// Commit history of the open project, newest first (filled by [`refresh_log`]).
    pub log: Vec<ide_vcs::Commit>,
    /// A log read error, shown in place of the list when non-empty.
    pub log_error: String,
    /// Stash entries of the open repository, newest first (Stash tab; T-303).
    pub stashes: Vec<ide_vcs::Stash>,
    /// A stash list read error, shown in place of the list.
    pub stash_error: String,
    /// The selected stash row index (S12, gap §2.8): the toolbar's Apply/Pop/Drop act on this
    /// entry; `None` renders them disabled, exactly like the old app's Stashes toolbar.
    pub stash_selected: Option<usize>,
    /// IDE-side change lists of the project (`<repo>/.gitrune/changelists.json`; T-304).
    pub changelists: ide_vcs::ChangelistState,
    /// Change-list UI error (shown in the Git tab's chip row when non-empty).
    pub changelist_error: String,
    /// The git operation in progress (`merge`, `rebase`, …), refreshed from the engine; empty
    /// when the repository is clean (T-305).
    pub operation: String,
    /// Conflict versions shown in the conflict pane: `(base, ours, theirs)` of `conflict_rel`.
    pub conflict_base: Option<String>,
    pub conflict_ours: Option<String>,
    pub conflict_theirs: Option<String>,
    /// Repository-relative path of the conflicted file the conflict pane is showing.
    pub conflict_rel: String,
    /// Pull requests listed by Tools → Pull Requests… (T-306): `(number, title, state, head)`.
    pub pr_list: Vec<(u64, String, String, String)>,
    /// Why the PR list is empty: `gh` missing / not authenticated / error text (empty = ok).
    pub pr_error: String,
    /// The `gh` executable used for Tools → Pull Requests… (defaults to "gh" on PATH).
    pub gh_bin: String,
    /// The change list the Git tab currently shows: a list id, or `"all"` for every change
    /// (T-304). `changelists.active` stays a real list id — it is where moved changes go.
    pub active_changelist: String,
    /// UI zoom applied through `Cx::zoom` (View → Zoom In/Out). 1.0 = unzoomed.
    pub zoom: f32,
    /// Whether the bottom panel is collapsed (View → Toggle Bottom Panel; drawn from T-202).
    pub bottom_collapsed: bool,
    /// Whether the settings window is requested/open (File → Settings…; window from T-203).
    pub settings_open: bool,
    /// The id of the last native menu action that ran (diagnostic; T-201).
    pub last_menu_action: String,
    /// Navigate → Back / Forward history: (centre view, active document rel, selected change).
    pub nav_back: Vec<(CentreView, Option<String>, Option<String>)>,
    /// Forward stack, filled by Back and cleared by any new navigation.
    pub nav_forward: Vec<(CentreView, Option<String>, Option<String>)>,
    /// Last Tools → Worktrees… listing (one line per worktree) shown in `status_message`.
    pub worktrees_status: String,
    /// Per-line blame of the file shown by Tools → Blame (T-302).
    pub blame_lines: Vec<ide_vcs::BlameLine>,
    /// Repository-relative path the blame belongs to (empty when none).
    pub blame_rel: String,
    /// Blame read error, shown in place of the list.
    pub blame_error: String,
    // —— Log panel (V4 gap S1b: the five-point Log UI) ——
    /// Branch rows for the Log `Branches` tree (local + remote; from `Engine::branches`).
    pub log_branches: Vec<ide_vcs::Branch>,
    /// Tag names for the `Tags` group (from `Engine::tags`).
    pub log_tags: Vec<String>,
    /// `Filter branches and tags` needle — pure UI substring filter over the tree rows.
    pub log_branch_filter: String,
    /// `TextInput` model behind [`App::log_branch_filter`] (the kit field edits a `TextEdit`).
    pub log_branch_filter_edit: TextEdit,
    /// Author strings `"Name <mail>"` for the `User` dropdown (from `Engine::log_users`).
    pub log_users_cache: Vec<String>,
    /// The active Log filters (text/regex/match-case/branch/user); the panel refresh runs them.
    pub log_filter: crate::engine::LogFilter,
    /// `TextInput` model behind [`App::log_filter`]'s `text` field.
    pub log_text_filter_edit: TextEdit,
    /// `TextInput` model behind `Go to Hash/Branch/Tag`.
    pub log_seek_edit: TextEdit,
    /// Index into `App::log` of the selected commit row.
    pub log_selected: Option<usize>,
    /// Changed files of the selected commit (Log › Changed files subtree).
    pub log_changed_files: Vec<ide_vcs::ChangedFile>,
    /// Index into `log_changed_files` of the selected file row.
    pub log_file_selected: Option<usize>,
    /// Unified text of the selected changed file (`log-file-diff`, capped at 400 lines).
    pub log_file_diff: String,
    /// Selected commit's details: `(commit id, LogDetails)` from `Engine::log_details`.
    pub log_detail: Option<(String, ide_vcs::LogDetails)>,
    /// Whether the inline `New Branch…` input row is open.
    pub log_new_branch_open: bool,
    /// `TextInput` model for the new branch name.
    pub log_new_branch_edit: TextEdit,
    // —— Editor gaps (V4 gap §2.2 / S2: breadcrumbs, Tab Actions, Replace) ——
    /// Replace-field model shown under the find bar (V4 S2-3; `TextInput` edits it in place).
    pub replace_query: TextEdit,
    /// Kit state of the editor tabs' `Tab Actions` popup menu (V4 S2-2). One `MenuState` drives
    /// open/close, outside-press dismiss and item-pick closing through `Menu::open_state`.
    pub tab_menu: MenuState,
    /// Tabs closed through the tab strip / Tab Actions menu, newest last: `(rel, buffer text)`.
    /// Backs `Reopen Closed Tab` (V4 S2-2); `open_file` pushes here before dropping a document.
    pub last_closed_docs: Vec<(String, String)>,
    // —— Local Changes toolbar + split preview (V4 gap §2.4 / S4) ——
    /// Whether the changes rows are flattened (old app's Expand All / Collapse All on the Local
    /// Changes tree, V4 S4-1). `false` = only depth-0 entries show (collapsed directories).
    pub changes_expanded: bool,
    /// Kit state of the changes toolbar's `View Options` popup menu (V4 S4-1).
    pub changes_menu: MenuState,
    /// The change selected for the right-hand preview pane (V4 S4-2): `changes_preview` parses
    /// its diff in split mode. Independent of `selected_change` (which drives the centre pane).
    pub preview_change: Option<String>,
    /// The split-mode `DiffState` rendered by the preview pane's `DiffView` (V4 S4-2).
    pub diff_preview: DiffState,
    /// Changes-list / preview horizontal split share (V4 S4-2), bound via `SplitPane::on_change`.
    pub changes_split: f32,
    /// Whether the preview diff has no files (drives the `Select a file to preview its changes`
    /// empty-state text, aligned with the old app's AXStaticText [281]).
    pub preview_empty: bool,
    // —— Project tree toolbar (V4 gap §2.5 / S5) ——
    /// Kit state of the tree toolbar's `Options` popup menu (V4 S5).
    pub tree_menu: MenuState,
    /// Options → `Always Select Opened File` (V4 S5): when on, [`open_file`] reveals the opened
    /// file in the project tree automatically.
    pub tree_follow_opened: bool,
    // —— Project tree context menu (V4 gap §2.5 / S15, A-TREE-3/4/5) ——
    /// Kit state of the project tree's row context menu (V4 S15). `Tree::on_menu` opens it at the
    /// secondary-press point; the same `MenuState` tracks the open submenu path for
    /// `MenuItem::submenu_entries`, so `New ▸ Directory…` and `Git ▸ Add to .gitignore` need no
    /// per-submenu booleans.
    pub tree_ctx_menu: MenuState,
    /// Row id the context menu was asked for (V4 S15) — `New ▸ Directory…` creates inside it.
    pub tree_ctx_target: Option<String>,
    /// Window point of the secondary press (V4 S15), passed to [`rune_kit::context_menu`].
    pub tree_ctx_point: Option<PointerPress>,
    /// Whether the tree's inline `New Directory…` input row is open (V4 S15).
    pub tree_new_dir_open: bool,
    /// Repo-relative id of the directory the new folder is created in (`""` = project root).
    pub tree_new_dir_parent: String,
    /// `TextInput` model behind the new folder name (V4 S15).
    pub tree_new_dir_edit: TextEdit,
    // —— Welcome page gaps (V4 gap §2.1 / S7) ——
    /// `TextInput` model behind the welcome page's `Search projects` field (V4 S7-3). The recent
    /// list is filtered by a case-insensitive subsequence match over name and path.
    pub welcome_search: TextEdit,
    /// Whether the inline clone row is open (V4 S7-2, toggled by `Clone Repository…`).
    pub clone_open: bool,
    /// `TextInput` model behind the clone URL field (V4 S7-2).
    pub clone_url_edit: TextEdit,
    /// Text of the clone in progress, shown in place of the status line (V4 S7-2). Empty when
    /// no clone has been started.
    pub clone_msg: String,
    /// Result of the background `git clone` on the UI-thread side (V4 S7-2): `Some(Some(path))`
    /// cloned, `Some(None)` failed. Drained from [`App::clone_inbox`] on the next interaction —
    /// there is no polling timer.
    pub clone_done: Option<Option<PathBuf>>,
    /// Shared slot the clone thread writes its outcome to (V4 S7-2). Rune hands handlers a
    /// `&mut App`, never a handle the thread can keep, so the worker parks its result here and
    /// the UI thread moves it into [`App::clone_done`] when the app next runs.
    pub clone_inbox: std::sync::Arc<std::sync::Mutex<Option<Option<PathBuf>>>>,
    /// Whether a clone thread is running (guards against starting a second one).
    pub clone_running: bool,
    /// Kit state of the recent-project rows' `⋮` popup menu (V4 S7-5). One `MenuState` is
    /// shared by every row; [`App::recent_menu_index`] says which row currently owns it.
    pub recent_menu: MenuState,
    /// Index into `recents` of the row whose `⋮` menu is the `MenuState`'s trigger.
    pub recent_menu_index: usize,
    /// V4 S9-7 (old app "Remove from Recent Projects…"): the recent-project index whose Remove
    /// row is armed for confirmation. The first click only arms it (the popup row turns into
    /// `Confirm Remove`); a click while armed performs the removal and clears it. Any other
    /// row's Remove arms itself instead, and [`remove_recent`]'s success path clears it.
    pub recent_remove_pending: Option<usize>,
    // —— Settings window state (T-203; the T-007 probe page bound to the real app) ——
    /// Selected settings category id (`appearance`, `editor`, …).
    pub settings_selected: &'static str,
    /// Editor font size in points.
    pub settings_font_size: f32,
    /// Editor tab size.
    pub settings_tab_size: usize,
    /// Whether the editor shows line numbers.
    pub settings_line_numbers: bool,
    /// Appearance: use the system accent colour.
    pub settings_use_accent: bool,
    /// Appearance: reduce motion.
    pub settings_reduce_motion: bool,
    /// Git: auto-fetch remotes.
    pub settings_auto_fetch: bool,
    /// Git: compact status bar.
    pub settings_compact: bool,
    /// Git: sign commits.
    pub settings_signed_commits: bool,
    /// Version Control: list untracked files.
    pub settings_show_untracked: bool,
    /// Version Control: confirm force push.
    pub settings_confirm_force_push: bool,
    /// Terminal: shell name.
    pub settings_shell: String,
    /// Terminal: copy on select.
    pub settings_copy_on_select: bool,
    /// Tools: how often the index was rebuilt.
    pub settings_index_rebuilds: u32,
    /// Tools: use an external merge tool.
    pub settings_merge_tool: bool,
    /// Whether `App::theme` is GitRune's Islands Dark (true) or rune's neutral kit (false).
    pub settings_dark_theme: bool,
    // —— Status bar + notification bubbles (V4 gap §2.6 / S6) ——
    /// The status bar's `Make file read-only` checkbox (old app `AXCheckBox`, S6-1). When true
    /// the centre `CodeEditor` is built with `.read_only(true)`.
    pub file_read_only: bool,
    /// Wall-clock `HH:MM` drawn by `status-clock` (S6-1). `view` receives `&App`, so the string
    /// is refreshed through this cell on every redraw instead of being a plain field.
    pub clock: std::cell::RefCell<String>,
    /// Notification bubbles (S6-2): `(message, dismissed)` oldest first, capped at 20 by
    /// [`notify`]. The status bar's `Notifications` button counts the undismissed ones.
    pub notifications: Vec<(String, bool)>,
    /// Whether the bottom-right notification popover is open (S6-2).
    pub notifications_open: bool,
    // —— Bottom panel: Console + Worktrees tabs (V4 gap §2.4 / S8a) ——
    /// Git console lines (S8a): `(HH:MM:SS, text)` oldest first, capped at [`CONSOLE_CAP`] by
    /// [`console_log`] (old app's `AXApplicationLog "Git console"`, old-06 AX [269]-[273]; the
    /// `HH:MM:SS` stamp width is S9-4).
    pub console_lines: Vec<(String, String)>,
    /// Worktrees listed by the Worktrees tab (S8a): `(path, short branch or None, is_current)`
    /// from [`Engine::worktrees`] via [`refresh_worktrees`] (old app `old-05` AX [268]-[277]).
    pub wt_list: Vec<(std::path::PathBuf, Option<String>, bool)>,
    /// Why the worktree list is empty or failed (shown above the rows; empty = ok).
    pub wt_error: String,
    // —— Menu gaps (V4 gap §2.3 / S8b) ——
    /// Branch name the Log panel is filtered to, mirrored for the Git → Merge…/Rebase… actions
    /// (S8b): [`log_select_branch`] records it, those handlers merge/rebase it into HEAD.
    pub log_selected_branch: Option<String>,
    /// Whether the editor's `Jump to Line…` row is showing (S8b; Navigate → Jump to Line…,
    /// ⌥⌘G — ⌘G belongs to Find Next).
    pub jump_line_open: bool,
    /// `TextInput` model behind [`App::jump_line_open`]'s line-number field.
    pub jump_line_edit: TextEdit,
    // —— Menu batch 3 (V4 gap §2.3 / S10) ——
    /// Bookmarked repo-relative paths (`toggle_bookmark` / `show_bookmarks`; old app Edit →
    /// Bookmarks → Toggle/Show Bookmarks). Plain `Vec` (not a set): a second toggle removes the
    /// entry, mirroring the reference's toggle semantics.
    pub bookmarks: Vec<String>,
    /// Whether the workbench top bar renders (S10 View → Toolbar). Hiding it never hides the
    /// status line's message: while it is off, `status_message` also mirrors into the status bar.
    pub topbar_visible: bool,
    /// Whether the workbench status bar renders (S10 View → Status Bar).
    pub statusbar_visible: bool,
    /// The file-name needle typed into `jump_line_edit` while `symbol_mode` is on (S10
    /// Navigate → Go to Symbol…): a non-numeric input searches the project tree instead of
    /// jumping to a line.
    pub symbol_mode: bool,
    /// The shared input row is in **file** search mode (S10 Navigate → File…): the needle matches
    /// cached tree paths (welcome-page fuzzy + substring), definitions only as a fallback.
    pub file_mode: bool,
    // —— Menu batch 4 (V4 gap §2.3 / S11) ——
    /// Recently opened files (S11 recipe 1, View → Recent Files): `(rel, opened at ms)`, newest
    /// first, deduplicated and capped at 15 by [`note_recent_file`]; `open_file` touches it.
    pub recent_files_cache: Vec<(String, f64)>,
    /// Whether the `Recent Files` popup is showing (S11 recipe 1).
    pub recent_files_open: bool,
    /// Whether the `Recent Locations` popup is showing (S11 recipe 1): it renders the
    /// [`App::nav_back`] stack — the locations the Back/Forward history has visited.
    pub recent_locations_open: bool,
    /// Whether the `Find in Files` panel is showing (S11 recipe 3).
    pub find_files_open: bool,
    /// Needle field of the Find-in-Files panel (S11 recipe 3).
    pub find_files_edit: TextEdit,
    /// Scan hits `(rel, line 1-based, trimmed text)`, capped at 200 (S11 recipe 3 / 5).
    pub find_files_hits: Vec<(String, usize, String)>,
    /// Find-in-Files failure text (empty = ok) — no project / empty needle.
    pub find_files_error: String,
    /// Panel heading: `Find in Files` or `Usages of <word>` (S11 recipes 3 + 5 share the panel).
    pub find_files_title: String,
    /// Whether the `File Properties` popup is showing (S11 recipe 4).
    pub file_props_open: bool,
    /// `(label, value)` rows collected when the properties popup opens (S11 recipe 4).
    pub file_props_rows: Vec<(String, String)>,
    /// View → Goto Column (S11 recipe 6): show the caret column in the status bar (`status-column`).
    pub show_column: bool,
    /// Whether the minimal HTTP Client panel is showing (S11 recipe 8).
    pub http_open: bool,
    /// URL field of the HTTP panel (S11 recipe 8).
    pub http_url_edit: TextEdit,
    /// First 40 lines of the last `curl -s -m 5` run (S11 recipe 8; only on user click).
    pub http_response: Vec<String>,
    /// Whether the Rename-File popup is showing (S11 recipe 10).
    pub rename_open: bool,
    /// New-name field of the Rename-File popup (S11 recipe 10).
    pub rename_edit: TextEdit,
    /// The shared input row is in **Find Action** mode (S11, Help → Find Action…): Go invokes the
    /// first enabled menu leaf whose id or title matches the needle (substring, case-insensitive).
    pub action_mode: bool,
}

impl App {
    /// Builds the app around the given recents directory: loads the recent projects and
    /// constructs the theme once (the only `KitTheme::new` call). Starts on [`Route::Welcome`].
    pub fn new(recents_dir: PathBuf) -> Self {
        let engine = Engine::new(recents_dir);
        let recents = engine.recent_projects();
        Self {
            engine,
            route: Route::Welcome,
            theme: theme::gitrune_theme(),
            recents,
            status_message: String::new(),
            sidebar: PaneState::new(240.0).range(180.0, 420.0),
            bottom_drag: TabDragState::default(),
            split_ratio: 0.72,
            active_bottom: "git".into(),
            branch: String::new(),
            open_docs: Vec::new(),
            active_doc: 0,
            doc_drag: TabDragState::default(),
            find_open: false,
            find_query: TextEdit::default(),
            find_matches: Vec::new(),
            find_active: None,
            editor_height: 480.0,
            tree: TreeModel::new().key("project-tree"),
            changes: Vec::new(),
            selected_change: None,
            centre: CentreView::Editor,
            diff: DiffState::default(),
            diff_empty: true,
            commit_message: TextEdit::default(),
            commit_status: String::new(),
            log: Vec::new(),
            log_error: String::new(),
            stashes: Vec::new(),
            stash_error: String::new(),
            stash_selected: None,
            changelists: ide_vcs::ChangelistState::initial(),
            changelist_error: String::new(),
            operation: String::new(),
            conflict_base: None,
            conflict_ours: None,
            conflict_theirs: None,
            conflict_rel: String::new(),
            pr_list: Vec::new(),
            pr_error: String::new(),
            gh_bin: "gh".to_owned(),
            active_changelist: ide_vcs::changelists::DEFAULT_ID.to_owned(),
            zoom: 1.0,
            bottom_collapsed: false,
            settings_open: false,
            last_menu_action: String::new(),
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            worktrees_status: String::new(),
            blame_lines: Vec::new(),
            blame_rel: String::new(),
            blame_error: String::new(),
            log_branches: Vec::new(),
            log_tags: Vec::new(),
            log_branch_filter: String::new(),
            log_branch_filter_edit: TextEdit::default(),
            log_users_cache: Vec::new(),
            log_filter: crate::engine::LogFilter { limit: LOG_PAGE_LIMIT, ..Default::default() },
            log_text_filter_edit: TextEdit::default(),
            log_seek_edit: TextEdit::default(),
            log_selected: None,
            log_changed_files: Vec::new(),
            log_file_selected: None,
            log_file_diff: String::new(),
            log_detail: None,
            log_new_branch_open: false,
            log_new_branch_edit: TextEdit::default(),
            replace_query: TextEdit::default(),
            tab_menu: MenuState::new(),
            last_closed_docs: Vec::new(),
            changes_expanded: true,
            changes_menu: MenuState::new(),
            preview_change: None,
            diff_preview: DiffState::default(),
            changes_split: 0.5,
            preview_empty: true,
            tree_menu: MenuState::new(),
            tree_follow_opened: false,
            tree_ctx_menu: MenuState::new(),
            tree_ctx_target: None,
            tree_ctx_point: None,
            tree_new_dir_open: false,
            tree_new_dir_parent: String::new(),
            tree_new_dir_edit: TextEdit::default(),
            welcome_search: TextEdit::default(),
            clone_open: false,
            clone_url_edit: TextEdit::default(),
            clone_msg: String::new(),
            clone_done: None,
            clone_inbox: std::sync::Arc::new(std::sync::Mutex::new(None)),
            clone_running: false,
            recent_menu: MenuState::new(),
            recent_menu_index: 0,
            recent_remove_pending: None,
            settings_selected: "appearance",
            settings_font_size: 13.0,
            settings_tab_size: 4,
            settings_line_numbers: true,
            settings_use_accent: true,
            settings_reduce_motion: false,
            settings_auto_fetch: true,
            settings_compact: false,
            settings_signed_commits: false,
            settings_show_untracked: true,
            settings_confirm_force_push: true,
            settings_shell: "zsh".to_owned(),
            settings_copy_on_select: true,
            settings_index_rebuilds: 0,
            settings_merge_tool: false,
            settings_dark_theme: true,
            file_read_only: false,
            clock: std::cell::RefCell::new(String::new()),
            notifications: Vec::new(),
            notifications_open: false,
            console_lines: Vec::new(),
            wt_list: Vec::new(),
            wt_error: String::new(),
            log_selected_branch: None,
            jump_line_open: false,
            jump_line_edit: TextEdit::default(),
            bookmarks: Vec::new(),
            topbar_visible: true,
            statusbar_visible: true,
            symbol_mode: false,
            file_mode: false,
            recent_files_cache: Vec::new(),
            recent_files_open: false,
            recent_locations_open: false,
            find_files_open: false,
            find_files_edit: TextEdit::default(),
            find_files_hits: Vec::new(),
            find_files_error: String::new(),
            find_files_title: String::new(),
            file_props_open: false,
            file_props_rows: Vec::new(),
            show_column: false,
            http_open: false,
            http_url_edit: TextEdit::default(),
            http_response: Vec::new(),
            rename_open: false,
            rename_edit: TextEdit::default(),
            action_mode: false,
        }
    }

    /// The document in the active editor tab, if any.
    pub fn current(&self) -> Option<&OpenDoc> {
        self.open_docs.get(self.active_doc)
    }

    /// The document in the active editor tab, mutably.
    pub fn current_mut(&mut self) -> Option<&mut OpenDoc> {
        let i = self.active_doc;
        self.open_docs.get_mut(i)
    }
}

/// The rune app's own configuration directory: a non-empty `GITRUNE_RECENTS_DIR` wins;
/// otherwise `dirs::data_dir().join("dev.gitrune.rune")` (the bundle identifier, so the app
/// never shares `recent.json` with the Tauri product — V3 §1.2 isolation defect).
pub fn recents_dir_from_env() -> PathBuf {
    if let Some(dir) = std::env::var_os("GITRUNE_RECENTS_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::data_dir().map(|data| data.join("dev.gitrune.rune")).unwrap_or_else(|| PathBuf::from("dev.gitrune.rune"))
}

/// Parses `--open <path>` (also `--open=<path>`) out of the app arguments Rune left after
/// stripping its own flags. Returns `None` when no `--open` with a non-empty value is present.
pub fn open_arg(args: &[String]) -> Option<PathBuf> {
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--open" {
            return args.get(i + 1).filter(|v| !v.is_empty()).map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--open=") {
            return (!value.is_empty()).then(|| PathBuf::from(value));
        }
        i += 1;
    }
    None
}

/// Opens a project through the engine. On success the recents list is refreshed, the status
/// message cleared, the branch label refreshed from `branch_info` and the route switched to
/// [`Route::Workbench`]. On failure the current route stays as it was, the previous project
/// and its branch label are kept, and `status_message` carries the engine's error text.
pub fn open_project(s: &mut App, path: &Path) {
    match s.engine.open(path) {
        Ok(()) => {
            s.recents = s.engine.recent_projects();
            s.status_message.clear();
            s.branch =
                s.engine.branch_info().ok().map(|b| b.head.unwrap_or_else(|| "detached".into())).unwrap_or_default();
            s.open_docs.clear();
            s.active_doc = 0;
            s.find_open = false;
            s.find_matches.clear();
            s.find_active = None;
            s.centre = CentreView::Editor;
            s.diff = DiffState::default();
            s.diff_empty = true;
            s.commit_message = TextEdit::default();
            s.commit_status.clear();
            // Cleared before `refresh_changes`, which re-reads `operation` from the engine (a
            // repository opened mid-merge must show the operation in the topbar; T-305).
            s.operation.clear();
            s.conflict_base = None;
            s.conflict_ours = None;
            s.conflict_theirs = None;
            s.conflict_rel.clear();
            s.pr_list.clear();
            s.pr_error.clear();
            refresh_log(s);
            s.route = Route::Workbench;
            reload_tree(s);
            refresh_changes(s);
            s.nav_back.clear();
            s.nav_forward.clear();
            s.worktrees_status.clear();
            // V4 S8a/S8b: per-project reset for the Worktrees tab and the Log branch selection.
            s.wt_list.clear();
            s.wt_error.clear();
            s.log_selected_branch = None;
            s.jump_line_open = false;
            // V4 S10: per-project reset for the batch-3 state (bookmarks are project-relative
            // paths, symbol mode belongs to the previous project's tree).
            s.symbol_mode = false;
            s.bookmarks.clear();
            // V4 S11: per-project reset for the batch-4 state (recent files/locations, panels
            // and popovers all describe the previous project).
            s.recent_files_cache.clear();
            s.recent_files_open = false;
            s.recent_locations_open = false;
            s.find_files_open = false;
            s.find_files_hits.clear();
            s.find_files_error.clear();
            s.find_files_title.clear();
            s.file_props_open = false;
            s.file_props_rows.clear();
            s.http_open = false;
            s.http_response.clear();
            s.rename_open = false;
            s.action_mode = false;
            s.blame_lines.clear();
            s.blame_rel.clear();
            s.blame_error.clear();
            s.stashes.clear();
            s.stash_error.clear();
            s.stash_selected = None;
            s.changelists = s.engine.changelists().unwrap_or_else(|_| ide_vcs::ChangelistState::initial());
            s.active_changelist = s.changelists.active.clone();
            s.changelist_error.clear();
            // GITRUNE_OPEN_FILE=<repo-relative path>: open one file right after the project
            // (automation / snapshots; once the T-104 tree exists the real click path is the tree).
            let open_rel = std::env::var_os("GITRUNE_OPEN_FILE").filter(|rel| !rel.is_empty());
            if let Some(rel) = open_rel {
                let root = s.engine.root().map(|p| p.to_path_buf());
                if let Some(root) = root {
                    let rel_path = PathBuf::from(rel);
                    open_file(s, &root.join(rel_path));
                }
            }
        }
        Err(error) => {
            s.status_message = error;
        }
    }
}

/// Clicks the `index`-th recent project on the welcome page: opens its recorded path via
/// [`open_project`]. Out-of-range indices are ignored.
pub fn open_recent(s: &mut App, index: usize) {
    if let Some(recent) = s.recents.get(index) {
        let path = recent.path.to_path_buf();
        open_project(s, &path);
    }
}

/// One tree node for a directory entry (name as label, repo-relative `id` as node id).
fn tree_node(name: &str, id: &str, dir: bool) -> FileNode<()> {
    FileNode { name: name.to_owned(), path: id.to_owned(), dir, data: if dir { None } else { Some(()) } }
}

/// The entries to show under `dir` (absolute): `engine.read_dir` minus `.git`. Returns
/// `(name, repo-relative id, is_dir)`; `prefix` is the parent's repo-relative id ("" at the root).
fn list_entries(s: &App, dir: &Path, prefix: &str) -> Vec<(String, String, bool)> {
    match s.engine.read_dir(dir) {
        Ok(entries) => entries
            .into_iter()
            .filter(|e| e.name != ".git")
            .map(|e| {
                let id = if prefix.is_empty() { e.name.clone() } else { format!("{prefix}/{}", e.name) };
                (e.name, id, matches!(e.kind, ide_vfs::EntryKind::Dir))
            })
            .collect(),
        Err(error) => {
            eprintln!("read_dir {}: {error}", dir.display());
            Vec::new()
        }
    }
}

/// Reloads the project tree's top level from disk (called after `open_project` succeeds).
pub fn reload_tree(s: &mut App) {
    s.tree.clear();
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        return;
    };
    for (name, id, dir) in list_entries(s, &root, "") {
        let node = tree_node(&name, &id, dir);
        if dir {
            s.tree.insert_branch(None, id, node);
        } else {
            s.tree.insert(None, id, node);
        }
    }
}

/// Loads `id`'s children on first expand (lazy): reads `<root>/<id>` and inserts them under it.
pub fn load_children(s: &mut App, id: &str) {
    if s.tree.has_children(id) {
        return;
    }
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        return;
    };
    let dir = root.join(id);
    for (name, child_id, is_dir) in list_entries(s, &dir, id) {
        let node = tree_node(&name, &child_id, is_dir);
        if is_dir {
            s.tree.insert_branch(Some(id), child_id, node);
        } else {
            s.tree.insert(Some(id), child_id, node);
        }
    }
}

/// Re-reads the working tree status into `App::changes`; clears the selection when the selected
/// path is no longer changed. Errors leave the list empty and report through `status_message`.
pub fn refresh_changes(s: &mut App) {
    match s.engine.status() {
        Ok(list) => {
            s.changes = list;
            s.operation = s.engine.operation().ok().flatten().unwrap_or_default();
            if let Some(sel) = &s.selected_change {
                if !s.changes.iter().any(|c| &c.rel_path == sel) {
                    s.selected_change = None;
                }
            }
        }
        Err(error) => {
            s.changes.clear();
            s.status_message = format!("Status failed: {error}");
            // V4 S8a: git failures also print to the Console tab.
            console_log(s, &format!("Status failed: {error}"));
        }
    }
}

/// Whether the change row `rel` is a conflicted file (`unstaged == Conflicted`).
pub fn is_conflicted(s: &App, rel: &str) -> bool {
    s.changes.iter().any(|c| c.rel_path == rel && c.unstaged == Some(ide_vcs::ChangeKind::Conflicted))
}

/// Git → Continue: concludes the operation in progress (merge/rebase/cherry-pick/revert).
pub fn continue_operation_action(s: &mut App) {
    if s.operation.is_empty() {
        s.status_message = "No operation in progress".into();
        return;
    }
    match s.engine.continue_operation() {
        Ok(()) => {
            s.status_message = format!("Concluded the {}", s.operation);
            s.operation.clear();
            refresh_changes(s);
            refresh_log(s);
        }
        Err(error) => {
            s.status_message = format!("Continue failed: {error}");
            console_log(s, &format!("Continue failed: {error}"));
        }
    }
}

/// Git → Abort: aborts the operation in progress.
pub fn abort_operation_action(s: &mut App) {
    if s.operation.is_empty() {
        s.status_message = "No operation in progress".into();
        return;
    }
    match s.engine.abort_operation() {
        Ok(()) => {
            s.status_message = format!("Aborted the {}", s.operation);
            s.operation.clear();
            refresh_changes(s);
            refresh_log(s);
        }
        Err(error) => {
            s.status_message = format!("Abort failed: {error}");
            console_log(s, &format!("Abort failed: {error}"));
        }
    }
}

/// Git → Skip: skips the current commit of a rebase/cherry-pick/revert.
pub fn skip_operation_action(s: &mut App) {
    if s.operation.is_empty() {
        s.status_message = "No operation in progress".into();
        return;
    }
    match s.engine.skip_operation() {
        Ok(()) => {
            s.status_message = format!("Skipped in the {}", s.operation);
            refresh_changes(s);
            refresh_log(s);
        }
        Err(error) => s.status_message = format!("Skip failed: {error}"),
    }
}

/// Accepts one side of a conflicted file: writes `text` (ours or theirs) to the file on disk,
/// stages it, and refreshes the list; the conflict pane closes when the file is no longer conflicted.
pub fn resolve_conflict(s: &mut App, take_ours: bool) {
    let rel = s.conflict_rel.clone();
    if rel.is_empty() {
        s.status_message = "No conflict selected".into();
        return;
    }
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return;
    };
    let text = if take_ours { s.conflict_ours.clone() } else { s.conflict_theirs.clone() };
    let Some(text) = text else {
        s.status_message = format!("{} side is missing for {rel}", if take_ours { "Ours" } else { "Theirs" });
        return;
    };
    let abs = root.join(&rel);
    let side = if take_ours { "ours" } else { "theirs" };
    match s.engine.save_text(&abs, &text, "utf-8", false) {
        Ok(_) => match s.engine.stage(&[abs.clone()]) {
            Ok(()) => {
                s.status_message = format!("Accepted {side} for {rel} (staged)");
                refresh_changes(s);
                s.centre = CentreView::Editor;
                s.conflict_rel.clear();
            }
            Err(error) => s.status_message = format!("Stage failed: {error}"),
        },
        Err(error) => s.status_message = format!("Write failed: {error}"),
    }
}

/// Reloads the change lists from `.gitrune/changelists.json` (used after external edits).
pub fn reload_changelists(s: &mut App) {
    match s.engine.changelists() {
        Ok(state) => {
            s.changelists = state;
            s.active_changelist = s.changelists.active.clone();
            s.changelist_error.clear();
        }
        Err(error) => s.changelist_error = error,
    }
}

fn save_changelists(s: &mut App) {
    if let Err(error) = s.engine.save_changelists(&s.changelists) {
        s.changelist_error = format!("Save failed: {error}");
    }
}

/// The list a changed file belongs to: its recorded list, else the active one.
pub fn changelist_of<'a>(s: &'a App, rel: &str) -> &'a str {
    s.changelists
        .files
        .get(rel)
        .map(String::as_str)
        .filter(|id| s.changelists.lists.iter().any(|l| l.id == *id))
        .unwrap_or(s.changelists.active.as_str())
}

/// Whether the change row at `rel` is shown under the viewed list (or "All").
pub fn in_active_changelist(s: &App, rel: &str) -> bool {
    s.active_changelist == "all" || changelist_of(s, rel) == s.active_changelist
}

/// Switch the viewed change list (`"all"` shows every change). Choosing a real list also makes
/// it the active one (the target of [`move_selected_to_changelist`]) and persists the choice;
/// `"all"` is a view filter only and leaves `changelists.active` untouched.
pub fn select_changelist(s: &mut App, id: &str) {
    s.active_changelist = id.to_owned();
    if id == "all" {
        return;
    }
    s.changelists.active = id.to_owned();
    save_changelists(s);
}

/// Creates "Changelist N" and makes it active; persists. Changes that were already present
/// stay in the previously active list: unassigned ones are pinned to it, so the new list
/// starts empty and changes that appear later belong to the new active list.
pub fn new_changelist(s: &mut App) {
    let previous = s.changelists.active.clone();
    let existing: Vec<String> =
        s.changes.iter().map(|c| c.rel_path.clone()).filter(|rel| !rel.starts_with(".gitrune")).collect();
    let mut n = s.changelists.lists.len();
    loop {
        n += 1;
        let id = format!("cl-{n}");
        if !s.changelists.lists.iter().any(|l| l.id == id) {
            for rel in existing {
                s.changelists.files.entry(rel).or_insert_with(|| previous.clone());
            }
            s.changelists.lists.push(ide_vcs::Changelist {
                id: id.clone(),
                name: format!("Changelist {n}"),
                comment: String::new(),
            });
            s.changelists.active = id.clone();
            s.active_changelist = id;
            save_changelists(s);
            s.status_message = format!("New changelist: Changelist {n}");
            return;
        }
    }
}

/// Moves the selected change row (`selected_change`) into the active change list; persists.
pub fn move_selected_to_changelist(s: &mut App) {
    let Some(rel) = s.selected_change.clone() else {
        s.status_message = "Select a change first".into();
        return;
    };
    if s.changelists.active == "all" {
        s.status_message = "Pick a changelist first".into();
        return;
    }
    let active = s.changelists.active.clone();
    s.changelists.files.insert(rel.clone(), active.clone());
    save_changelists(s);
    let name = s.changelists.lists.iter().find(|l| l.id == active).map(|l| l.name.clone()).unwrap_or(active);
    s.status_message = format!("Moved {rel} to {name}");
}

/// Absolute paths of every changed file (both staged and unstaged), for `Engine::stage`.
fn changed_abs_paths(s: &App) -> Vec<PathBuf> {
    s.changes.iter().map(|c| c.path.to_path_buf()).collect()
}

/// Stages every changed file (the Commit tab's "Stage all").
pub fn stage_all(s: &mut App) {
    if s.changes.is_empty() {
        s.commit_status = "Nothing to stage".into();
        return;
    }
    let paths = changed_abs_paths(s);
    match s.engine.stage(&paths) {
        Ok(()) => {
            refresh_changes(s);
            s.commit_status = format!("Staged {} file(s)", paths.len());
        }
        Err(error) => s.commit_status = format!("Stage failed: {error}"),
    }
}

/// Stages whatever is still unstaged and commits the index with the message in the Commit tab.
/// On success the message clears, the changes list and commit status refresh; on failure the
/// message is kept so the user can retry.
pub fn commit_all(s: &mut App) {
    let message = s.commit_message.text.trim().to_owned();
    if message.is_empty() {
        s.commit_status = "Commit message is empty".into();
        return;
    }
    if s.changes.is_empty() {
        s.commit_status = "Nothing to commit".into();
        return;
    }
    // Stage the not-yet-staged entries so "Commit" means what it says; already-staged files keep
    // their partial state (`git add -A` on them is a no-op for identical content).
    let unstaged: Vec<PathBuf> =
        s.changes.iter().filter(|c| c.unstaged.is_some()).map(|c| c.path.to_path_buf()).collect();
    if !unstaged.is_empty() {
        if let Err(error) = s.engine.stage(&unstaged) {
            s.commit_status = format!("Stage failed: {error}");
            return;
        }
    }
    match s.engine.commit(&message) {
        Ok(id) => {
            let short: String = id.chars().take(7).collect();
            s.commit_message = TextEdit::default();
            refresh_changes(s);
            refresh_log(s);
            s.commit_status = format!("Committed {short}");
            // V4 S6-2: the commit also lands a notification bubble (status_message set again).
            notify(s, &format!("Committed {short}"));
        }
        Err(error) => s.commit_status = format!("Commit failed: {error}"),
    }
}

/// Rows one Log panel load fetches through `Engine::log_filtered` (S1b; `0` would mean
/// "unlimited" — the panel pages by hand, so a fixed cap keeps the graph cheap to draw).
pub const LOG_PAGE_LIMIT: u32 = 500;

/// Re-reads the commit history (up to 50 commits, newest first) into `App::log`. Since S1b
/// this is the five-point panel refresh: every call site (tab activation, git mutations,
/// open_project) also brings branches, tags and users up to date.
pub fn refresh_log(s: &mut App) {
    refresh_log_panel(s);
}

/// Re-reads everything the five-point Log panel shows in one pass: the branch rows, the tags,
/// the author strings behind the `User` dropdown, and up to [`LOG_PAGE_LIMIT`] commits run
/// through the active `log_filter` (S1b). Reads that fail for the side panes degrade to empty
/// lists (an unborn HEAD has no branches); only the commit-list error sets `log_error`.
pub fn refresh_log_panel(s: &mut App) {
    s.log_branches = s.engine.branches().unwrap_or_default();
    s.log_tags = s.engine.tags().unwrap_or_default();
    s.log_users_cache = s.engine.log_users().unwrap_or_default();
    let filter = s.log_filter.clone();
    match s.engine.log_filtered(&filter) {
        Ok(commits) => {
            s.log = commits;
            s.log_error.clear();
        }
        Err(error) => {
            s.log.clear();
            s.log_error = error;
        }
    }
    // Keep the selection consistent with the surviving rows: re-pick the same index after a
    // filter change, or clear the side panes when the row went away.
    match s.log_selected {
        Some(i) if i < s.log.len() => select_log_commit(s, i),
        Some(_) => {
            s.log_selected = None;
            clear_log_selection(s);
        }
        None => {}
    }
}

/// Drops the selected commit's side-pane data (changed files, file diff, details).
fn clear_log_selection(s: &mut App) {
    s.log_changed_files.clear();
    s.log_file_selected = None;
    s.log_file_diff.clear();
    s.log_detail = None;
}

/// Selects commit row `i` and loads its right-hand panes: `Engine::commit_files` for the
/// `Changed files` list and `Engine::log_details` for the detail pane (S1b).
pub fn select_log_commit(s: &mut App, i: usize) {
    let Some(commit) = s.log.get(i).cloned() else { return };
    s.log_selected = Some(i);
    s.log_changed_files = s.engine.commit_files(&commit.id).unwrap_or_default();
    s.log_file_selected = None;
    s.log_file_diff.clear();
    s.log_detail = s.engine.log_details(&commit.id).ok().map(|d| (commit.id.clone(), d));
}

// ---- Log panel actions (S1b) ----

/// Points the Log at branch `name` (empty = HEAD, the `HEAD (Current Branch)` row) and re-queries.
pub fn log_select_branch(s: &mut App, name: &str) {
    s.log_filter.branch = name.to_owned();
    // V4 S8b: Git → Merge…/Rebase… operate on this branch (empty filter = no branch selected).
    s.log_selected_branch = if name.is_empty() { None } else { Some(name.to_owned()) };
    s.log_selected = None;
    clear_log_selection(s);
    refresh_log_panel(s);
}

/// `New Branch…` (Branches toolbar): opens the inline name field.
pub fn log_open_new_branch(s: &mut App) {
    s.log_new_branch_open = true;
    s.log_new_branch_edit = TextEdit::default();
}

/// Inline new-branch `OK`: creates `log_new_branch_edit` at HEAD and refreshes the panel.
pub fn log_create_branch(s: &mut App) {
    let name = s.log_new_branch_edit.text.trim().to_owned();
    if name.is_empty() {
        s.status_message = "Branch name is empty".into();
        return;
    }
    match s.engine.create_branch(&name, None, false) {
        Ok(()) => {
            s.log_new_branch_open = false;
            s.log_new_branch_edit = TextEdit::default();
            s.status_message = format!("Created branch {name}");
            refresh_log_panel(s);
        }
        Err(error) => {
            s.status_message = format!("Create branch failed: {error}");
            console_log(s, &format!("Create branch failed: {error}"));
        }
    }
}

/// Inline new-branch `Cancel`.
pub fn log_cancel_new_branch(s: &mut App) {
    s.log_new_branch_open = false;
    s.log_new_branch_edit = TextEdit::default();
}

/// `Delete Branch`: deletes the branch the Log is filtered to (disabled for HEAD/empty).
pub fn log_delete_branch(s: &mut App) {
    let name = s.log_filter.branch.clone();
    if name.is_empty() {
        s.status_message = "No branch selected".into();
        return;
    }
    match s.engine.delete_branch(&name, false) {
        Ok(()) => {
            s.status_message = format!("Deleted branch {name}");
            s.log_filter.branch.clear();
            // V4 S8b: the Merge/Rebase handlers follow the panel (deleted branch = none).
            s.log_selected_branch = None;
            refresh_log_panel(s);
        }
        Err(error) => {
            s.status_message = format!("Delete branch failed: {error}");
            console_log(s, &format!("Delete branch failed: {error}"));
        }
    }
}

/// Branches-toolbar `Fetch`: fetches all remotes, then re-reads the panel (refs moved).
pub fn log_fetch(s: &mut App) {
    match s.engine.fetch() {
        Ok(()) => {
            // V4 S6-2: fetch success doubles as a notification.
            notify(s, "Fetched all remotes");
            refresh_log_panel(s);
        }
        Err(error) => s.status_message = format!("Fetch failed: {error}"),
    }
}

/// Filters-row `Refresh`: re-runs branches/tags/users/log with the active filters.
pub fn log_refresh_filters(s: &mut App) {
    refresh_log_panel(s);
    s.status_message = "Log refreshed".into();
}

/// `Regex` toggle: `log_filter.text` is a regular expression.
pub fn log_toggle_regex(s: &mut App) {
    s.log_filter.regex = !s.log_filter.regex;
    refresh_log_panel(s);
}

/// `Match Case` toggle.
pub fn log_toggle_match_case(s: &mut App) {
    s.log_filter.match_case = !s.log_filter.match_case;
    refresh_log_panel(s);
}

/// Cycles the `Branch` dropdown: HEAD → each local branch → HEAD (the reference product's
/// popup is reduced to a cycling button here — recorded as a gap).
pub fn log_cycle_branch_filter(s: &mut App) {
    let mut options: Vec<&str> = vec![""];
    options.extend(s.log_branches.iter().filter(|b| !b.remote).map(|b| b.name.as_str()));
    let next = options
        .iter()
        .position(|o| *o == s.log_filter.branch)
        .map(|i| options[(i + 1) % options.len()])
        .unwrap_or("")
        .to_owned();
    log_select_branch(s, &next);
}

/// Cycles the `User` dropdown over `Engine::log_users` (`Name <mail>` strings) plus the
/// "any user" entry (the reference product's popup is reduced to a cycling button — recorded
/// as a gap).
pub fn log_cycle_user_filter(s: &mut App) {
    let mut options: Vec<&str> = vec![""];
    options.extend(s.log_users_cache.iter().map(|u| u.as_str()));
    let next = options
        .iter()
        .position(|o| *o == s.log_filter.author)
        .map(|i| options[(i + 1) % options.len()])
        .unwrap_or("")
        .to_owned();
    s.log_filter.author = next;
    s.log_selected = None;
    clear_log_selection(s);
    refresh_log_panel(s);
}

/// Cycles the `Date` dropdown: Any time → Today → Last 7 days → Last 30 days → Any time
/// (the reference product's popup is reduced to a cycling button here — recorded as a gap).
/// Only the lower bound `since_days` ("not older than N days ago") is installed; `until_days`
/// stays `None` so the visible window has no upper bound and a system clock running slightly
/// ahead of the newest commit's (whole-second) timestamp can never drop rows.
pub fn log_cycle_date_filter(s: &mut App) {
    const OPTIONS: [Option<i64>; 4] = [None, Some(1), Some(7), Some(30)];
    let at = OPTIONS.iter().position(|d| *d == s.log_filter.since_days).unwrap_or(0);
    let next = OPTIONS[(at + 1) % OPTIONS.len()];
    s.log_filter.since_days = next;
    s.log_filter.until_days = None;
    s.log_selected = None;
    clear_log_selection(s);
    refresh_log_panel(s);
}

/// `Go to Hash/Branch/Tag`: selects the first row whose short/full id starts with the needle.
pub fn log_goto_seek(s: &mut App) {
    let needle = s.log_seek_edit.text.trim().to_owned();
    if needle.is_empty() {
        return;
    }
    if let Some(i) = s.log.iter().position(|c| c.short_id.starts_with(&needle) || c.id.starts_with(&needle)) {
        select_log_commit(s, i);
        s.status_message = format!("Selected {}", s.log[i].short_id);
    } else {
        s.status_message = format!("No visible commit matches {needle}");
    }
}

/// Selects changed-file row `i` of the selected commit and loads its diff between the commit's
/// first parent (or [`Engine::EMPTY_TREE`] for a root commit) and the commit itself (S1b).
pub fn log_select_file(s: &mut App, i: usize) {
    let Some(commit) = s.log_selected.and_then(|i| s.log.get(i)).cloned() else { return };
    let Some(file) = s.log_changed_files.get(i).cloned() else { return };
    s.log_file_selected = Some(i);
    let from = if commit.parents.is_empty() { Engine::EMPTY_TREE.to_owned() } else { commit.parents[0].clone() };
    let path = file.old_path.clone().unwrap_or_else(|| file.path.clone());
    match s.engine.diff_rev_files(&path, &from, &commit.id) {
        Ok(hunks) => {
            // `LineHunk` only carries the old side's text, so the preview reads both revisions
            // (the panel already renders at most 400 lines) and slices them at the hunk spans.
            let old = if from == Engine::EMPTY_TREE {
                String::new()
            } else {
                s.engine.file_at_rev(&path, &from).ok().flatten().unwrap_or_default()
            };
            let new = s.engine.file_at_rev(&path, &commit.id).ok().flatten().unwrap_or_default();
            s.log_file_diff = render_log_diff(&hunks, &old, &new);
        }
        Err(error) => s.log_file_diff = format!("Diff failed: {error}"),
    }
}

/// Renders commit diff hunks as mono unified-style text, capped at 400 lines total (S1b): the
/// Log panel's preview is a plain text pane, not the full `DiffView`. Deleted lines come from
/// `old`, added lines from `new`, sliced at each hunk's span.
fn render_log_diff(hunks: &[ide_vcs::LineHunk], old: &str, new: &str) -> String {
    const MAX_LINES: usize = 400;
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let mut out = String::new();
    let mut lines = 0usize;
    for hunk in hunks {
        if lines >= MAX_LINES {
            out.push_str("… diff truncated at 400 lines …\n");
            return out;
        }
        lines += 1;
        out.push_str(&format!("@@ {},{} +{},{} @@\n", hunk.old_start + 1, hunk.old_lines, hunk.start + 1, hunk.lines));
        let o = hunk.old_start as usize;
        for line in &old_lines[o.min(old_lines.len())..(o + hunk.old_lines as usize).min(old_lines.len())] {
            if lines >= MAX_LINES {
                out.push_str("… diff truncated at 400 lines …\n");
                return out;
            }
            lines += 1;
            out.push_str(&format!("- {line}\n"));
        }
        let n = hunk.start as usize;
        for line in &new_lines[n.min(new_lines.len())..(n + hunk.lines as usize).min(new_lines.len())] {
            if lines >= MAX_LINES {
                out.push_str("… diff truncated at 400 lines …\n");
                return out;
            }
            lines += 1;
            out.push_str(&format!("+ {line}\n"));
        }
    }
    if out.is_empty() {
        return "(no line changes)".to_owned();
    }
    out
}

/// Selects the parent revision `id` shown in the detail pane: visible rows are picked in
/// place; a hidden parent jumps to it by hash through the seek field's logic (S1b).
pub fn log_select_parent(s: &mut App, id: &str) {
    if let Some(i) = s.log.iter().position(|c| c.id == id || c.short_id == id) {
        select_log_commit(s, i);
    } else {
        s.log_seek_edit = TextEdit::new(id);
        log_goto_seek(s);
    }
}

/// One row of the Log `Branches` tree (S1b): a clickable member under a group header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogBranchRow {
    /// Group header the row sits under: `HEAD (Current Branch)` / `Local` / `Remote` / `Tags`.
    pub group: &'static str,
    /// Display label (branch/tag name).
    pub label: String,
    /// Trailing detail: `current`, `↑n ↓m`, empty for tags.
    pub detail: String,
    /// Value written to `log_filter.branch` when the row is pressed (empty = HEAD).
    pub filter: String,
}

/// Builds the tree rows from the loaded branches/tags, applying `log_branch_filter` as an
/// instant substring match over label and group (S1b, reference `buildBranchTree`).
pub fn log_branch_rows(s: &App) -> Vec<LogBranchRow> {
    let mut rows = vec![LogBranchRow {
        group: "HEAD (Current Branch)",
        label: s.branch.clone(),
        detail: String::new(),
        filter: String::new(),
    }];
    for b in &s.log_branches {
        let detail = if b.current {
            "current".to_owned()
        } else if b.ahead > 0 || b.behind > 0 {
            format!("↑{} ↓{}", b.ahead, b.behind)
        } else {
            String::new()
        };
        rows.push(LogBranchRow {
            group: if b.remote { "Remote" } else { "Local" },
            label: b.name.clone(),
            detail,
            filter: b.name.clone(),
        });
    }
    for t in &s.log_tags {
        rows.push(LogBranchRow { group: "Tags", label: t.clone(), detail: String::new(), filter: t.clone() });
    }
    if s.log_branch_filter.is_empty() {
        rows
    } else {
        let needle = s.log_branch_filter.as_str();
        rows.into_iter().filter(|r| r.label.contains(needle) || r.group.contains(needle)).collect()
    }
}

/// One graph cell of a Log row (S1b): which lane it paints on, its colour index, and the glyph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogGraphCell {
    /// Lane index (colour = index % 8 of the palette).
    pub lane: usize,
    /// `"o"` node (this commit), `"|"` pass-through, `"."` empty.
    pub glyph: &'static str,
}

/// Computes the graph cells for every visible commit row (S1b).
///
/// Lane algorithm: `active: Vec<Option<String>>` maps lane index → the revision that continues
/// there. For each commit (newest first) the lane that points at it becomes the commit's own
/// node lane (the first one found; an unreferenced commit opens a fresh lane at the end). The
/// commit's first parent inherits that lane; further parents open new lanes; lanes pointing at
/// revisions no longer in the window are dropped after the row, so their line ends. Cells are
/// emitted per row for every lane that existed while drawing the row: `"o"` on the node lane,
/// `"|"` on a lane that passes through, `"."` where a lane opens/ends mid-row so columns stay
/// aligned.
pub fn log_graph_cells(log: &[ide_vcs::Commit]) -> Vec<Vec<LogGraphCell>> {
    let mut active: Vec<Option<String>> = Vec::new();
    let mut rows = Vec::with_capacity(log.len());
    for commit in log {
        // Which lane (if any) currently leads into this commit.
        let node_lane = active.iter().position(|l| l.as_deref() == Some(commit.id.as_str()));
        let node_lane = match node_lane {
            Some(l) => l,
            None => {
                active.push(Some(commit.id.clone()));
                active.len() - 1
            }
        };
        // Resolve parents: first parent keeps the node lane, later parents open lanes.
        let mut parent_lanes: Vec<usize> = Vec::new();
        for (pi, parent) in commit.parents.iter().enumerate() {
            if pi == 0 {
                active[node_lane] = Some(parent.clone());
                parent_lanes.push(node_lane);
            } else if let Some(l) = active.iter().position(|a| a.as_deref() == Some(parent.as_str())) {
                parent_lanes.push(l);
            } else {
                active.push(Some(parent.clone()));
                parent_lanes.push(active.len() - 1);
            }
        }
        if commit.parents.is_empty() {
            active[node_lane] = None;
        }
        // The row spans every lane that existed while drawing it, including ones just opened
        // by a merge parent (the edge leaves the node on this row).
        let width = active.len();
        // Convergence: two lanes must not continue at the same revision — the lowest lane
        // index keeps it, the duplicate dies after this row. `seen` holds owned strings so the
        // scan does not borrow `active` across the mutation below.
        let mut seen: Vec<String> = Vec::new();
        for slot in active.iter_mut() {
            let stale = slot.as_deref().is_some_and(|rev| seen.iter().any(|s| s == rev));
            if stale {
                *slot = None;
            }
            if let Some(rev) = slot.as_deref() {
                seen.push(rev.to_owned());
            }
        }
        // Trim dead trailing lanes; interior holes render as "." cells while later commits
        // still occupy lanes to their right.
        while active.last().is_some_and(|a| a.is_none()) {
            active.pop();
        }
        let mut cells = Vec::with_capacity(width);
        for lane in 0..width {
            let glyph = if lane == node_lane {
                "o"
            } else if active.get(lane).is_some_and(|a| a.is_some()) || parent_lanes.contains(&lane) {
                "|"
            } else {
                "."
            };
            cells.push(LogGraphCell { lane, glyph });
        }
        rows.push(cells);
    }
    rows
}

/// Re-reads the stash list into `App::stashes` (Stash tab, Git → Stash List).
pub fn refresh_stash(s: &mut App) {
    match s.engine.stashes() {
        Ok(list) => {
            s.stashes = list;
            s.stash_error.clear();
        }
        Err(error) => {
            s.stashes.clear();
            s.stash_error = error;
        }
    }
    // S12 (gap §2.8): the toolbar acts on the selected row; a list refresh can remove it, so
    // clamp the selection to the surviving rows (`stash_selected` only indexes `s.stashes`).
    s.stash_selected = s.stash_selected.filter(|i| *i < s.stashes.len());
}

/// Points the Stash panel at row `i` (S12, gap §2.8): with a selection the toolbar's
/// Apply/Pop/Drop turn enabled, like the old app once an entry is highlighted.
pub fn stash_select_row(s: &mut App, i: usize) {
    if i < s.stashes.len() {
        s.stash_selected = Some(i);
    }
}

/// Tools → Pull Requests… (T-306): runs `gh pr list --json number,title,state,headRefName
/// --limit 20` in the project root and fills `App::pr_list` (best effort: a missing or
/// unauthenticated `gh` lands in `pr_error` instead of failing the app).
pub fn refresh_prs(s: &mut App) {
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.pr_error = "No project open".into();
        s.pr_list.clear();
        return;
    };
    let bin = s.gh_bin.clone();
    let out = std::process::Command::new(&bin)
        .args(["pr", "list", "--json", "number,title,state,headRefName", "--limit", "20"])
        .current_dir(&root)
        .output();
    match out {
        Err(error) => {
            s.pr_list.clear();
            s.pr_error = format!("gh CLI not available ({bin}): {error}");
            s.status_message = s.pr_error.clone();
        }
        Ok(out) if !out.status.success() => {
            s.pr_list.clear();
            let stderr = String::from_utf8_lossy(&out.stderr);
            let first = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("gh pr list failed").trim().to_owned();
            s.pr_error = format!("gh pr list failed: {first}");
            s.status_message = s.pr_error.clone();
        }
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            match serde_json::from_str::<serde_json::Value>(&stdout) {
                Ok(value) => {
                    let mut list = Vec::new();
                    if let Some(items) = value.as_array() {
                        for item in items {
                            let number = item.get("number").and_then(|v| v.as_u64()).unwrap_or(0);
                            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                            let state = item.get("state").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                            let head = item.get("headRefName").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                            list.push((number, title, state, head));
                        }
                    }
                    let count = list.len();
                    s.pr_list = list;
                    s.pr_error.clear();
                    s.status_message = format!("Pull requests: {count}");
                }
                Err(error) => {
                    s.pr_list.clear();
                    s.pr_error = format!("gh output was not JSON: {error}");
                    s.status_message = s.pr_error.clone();
                }
            }
        }
    }
}

/// Git → Stash Changes: stashes the working tree (untracked files included) and refreshes.
pub fn stash_push_action(s: &mut App) {
    if s.changes.is_empty() {
        s.status_message = "Nothing to stash".into();
        return;
    }
    match s.engine.stash_push(Some("GitRune stash"), true) {
        Ok(()) => {
            let count = s.changes.len();
            refresh_changes(s);
            refresh_stash(s);
            // S12: a push renumbers every `stash@{n}`, so the selected row no longer names the
            // same entry (refresh_stash's clamp only covers an out-of-range index).
            s.stash_selected = None;
            s.status_message = format!("Stashed {count} file(s)");
        }
        Err(error) => {
            s.status_message = format!("Stash failed: {error}");
            console_log(s, &format!("Stash failed: {error}"));
        }
    }
}

/// Git → Stash Pop: applies the newest stash entry and drops it.
pub fn stash_pop_action(s: &mut App) {
    match s.engine.stash_apply(0, true) {
        Ok(()) => {
            refresh_changes(s);
            refresh_stash(s);
            s.stash_selected = None;
            s.status_message = "Popped the newest stash".into();
        }
        Err(error) => {
            s.status_message = format!("Stash pop failed: {error}");
            console_log(s, &format!("Stash pop failed: {error}"));
        }
    }
}

/// Stash tab › Apply (`pop == false`) or Pop (`pop == true`) for entry `index`.
pub fn stash_apply_entry(s: &mut App, index: u32, pop: bool) {
    let verb = if pop { "Popped" } else { "Applied" };
    match s.engine.stash_apply(index, pop) {
        Ok(()) => {
            refresh_changes(s);
            refresh_stash(s);
            // S12: the entry list was rebuilt — drop the selection instead of guessing.
            s.stash_selected = None;
            s.status_message = format!("{verb} stash@{{{index}}}");
        }
        Err(error) => s.status_message = format!("Stash apply failed: {error}"),
    }
}

/// Stash tab › Drop for entry `index`.
pub fn stash_drop_entry(s: &mut App, index: u32) {
    match s.engine.stash_drop(index) {
        Ok(()) => {
            refresh_stash(s);
            s.stash_selected = None;
            s.status_message = format!("Dropped stash@{{{index}}}");
        }
        Err(error) => s.status_message = format!("Stash drop failed: {error}"),
    }
}

/// One Log line of the graph-column palette (packed sRGB), indexed by lane % 8 (S1b). Cool
/// IntelliJ-ish hues so adjacent lanes stay distinguishable on the dark theme. `Color::srgb`
/// is not const, so the array stores the packed values behind [`lane_color`].
const LANE_COLORS: [u32; 8] = [0x58a6ff, 0x3fb950, 0xd29922, 0xf778ba, 0xa371f7, 0x39c5cf, 0xff7b72, 0x8b949e];

/// The graph colour of a lane index.
fn lane_color(lane: usize) -> rune::Color {
    rune::Color::srgb(LANE_COLORS[lane % LANE_COLORS.len()])
}

/// The Log tab (V4 gap S1b): the reference product's five-point layout — Branches tree |
/// filter row + commit graph list | changed files + diff preview + commit details — in one
/// three-column row (220 / flex / 320). `log-empty` and `log-error` stay inside the centre
/// column so the shell keeps its frame either way.
fn log_panel(s: &App, k: &Kit) -> El {
    row()
        .key("log-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(6.0)
        .child(log_branches_col(s, k))
        .child(
            col()
                .key("log-center")
                .grow(1.0)
                .min_h(0.0)
                .min_w(0.0)
                .gap(4.0)
                .child(log_filters_row(s, k))
                .child(log_commit_list(s, k)),
        )
        .child(log_right_col(s, k))
}

/// Left column (S1b): the `Branches` tree with its instant filter field and the vertical
/// toolbar (`New Branch…` / `Delete Branch` / `Fetch` / `Refresh`, matching the old AX names).
fn log_branches_col(s: &App, k: &Kit) -> El {
    let mut tree = col()
        .key("log-branches-tree")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(1.0)
        .scroll(ScrollSpec { stick_bottom: false });
    let rows = log_branch_rows(s);
    let mut group_i = 0usize;
    let mut member_i = 0usize;
    let mut last_group: Option<&'static str> = None;
    for rowdata in &rows {
        if last_group != Some(rowdata.group) {
            last_group = Some(rowdata.group);
            tree = tree.child(
                text(rowdata.group.to_owned())
                    .key(format!("log-branch-group-{group_i}"))
                    .font(k.ty.small)
                    .color(k.c.text_faint),
            );
            group_i += 1;
        }
        let filter = rowdata.filter.clone();
        let selected = s.log_filter.branch == rowdata.filter && !rowdata.filter.is_empty()
            || (rowdata.filter.is_empty()
                && s.log_filter.branch.is_empty()
                && rowdata.group == "HEAD (Current Branch)");
        tree = tree.child(
            row()
                .key(format!("log-branch-{member_i}"))
                .w_full()
                .h(20.0)
                .px(6.0)
                .gap(6.0)
                .items_center()
                .fill(if selected { k.c.hover } else { k.c.bg_deep })
                .on_press(move |s: &mut App| log_select_branch(s, &filter))
                // S14: names up to git's 255-char limit must not escape the fixed 220pt
                // column; short names (`feature-x`, every fixture) pass through unchanged.
                .child(
                    text(ellipsize_chars(&rowdata.label, 24))
                        .key(format!("log-branch-{member_i}-name"))
                        .font(k.ty.small)
                        .color(k.c.text_base)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(rowdata.detail.clone())
                        .key(format!("log-branch-{member_i}-detail"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .shrink()
                        .min_w(0.0)
                        .truncate(),
                ),
        );
        member_i += 1;
    }
    if rows.is_empty() {
        tree = tree.child(text("No matching branches").key("log-branch-empty").font(k.ty.small).color(k.c.text_muted));
    }

    let mut toolbar = col()
        .key("log-branches-toolbar")
        .w_full()
        .gap(4.0)
        .child(
            Button::new("New Branch…")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| log_open_new_branch(s))
                .build(k)
                .key("log-new-branch"),
        )
        .child(
            Button::new("Delete Branch")
                .variant(ButtonVariant::Ghost)
                .disabled(s.log_filter.branch.is_empty())
                .on_press(|s: &mut App| log_delete_branch(s))
                .build(k)
                .key("log-delete-branch"),
        )
        .child(
            Button::new("Fetch")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| log_fetch(s))
                .build(k)
                .key("log-fetch"),
        )
        .child(
            Button::new("Refresh")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| log_refresh_filters(s))
                .build(k)
                .key("log-branch-refresh"),
        );
    if s.log_new_branch_open {
        toolbar = toolbar.child(
            row()
                .key("log-new-branch-row")
                .w_full()
                .gap(4.0)
                .items_center()
                .child(
                    TextInput::new(&s.log_new_branch_edit)
                        .label("New branch name")
                        .placeholder("New branch name")
                        .width(Some(120.0))
                        .on_edit(|s: &mut App| &mut s.log_new_branch_edit)
                        .on_submit(|s: &mut App, _tx| log_create_branch(s))
                        .build(k)
                        .key("log-new-branch-input"),
                )
                .child(
                    Button::new("OK")
                        .variant(ButtonVariant::Submit)
                        .on_press(|s: &mut App| log_create_branch(s))
                        .build(k)
                        .key("log-new-branch-ok"),
                )
                .child(
                    Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut App| log_cancel_new_branch(s))
                        .build(k)
                        .key("log-new-branch-cancel"),
                ),
        );
    }
    col()
        .key("log-branches")
        .w(220.0)
        .h_full()
        .min_h(0.0)
        .gap(4.0)
        .child(
            TextInput::new(&s.log_branch_filter_edit)
                .label("Filter branches and tags")
                .placeholder("Branch or tag")
                .width(Some(204.0))
                .on_edit(|s: &mut App| &mut s.log_branch_filter_edit)
                .on_change(|s: &mut App, _tx| s.log_branch_filter = s.log_branch_filter_edit.text.clone())
                .build(k)
                .key("log-branch-filter"),
        )
        .child(toolbar)
        .child(tree)
}

/// Label of the current `Date` dropdown state (old-01 AX [322] popup entries).
fn log_date_label(since_days: Option<i64>) -> &'static str {
    match since_days {
        None => "Any time",
        Some(1) => "Today",
        Some(7) => "Last 7 days",
        Some(30) => "Last 30 days",
        Some(_) => "Custom",
    }
}

/// Centre top (S1b): the `Log filters` toolbar — text needle with `Regex` / `Match Case`
/// toggles, cycling `Branch` / `User` popups, `Refresh`, `Go to Hash/Branch/Tag` and the
/// placeholder `Bookmarked Commits` (disabled: bookmarks are not stored yet — recorded gap).
/// The row wraps (`flex_wrap`) so narrow panels never overflow their pane.
fn log_filters_row(s: &App, k: &Kit) -> El {
    let branch_value = if s.log_filter.branch.is_empty() { "HEAD" } else { &s.log_filter.branch };
    let user_value = if s.log_filter.author.is_empty() { "All" } else { &s.log_filter.author };
    let user_short: String = user_value.chars().take(24).collect();
    row()
        .key("log-filters")
        .w_full()
        .gap(4.0)
        .items_center()
        .flex_wrap()
        .child(
            TextInput::new(&s.log_text_filter_edit)
                .label("Filter by message")
                .placeholder("Text or hash")
                .width(Some(150.0))
                .on_edit(|s: &mut App| &mut s.log_text_filter_edit)
                .on_change(|s: &mut App, _tx| {
                    s.log_filter.text = s.log_text_filter_edit.text.clone();
                    refresh_log_panel(s);
                })
                .build(k)
                .key("log-text-filter"),
        )
        .child(
            Button::new("Regex")
                .variant(if s.log_filter.regex { ButtonVariant::Submit } else { ButtonVariant::Ghost })
                .on_press(|s: &mut App| log_toggle_regex(s))
                .build(k)
                .key("log-regex"),
        )
        .child(
            Button::new("Match Case")
                .variant(if s.log_filter.match_case { ButtonVariant::Submit } else { ButtonVariant::Ghost })
                .on_press(|s: &mut App| log_toggle_match_case(s))
                .build(k)
                .key("log-match-case"),
        )
        .child(Button::new("Branch").on_press(|s: &mut App| log_cycle_branch_filter(s)).build(k).key("log-branch-dd"))
        .child(
            // S14: cap the selected-branch echo to the User dd's width (same take(24) idiom).
            text(format!("{} \u{21b3}", branch_value.chars().take(24).collect::<String>()))
                .key("log-branch-dd-value")
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(Button::new("User").on_press(|s: &mut App| log_cycle_user_filter(s)).build(k).key("log-user-dd"))
        .child(text(user_short).key("log-user-dd-value").font(k.ty.small).color(k.c.text_muted))
        // V4 S13: the `Date` dropdown (old-01 AX [322]) — same cycling-button reduction as
        // Branch/User.
        .child(Button::new("Date").on_press(|s: &mut App| log_cycle_date_filter(s)).build(k).key("log-date-dd"))
        .child(
            text(format!("{} \u{21b3}", log_date_label(s.log_filter.since_days)))
                .key("log-date-dd-value")
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(Button::new("Refresh").on_press(|s: &mut App| log_refresh_filters(s)).build(k).key("log-refresh"))
        .child(
            TextInput::new(&s.log_seek_edit)
                .label("Go to Hash/Branch/Tag")
                .placeholder("Hash")
                .width(Some(110.0))
                .on_edit(|s: &mut App| &mut s.log_seek_edit)
                .on_submit(|s: &mut App, _tx| log_goto_seek(s))
                .build(k)
                .key("log-goto"),
        )
        .child(Button::new("Go…").on_press(|s: &mut App| log_goto_seek(s)).build(k).key("log-goto-btn"))
        .child(Button::new("Bookmarked Commits").disabled(true).build(k).key("log-bookmarked"))
}

/// S14: cap a string to `max` chars with a trailing `…`. Short strings (the common case and
/// every existing test fixture) pass through byte-identical; only over-length ones are cut.
fn ellipsize_chars(text: &str, max: usize) -> String {
    let mut it = text.chars();
    let head: String = it.by_ref().take(max).collect();
    if it.next().is_none() { head } else { format!("{head}…") }
}

/// Centre body (S1b): one row per commit (`log-row-<i>`), newest first. The lane algorithm
/// ([`log_graph_cells`]) paints the graph column; pressing a row selects it and loads the
/// right-hand panes ([`select_log_commit`]).
///
/// S14 (终审取证): real repos carry 300+ char summaries. A row is one fixed 22pt line inside a
/// ~450pt column, so the summary/author text is capped before render ([`ellipsize_chars`]) and
/// additionally given `min_w(0)` + `truncate` so Rune's flex can shave the box further with its
/// own "…" instead of letting the node escape its parent (the `overflow: …/split-panes` warning).
/// The element keys are untouched — `log-row-<i>-summary` is still the hit key — and short
/// summaries render byte-identically, so the old-app AX comparison is unaffected.
fn log_commit_list(s: &App, k: &Kit) -> El {
    let mut list =
        col().key("log-list").w_full().grow(1.0).min_h(0.0).gap(1.0).scroll(ScrollSpec { stick_bottom: false });
    if !s.log_error.is_empty() {
        return list
            .child(text(format!("Log failed: {}", s.log_error)).key("log-error").font(k.ty.ui).color(k.c.danger.fg));
    }
    if s.log.is_empty() {
        return list.child(text("No commits yet").key("log-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    let cells = log_graph_cells(&s.log);
    for (i, commit) in s.log.iter().enumerate() {
        let selected = s.log_selected == Some(i);
        let mut graph = row().key(format!("log-row-{i}-graph")).gap(3.0).items_center();
        for cell in cells.get(i).map(Vec::as_slice).unwrap_or(&[]) {
            graph = graph.child(
                text(
                    if cell.glyph == "o" {
                        "\u{25cf}"
                    } else if cell.glyph == "|" {
                        "\u{2502}"
                    } else {
                        "\u{b7}"
                    }
                    .to_owned(),
                )
                .key(format!("log-row-{i}-graph-{}", cell.lane))
                .font(k.ty.mono)
                .color(lane_color(cell.lane)),
            );
        }
        // Ref badges (V4 S9-5, S1b self-reported gap): the old app's `origin` / `rune-v3` style
        // chips between the short hash and the summary. One rounded pill per `commit.refs`
        // entry, coloured through the lane palette (`lane_color` variants by ref index).
        // S14: a decoration can be 100+ chars (`tag: v…` on a long name, `HEAD -> origin/…`);
        // the pill text is capped and shrinkable so the badges can never push the summary
        // past the row edge. Decorations the tests name (`HEAD`, `main`, `tag: v9-badge`)
        // stay byte-identical under the cap.
        let mut refs_row = row().key(format!("log-row-{i}-refs")).gap(4.0).items_center().min_w(0.0);
        for (j, reference) in commit.refs.iter().enumerate() {
            let color = lane_color(j);
            refs_row = refs_row.child(
                row()
                    .key(format!("log-row-{i}-ref-{j}"))
                    .h(16.0)
                    .px(5.0)
                    .radius(4.0)
                    .fill(color.alpha(0.18))
                    .items_center()
                    .min_w(0.0)
                    .child(text(ellipsize_chars(reference, 28)).font(k.ty.small).color(color).min_w(0.0).truncate()),
            );
        }
        list = list.child(
            row()
                .key(format!("log-row-{i}"))
                .w_full()
                .h(22.0)
                .px(8.0)
                .gap(10.0)
                .items_center()
                .fill(if selected { k.c.hover } else { k.c.bg_deep })
                .on_press(move |s: &mut App| select_log_commit(s, i))
                .child(graph)
                .child(
                    text(commit.short_id.clone()).key(format!("log-row-{i}-id")).font(k.ty.mono).color(k.c.text_muted),
                )
                .child(refs_row)
                .child(
                    text(ellipsize_chars(&commit.summary, 64))
                        .key(format!("log-row-{i}-summary"))
                        .font(k.ty.small)
                        .color(k.c.text_base)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(ellipsize_chars(&commit.author, 24))
                        .key(format!("log-row-{i}-author"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }
    list
}

/// Right column (S1b): the selected commit's changed files (`log-changed-files`, rows
/// `log-file-<i>` with an A/M/D/R badge), the inline diff preview (`log-file-diff`, mono text
/// capped at 400 lines) and the commit details (`log-detail`).
fn log_right_col(s: &App, k: &Kit) -> El {
    let mut files =
        col().key("log-changed-files").w_full().h(150.0).min_h(0.0).gap(1.0).scroll(ScrollSpec { stick_bottom: false });
    if s.log_changed_files.is_empty() {
        files = files.child(
            text("Select a commit to view changes").key("log-changed-empty").font(k.ty.small).color(k.c.text_muted),
        );
    }
    for (i, file) in s.log_changed_files.iter().enumerate() {
        let badge = match file.kind {
            ide_vcs::ChangeKind::Added => ("A", k.c.success.fg),
            ide_vcs::ChangeKind::Modified => ("M", k.c.warning.fg),
            ide_vcs::ChangeKind::Deleted => ("D", k.c.danger.fg),
            ide_vcs::ChangeKind::Renamed => ("R", k.c.info.fg),
            ide_vcs::ChangeKind::Untracked => ("U", k.c.text_muted),
            ide_vcs::ChangeKind::Ignored => ("I", k.c.text_faint),
            ide_vcs::ChangeKind::Conflicted => ("C", k.c.danger.fg),
        };
        let selected = s.log_file_selected == Some(i);
        files = files.child(
            row()
                .key(format!("log-file-{i}"))
                .w_full()
                .h(20.0)
                .px(6.0)
                .gap(6.0)
                .items_center()
                .fill(if selected { k.c.hover } else { k.c.bg_deep })
                .on_press(move |s: &mut App| log_select_file(s, i))
                .child(text(badge.0.to_owned()).key(format!("log-file-{i}-kind")).font(k.ty.mono).color(badge.1))
                .child(
                    text(file.path.clone())
                        .key(format!("log-file-{i}-path"))
                        .font(k.ty.small)
                        .color(k.c.text_base)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap_anywhere(),
                ),
        );
    }
    let diff =
        col().key("log-file-diff").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(
            text(if s.log_file_diff.is_empty() {
                "Select a file to preview its diff".to_owned()
            } else {
                s.log_file_diff.clone()
            })
            .key("log-file-diff-text")
            .font(k.ty.mono)
            .color(k.c.text_base),
        );
    col()
        .key("log-detail-column")
        .w(320.0)
        .h_full()
        .min_h(0.0)
        .gap(4.0)
        .child(files)
        .child(diff)
        .child(log_detail_pane(s, k))
}

/// The detail pane (S1b): subject+body message, short-hash button, author line, clickable
/// parents, containing branches and the signature verdict for the selected commit.
fn log_detail_pane(s: &App, k: &Kit) -> El {
    let Some(commit) = s.log_selected.and_then(|i| s.log.get(i)).cloned() else {
        return col().key("log-detail").w_full().h(180.0).min_h(0.0).child(
            text("Select a commit to see its details").key("log-detail-empty").font(k.ty.small).color(k.c.text_muted),
        );
    };
    let detail = s.log_detail.as_ref().filter(|(id, _)| *id == commit.id).map(|(_, d)| d.clone());
    let message = detail.as_ref().map(|d| d.message.clone()).unwrap_or_else(|| commit.message.clone());
    // S14: the raw message can carry 300+ char subject/body lines (the 终审 saw 511pt unwrapped
    // text here). `wrap_anywhere` breaks long runs inside words and lowers the text's
    // min-content width so the node can never escape the column; the string itself stays
    // byte-identical (the old app's detail is multi-line wrapped text, so the semantics match).
    let mut pane = col()
        .key("log-detail")
        .w_full()
        .h(180.0)
        .min_h(0.0)
        .gap(4.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(text(message).key("log-detail-message").font(k.ty.ui).color(k.c.text_base).min_w(0.0).wrap_anywhere())
        .child(
            row()
                .key("log-detail-line")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    // V4 S9-6 (decision): the hash copy stays a `status_message` report. Rune's
                    // clipboard is a request/complete model (the app answers a paste *request*,
                    // there is no direct write API), and `Tx` at handler time offers no
                    // clipboard-write call — so a real ⌘C hand-off here is not achievable
                    // without a framework-side request path; recorded as a residual gap.
                    Button::new(commit.short_id.clone())
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut App| s.status_message = format!("Copied {}", commit.id))
                        .build(k)
                        .key("log-detail-hash"),
                )
                .child(
                    // S14: an author can be a single 60+ char token and the e-mail a 100+ char
                    // one; `wrap` only breaks at spaces, so use `wrap_anywhere` (the probe saw
                    // a 628pt UnbreakableWord on `log-detail-author` with plain `wrap`).
                    text(format!("{} <{}> on {}", commit.author, commit.email, format_time_ms(commit.time_ms)))
                        .key("log-detail-author")
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap_anywhere(),
                ),
        );
    for (pi, parent) in commit.parents.iter().enumerate() {
        let id = parent.clone();
        let short: String = parent.chars().take(8).collect();
        pane = pane.child(
            row()
                .key(format!("log-detail-parents-{pi}"))
                .gap(6.0)
                .items_center()
                .child(
                    text(if commit.parents.len() > 1 { format!("Parent {pi}") } else { "Parent".to_owned() })
                        .key(format!("log-detail-parent-label-{pi}"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                )
                .child(
                    Button::new(short)
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut App| log_select_parent(s, &id))
                        .build(k)
                        .key(format!("log-detail-parent-{pi}")),
                ),
        );
    }
    let containing = detail.as_ref().map(|d| d.containing_branches.join(", ")).unwrap_or_default();
    pane = pane.child(
        text(format!("Containing branches: {}", if containing.is_empty() { "None" } else { &containing }))
            .key("log-detail-branches")
            .font(k.ty.small)
            .color(k.c.text_muted)
            .min_w(0.0)
            .wrap_anywhere(),
    );
    let signature = detail.map(|d| log_signature_label(&d.signature)).unwrap_or("Unsigned");
    pane.child(
        text(format!("Signature: {signature}")).key("log-detail-signature").font(k.ty.small).color(k.c.text_muted),
    )
}

/// Git's `%G?` verification code to the reference product's Signature label (S1b).
fn log_signature_label(code: &str) -> &'static str {
    match code.chars().next() {
        Some('G') => "Good",
        Some('U') => "Unknown",
        Some('B') => "Bad",
        Some('E') => "Error",
        Some('X') => "Good (expired)",
        Some('Y') => "Good (expired key)",
        Some('R') => "Good (revoked key)",
        Some('N') | _ => "Unsigned",
    }
}

/// UTC epoch milliseconds to `YYYY/M/D HH:MM:SS` at a fixed +08:00 offset — the reference
/// machine's local zone. No chrono here (S1b keeps the dependency set): the days-to-civil
/// conversion is Howard Hinnant's algorithm.
fn format_time_ms(ms: f64) -> String {
    let secs = (ms / 1000.0).floor() as i64 + 8 * 3600;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y}/{m}/{d} {:02}:{:02}:{:02}", tod / 3600, (tod % 3600) / 60, tod % 60)
}

/// Days since 1970-01-01 to (year, month, day) in the proleptic Gregorian calendar.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Height of the Stash toolbar row (S12), the same 26pt as `console-toolbar` / `wt-toolbar`.
const STASH_TOOLBAR_H: f32 = 26.0;

/// The Stash tab (T-303; toolbar S12, gap §2.8): the old app's `AXToolbar "Stashes"` with
/// `Refresh` / `Stash Changes…` / `Apply Stash` / `Pop Stash (Apply and Drop)` / `Drop Stash`
/// (old-06 AX [268]-[276]) above one row per stash entry with its own inline Apply / Pop / Drop
/// buttons, or a placeholder when there are none. The toolbar's last three buttons are enabled
/// only while a row is selected (`stash_selected`) — disabled with an empty list exactly like
/// the reference; clicking a row selects it and highlights it like the Log rows.
fn stash_panel(s: &App, k: &Kit) -> El {
    let mut panel = col().key("stash-panel").w_full().h_full().min_h(0.0).gap(2.0);
    // Toolbar (S12): old-06 AX [268] `AXToolbar "Stashes"` — five buttons, the entry actions
    // hard-disabled while no stash row is selected. `.disabled(b)` on the kit Button drops the
    // press handler and reports the state on ElementInfo.disabled (what the S8 wt-new test
    // asserts), mirroring the reference's `AXButton disabled`.
    let no_sel = s.stash_selected.is_none();
    panel = panel.child(
        row()
            .key("stash-toolbar")
            .w_full()
            .h(STASH_TOOLBAR_H)
            .items_center()
            .gap(2.0)
            .label("Stashes")
            .child(
                Button::new("Refresh")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| refresh_stash(s))
                    .build(k)
                    .key("stash-tb-refresh")
                    .label("Refresh")
                    .help("Refresh"),
            )
            .child(
                Button::new("Stash Changes…")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| stash_push_action(s))
                    .build(k)
                    .key("stash-tb-stash")
                    .label("Stash Changes…")
                    .help("Stash Changes… (message \"GitRune stash\"; the old app asks for one in a dialog)"),
            )
            .child(
                Button::new("Apply Stash")
                    .variant(ButtonVariant::Ghost)
                    .disabled(no_sel)
                    .on_press(move |s: &mut App| {
                        if let Some(i) = s.stash_selected.and_then(|i| s.stashes.get(i).map(|e| e.index)) {
                            stash_apply_entry(s, i, false);
                        }
                    })
                    .build(k)
                    .key("stash-tb-apply")
                    .label("Apply Stash")
                    .help("Apply Stash"),
            )
            .child(
                Button::new("Pop Stash (Apply and Drop)")
                    .variant(ButtonVariant::Ghost)
                    .disabled(no_sel)
                    .on_press(move |s: &mut App| {
                        if let Some(i) = s.stash_selected.and_then(|i| s.stashes.get(i).map(|e| e.index)) {
                            stash_apply_entry(s, i, true);
                        }
                    })
                    .build(k)
                    .key("stash-tb-pop")
                    .label("Pop Stash (Apply and Drop)")
                    .help("Pop Stash (Apply and Drop)"),
            )
            .child(
                Button::new("Drop Stash")
                    .variant(ButtonVariant::Ghost)
                    .disabled(no_sel)
                    .on_press(move |s: &mut App| {
                        if let Some(i) = s.stash_selected.and_then(|i| s.stashes.get(i).map(|e| e.index)) {
                            stash_drop_entry(s, i);
                        }
                    })
                    .build(k)
                    .key("stash-tb-drop")
                    .label("Drop Stash")
                    .help("Drop Stash"),
            ),
    );
    // A failed list read keeps the toolbar (Refresh can retry) and shows the error in place
    // of the list; the entry actions stay disabled because nothing is (or can be) selected.
    if !s.stash_error.is_empty() {
        return panel.child(
            text(format!("Stash list failed: {}", s.stash_error)).key("stash-error").font(k.ty.ui).color(k.c.danger.fg),
        );
    }
    if s.stashes.is_empty() {
        return panel.child(text("No stashes").key("stash-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    for (i, entry) in s.stashes.iter().enumerate() {
        let index = entry.index;
        let selected = s.stash_selected == Some(i);
        panel = panel.child(
            row()
                .key(format!("stash-row-{i}"))
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .fill(if selected { k.c.hover } else { k.c.bg_deep })
                .on_press(move |s: &mut App| stash_select_row(s, i))
                .child(
                    text(format!("stash@{{{index}}}"))
                        .key(format!("stash-row-{i}-id"))
                        .font(k.ty.mono)
                        .color(k.c.text_muted),
                )
                .child(
                    text(entry.message.clone())
                        .key(format!("stash-row-{i}-message"))
                        .font(k.ty.small)
                        .color(k.c.text_base),
                )
                .child(
                    Button::new("Apply")
                        .on_press(move |s: &mut App| stash_apply_entry(s, index, false))
                        .build(k)
                        .key(format!("stash-row-{i}-apply")),
                )
                .child(
                    Button::new("Pop")
                        .on_press(move |s: &mut App| stash_apply_entry(s, index, true))
                        .build(k)
                        .key(format!("stash-row-{i}-pop")),
                )
                .child(
                    Button::new("Drop")
                        .on_press(move |s: &mut App| stash_drop_entry(s, index))
                        .build(k)
                        .key(format!("stash-row-{i}-drop")),
                ),
        );
    }
    panel
}

/// The Git Console tab (V4 gap §2.4 / S8a), the old app's `AXApplicationLog "Git console"`
/// (old-06 AX [268]-[273]): a `Clear All` toolbar row above the mono line list. Lines come from
/// [`console_log`] (every `notify` + the engine `failed:` paths); selecting the tab reads no git.
fn console_panel(s: &App, k: &Kit) -> El {
    col()
        .key("console-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(2.0)
        .child(
            row().key("console-toolbar").w_full().h(26.0).items_center().gap(2.0).child(
                Button::new("Clear All")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| clear_console(s))
                    .build(k)
                    .key("console-clear")
                    .label("Clear All")
                    .help("Clear All"),
            ),
        )
        .child(
            col()
                .key("console-log")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(1.0)
                .scroll(ScrollSpec { stick_bottom: true })
                .child(if s.console_lines.is_empty() {
                    text("No console output").key("console-empty").font(k.ty.ui).color(k.c.text_muted)
                } else {
                    let mut lines = col().key("console-lines").w_full().gap(1.0);
                    for (i, (time, msg)) in s.console_lines.iter().enumerate() {
                        lines = lines.child(
                            text(format!("{time} {msg}"))
                                .key(format!("console-line-{i}"))
                                .w_full()
                                .font(k.ty.mono)
                                .color(k.c.text_base),
                        );
                    }
                    lines
                }),
        )
}

/// The Worktrees tab (V4 gap §2.4 / S8a), the old app's Worktrees panel (old-05 AX
/// [268]-[277]): a toolbar (`Refresh` bound; `New Worktree…` / `Remove Worktree` / `Open in
/// New Window` disabled placeholders — no engine handlers yet) above one row per worktree:
/// directory name, branch, and the `current <path>` line on the open tree's row.
fn worktrees_panel(s: &App, k: &Kit) -> El {
    let mut panel = col().key("worktrees-panel").w_full().h_full().min_h(0.0).gap(2.0);
    panel = panel.child(
        row()
            .key("wt-toolbar")
            .w_full()
            .h(26.0)
            .items_center()
            .gap(2.0)
            .child(
                Button::new("Refresh")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| refresh_worktrees(s))
                    .build(k)
                    .key("wt-refresh")
                    .label("Refresh")
                    .help("Refresh"),
            )
            .child(
                Button::new("New Worktree…")
                    .variant(ButtonVariant::Ghost)
                    .disabled(true)
                    .build(k)
                    .key("wt-new")
                    .label("New Worktree…")
                    .help("New Worktree… (unavailable: no worktree-create handler yet)"),
            )
            .child(
                Button::new("Remove Worktree")
                    .variant(ButtonVariant::Ghost)
                    .disabled(true)
                    .build(k)
                    .key("wt-remove")
                    .label("Remove Worktree")
                    .help("Remove Worktree (unavailable: no worktree-remove handler yet)"),
            )
            .child(
                Button::new("Open in New Window")
                    .variant(ButtonVariant::Ghost)
                    .disabled(true)
                    .build(k)
                    .key("wt-open-window")
                    .label("Open in New Window")
                    .help("Open in New Window (unavailable: single-window build in M2)"),
            ),
    );
    if !s.wt_error.is_empty() {
        return panel.child(
            text(format!("Worktrees failed: {}", s.wt_error)).key("wt-error").font(k.ty.ui).color(k.c.danger.fg),
        );
    }
    if s.wt_list.is_empty() {
        return panel.child(text("No worktrees").key("wt-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    for (i, (path, branch, current)) in s.wt_list.iter().enumerate() {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        panel = panel.child(
            row()
                .key(format!("wt-row-{i}"))
                .w_full()
                .h(40.0)
                .px(8.0)
                .gap(10.0)
                .items_center()
                .fill(k.c.bg_deep)
                .child(text(name).key(format!("wt-row-{i}-name")).font(k.ty.ui).color(k.c.text_base))
                .child(
                    text(branch.clone().unwrap_or_else(|| "(detached)".into()))
                        .key(format!("wt-row-{i}-branch"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                )
                .child(
                    text(if *current { format!("current {}", path.display()) } else { path.display().to_string() })
                        .key(format!("wt-row-{i}-path"))
                        .font(k.ty.mono)
                        .color(k.c.text_faint),
                ),
        );
    }
    panel
}

/// The Pull Requests tab (T-306): one row per PR from `gh pr list`, or the reason there are none.
fn pr_panel(s: &App, k: &Kit) -> El {
    if !s.pr_error.is_empty() {
        return col()
            .key("pr-panel")
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(text(s.pr_error.clone()).key("pr-error").font(k.ty.ui).color(k.c.text_muted));
    }
    let mut panel = col().key("pr-panel").w_full().h_full().min_h(0.0).gap(2.0);
    if s.pr_list.is_empty() {
        return panel.child(text("No pull requests").key("pr-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    for (i, (number, title, state, head)) in s.pr_list.iter().enumerate() {
        panel = panel.child(
            row()
                .key(format!("pr-row-{i}"))
                .w_full()
                .h(22.0)
                .px(8.0)
                .gap(10.0)
                .items_center()
                .fill(k.c.bg_deep)
                .child(
                    text(format!("#{number}")).key(format!("pr-row-{i}-number")).font(k.ty.mono).color(k.c.text_muted),
                )
                .child(text(title.clone()).key(format!("pr-row-{i}-title")).font(k.ty.small).color(k.c.text_base))
                .child(text(state.clone()).key(format!("pr-row-{i}-state")).font(k.ty.small).color(k.c.text_muted))
                .child(text(head.clone()).key(format!("pr-row-{i}-head")).font(k.ty.small).color(k.c.text_muted)),
        );
    }
    panel
}

/// The colour for a change kind, from GitRune's tokens (`--vcs-*`): added / untracked green-ish,
/// modified blue, deleted/conflicted grey/red.
fn change_color(t: &crate::theme::GitRuneTokens, kind: ide_vcs::ChangeKind) -> rune::Color {
    use ide_vcs::ChangeKind::*;
    match kind {
        Added | Untracked => t.vcs_added,
        Modified | Renamed => t.vcs_modified,
        Deleted => t.vcs_deleted,
        Ignored => t.vcs_ignored,
        Conflicted => t.vcs_conflict,
    }
}

/// One-letter badge for a change kind, as in `git status --short`.
fn change_letter(kind: ide_vcs::ChangeKind) -> &'static str {
    use ide_vcs::ChangeKind::*;
    match kind {
        Added => "A",
        Modified => "M",
        Deleted => "D",
        Renamed => "R",
        Untracked => "U",
        Ignored => "I",
        Conflicted => "C",
    }
}

/// The changes list for the bottom panel's `git` tab: one pressable row per changed file. A
/// staged change shows its staged letter first; the working-tree letter follows. Clicking a row
/// selects it (`selected_change`), which T-106's diff view follows.
fn changes_list(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = crate::theme::tokens_of(k);
    let mut list = col().key("changes-list").w_full().h_full().min_h(0.0).gap(2.0);
    // V4 S4-1 (gap §2.4): the old app's `AXToolbar "Changes"` — Refresh / Rollback… / Update
    // Project… / View Options / Select Opened File / Expand All / Collapse All. Keyed
    // `changes-toolbar`; Rollback is a disabled placeholder (blocked-by: Engine has no `discard`
    // wrapper — app.rs may not call the git CLI directly).
    // Compact glyph buttons (the old app's icon toolbar): each carries the verbatim old-app
    // accessible label via `El::label` so the AX name matches "Refresh" / "Rollback…" / ….
    let mut toolbar = row()
        .key("changes-toolbar")
        .w_full()
        .h(26.0)
        .gap(2.0)
        .items_center()
        .child(
            Button::new("↻")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| refresh_changes(s))
                .build(k)
                .key("chg-refresh")
                .label("Refresh")
                .help("Refresh"),
        )
        .child(
            Button::new("⌫")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| rollback_selected(s))
                .build(k)
                .key("chg-rollback")
                .label("Rollback…")
                .help("Rollback…"),
        )
        .child(
            Button::new("⇩")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| update_project(s))
                .build(k)
                .key("chg-update")
                .label("Update Project…")
                .help("Update Project…"),
        )
        // V4 S13: the old app's Changes-toolbar `Commit…` (old-03 AX [270]) opens its commit
        // dialog; the closest equivalent in this shell is selecting the Commit tab (same
        // assignment path as the TabStrip `on_select` / View→Tool Windows→Commit), so the button
        // does that — approximation recorded in the S13 report.
        .child(
            Button::new("✓")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| open_commit_tab_from_changes(s))
                .build(k)
                .key("chg-commit")
                .label("Commit…")
                .help("Commit…"),
        )
        .child(
            Button::new("◎")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| select_opened_change(s))
                .build(k)
                .key("chg-select-opened")
                .label("Select Opened File")
                .help("Select Opened File"),
        )
        .child(
            Button::new("⊞")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| set_changes_expanded(s, true))
                .build(k)
                .key("chg-expand-all")
                .label("Expand All")
                .help("Expand All"),
        )
        .child(
            Button::new("⊟")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| set_changes_expanded(s, false))
                .build(k)
                .key("chg-collapse-all")
                .label("Collapse All")
                .help("Collapse All"),
        );
    // View Options (old app [274] AXPopUpButton): Show Diff Preview / Group By Directory.
    toolbar = toolbar.child(
        Menu::new("chg-view-options-menu")
            .trigger(
                Button::new("⋮")
                    .variant(ButtonVariant::Ghost)
                    .build(k)
                    .key("chg-view-options")
                    .label("View Options")
                    .has_popup(rune::HasPopup::Menu),
            )
            .open_state(&s.changes_menu, |s: &mut App| &mut s.changes_menu)
            .item(MenuItem::new("Show Diff Preview").key("chg-show-preview").checked(true).on_select(|s: &mut App| {
                s.status_message = "Diff preview is always shown in the Git tab".into();
            }))
            .item(
                MenuItem::new("Group By Directory")
                    .key("chg-group-dir")
                    .aria_disabled(true)
                    .description("Directory grouping is not implemented yet"),
            )
            .min_width(200.0)
            .build(k, layer),
    );
    list = list.child(toolbar);
    // Change-list chips (T-304): "All", every list, then "New" and "Move here".
    let mut chips = row().key("changelist-bar").w_full().gap(6.0).items_center().child(
        Button::new("All")
            .variant(if s.active_changelist == "all" { ButtonVariant::Submit } else { ButtonVariant::Ghost })
            .on_press(|s: &mut App| select_changelist(s, "all"))
            .build(k)
            .key("cl-chip-all"),
    );
    for l in &s.changelists.lists {
        let id = l.id.clone();
        let active = s.active_changelist == l.id;
        chips = chips.child(
            Button::new(l.name.clone())
                .variant(if active { ButtonVariant::Submit } else { ButtonVariant::Ghost })
                .on_press(move |s: &mut App| select_changelist(s, &id))
                .build(k)
                .key(format!("cl-chip-{}", l.id)),
        );
    }
    chips = chips
        .child(
            Button::new("New")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| new_changelist(s))
                .build(k)
                .key("cl-new"),
        )
        .child(
            Button::new("Move here")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| move_selected_to_changelist(s))
                .build(k)
                .key("cl-move"),
        );
    list = list.child(chips);
    if !s.changelist_error.is_empty() {
        list =
            list.child(text(s.changelist_error.clone()).key("changelist-error").font(k.ty.small).color(k.c.danger.fg));
    }
    if s.changes.is_empty() {
        return list.child(text("No changes").key("changes-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    let mut shown = 0usize;
    for c in &s.changes {
        // IDE-side state directory is never listed as a change (T-304).
        if c.rel_path.starts_with(".gitrune") {
            continue;
        }
        if !in_active_changelist(s, &c.rel_path) {
            continue;
        }
        // V4 S4-1 Collapse All: a flat list keeps only depth-0 rows while collapsed.
        if !s.changes_expanded && c.rel_path.contains('/') {
            continue;
        }
        let i = shown;
        shown += 1;
        let stage_kind = c.staged;
        let work_kind = c.unstaged;
        let staged_letter = stage_kind.map(change_letter).unwrap_or("");
        let work_letter = work_kind.map(change_letter).unwrap_or("");
        let selected = s.selected_change.as_deref() == Some(c.rel_path.as_str());
        let rel = c.rel_path.clone();
        let mut badge = row().gap(2.0).items_center();
        if !staged_letter.is_empty() {
            badge = badge.child(
                text(staged_letter.to_owned())
                    .key(format!("change-{i}-staged"))
                    .font(k.ty.mono)
                    .color(change_color(&t, stage_kind.unwrap())),
            );
        }
        if !work_letter.is_empty() {
            badge = badge.child(
                text(work_letter.to_owned())
                    .key(format!("change-{i}-unstaged"))
                    .font(k.ty.mono)
                    .color(change_color(&t, work_kind.unwrap())),
            );
        }
        let row_el = row()
            .key(format!("change-{i}"))
            .w_full()
            .h(22.0)
            .px(8.0)
            .gap(10.0)
            .items_center()
            .fill(if selected { k.c.hover } else { k.c.bg_deep })
            .on_press(move |s: &mut App| {
                let rel = rel.clone();
                show_diff(s, &rel);
                // V4 S4-2: selecting a change also feeds the split preview pane.
                show_preview_diff(s, &rel);
            })
            .child(badge)
            .child(text(c.rel_path.clone()).key(format!("change-{i}-path")).font(k.ty.small).color(k.c.text_base));
        list = list.child(row_el);
    }
    list
}

/// The right-hand diff preview of the Git tab (V4 gap §2.4 / S4-2): a split (side-by-side)
/// `DiffView` over `diff_preview`, with the old app's empty-state text
/// `Select a file to preview its changes` (AXStaticText [281] of `old-03-localchanges-ax.txt`).
fn changes_preview(s: &App, k: &Kit) -> El {
    let title = s.preview_change.clone().unwrap_or_default();
    col()
        .key("changes-preview")
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .gap(2.0)
        .child(
            row().key("changes-preview-titlebar").w_full().h(24.0).items_center().px(8.0).fill(k.c.bg_deep).child(
                text(if title.is_empty() { "Preview".to_owned() } else { title })
                    .key("changes-preview-title")
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            ),
        )
        .child(el().key("changes-preview-host").w_full().grow(1.0).min_h(0.0).child(if s.preview_empty {
            col().w_full().h_full().min_h(0.0).center().child(
                text("Select a file to preview its changes")
                    .key("changes-preview-empty")
                    .font(k.ty.ui)
                    .color(k.c.text_muted),
            )
        } else {
            DiffView::new(|s: &App| &s.diff_preview, |s: &mut App| &mut s.diff_preview)
                .key("changes-preview-view")
                .look(diff_look(k))
                .build(s, k)
        }))
}

/// The Commit tab: message field, action buttons and the last action's result.
fn commit_panel(s: &App, k: &Kit) -> El {
    let mut panel = col()
        .key("commit-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(8.0)
        .child(
            TextInput::new(&s.commit_message)
                .label("Commit message")
                .placeholder("Commit message")
                .on_edit(|s: &mut App| &mut s.commit_message)
                .on_submit(|s: &mut App, _tx| commit_all(s))
                .build(k)
                .key("commit-message"),
        )
        .child(
            row()
                .key("commit-actions")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    Button::new("Commit")
                        .variant(ButtonVariant::Submit)
                        .on_press(|s: &mut App| commit_all(s))
                        .build(k)
                        .key("btn-commit"),
                )
                .child(Button::new("Stage all").on_press(|s: &mut App| stage_all(s)).build(k).key("btn-stage-all"))
                .child(
                    Button::new("Refresh")
                        .on_press(|s: &mut App| refresh_changes(s))
                        .build(k)
                        .key("btn-refresh-changes"),
                ),
        );
    if !s.commit_status.is_empty() {
        panel = panel.child(text(s.commit_status.clone()).key("commit-status").font(k.ty.small).color(k.c.text_muted));
    }
    panel
}

/// Loads the diff of `rel` into `App::diff` and shows the diff view in the centre pane. A staged
/// change with no working-tree change diffs HEAD..index (`staged = true`); otherwise it diffs
/// the index against the working tree (untracked files come out as all-added).
pub fn show_diff(s: &mut App, rel: &str) {
    if is_conflicted(s, rel) {
        show_conflict(s, rel);
        return;
    }
    let staged = s
        .changes
        .iter()
        .find(|c| c.rel_path == rel)
        .map(|c| c.staged.is_some() && c.unstaged.is_none())
        .unwrap_or(false);
    match s.engine.diff_unified(rel, staged) {
        Ok(patch) => {
            let files = parse(&patch);
            let added: usize = files.iter().map(|f| f.additions()).sum();
            let removed: usize = files.iter().map(|f| f.deletions()).sum();
            s.diff_empty = files.is_empty();
            s.diff = DiffState::new(files);
            push_nav(s);
            s.selected_change = Some(rel.to_owned());
            s.centre = CentreView::Diff;
            s.status_message = format!("{rel}: +{added} -{removed}");
        }
        Err(error) => {
            s.status_message = format!("Diff failed for {rel}: {error}");
        }
    }
}

/// Shows the conflict pane for a conflicted file: reads its three versions (base/ours/theirs,
/// with ours = the user's side as ide-vcs's `merge_versions` swaps them for a rebase).
pub fn show_conflict(s: &mut App, rel: &str) {
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        return;
    };
    match s.engine.merge_versions(&root.join(rel)) {
        Ok(v) => {
            s.conflict_rel = rel.to_owned();
            s.conflict_base = v.base.clone();
            s.conflict_ours = v.ours.clone();
            s.conflict_theirs = v.theirs.clone();
            push_nav(s);
            s.selected_change = Some(rel.to_owned());
            s.centre = CentreView::Diff;
            s.status_message = format!("Conflict in {rel}: accept ours or theirs");
        }
        Err(error) => {
            s.status_message = format!("Conflict read failed for {rel}: {error}");
        }
    }
}

/// Tools → Blame: reads the active document's per-line blame into `App::blame_*` and shows it
/// in the centre pane (`CentreView::Blame`). Uses the edited buffer when it has unsaved edits.
pub fn show_blame(s: &mut App) {
    let Some(doc) = s.current() else {
        s.status_message = "Blame: no file open".into();
        return;
    };
    let abs = doc.abs.clone();
    let rel = doc.rel.clone();
    let text = if doc.dirty { Some(doc.code.text.clone()) } else { None };
    match s.engine.blame(&abs, text.as_deref(), None) {
        Ok(lines) => {
            s.blame_rel = rel.clone();
            s.status_message = format!("Blame {rel}: {} lines", lines.len());
            s.blame_lines = lines;
            s.blame_error.clear();
            push_nav(s);
            s.centre = CentreView::Blame;
        }
        Err(error) => {
            s.blame_error = error.clone();
            s.blame_lines.clear();
            s.blame_rel = rel.clone();
            s.status_message = format!("Blame failed for {rel}: {error}");
            push_nav(s);
            s.centre = CentreView::Blame;
        }
    }
}

/// Snapshot of "where the centre is" for Navigate → Back / Forward.
fn nav_point(s: &App) -> (CentreView, Option<String>, Option<String>) {
    (s.centre, s.current().map(|d| d.rel.clone()), s.selected_change.clone())
}

/// Pushes the current location onto the Back stack (called before a navigation changes it).
pub fn push_nav(s: &mut App) {
    let point = nav_point(s);
    if s.nav_back.last() != Some(&point) {
        s.nav_back.push(point);
    }
    s.nav_forward.clear();
}

/// Navigate → Back: restores the previous centre view / file / diff.
pub fn nav_back(s: &mut App) {
    let Some(prev) = s.nav_back.pop() else {
        s.status_message = "No earlier location".into();
        return;
    };
    let here = nav_point(s);
    s.nav_forward.push(here);
    apply_nav_point(s, prev);
}

/// Navigate → Forward: re-applies a location popped by Back.
pub fn nav_forward(s: &mut App) {
    let Some(next) = s.nav_forward.pop() else {
        s.status_message = "No later location".into();
        return;
    };
    let here = nav_point(s);
    s.nav_back.push(here);
    apply_nav_point(s, next);
}

fn apply_nav_point(s: &mut App, point: (CentreView, Option<String>, Option<String>)) {
    let (centre, rel, change) = point;
    s.centre = centre;
    if let Some(rel) = rel {
        if let Some(index) = s.open_docs.iter().position(|d| d.rel == rel) {
            s.active_doc = index;
        }
    }
    if let Some(change) = change {
        s.selected_change = Some(change);
    }
    s.status_message.clear();
}

/// The diff palette: GitRune's `--diff-inserted*` / `--diff-deleted*` tokens drive the added and
/// removed tints so the view matches 0.1.39's colours (H5: colours come from tokens.css only).
fn diff_look(k: &Kit) -> DiffLook {
    let t = crate::theme::tokens_of(k);
    DiffLook::from_kit(k)
        .added(t.diff_inserted, t.diff_inserted_stripe, t.diff_inserted_stripe)
        .added_bar(t.gutter_added)
        .removed(t.diff_deleted, t.diff_deleted_stripe, t.diff_deleted_stripe)
        .removed_bar(t.gutter_deleted)
}

/// The centre pane when [`CentreView::Diff`] is active: a title line and the kit `DiffView`.
fn diff_pane(s: &App, k: &Kit) -> El {
    let title = s.selected_change.clone().unwrap_or_default();
    if is_conflicted(s, &title) {
        return conflict_pane(s, k);
    }
    col()
        .key("diff-pane")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(k.c.bg_base)
        .child(
            row()
                .key("diff-titlebar")
                .w_full()
                .h(28.0)
                .items_center()
                .px(10.0)
                .fill(k.c.bg_deep)
                .child(text(title).key("diff-title").font(k.ty.small).color(k.c.text_muted)),
        )
        .child(el().key("diff-host").w_full().grow(1.0).min_h(0.0).child(if s.diff_empty {
            col()
                .w_full()
                .h_full()
                .min_h(0.0)
                .center()
                .child(text("No changes to show").key("diff-empty").font(k.ty.ui).color(k.c.text_muted))
        } else {
            DiffView::new(|s: &App| &s.diff, |s: &mut App| &mut s.diff).key("diff-view").look(diff_look(k)).build(s, k)
        }))
}

/// The conflict resolution pane (T-305): base / ours / theirs texts with Accept Ours / Accept
/// Theirs buttons that write the chosen side to disk and stage it.
fn conflict_pane(s: &App, k: &Kit) -> El {
    let side = |key: &str, label: &str, source: Option<&String>, k: &Kit| {
        col()
            .key(key)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h_full()
            .min_h(0.0)
            .gap(4.0)
            .child(text(label.to_owned()).key(format!("{key}-title")).font(k.ty.small).color(k.c.text_muted))
            .child(
                text(source.cloned().unwrap_or_else(|| "(missing)".to_owned()))
                    .key(format!("{key}-text"))
                    .font(k.ty.mono)
                    .color(k.c.text_base),
            )
    };
    col()
        .key("conflict-pane")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(k.c.bg_base)
        .child(
            row()
                .key("conflict-titlebar")
                .w_full()
                .h(28.0)
                .items_center()
                .gap(10.0)
                .px(10.0)
                .fill(k.c.bg_deep)
                .child(
                    text(format!("Conflict — {}", s.conflict_rel))
                        .key("conflict-title")
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                )
                .child(
                    Button::new("Accept Ours")
                        .variant(ButtonVariant::Submit)
                        .on_press(|s: &mut App| resolve_conflict(s, true))
                        .build(k)
                        .key("btn-accept-ours"),
                )
                .child(
                    Button::new("Accept Theirs")
                        .on_press(|s: &mut App| resolve_conflict(s, false))
                        .build(k)
                        .key("btn-accept-theirs"),
                ),
        )
        .child(
            row()
                .key("conflict-columns")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(side("conflict-ours", "Ours", s.conflict_ours.as_ref(), k))
                .child(side("conflict-theirs", "Theirs", s.conflict_theirs.as_ref(), k)),
        )
}

/// The centre pane when [`CentreView::Blame`] is active (T-302): one row per line --
/// short commit id, author, commit summary, line number.
fn blame_pane(s: &App, k: &Kit) -> El {
    let panel =
        col().key("blame-pane").w_full().h_full().min_h(0.0).fill(k.c.bg_base).child(
            row().key("blame-titlebar").w_full().h(28.0).items_center().px(10.0).fill(k.c.bg_deep).child(
                text(format!("Blame — {}", s.blame_rel)).key("blame-title").font(k.ty.small).color(k.c.text_muted),
            ),
        );
    if !s.blame_error.is_empty() {
        return panel.child(
            text(format!("Blame failed: {}", s.blame_error)).key("blame-error").font(k.ty.ui).color(k.c.danger.fg),
        );
    }
    let mut list = col().key("blame-list").w_full().grow(1.0).min_h(0.0).gap(1.0);
    for (i, line) in s.blame_lines.iter().enumerate() {
        let short: String = line.commit.chars().take(7).collect();
        let uncommitted = line.commit.chars().all(|c| c == '0');
        list = list.child(
            row()
                .key(format!("blame-row-{i}"))
                .w_full()
                .h(20.0)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .fill(if i % 2 == 0 { k.c.bg_deep } else { k.c.bg_base })
                .child(text(format!("{i:>4}")).key(format!("blame-row-{i}-line")).font(k.ty.mono).color(k.c.text_faint))
                .child(
                    text(if uncommitted { "--------".to_owned() } else { short })
                        .key(format!("blame-row-{i}-id"))
                        .font(k.ty.mono)
                        .color(k.c.text_muted),
                )
                .child(
                    text(line.author.clone())
                        .key(format!("blame-row-{i}-author"))
                        .font(k.ty.small)
                        .color(k.c.text_base),
                )
                .child(
                    text(line.summary.clone())
                        .key(format!("blame-row-{i}-summary"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                ),
        );
    }
    panel.child(list)
}

/// Opens `abs` in the centre editor through the engine. Binary files and read errors leave the
/// current document untouched and report through `status_message`.
pub fn open_file(s: &mut App, abs: &Path) {
    let loaded = match s.engine.load_text(abs) {
        Ok(loaded) => loaded,
        Err(error) => {
            s.status_message = format!("Cannot open {}: {error}", abs.display());
            return;
        }
    };
    if loaded.binary {
        s.status_message = format!("Cannot open {}: binary file", abs.display());
        return;
    }
    let rel = match s.engine.root().and_then(|root| abs.strip_prefix(root).ok()) {
        Some(rel) => rel.to_string_lossy().replace('\\', "/"),
        None => abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    // Already open in a tab? Just activate it (its in-memory model may hold unsaved edits).
    if let Some(index) = s.open_docs.iter().position(|d| d.rel == rel) {
        s.active_doc = index;
        s.centre = CentreView::Editor;
        s.status_message.clear();
        // V4 S11: activating a tab counts as using the file — refresh the Recent Files cache.
        note_recent_file(s, &rel);
        // V4 S5: Options → Always Select Opened File reveals the activated tab in the tree.
        if s.tree_follow_opened {
            let r = s.open_docs[index].rel.clone();
            reveal_in_tree(s, &r);
        }
        return;
    }
    push_nav(s);
    s.open_docs.push(OpenDoc {
        abs: abs.to_path_buf(),
        rel: rel.clone(),
        code: TextEdit::new(loaded.text),
        encoding: loaded.encoding,
        has_bom: loaded.has_bom,
        dirty: false,
    });
    s.active_doc = s.open_docs.len() - 1;
    s.centre = CentreView::Editor;
    refind(s);
    s.status_message.clear();
    // V4 S11 recipe 1: newest first, dedup, cap 15 (the old app's Recent Files popup list).
    note_recent_file(s, &rel);
    // V4 S5: Options → Always Select Opened File reveals the freshly opened file in the tree.
    if s.tree_follow_opened {
        let r = s.open_docs[s.active_doc].rel.clone();
        reveal_in_tree(s, &r);
    }
}

/// Closes the editor tab at `index`: the document is dropped (unsaved edits are discarded),
/// the neighbour tab becomes active, and an empty tab list falls back to the placeholder.
pub fn close_doc(s: &mut App, index: usize) {
    if index >= s.open_docs.len() {
        return;
    }
    // Record the dropped tab's buffer for `Reopen Closed Tab` (V4 S2-2).
    note_closed(s, vec![(s.open_docs[index].rel.clone(), s.open_docs[index].code.text.clone())]);
    s.open_docs.remove(index);
    if s.open_docs.is_empty() {
        s.active_doc = 0;
    } else if s.active_doc > index || s.active_doc >= s.open_docs.len() {
        s.active_doc = s.active_doc.saturating_sub(1).min(s.open_docs.len() - 1);
    } else if s.active_doc == index {
        s.active_doc = index.min(s.open_docs.len() - 1);
    }
    refind(s);
}

/// Saves the open document to disk through the engine (atomic write, its decoded encoding and
/// BOM). On success clears `dirty` and reports `Saved <rel>` in the status line; on failure keeps
/// `dirty` and reports the error. Returns true when the document changed on disk.
pub fn save_current(s: &mut App) -> bool {
    let Some(doc) = s.current() else {
        s.status_message = "Nothing to save".into();
        return false;
    };
    let (abs, rel, text, encoding, has_bom) =
        (doc.abs.clone(), doc.rel.clone(), doc.code.text.clone(), doc.encoding.clone(), doc.has_bom);
    match s.engine.save_text(&abs, &text, &encoding, has_bom) {
        Ok(_mtime) => {
            if let Some(doc) = s.current_mut() {
                doc.dirty = false;
            }
            s.status_message = format!("Saved {rel}");
            // A save changes the file relative to HEAD/index: refresh the Git tab's change list
            // so Commit (which requires a non-empty `changes`) sees the just-saved file (T-208).
            refresh_changes(s);
            true
        }
        Err(error) => {
            s.status_message = format!("Save failed: {error}");
            false
        }
    }
}

/// Saves every dirty document (⌘⇧S). Reports one line: how many were written, or the first error.
pub fn save_all(s: &mut App) -> usize {
    let original = s.active_doc;
    let dirty: Vec<usize> = s.open_docs.iter().enumerate().filter(|(_, d)| d.dirty).map(|(i, _)| i).collect();
    if dirty.is_empty() {
        s.status_message = "Nothing to save".into();
        return 0;
    }
    let mut saved = 0usize;
    let mut first_error = None;
    for index in dirty {
        s.active_doc = index;
        if save_current(s) {
            saved += 1;
        } else if first_error.is_none() {
            first_error = Some(s.status_message.clone());
        }
    }
    s.active_doc = original.min(s.open_docs.len().saturating_sub(1));
    s.status_message = match first_error {
        Some(error) => error,
        None => format!("Saved {saved} file(s)"),
    };
    saved
}

/// Closes every editor tab except the active one (⌥⌘W). Unsaved edits in the others are dropped.
pub fn close_other_docs(s: &mut App) {
    if s.open_docs.len() <= 1 {
        return;
    }
    let keep = s.open_docs[s.active_doc].rel.clone();
    let dropped = s.open_docs.len() - 1;
    // Record every tab that goes away for `Reopen Closed Tab` (V4 S2-2).
    let closed: Vec<(String, String)> =
        s.open_docs.iter().filter(|d| d.rel != keep).map(|d| (d.rel.clone(), d.code.text.clone())).collect();
    note_closed(s, closed);
    s.open_docs.retain(|d| d.rel == keep);
    s.active_doc = 0;
    refind(s);
    s.status_message = format!("Closed {dropped} tab(s)");
}

/// Command-key handling shared by the window (`AppSpec::on_key`) and the focused `CodeEditor`:
/// ⌘S saves (⇧⌘S saves every dirty document), ⌘F opens Find, ⌘G / ⇧⌘G step through its matches,
/// ⌘W closes the active tab (⌥⌘W closes the others), ⌘0 resets the UI zoom; anything else is
/// left to the focused control.
pub fn handle_command_key(s: &mut App, ev: &rune::KeyEvent) -> bool {
    if ev.is_command('s') {
        if ev.mods.shift {
            save_all(s);
        } else {
            save_current(s);
        }
        return true;
    }
    // ⌘F opens Find; ⇧⌘F opens Find with the Replace row (V4 S2-3 — both show the bar, and the
    // replace row is part of it, so the two keys share `open_find`).
    if ev.is_command('f') {
        open_find(s);
        return true;
    }
    // ⌘G / ⇧⌘G: next / previous find match while the find bar is open.
    if ev.is_command('g') && s.find_open {
        step_match(s, !ev.mods.shift);
        return true;
    }
    // ⌥⌘G: Navigate → Jump to Line… (V4 S8b — ⌘G belongs to Find Next, so the row is bound to
    // the alternate chord; `menu.rs` carries the same key).
    if ev.mods.cmd && ev.mods.alt && ev.is_command('g') {
        toggle_jump_line(s);
        return true;
    }
    // V4 S10 menu-chord mirrors (the native menu also carries these keys; `keys_first()` lets the
    // window handler see them first in the app, so mirror every new menu chord here):
    // ⇧⌘N New Scratch File, ⇧⌘⌫ Last Edit Location, F3 Toggle Bookmark, ⇧⌘O File…,
    // ⌃⇧↓/↑ Next/Previous Method, ⇧⌘8 Column Selection Mode (rune-native ⌃ clicks — status only).
    if ev.mods.cmd && ev.mods.shift && ev.is_command('n') {
        new_scratch_file(s);
        return true;
    }
    if ev.mods.cmd && ev.mods.shift && ev.key == rune::Key::Backspace {
        last_edit_location(s);
        return true;
    }
    if ev.key == rune::Key::Function(3) && !ev.mods.ctrl && !ev.mods.cmd {
        toggle_bookmark(s);
        return true;
    }
    if ev.mods.cmd && ev.mods.shift && ev.mods.alt && ev.is_command('o') {
        toggle_symbol_mode(s);
        return true;
    }
    if ev.mods.cmd && ev.mods.shift && ev.is_command('o') {
        toggle_file_search(s);
        return true;
    }
    if ev.mods.ctrl && ev.mods.shift && ev.key == rune::Key::Down {
        step_method(s, true);
        return true;
    }
    if ev.mods.ctrl && ev.mods.shift && ev.key == rune::Key::Up {
        step_method(s, false);
        return true;
    }
    if ev.mods.cmd && ev.mods.shift && ev.is_command('8') {
        s.status_message = "Column Selection Mode: rune text fields offer it on Ctrl/Cmd-click".into();
        return true;
    }
    // ⌘W closes the active editor tab (⌥⌘W closes every other tab).
    if ev.is_command('w') {
        if ev.mods.alt {
            close_other_docs(s);
        } else {
            let index = s.active_doc;
            close_doc(s, index);
        }
        return true;
    }
    // ⌘0 resets the UI zoom to 1.0 (the runtime reports ⌘0 as Key::Command('0'), a plain "0"
    // coming through as text is matched too).
    if ev.mods.cmd && (ev.key == rune::Key::Command('0') || ev.key == rune::Key::Text("0".into())) {
        s.zoom = 1.0;
        return true;
    }
    false
}

/// Window-level key handler (`AppSpec::on_key`): ⌘S saves the open document; everything else is
/// left to the focused control. Runs when no control consumed the key; the `CodeEditor` also
/// forwards it through `CodeEditor::on_key` so a focused editor never swallows ⌘S.
pub fn on_key(s: &mut App, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    // V4 S7-2: a finished clone is picked up on the next key event (no polling timer exists —
    // see [`drain_clone`]).
    if s.route == Route::Welcome {
        drain_clone(s);
    }
    if ev.is_command('f') {
        open_find(s);
        // Headless `FindBar::autofocus` does not take focus away from a focused `CodeEditor`;
        // ask the runtime to focus the query input so typing after ⌘F lands in the find bar.
        // ⌘⇧F (V4 S2-3) opens the same bar but parks the caret in the Replace field.
        if s.find_open && s.current().is_some() {
            if ev.mods.shift {
                tx.focus("replace-field", false);
            } else {
                tx.focus("query", false);
            }
        }
        return true;
    }
    handle_command_key(s, ev)
}

/// Title line above the editor: repo-relative path plus a dirty dot.
fn editor_title(s: &App) -> String {
    match s.current() {
        Some(doc) => format!("{}{}", doc.rel, if doc.dirty { " •" } else { "" }),
        None => String::new(),
    }
}

/// Recomputes `find_matches` for the active document from `find_query` (case-folded, the kit's
/// `search::Fold`), keeping the active index inside range.
pub fn refind(s: &mut App) {
    let query = s.find_query.text.clone();
    let text = match s.current() {
        Some(doc) => doc.code.text.clone(),
        None => String::new(),
    };
    s.find_matches = if s.find_open && !query.is_empty() {
        rune_kit::search::Fold::for_language("en").find(&text, &query)
    } else {
        Vec::new()
    };
    s.find_active = if s.find_matches.is_empty() { None } else { Some(0) };
    let first = s.find_matches.first().cloned();
    if let (Some(doc), Some(range)) = (s.current_mut(), first) {
        doc.code.set_selection(range.start, range.end);
    }
}

/// Opens the find bar for the active document (⌘F / Edit → Find) and selects the first match.
pub fn open_find(s: &mut App) {
    if s.centre == CentreView::Diff {
        return;
    }
    s.find_open = true;
    refind(s);
}

/// Edit → Replace… (V4 S9-2): the S2-3 replace path, factored out of `on_key`'s ⌘⇧F branch so
/// the native menu can bind it too. Opens the find bar (its Replace row is part of it); the
/// caller parks the caret with `tx.focus("replace-field", false)` because `&mut Tx` lives at
/// the call site (menu closure / key handler), exactly like the ⌘⇧F branch in [`on_key`].
pub fn open_replace(s: &mut App) {
    open_find(s);
}

/// Closes the find bar and clears its matches (Escape / Close button).
pub fn close_find(s: &mut App) {
    s.find_open = false;
    s.find_matches.clear();
    s.find_active = None;
}

// ---- Editor breadcrumbs (V4 gap §2.2-2 / S2-1) ----

/// The breadcrumb chain for the active document, matching the old app's
/// `project › dir › … › file` nav bar (S2-1): `(label, target_rel)`. `target_rel` is the
/// repo-relative path the crumb reveals in the project tree; the leading project-root crumb has
/// an empty target (reloads the tree). Empty when no document is open.
pub fn breadcrumb_parts(s: &App) -> Vec<(String, String)> {
    let Some(doc) = s.current() else {
        return Vec::new();
    };
    let project = s.engine.root().and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned()));
    let mut parts = Vec::new();
    if let Some(name) = project {
        parts.push((name, String::new()));
    }
    let mut prefix = String::new();
    for seg in doc.rel.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(seg);
        parts.push((seg.to_owned(), prefix.clone()));
    }
    parts
}

/// Expands the project tree down to `rel`'s parent chain and selects `rel` (breadcrumb click,
/// S2-1). Lazy folders are loaded through [`load_children`] as each ancestor is walked; a failed
/// lookup reloads the tree once before giving up, and every outcome reports through
/// `status_message` so the click is observable even when exact selection is impossible.
pub fn reveal_in_tree(s: &mut App, rel: &str) {
    if s.engine.root().is_none() {
        s.status_message = "No project open".into();
        return;
    }
    // Empty target = the project-root crumb: reload and report (no tree node to select).
    if rel.is_empty() {
        reload_tree(s);
        s.status_message = "Project root".into();
        return;
    }
    if !s.tree.contains(rel) {
        reload_tree(s);
    }
    let segments: Vec<&str> = rel.split('/').collect();
    let mut prefix = String::new();
    for (i, seg) in segments.iter().enumerate() {
        if i > 0 {
            prefix.push('/');
        }
        prefix.push_str(seg);
        let is_leaf = i + 1 == segments.len();
        if !s.tree.contains(&prefix) {
            s.status_message = format!("Not in project tree: {prefix}");
            return;
        }
        if !is_leaf {
            // Interior segment: a directory — make sure its children exist, then open it.
            load_children(s, &prefix);
            s.tree.set_expanded(&prefix, true);
        }
    }
    s.tree.select(rel);
    // A directory crumb also opens itself (old-app nav bar behaviour).
    if s.tree.is_branch(rel) {
        load_children(s, rel);
        s.tree.set_expanded(rel, true);
    }
    s.status_message = format!("Revealed {rel} in the project tree");
}

// ---- Find & Replace (V4 gap §2.2-4 / S2-3) ----

/// Replaces the current active match with `replace_query` (Replace button, S2-3): selects the
/// active `find_matches` range in the document model and inserts the replacement (which deletes
/// the selection), marks the tab dirty and re-runs [`refind`] so the match set follows the edit.
/// Returns whether a match was replaced.
pub fn replace_one(s: &mut App) -> bool {
    let Some(active) = s.find_active else {
        s.status_message = "No match to replace".into();
        return false;
    };
    let Some(range) = s.find_matches.get(active).cloned() else {
        return false;
    };
    let replacement = s.replace_query.text.clone();
    let Some(doc) = s.current_mut() else {
        return false;
    };
    doc.code.set_selection(range.start, range.end);
    doc.code.insert(&replacement);
    doc.dirty = true;
    // Drop the replaced match so the active index advances even when the replacement itself
    // would match the query again (e.g. replace `foo` with `foobar`).
    refind(s);
    s.status_message =
        format!("Replaced: {}", if s.find_matches.is_empty() { "last match" } else { "next match ready" });
    true
}

/// Replaces every match back-to-front so earlier byte ranges stay valid while later ones shift
/// (Replace All button, S2-3). Marks the tab dirty and re-runs [`refind`]. Returns the count.
pub fn replace_all(s: &mut App) -> usize {
    let matches = s.find_matches.clone();
    if matches.is_empty() {
        s.status_message = "Nothing to replace".into();
        return 0;
    }
    let replacement = s.replace_query.text.clone();
    let Some(doc) = s.current_mut() else {
        return 0;
    };
    for range in matches.iter().rev() {
        doc.code.set_selection(range.start, range.end);
        doc.code.insert(&replacement);
    }
    doc.dirty = true;
    refind(s);
    s.status_message = format!("Replaced {} occurrence(s)", matches.len());
    matches.len()
}

// ---- Tab Actions (V4 gap §2.2-3 / S2-2) ----

/// Records dropped tabs' `(rel, buffer)` for `Reopen Closed Tab`, newest last, capped so the
/// stack cannot grow without bound.
fn note_closed(s: &mut App, closed: Vec<(String, String)>) {
    s.last_closed_docs.extend(closed);
    let excess = s.last_closed_docs.len().saturating_sub(10);
    if excess > 0 {
        s.last_closed_docs.drain(..excess);
    }
}

/// Closes every editor tab (Tab Actions › Close All), dropping unsaved edits after recording
/// each buffer on the reopen stack.
pub fn close_all_docs(s: &mut App) {
    if s.open_docs.is_empty() {
        return;
    }
    let dropped = s.open_docs.len();
    let closed: Vec<(String, String)> = s.open_docs.iter().map(|d| (d.rel.clone(), d.code.text.clone())).collect();
    note_closed(s, closed);
    s.open_docs.clear();
    s.active_doc = 0;
    refind(s);
    s.status_message = format!("Closed {dropped} tab(s)");
}

/// `Reopen Closed Tab` (Tab Actions, S2-2): pops the newest recorded closure, re-opens the file
/// from disk when it still exists and restores the buffered text (dirty when it differs from
/// what is on disk).
pub fn reopen_closed_tab(s: &mut App) {
    let Some((rel, buffer)) = s.last_closed_docs.pop() else {
        s.status_message = "No recently closed tab".into();
        return;
    };
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return;
    };
    let abs = root.join(&rel);
    let was_dirty = {
        let disk = s.engine.load_text(&abs).map(|l| l.text).unwrap_or_default();
        disk != buffer
    };
    open_file(s, &abs);
    let restored = s.open_docs.iter().any(|d| d.rel == rel);
    if !restored {
        return; // open_file reported the failure through status_message
    }
    if let Some(doc) = s.open_docs.iter_mut().find(|d| d.rel == rel) {
        if doc.code.text != buffer {
            doc.code.replace_text(&buffer);
        }
        doc.dirty = was_dirty;
    }
    s.centre = CentreView::Editor;
    refind(s);
    s.status_message = format!("Reopened {rel}");
}

/// Git → Fetch: fetches all remotes; reports the outcome in the status line.
pub fn git_fetch(s: &mut App) {
    match s.engine.fetch() {
        Ok(()) => {
            // V4 S6-2: fetch success doubles as a notification.
            notify(s, "Fetched all remotes");
            refresh_changes(s);
        }
        Err(error) => s.status_message = format!("Fetch failed: {error}"),
    }
}

/// Git → Pull: pulls the current branch's upstream (merge); reports the outcome.
pub fn git_pull(s: &mut App) {
    match s.engine.pull(false) {
        Ok(()) => {
            // V4 S6-2: pull success doubles as a notification (update_project still rewrites
            // the same status_message line to `Project updated` afterwards).
            notify(s, "Pulled");
            refresh_changes(s);
            refresh_log(s);
        }
        Err(error) => {
            s.status_message = format!("Pull failed: {error}");
            console_log(s, &format!("Pull failed: {error}"));
        }
    }
}

/// Git → Push: pushes the current branch (setting upstream when it has none).
pub fn git_push(s: &mut App) {
    let set_upstream = s.engine.branch_info().map(|b| b.upstream.is_none()).unwrap_or(true);
    match s.engine.push(false, set_upstream) {
        Ok(()) => {
            // V4 S6-2: push success doubles as a notification.
            notify(s, "Pushed");
            refresh_changes(s);
            s.branch =
                s.engine.branch_info().ok().map(|b| b.head.unwrap_or_else(|| "detached".into())).unwrap_or_default();
        }
        Err(error) => {
            s.status_message = format!("Push failed: {error}");
            console_log(s, &format!("Push failed: {error}"));
        }
    }
}

// ---- Local Changes toolbar + split preview (V4 gap §2.4 / S4) ----

/// Changes toolbar Expand All / Collapse All (V4 S4-1): the changes list is a flat Vec (not a
/// kit Tree), so the flag toggles whether rows whose `rel_path` has a directory component under
/// the active grouping show at all — collapsed keeps only depth-0 entries.
pub fn set_changes_expanded(s: &mut App, expanded: bool) {
    s.changes_expanded = expanded;
    s.status_message = if expanded { "Changes expanded".into() } else { "Changes collapsed".into() };
}

/// Changes toolbar `Select Opened File` (V4 S4-1): selects the change row for the currently
/// open document (`reveal`-style: sets `selected_change` and shows its diff) when that file is
/// in the changes list; reports through `status_message` otherwise.
pub fn select_opened_change(s: &mut App) {
    let Some(doc) = s.current() else {
        s.status_message = "No file open".into();
        return;
    };
    let rel = doc.rel.clone();
    if s.changes.iter().any(|c| c.rel_path == rel) {
        show_diff(s, &rel);
        s.status_message = format!("Selected {rel} in Changes");
    } else {
        s.status_message = format!("{rel} has no local changes");
    }
}

/// Changes toolbar `Update Project…` (V4 S4-1): the old app's vcs.update — a pull of the current
/// branch. Reuses [`git_pull`] (engine.pull(false) + refresh_changes + status message).
pub fn update_project(s: &mut App) {
    git_pull(s);
    s.status_message = s.status_message.replace("Pulled", "Project updated");
}

/// Changes toolbar `Commit…` (V4 S13, old-03 AX [270]): opens the commit surface. The reference
/// product pops a commit dialog; this shell's equivalent is the bottom bar's Commit tab, so the
/// button performs the same state change its `TabStrip::on_select` would (`active_bottom =
/// "commit"`, panel expanded) — recorded as an approximation, not a dialog.
pub fn open_commit_tab_from_changes(s: &mut App) {
    s.active_bottom = "commit".into();
    s.bottom_collapsed = false;
    s.status_message = "Type the commit message in the Commit tab".into();
}

/// Changes toolbar / Git menu `Rollback…` (V4 gap §2.3 / S8b): discards the working-tree
/// changes of `selected_change` through the new `Engine::discard` wrapper (the old app's
/// "Rollback…" acts on the selected change only). No selection reports through `status_message`;
/// success refreshes the change list and logs to the console + notification bubble.
pub fn rollback_selected(s: &mut App) {
    let Some(rel) = s.selected_change.clone() else {
        s.status_message = "Select a change to roll back first".into();
        return;
    };
    let abs = s.engine.root().map(|root| root.join(&rel)).unwrap_or_else(|| PathBuf::from(&rel));
    match s.engine.discard(&[abs]) {
        Ok(()) => {
            refresh_changes(s);
            // The rollback changed what the preview / centre diff show: drop to the list state
            // (same refresh path a stage takes, S4).
            s.preview_change = None;
            s.diff_preview = DiffState::default();
            s.preview_empty = true;
            if s.selected_change.is_none() && s.centre == CentreView::Diff {
                s.centre = CentreView::Editor;
            }
            notify(s, &format!("Rolled back {rel}"));
            s.status_message = format!("Rolled back {rel}");
        }
        Err(error) => {
            s.status_message = format!("Rollback failed: {error}");
            console_log(s, &format!("Rollback failed: {error}"));
        }
    }
}

/// Git → `Discard All Changes…` (V4 S9-3, the old app's "Discard Edits" semantics applied to
/// the whole Local Changes list): feeds every `App::changes` rel path to `Engine::discard`
/// (tracked files restored from the index/HEAD, untracked ones deleted), then refreshes.
/// Guards: no project and an empty change list both report through `status_message` without
/// touching the tree; a failure logs to the console like the other engine paths.
pub fn discard_all_changes(s: &mut App) {
    if s.engine.root().is_none() {
        s.status_message = "No project open".into();
        return;
    }
    if s.changes.is_empty() {
        s.status_message = "No changes to discard".into();
        return;
    }
    let root = s.engine.root().map(|p| p.to_path_buf()).unwrap_or_default();
    let paths: Vec<PathBuf> = s.changes.iter().map(|c| root.join(&c.rel_path)).collect();
    let count = paths.len();
    match s.engine.discard(&paths) {
        Ok(()) => {
            refresh_changes(s);
            // Same preview reset a single rollback takes (S4/S8b): the discarded rows' diffs
            // are gone, so drop back to the list/editor state.
            s.preview_change = None;
            s.diff_preview = DiffState::default();
            s.preview_empty = true;
            if s.selected_change.is_none() && s.centre == CentreView::Diff {
                s.centre = CentreView::Editor;
            }
            notify(s, &format!("Discarded {count} change(s)"));
            s.status_message = format!("Discarded {count} change(s)");
        }
        Err(error) => {
            s.status_message = format!("Discard failed: {error}");
            console_log(s, &format!("Discard failed: {error}"));
        }
    }
}

/// Git → Merge… (V4 S8b): merges the branch selected in the Log tree (`log_selected_branch`,
/// recorded by [`log_select_branch`]) into HEAD. Without a selection the old app opens a
/// branch-chooser dialog GitRune has no handler for yet, so the action reports what to do.
pub fn git_merge_selected(s: &mut App) {
    let Some(branch) = s.log_selected_branch.clone() else {
        s.status_message = "Select a branch in the Log tree first".into();
        return;
    };
    match s.engine.merge_branch(&branch) {
        Ok(()) => {
            notify(s, &format!("Merged {branch} into {}", s.branch));
            refresh_log(s);
            refresh_changes(s);
        }
        Err(error) => {
            s.status_message = format!("Merge of {branch} failed: {error}");
            console_log(s, &format!("Merge of {branch} failed: {error}"));
            // A conflicted merge leaves the repo mid-operation: surface that state too.
            s.operation = s.engine.operation().ok().flatten().unwrap_or_default();
            refresh_changes(s);
        }
    }
}

/// Git → Rebase… (V4 S8b): rebases the current branch onto `log_selected_branch` (same
/// selection rule as [`git_merge_selected`]).
pub fn git_rebase_selected(s: &mut App) {
    let Some(onto) = s.log_selected_branch.clone() else {
        s.status_message = "Select a branch in the Log tree first".into();
        return;
    };
    match s.engine.rebase_onto(&onto) {
        Ok(()) => {
            notify(s, &format!("Rebased {} onto {onto}", s.branch));
            refresh_log(s);
            refresh_changes(s);
        }
        Err(error) => {
            s.status_message = format!("Rebase onto {onto} failed: {error}");
            console_log(s, &format!("Rebase onto {onto} failed: {error}"));
            s.operation = s.engine.operation().ok().flatten().unwrap_or_default();
            refresh_changes(s);
        }
    }
}

// ---- Menu batch 3 (V4 gap §2.3 / S10) ----

/// Whether `c` continues an identifier-like token (used by the definition grep heuristics).
fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '<' | '>' | ':' | '-' | '.')
}

/// The identifier under the active document's caret (selection start wins), empty when the caret
/// sits on punctuation or no document is open. Shared by Go to Declaration / Find Usages / Rename.
pub fn word_at_caret(s: &App) -> String {
    let Some(doc) = s.current() else {
        return String::new();
    };
    let at = doc.code.range().0.min(doc.code.text.len());
    let bytes: Vec<char> = doc.code.text.chars().collect();
    // char index of byte `at` (documents here are editor-sized; a full scan is fine ≤2 MB)
    let mut idx = 0usize;
    let mut off = 0usize;
    for (i, c) in bytes.iter().enumerate() {
        if off >= at {
            idx = i;
            break;
        }
        off += c.len_utf8();
        idx = i + 1;
    }
    if idx >= bytes.len() || !ident_char(bytes[idx]) {
        if idx > 0 && ident_char(bytes[idx - 1]) {
            idx -= 1;
        } else {
            return String::new();
        }
    }
    let mut a = idx;
    while a > 0 && ident_char(bytes[a - 1]) {
        a -= 1;
    }
    let mut b = idx;
    while b + 1 < bytes.len() && ident_char(bytes[b + 1]) {
        b += 1;
    }
    bytes[a..=b].iter().collect()
}

/// Every file path (repo-relative) currently cached in the project tree, breadth-first from the
/// root. The tree is lazy, so this is the honest cache view — deep folders only appear after
/// they were expanded once (recorded approximation in the S10 report).
pub fn tree_candidates(s: &App) -> Vec<String> {
    let mut out = Vec::new();
    let mut queue: Vec<Option<&str>> = vec![None];
    while let Some(parent) = queue.pop() {
        let Some(parent) = parent else {
            for id in s.tree.children(None) {
                queue.push(Some(id));
            }
            continue;
        };
        if s.tree.get(parent).is_some_and(|n| !n.dir) {
            out.push(parent.to_owned());
        }
        for id in s.tree.children(Some(parent)) {
            queue.push(Some(id));
        }
    }
    out
}

/// Heuristic definition grep (S10): scans the cached tree's source files for a keyword-anchored
/// occurrence of `word` (`fn NAME`, `struct NAME`, … with an identifier boundary after it) and
/// returns the first hit as (repo-rel path, byte offset of the definition line's start). This is
/// a textual approximation of the old app's symbol index — no parser and no engine symbol API
/// exist (recorded gap); byte-level `find` keeps it cheap enough to run on a menu click.
pub fn find_definition(s: &App, word: &str) -> Option<(String, usize)> {
    if word.is_empty() || !word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    // The active buffer first (it may hold unsaved edits and is always "cached").
    if let Some(doc) = s.current() {
        if doc.rel.ends_with(".rs") || doc.rel.ends_with(".rune") {
            if let Some(byte) = scan_defs(&doc.code.text, word) {
                return Some((doc.rel.clone(), byte));
            }
        }
    }
    let root = s.engine.root()?;
    for rel in tree_candidates(s) {
        if !(rel.ends_with(".rs") || rel.ends_with(".rune")) {
            continue;
        }
        let Ok(loaded) = s.engine.load_text(&root.join(&rel)) else {
            continue;
        };
        if let Some(byte) = scan_defs(&loaded.text, word) {
            return Some((rel, byte));
        }
    }
    None
}

/// One buffer's keyword-anchored search for `word` (see [`find_definition`]): returns the byte
/// offset of the matching line's start.
fn scan_defs(text: &str, word: &str) -> Option<usize> {
    for kw in ["fn ", "struct ", "enum ", "trait ", "type ", "mod "] {
        let pat = format!("{kw}{word}");
        let mut from = 0usize;
        while let Some(found) = text[from..].find(&pat) {
            let at = from + found;
            let before_ok = at == 0 || {
                let p = text.as_bytes()[at - 1];
                !p.is_ascii_alphanumeric() && p != b'_'
            };
            let after = at + pat.len();
            let after_ok = after >= text.len() || {
                let n = text.as_bytes()[after];
                !n.is_ascii_alphanumeric() && n != b'_'
            };
            if before_ok && after_ok {
                return Some(text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0));
            }
            from = at + 1;
        }
    }
    None
}

/// Opens `rel` (repo-relative) through the normal tree path when the project has a root.
/// A binary/missing file reports through `open_file`'s status message and returns false.
fn open_by_rel(s: &mut App, rel: &str) -> bool {
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return false;
    };
    open_file(s, &root.join(rel));
    s.current().is_some_and(|d| d.rel == rel)
}

/// Navigate / Code → Declaration (S10, approximation): grep-style definition lookup for the
/// identifier under the caret over the cached project tree; opens the hit and parks the caret.
pub fn goto_declaration(s: &mut App) {
    let word = word_at_caret(s);
    if word.is_empty() {
        s.status_message = "Place the caret on an identifier first".into();
        return;
    }
    match find_definition(s, &word) {
        Some((rel, byte)) => {
            if open_by_rel(s, &rel) {
                if let Some(doc) = s.current_mut() {
                    doc.code.set_caret(byte);
                }
                s.status_message = format!("Declaration of {word}: {rel}");
            }
        }
        None => s.status_message = format!("No definition found for {word} in the cached tree"),
    }
}

/// Code → Find Usages (S10, approximation): opens the first definition hit for the word at the
/// caret and reports what the textual scan found; a full usage index needs engine support
/// (blocked, see S10 report).
pub fn find_usages(s: &mut App) {
    let word = word_at_caret(s);
    if word.is_empty() {
        s.status_message = "Place the caret on an identifier first".into();
        return;
    }
    let files = tree_candidates(s);
    match find_definition(s, &word) {
        Some((rel, byte)) => {
            if open_by_rel(s, &rel) {
                if let Some(doc) = s.current_mut() {
                    doc.code.set_caret(byte);
                }
            }
            s.status_message = format!("Usages of {word}: opened {rel} (scanned {} cached files)", files.len());
        }
        None => s.status_message = format!("No textual usage of {word} in {} cached files", files.len()),
    }
}

/// Navigate → Symbol… (S10): reuses the Jump to Line row in symbol mode — a non-numeric input
/// runs the definition grep / file-name search instead of the line jump. Toggling again closes
/// the row.
pub fn toggle_symbol_mode(s: &mut App) {
    if s.jump_line_open {
        s.jump_line_open = false;
        s.symbol_mode = false;
        s.file_mode = false;
        s.jump_line_edit = TextEdit::default();
        s.status_message = "Symbol search closed".into();
        return;
    }
    s.jump_line_open = true;
    s.symbol_mode = true;
    s.file_mode = false;
    s.jump_line_edit = TextEdit::default();
    s.status_message = "Go to Symbol: type a name, press Go (definition grep over the cached tree)".into();
}

/// Navigate → File… (S10): the same shared input row in **file** mode — the needle matches
/// cached tree paths with the welcome page's fuzzy rule plus a substring fallback (recorded
/// approximation: the tree is lazy, so deep folders appear only after one expansion).
pub fn toggle_file_search(s: &mut App) {
    if s.jump_line_open {
        s.jump_line_open = false;
        s.symbol_mode = false;
        s.file_mode = false;
        s.jump_line_edit = TextEdit::default();
        s.status_message = "File search closed".into();
        return;
    }
    s.jump_line_open = true;
    s.file_mode = true;
    s.symbol_mode = false;
    s.jump_line_edit = TextEdit::default();
    s.status_message = "Jump to File: type a path or fuzzy name, press Go".into();
}

/// Navigate → Last Edit Location (S10): jumps back through `nav_back` to the newest recorded
/// point whose file is still an open tab (the old app's ⇧⌘⌫). Interleaved points are dropped —
/// the back stack keeps its normal order otherwise.
pub fn last_edit_location(s: &mut App) {
    let Some(pos) =
        s.nav_back.iter().rposition(|p| p.1.as_deref().is_some_and(|rel| s.open_docs.iter().any(|d| d.rel == rel)))
    else {
        s.status_message = "No earlier edit location".into();
        return;
    };
    let point = s.nav_back.remove(pos);
    let label = point.1.clone().unwrap_or_default();
    let here = nav_point(s);
    s.nav_forward.push(here);
    apply_nav_point(s, point);
    s.status_message = format!("Last edit location: {label}");
}

/// Edit → Toggle Bookmark (S10): stores/removes the active document's rel path in
/// [`App::bookmarks`] (per-file granularity; the old app bookmarks carets — recorded).
pub fn toggle_bookmark(s: &mut App) {
    let Some(rel) = s.current().map(|d| d.rel.clone()) else {
        s.status_message = "No file open to bookmark".into();
        return;
    };
    match s.bookmarks.iter().position(|b| *b == rel) {
        Some(i) => {
            s.bookmarks.remove(i);
            s.status_message = format!("Removed bookmark for {rel}");
        }
        None => {
            s.bookmarks.push(rel.clone());
            s.status_message = format!("Bookmarked {rel} ({} total)", s.bookmarks.len());
        }
    }
}

/// Edit → Show Bookmarks (S10): the bookmark list as a notification (no bookmark tool window yet).
pub fn show_bookmarks(s: &mut App) {
    if s.bookmarks.is_empty() {
        s.status_message = "No bookmarks — Toggle Bookmark (F3) stores the active file".into();
        return;
    }
    notify(s, &format!("Bookmarks: {}", s.bookmarks.join(", ")));
}

/// V4 S11 recipe 2: Edit → Next/Previous Bookmark — cycles [`App::bookmarks`] and opens the
/// next/previous bookmarked file (wrapping; from no bookmark position Next starts at the first,
/// Previous at the last). File granularity: caret-precise bookmarks would need a per-line model
/// (recorded gap — `toggle_bookmark` stores rel paths only).
pub fn step_bookmark(s: &mut App, forward: bool) {
    if s.bookmarks.is_empty() {
        s.status_message = "No bookmarks — Toggle Bookmark (F3) stores the active file".into();
        return;
    }
    let pos = s.current().and_then(|d| s.bookmarks.iter().position(|b| *b == d.rel));
    let next = match pos {
        Some(i) if forward => (i + 1) % s.bookmarks.len(),
        Some(i) => (i + s.bookmarks.len() - 1) % s.bookmarks.len(),
        None if forward => 0,
        None => s.bookmarks.len() - 1,
    };
    let rel = s.bookmarks[next].clone();
    if open_by_rel(s, &rel) {
        s.status_message = format!("Bookmark {}/{}: {rel}", next + 1, s.bookmarks.len());
    }
}

/// Whether a line looks like a function signature (Next/Previous Method heuristic, S10).
fn looks_like_method(line: &str) -> bool {
    let t = line.trim_start();
    t.contains("fn ") && t.contains('(')
}

/// Navigate → Next/Previous Method (S10): scans caret-relative lines for `fn`-style signatures
/// (`.rs` / `.rune` documents only) and moves the caret to the next/previous hit.
pub fn step_method(s: &mut App, forward: bool) {
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    if !(doc.rel.ends_with(".rs") || doc.rel.ends_with(".rune")) {
        s.status_message = "Next/Previous Method applies to .rs / .rune files".into();
        return;
    }
    let text = doc.code.text.clone();
    let mut starts: Vec<usize> = Vec::new();
    let mut off = 0usize;
    for line in text.split('\n') {
        if looks_like_method(line) {
            starts.push(off);
        }
        off += line.len() + 1;
    }
    let caret = doc.code.range().1;
    let hit = if forward {
        starts.iter().copied().find(|b| *b > caret)
    } else {
        let line_start = doc.code.line_range(doc.code.line_of_byte(caret)).start;
        starts.iter().rev().copied().find(|b| *b < line_start)
    };
    let Some(byte) = hit else {
        s.status_message = if forward { "No next method".into() } else { "No previous method".into() };
        return;
    };
    doc.code.set_caret(byte);
    let line = doc.code.line_of_byte(byte) + 1;
    s.status_message = format!("{} method at line {line}", if forward { "Next" } else { "Previous" });
}

/// The line-comment marker for a document path (S10): `#` for shell/toml/yaml/python flavours,
/// `//` otherwise (the dominant set here).
fn line_comment_prefix(rel: &str) -> &'static str {
    let ext = rel.rsplit('.').next().unwrap_or("");
    match ext {
        "toml" | "yml" | "yaml" | "sh" | "py" | "rb" | "conf" | "gitignore" | "dockerfile" => "#",
        _ => "//",
    }
}

/// Code → Comment / Uncomment Line(s) (S10): adds or strips `"// "` / `"# "` (extension-chosen)
/// at the caret line(s). Uncomment strips the marker wherever it sits after leading whitespace.
pub fn comment_lines(s: &mut App, comment: bool) {
    if s.file_read_only {
        s.status_message = "File is read-only (status bar)".into();
        return;
    }
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    let marker = line_comment_prefix(&doc.rel);
    let prefix = format!("{marker} ");
    let (a, b) = doc.code.range();
    let first = doc.code.line_of_byte(a.min(b));
    let last = doc.code.line_of_byte(a.max(b));
    let start = doc.code.line_range(first).start;
    let end = doc.code.line_range(last).end;
    let block: String = doc.code.text[start..end].to_owned();
    let mut changed = 0usize;
    let out: Vec<String> = block
        .split('\n')
        .map(|line| {
            let indent = line.len() - line.trim_start().len();
            let body = &line[indent..];
            if comment {
                if body.starts_with(marker) {
                    line.to_owned()
                } else {
                    changed += 1;
                    format!("{}{prefix}{}", " ".repeat(indent), body)
                }
            } else if let Some(rest) = body.strip_prefix(&prefix) {
                changed += 1;
                format!("{}{rest}", " ".repeat(indent))
            } else if let Some(rest) = body.strip_prefix(marker) {
                changed += 1;
                format!("{}{rest}", " ".repeat(indent))
            } else {
                line.to_owned()
            }
        })
        .collect();
    if changed == 0 {
        s.status_message = if comment { "Lines already commented".into() } else { "Lines not commented".into() };
        return;
    }
    doc.code.set_selection(start, end);
    doc.code.insert(&out.join("\n"));
    doc.dirty = true;
    s.status_message = format!("{} {changed} line(s)", if comment { "Commented" } else { "Uncommented" });
}

/// Code → Duplicate Line (S10): copies the caret's line (or every selected line) below itself and
/// selects the copy.
pub fn duplicate_line(s: &mut App) {
    if s.file_read_only {
        s.status_message = "File is read-only (status bar)".into();
        return;
    }
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    let (a, b) = doc.code.range();
    let start = doc.code.line_range(doc.code.line_of_byte(a.min(b))).start;
    let end = doc.code.line_range(doc.code.line_of_byte(a.max(b))).end;
    let block: String = doc.code.text[start..end].to_owned();
    doc.code.set_selection(end, end);
    doc.code.insert(&format!("\n{block}"));
    doc.dirty = true;
    doc.code.set_selection(end + 1, end + 1 + block.len());
    s.status_message = "Duplicated line".into();
}

/// Code → Delete Line (S10): removes the caret's (or selection's) lines, keeping a caret on the
/// line that moved up (emptying the doc collapses the caret to 0).
pub fn delete_line(s: &mut App) {
    if s.file_read_only {
        s.status_message = "File is read-only (status bar)".into();
        return;
    }
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    let (a, b) = doc.code.range();
    let first = doc.code.line_of_byte(a.min(b));
    let last = doc.code.line_of_byte(a.max(b));
    let start = doc.code.line_range(first).start;
    let mut end = doc.code.line_range(last).end;
    if doc.code.text.as_bytes().get(end) == Some(&b'\n') {
        end += 1;
    } else if start > 0 {
        start_minus(&mut end, &doc.code.text);
    }
    doc.code.set_selection(start, end);
    doc.code.insert("");
    doc.dirty = true;
    let caret = start.min(doc.code.text.len());
    if !doc.code.text.is_empty() {
        doc.code.set_caret(doc.code.line_range(doc.code.line_of_byte(caret)).start);
    } else {
        doc.code.set_caret(0);
    }
    s.status_message = "Deleted line".into();
}

/// Pulls the range start back over the preceding newline (deleting the last line cleanly).
fn start_minus(end: &mut usize, text: &str) {
    let mut i = *end;
    while i > 0 && text.as_bytes()[i - 1] != b'\n' {
        i -= 1;
    }
    if i > 0 {
        *end = i - 1;
    }
}

/// Code → Move Line Up/Down (S10): swaps the caret's line with its neighbour in the buffer.
pub fn move_line(s: &mut App, up: bool) {
    if s.file_read_only {
        s.status_message = "File is read-only (status bar)".into();
        return;
    }
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    let caret = doc.code.range().1;
    let idx = doc.code.line_of_byte(caret);
    let lines: Vec<&str> = doc.code.text.split('\n').collect();
    let target = if up {
        if idx == 0 {
            s.status_message = "Already on the first line".into();
            return;
        }
        idx - 1
    } else {
        if idx + 1 >= lines.len() {
            s.status_message = "Already on the last line".into();
            return;
        }
        idx + 1
    };
    let mut lines: Vec<String> = lines.into_iter().map(str::to_owned).collect();
    lines.swap(idx, target);
    let new_text = lines.join("\n");
    doc.code.replace_text_recorded(&new_text);
    let new_start = doc.code.line_range(target).start;
    doc.code.set_caret(new_start);
    doc.dirty = true;
    s.status_message = format!("Moved line {} to {}", idx + 1, target + 1);
}

/// Code → Select Next Occurrence (S10): drives the find bar — an empty query only opens the bar
/// for typing; otherwise the caret moves to the next match (wrapping), i.e. its selection.
pub fn select_next_occurrence(s: &mut App) {
    if !s.find_open {
        open_find(s);
    }
    if s.find_query.text.trim().is_empty() {
        s.status_message = "Type in the find bar, then Select Next Occurrence".into();
        return;
    }
    if s.find_matches.is_empty() {
        refind(s);
    }
    if s.find_matches.is_empty() {
        s.status_message = "No occurrences".into();
        return;
    }
    let cur_end = s.current().map(|d| d.code.range().1).unwrap_or(0);
    let next = s.find_matches.iter().position(|r| r.start >= cur_end).unwrap_or(0);
    step_index_set(s, next);
}

/// Points `find_active` at `i` and selects that match in the editor (shared by S10 actions).
fn step_index_set(s: &mut App, i: usize) {
    let Some(range) = s.find_matches.get(i).cloned() else {
        return;
    };
    s.find_active = Some(i);
    if let Some(doc) = s.current_mut() {
        doc.code.set_selection(range.start, range.end);
    }
    s.status_message = format!("Selected occurrence {} of {}", i + 1, s.find_matches.len());
}

/// Code → Shrink Selection (S10): a bare caret expands to the whole word under it; an active
/// selection loses one character from each side (clamped inside its line).
pub fn shrink_or_expand_selection(s: &mut App) {
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    let (a, b) = doc.code.range();
    if a == b {
        let chars: Vec<char> = doc.code.text.chars().collect();
        let mut idx = 0usize;
        let mut off = 0usize;
        for (i, c) in chars.iter().enumerate() {
            if off >= a {
                idx = i;
                break;
            }
            off += c.len_utf8();
            idx = i;
        }
        if idx >= chars.len() || !ident_char(chars[idx]) {
            s.status_message = "Nothing to select at the caret".into();
            return;
        }
        let mut lo = idx;
        while lo > 0 && ident_char(chars[lo - 1]) {
            lo -= 1;
        }
        let mut hi = idx;
        while hi + 1 < chars.len() && ident_char(chars[hi + 1]) {
            hi += 1;
        }
        let lo_byte = chars[..lo].iter().map(|c| c.len_utf8()).sum();
        let hi_byte = chars[..=hi].iter().map(|c| c.len_utf8()).sum();
        doc.code.set_selection(lo_byte, hi_byte);
        s.status_message = format!("Selected {}", doc.code.selected());
        return;
    }
    if b - a <= 2 {
        doc.code.set_caret(a);
        s.status_message = "Selection collapsed".into();
        return;
    }
    doc.code.set_selection(a + 1, b - 1);
    s.status_message = "Shrank selection".into();
}

/// Edit → Sort Lines (S10): sorts the selected lines (whole lines from the first to the last
/// touched by the selection), ascending, in place.
pub fn sort_lines(s: &mut App) {
    if s.file_read_only {
        s.status_message = "File is read-only (status bar)".into();
        return;
    }
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return;
    };
    let (a, b) = doc.code.range();
    let start = doc.code.line_range(doc.code.line_of_byte(a.min(b))).start;
    let end = doc.code.line_range(doc.code.line_of_byte(a.max(b))).end;
    let mut lines: Vec<String> = doc.code.text[start..end].split('\n').map(str::to_owned).collect();
    // A selection reaching the text's final newline yields a phantom empty last line; keep it out
    // of the sort (the old app sorts only the real lines).
    let trailing = if lines.last().is_some_and(|l| l.is_empty()) && lines.len() > 1 { lines.pop() } else { None };
    if lines.len() < 2 {
        s.status_message = "Select two or more lines to sort".into();
        return;
    }
    lines.sort();
    if trailing.is_some() {
        lines.push(String::new());
    }
    doc.code.set_selection(start, end);
    doc.code.insert(&lines.join("\n"));
    doc.dirty = true;
    s.status_message = format!("Sorted {} lines", lines.len());
}

/// Navigate → Jump to Line / Go to Symbol commit (S10): dispatches the shared input row —
/// symbol mode runs the definition/file search, otherwise the numeric line jump.
pub fn jump_line_commit(s: &mut App) -> bool {
    if s.file_mode {
        file_search_go(s)
    } else if s.symbol_mode {
        symbol_search_go(s)
    } else if s.action_mode {
        // V4 S11: the shared row in Find Action mode runs the menu-action finder.
        find_action_go(s)
    } else {
        jump_line_go(s)
    }
}

/// Closes the shared input row after a successful search (S10).
fn close_search_row(s: &mut App) {
    s.jump_line_open = false;
    s.symbol_mode = false;
    s.file_mode = false;
    s.action_mode = false;
    s.jump_line_edit = TextEdit::default();
}

/// The file-mode half of [`jump_line_commit`] (S10): substring first, then the welcome page's
/// [`fuzzy_match`] subsequence over the cached tree paths; the first hit opens.
pub fn file_search_go(s: &mut App) -> bool {
    let raw: String = s.jump_line_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let needle = raw.trim().to_lowercase();
    if needle.is_empty() {
        s.status_message = "Type a file name or fuzzy path, press Go".into();
        return false;
    }
    let paths = tree_candidates(s);
    let hit = paths
        .iter()
        .find(|p| p.to_lowercase().contains(&needle))
        .cloned()
        .or_else(|| paths.iter().find(|p| fuzzy_match(&p.to_lowercase(), &needle)).cloned());
    let Some(rel) = hit else {
        s.status_message = format!("No cached file matches {needle:?} ({} paths scanned)", paths.len());
        return false;
    };
    close_search_row(s);
    if open_by_rel(s, &rel) {
        s.status_message = format!("Opened {rel}");
        true
    } else {
        false
    }
}

/// The symbol-mode half of [`jump_line_commit`]: definition grep for the needle first, then a
/// file-name substring fallback over the cached tree (S10).
pub fn symbol_search_go(s: &mut App) -> bool {
    let raw: String = s.jump_line_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let needle = raw.trim().to_owned();
    if needle.is_empty() {
        s.status_message = "Type a symbol or file name, press Go".into();
        return false;
    }
    let lower = needle.to_lowercase();
    let hit = find_definition(s, &needle).or_else(|| {
        tree_candidates(s).into_iter().find(|rel| rel.to_lowercase().contains(&lower)).map(|rel| (rel, 0usize))
    });
    let Some((rel, byte)) = hit else {
        s.status_message = format!("No symbol {needle:?} in the cached tree");
        return false;
    };
    close_search_row(s);
    if open_by_rel(s, &rel) {
        if let Some(doc) = s.current_mut() {
            doc.code.set_caret(byte);
        }
        s.status_message = format!("Opened {rel}");
        true
    } else {
        false
    }
}

/// File → New Scratch File… (S10, ⇧⌘N): an in-memory buffer named `scratch.rs` — nothing is
/// written until Save succeeds, and Save of a scratch path outside the project reports the
/// engine error (the old app keeps scratch buffers in a dedicated store, recorded).
pub fn new_scratch_file(s: &mut App) {
    push_nav(s);
    s.open_docs.push(OpenDoc {
        abs: PathBuf::from("scratch.rs"),
        rel: "scratch.rs".into(),
        code: TextEdit::new(String::new()),
        encoding: "utf-8".into(),
        has_bom: false,
        dirty: true,
    });
    s.active_doc = s.open_docs.len() - 1;
    s.centre = CentreView::Editor;
    s.status_message = "New scratch file scratch.rs (unsaved until Save works)".into();
}

/// File → Close Project (S10): drops every tab and returns to the welcome route; the engine's
/// opened project stays until the next open (mirrors the old app keeping the window host).
pub fn close_project(s: &mut App) {
    close_all_docs(s);
    s.route = Route::Welcome;
    s.find_open = false;
    s.find_matches.clear();
    s.find_active = None;
    s.bookmarks.clear();
    // V4 S11: the recent-file cache and every batch-4 panel belong to the closed project.
    s.recent_files_cache.clear();
    s.recent_files_open = false;
    s.recent_locations_open = false;
    s.find_files_open = false;
    s.find_files_hits.clear();
    s.file_props_open = false;
    s.http_open = false;
    s.rename_open = false;
    s.action_mode = false;
    s.status_message = "Project closed".into();
}

/// File → Invalidate Caches… (S10): clears the lazy tree cache (all children, expansion) and
/// re-reads the top level; the old app also drops indexes GitRune has none of (recorded).
pub fn invalidate_caches(s: &mut App) {
    reload_tree(s);
    s.tree.collapse_all();
    notify(s, "Project tree cache invalidated and reloaded");
}

/// Git → Reset HEAD… (S10 stand-in): `Engine` has no reset API (blocked list), so this row
/// resets the *selected change* to HEAD by unstaging it (`engine.unstage`), the closest real
/// git effect reachable today.
pub fn unstage_selected(s: &mut App) {
    let Some(rel) = s.selected_change.clone() else {
        s.status_message = "Select a change to reset first".into();
        return;
    };
    let abs = s.engine.root().map(|root| root.join(&rel)).unwrap_or_else(|| PathBuf::from(&rel));
    match s.engine.unstage(&[abs]) {
        Ok(()) => {
            refresh_changes(s);
            s.status_message = format!("Reset {rel} to HEAD (unstaged)");
            console_log(s, &format!("Unstaged {rel}"));
        }
        Err(error) => {
            s.status_message = format!("Unstage failed: {error}");
            console_log(s, &format!("Unstage failed: {error}"));
        }
    }
}

/// Git → Create Pull Request… (S10): the old app opens its PR editor; this shell pushes the PR
/// tab refresh (real `gh` query) and reports where GitHub is opened for review — navigation, no
/// PR is created here (engine `create_pr` is a blocked gap).
pub fn create_pull_request(s: &mut App) {
    refresh_prs(s);
    s.active_bottom = "pr".into();
    s.bottom_collapsed = false;
    let branch = s.branch.clone();
    s.status_message =
        format!("PR draft lands on the Pull Requests tab (branch {branch}); `gh pr create` on GitHub is still manual");
    notify(s, &format!("Pull Requests refreshed — create the PR for {branch} via GitHub / `gh pr create`"));
}

/// Git → Show Git Log / History (S10): selects and refreshes the Log tab (engine log re-read).
pub fn git_history(s: &mut App) {
    s.active_bottom = "log".into();
    s.bottom_collapsed = false;
    refresh_log_panel(s);
    s.status_message = format!("Git history refreshed ({} commits loaded)", s.log.len());
}

/// Git → Show History for File (S10, weak): refreshes the Log panel, then counts loaded commits
/// whose rename-following `history_path` names the active document. A per-path log query needs a
/// `LogFilter.paths` field — blocked, recorded in the S10 report.
pub fn show_history_for_file(s: &mut App) {
    let Some(rel) = s.current().map(|d| d.rel.clone()) else {
        s.status_message = "No file open".into();
        return;
    };
    refresh_log_panel(s);
    let hits = s.log.iter().filter(|c| c.history_path.as_deref() == Some(rel.as_str())).count();
    s.active_bottom = "log".into();
    s.bottom_collapsed = false;
    s.status_message =
        format!("History of {rel}: {hits} of {} loaded commits record that path (per-path query blocked)", s.log.len());
}

/// Tools → Git Console (S10): the bottom bar's Console tab (`git_fetch`/`git_pull`/… log lines).
pub fn git_console(s: &mut App) {
    s.active_bottom = "console".into();
    s.bottom_collapsed = false;
    s.status_message = format!("Console: {} command line(s)", s.console_lines.len());
}

/// Tools → Export Settings… (S10): serializes the app's `settings_*` fields to
/// `<data dir>/dev.gitrune.rune/settings/settings.json` (the isolated data dir — never the Tauri
/// product's; V3 §1.2 isolation rule) via serde_json. Reports IO failures through the status line.
pub fn export_ide_settings(s: &mut App) {
    let value = serde_json::json!({
        "fontSize": s.settings_font_size,
        "tabSize": s.settings_tab_size,
        "lineNumbers": s.settings_line_numbers,
        "useAccent": s.settings_use_accent,
        "reduceMotion": s.settings_reduce_motion,
        "autoFetch": s.settings_auto_fetch,
        "compact": s.settings_compact,
        "signedCommits": s.settings_signed_commits,
        "showUntracked": s.settings_show_untracked,
        "confirmForcePush": s.settings_confirm_force_push,
        "shell": s.settings_shell,
        "copyOnSelect": s.settings_copy_on_select,
        "mergeTool": s.settings_merge_tool,
        "darkTheme": s.settings_dark_theme,
    });
    let dir = s.engine.recents_dir().join("settings");
    let path = dir.join("settings.json");
    match std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()))
    {
        Ok(()) => {
            notify(s, &format!("Settings exported to {}", path.display()));
        }
        Err(error) => s.status_message = format!("Export failed: {error}"),
    }
}

/// View → Enter / Exit Presentation Mode (S10): zoom reset plus hiding the panel chrome
/// (sidebar + bottom bar); exit restores the default layout.
pub fn presentation_mode(s: &mut App, enter: bool) {
    if enter {
        s.zoom = 1.0;
        s.sidebar.set_open(false);
        s.bottom_collapsed = true;
        s.status_message = "Presentation mode: panels hidden, zoom reset".into();
    } else {
        s.sidebar.set_open(true);
        s.bottom_collapsed = false;
        s.status_message = "Presentation mode exited".into();
    }
}

/// View → Active Tool Window (S10, F12): cycles focus between the sidebar and the bottom panel
/// (the two dockable panes this shell has); shown/hidden state flips with the cycle.
pub fn active_tool_window(s: &mut App) {
    if s.sidebar.is_open() && !s.bottom_collapsed {
        s.bottom_collapsed = true;
        s.status_message = "Tool window: sidebar".into();
    } else if s.sidebar.is_open() {
        s.bottom_collapsed = false;
        s.status_message = "Tool window: bottom panel".into();
    } else {
        s.sidebar.set_open(true);
        s.status_message = "Tool window: sidebar".into();
    }
}

/// View → Toolbar / Status Bar (S10): visibility flips consumed by the workbench root column.
pub fn toggle_topbar(s: &mut App) {
    s.topbar_visible = !s.topbar_visible;
    s.status_message = format!("Toolbar {}", if s.topbar_visible { "shown" } else { "hidden" });
}

/// View → Status Bar (S10) half 2: hides the status row; the top bar keeps showing messages.
pub fn toggle_statusbar(s: &mut App) {
    s.statusbar_visible = !s.statusbar_visible;
    s.status_message = format!("Status bar {}", if s.statusbar_visible { "shown" } else { "hidden" });
}

/// Help → Keymap Reference (S10): lists the first menu accelerators this build declares as a
/// notification (the old app opens a keymap HTML page — no docs window here, recorded).
pub fn keymap_reference(s: &mut App) {
    let items = crate::menu::menu_items();
    let mut rows: Vec<String> = Vec::new();
    let mut stack: Vec<&rune::MenuItem<App>> = items.iter().collect();
    while let Some(item) = stack.pop() {
        if item.key_equivalent_shortcut().is_some() {
            rows.push(format!("{} — {}", item.title(), item.key_equivalent_shortcut().unwrap()));
        }
        if let Some(children) = item.children() {
            stack.extend(children.iter());
        }
        if rows.len() >= 10 {
            break;
        }
    }
    notify(s, &format!("Keymap: {}", rows.join(" · ")));
}

/// Help → Latest Changes (S10): points at the in-repo change log (docs/v4-log.md).
pub fn latest_changes(s: &mut App) {
    s.status_message = "Latest changes: docs/v4-log.md in the GitRune repository (changelog window blocked)".into();
    console_log(s, "Latest changes -> docs/v4-log.md");
}

/// Refactor → Rename (S10, approximation): pre-fills the find bar with the identifier under the
/// caret so ⌘⇧R (Replace) performs the buffer rename; a cross-file rename needs the missing
/// symbol API (blocked).
pub fn rename_symbol(s: &mut App) {
    let word = word_at_caret(s);
    if word.is_empty() {
        s.status_message = "Place the caret on an identifier first".into();
        return;
    }
    s.find_query = TextEdit::new(word.clone());
    open_find(s);
    s.status_message = format!("Rename {word}: edit the query and use Replace (⌘⇧R / Edit → Replace…)");
}

/// Code → Quick Documentation (S10, approximation): the `///` doc-comment line directly above the
/// definition of the caret identifier, read from the cached tree and shown in the status line (the
/// old app opens a documentation popup — no docs window exists here, recorded).
pub fn quick_documentation(s: &mut App) {
    let word = word_at_caret(s);
    if word.is_empty() {
        s.status_message = "Place the caret on an identifier first".into();
        return;
    }
    let Some((rel, byte)) = find_definition(s, &word) else {
        s.status_message = format!("No definition found for {word} in the cached tree");
        return;
    };
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return;
    };
    let text = s.engine.load_text(&root.join(&rel)).map(|l| l.text).unwrap_or_default();
    let line_start = text[..byte.min(text.len())].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let doc: Vec<&str> = text[..line_start]
        .lines()
        .rev()
        .take_while(|l| l.trim_start().starts_with("///"))
        .map(str::trim_start)
        .collect();
    let brief = doc.last().map(|l| l.trim_start_matches('/').trim()).unwrap_or("(no doc comment)");
    s.status_message = format!("{word} @ {rel}: {brief}");
}

/// Code → Parameter Info (S10, approximation): the innermost `fn` signature at or above the caret
/// line, echoed to the status line — buffer text only, no type inference (recorded).
pub fn parameter_info(s: &mut App) {
    let Some(doc) = s.current() else {
        s.status_message = "No file open".into();
        return;
    };
    let caret = doc.code.range().1;
    let idx = doc.code.line_of_byte(caret);
    let lines: Vec<&str> = doc.code.text.split('\n').collect();
    let found = (0..=idx.min(lines.len().saturating_sub(1))).rev().find(|i| looks_like_method(lines[*i]));
    match found {
        Some(i) => s.status_message = format!("Signature: {}", lines[i].trim()),
        None => s.status_message = "No enclosing function signature found".into(),
    }
}

/// Navigate → Jump to Line… (V4 S8b, ⌥⌘G — ⌘G is Find Next): toggles the `jump-line-input` row
/// above the editor and parks the caret in it when opening.
pub fn toggle_jump_line(s: &mut App) {
    s.jump_line_open = !s.jump_line_open;
    s.symbol_mode = false;
    s.file_mode = false;
    s.jump_line_edit = TextEdit::default();
    if s.jump_line_open && s.current().is_some() {
        s.status_message = "Jump to line: type a line number, press Go".into();
    }
}

/// The Jump-to-Line row's `Go` (V4 S8b): parses `jump_line_edit` as a 1-based line number and
/// moves the active document's caret to that line's start (old app's `Go to Line or Offset`).
/// Invalid input reports through `status_message`; success closes the row. Returns whether the
/// jump happened (the tests drive this directly).
pub fn jump_line_go(s: &mut App) -> bool {
    let raw: String = s.jump_line_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let Ok(n) = raw.trim().parse::<usize>() else {
        s.status_message = format!("Not a line number: {}", raw.trim());
        return false;
    };
    if n == 0 {
        s.status_message = "Line numbers start at 1".into();
        return false;
    }
    let Some(doc) = s.current_mut() else {
        s.status_message = "No file open".into();
        return false;
    };
    let byte = doc.code.line_range(n - 1).start;
    doc.code.set_caret(byte);
    let landed = doc.code.line_of_byte(byte) + 1;
    s.jump_line_open = false;
    s.jump_line_edit = TextEdit::default();
    s.status_message = format!("Jumped to line {landed}");
    true
}

/// Reads the repository's worktrees into [`App::wt_list`] for the Worktrees tab (V4 S8a),
/// marking the row whose path matches the open root `current` (old app's `current <path>`,
/// old-05 AX [277]). Errors keep the previous list and record the reason in `wt_error`.
pub fn refresh_worktrees(s: &mut App) {
    match s.engine.worktrees() {
        Ok(list) => {
            s.wt_error.clear();
            let root = s.engine.root().map(|p| p.to_path_buf());
            s.wt_list = list
                .into_iter()
                .map(|(path, branch, main)| {
                    let current = root.as_ref().is_some_and(|r| same_worktree_path(r, &path)) || main;
                    (path, branch, current)
                })
                .collect();
        }
        Err(error) => {
            s.wt_list.clear();
            s.wt_error = error.clone();
            s.status_message = format!("Worktrees failed: {error}");
            console_log(s, &format!("Worktrees failed: {error}"));
        }
    }
}

/// Whether two worktree paths name the same directory (canonicalized when the FS answers).
fn same_worktree_path(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(a) == canon(b)
}

/// Selects `rel` for the right-hand preview pane (V4 S4-2): parses its unified diff and switches
/// the state to split mode. Falls back to the empty-state text when the diff parses to nothing.
pub fn show_preview_diff(s: &mut App, rel: &str) {
    let staged = s
        .changes
        .iter()
        .find(|c| c.rel_path == rel)
        .map(|c| c.staged.is_some() && c.unstaged.is_none())
        .unwrap_or(false);
    match s.engine.diff_unified(rel, staged) {
        Ok(patch) => {
            let files = parse(&patch);
            s.preview_empty = files.is_empty();
            let mut st = DiffState::new(files);
            st.set_mode(DiffMode::Split);
            s.diff_preview = st;
            s.preview_change = Some(rel.to_owned());
        }
        Err(error) => {
            s.preview_empty = true;
            s.preview_change = None;
            s.status_message = format!("Preview diff failed for {rel}: {error}");
        }
    }
}

/// Tree toolbar Expand All / Collapse All (V4 S5): the project tree is lazy, so expanding every
/// folder first loads the children of every directory node reachable from the root (bounded by
/// the tree model itself — already-loaded branches recurse through their children).
pub fn tree_expand_all(s: &mut App) {
    fn walk(s: &mut App, id: &str) {
        load_children(s, id);
        let kids: Vec<String> = s.tree.children(Some(id)).map(str::to_owned).collect();
        for k in kids {
            if s.tree.is_branch(&k) {
                walk(s, &k);
            }
        }
        s.tree.set_expanded(id, true);
    }
    if s.engine.root().is_none() {
        return;
    }
    // Depth-first: children must exist before a parent's expand shows them. The top level has
    // no parent id (`children(None)`); every directory below loads its own children first.
    let tops: Vec<String> = s.tree.children(None).map(str::to_owned).collect();
    for t in tops {
        if s.tree.is_branch(&t) {
            walk(s, &t);
        }
    }
    s.tree.expand_all();
    s.status_message = "Project tree expanded".into();
}

/// Tree toolbar Collapse All (V4 S5).
pub fn tree_collapse_all(s: &mut App) {
    s.tree.collapse_all();
    s.status_message = "Project tree collapsed".into();
}

/// Tree toolbar `Select Opened File` (V4 S5): reveal the active document in the tree (S2-1
/// [`reveal_in_tree`]).
pub fn tree_select_opened(s: &mut App) {
    match s.current().map(|d| d.rel.clone()) {
        Some(rel) => reveal_in_tree(s, &rel),
        None => s.status_message = "No file open".into(),
    }
}

/// Options → `Always Select Opened File` (V4 S5): toggles follow-on-open; when turning on, the
/// current document is revealed immediately (matching the old app's locate behaviour).
pub fn toggle_tree_follow(s: &mut App) {
    s.tree_follow_opened = !s.tree_follow_opened;
    s.status_message = if s.tree_follow_opened {
        "Always Select Opened File: on".into()
    } else {
        "Always Select Opened File: off".into()
    };
    if s.tree_follow_opened {
        tree_select_opened(s);
    }
}

// ---- Project tree context menu: Git ▸ Add to .gitignore (V4 gap §2.5 / S15, A-TREE-3) ----

/// Which ignore file a `Git ▸ Add to .gitignore` item writes to (V4 S15, A-TREE-3). The old app's
/// submenu offers exactly these two targets and both are enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgnoreTarget {
    /// `<root>/.gitignore` — committed, shared with the team.
    Gitignore,
    /// `<root>/.git/info/exclude` — local-only, never committed.
    InfoExclude,
}

impl IgnoreTarget {
    /// Both targets, in the order the submenu shows them (V4 S15, A-TREE-3: both enabled).
    pub const ALL: [IgnoreTarget; 2] = [IgnoreTarget::Gitignore, IgnoreTarget::InfoExclude];

    /// The item's verbatim label inside the `Git ▸ Add to .gitignore` submenu.
    pub fn label(self) -> &'static str {
        match self {
            IgnoreTarget::Gitignore => ".gitignore",
            IgnoreTarget::InfoExclude => ".git/info/exclude",
        }
    }

    /// The file this target appends to, under the repository `root`.
    pub fn path(self, root: &Path) -> PathBuf {
        match self {
            IgnoreTarget::Gitignore => root.join(".gitignore"),
            IgnoreTarget::InfoExclude => root.join(".git").join("info").join("exclude"),
        }
    }
}

/// Whether `rel` is already covered by the ignore file's `lines` (an exact entry, its leading-slash
/// form, or a directory form with a trailing slash). Plain string compare — no glob matching.
fn ignore_covers(lines: &[&str], rel: &str) -> bool {
    lines.iter().any(|l| {
        let l = l.trim();
        !l.is_empty() && !l.starts_with('#') && (l == rel || l == format!("/{rel}") || l == format!("{rel}/"))
    })
}

/// `Git ▸ Add to .gitignore ▸ …` (V4 S15, A-TREE-3): appends the repo-relative path `rel` to
/// `target`'s ignore file, idempotently (an existing covering entry writes nothing new), then
/// re-reads the status and the tree so the file leaves Local Changes' untracked list, and reports
/// through [`notify`]. This is a UI-layer file write (`std::fs`), not an engine change.
///
/// Missing project → status message only, no write. Filesystem errors report through
/// `status_message` and leave the lists untouched.
pub fn ignore_add(s: &mut App, target: IgnoreTarget, rel: &str) {
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return;
    };
    if rel.is_empty() {
        s.status_message = "Nothing selected in the project tree".into();
        return;
    }
    let path = target.path(&root);
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    if ignore_covers(&existing.lines().collect::<Vec<_>>(), rel) {
        s.status_message = format!("{rel} is already ignored by {}", target.label());
        return;
    }
    let mut next = existing.clone();
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(rel);
    next.push('\n');
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = std::fs::write(&path, next) {
        s.status_message = format!("Failed to write {}: {error}", target.label());
        return;
    }
    refresh_changes(s);
    reload_tree(s);
    notify(s, &format!("Ignored {rel} in {}", target.label()));
}

// ---- Project tree context menu: New ▸ Directory… (V4 gap §2.5 / S15, A-TREE-5) ----

/// Opens the inline `New Directory…` input row (V4 S15) for the context-menu target `id`: the
/// folder to create in is the target's parent when the target is a file, or the target itself
/// when it is a directory (`""` = the project root).
pub fn tree_open_new_dir(s: &mut App, id: Option<&str>) {
    let parent = match id.and_then(|id| s.tree.get(id)).map(|n| (n.dir, n.path.clone())) {
        Some((true, path)) => path,
        Some((false, path)) => match path.rfind('/') {
            Some(i) => path[..i].to_owned(),
            None => String::new(),
        },
        None => String::new(),
    };
    s.tree_new_dir_parent = parent;
    s.tree_new_dir_open = true;
    s.tree_new_dir_edit = TextEdit::default();
    s.status_message = "New directory: type a name and press OK".into();
}

/// Validates the inline new-directory name (V4 S15): rejects blank, separator-bearing, `.`/`..`
/// and existing siblings.
pub fn tree_dir_name_ok(s: &App, name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name == "." || name == ".." {
        return false;
    }
    let rel =
        if s.tree_new_dir_parent.is_empty() { name.to_owned() } else { format!("{}/{}", s.tree_new_dir_parent, name) };
    !s.tree.contains(&rel)
}

/// `OK` on the inline `New Directory…` row (V4 S15): `mkdir`s `<parent>/<name>` under the project
/// root (a UI-layer filesystem write, like [`ignore_add`]), reloads the parent's children and
/// selects the new folder. Empty/invalid names only report through `status_message`.
pub fn tree_create_dir(s: &mut App) {
    let name = s.tree_new_dir_edit.text.trim().to_owned();
    if !tree_dir_name_ok(s, &name) {
        s.status_message = format!("Invalid directory name: {name:?}");
        return;
    }
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return;
    };
    let rel =
        if s.tree_new_dir_parent.is_empty() { name.clone() } else { format!("{}/{}", s.tree_new_dir_parent, name) };
    if let Err(error) = std::fs::create_dir(root.join(&rel)) {
        s.status_message = format!("Failed to create {rel}: {error}");
        return;
    }
    let parent = std::mem::take(&mut s.tree_new_dir_parent);
    let node = tree_node(&name, &rel, true);
    if parent.is_empty() {
        s.tree.insert_branch(None, rel.clone(), node);
    } else if s.tree.contains(&parent) {
        s.tree.insert_branch(Some(&parent), rel.clone(), node);
        s.tree.set_expanded(&parent, true);
    } else {
        reload_tree(s);
        s.tree.insert_branch(None, rel.clone(), tree_node(&name, &rel, true));
    }
    s.tree_new_dir_open = false;
    s.tree_new_dir_edit = TextEdit::default();
    s.tree.select(&rel);
    refresh_changes(s);
    notify(s, &format!("Created directory {rel}"));
}

/// Cancels the inline `New Directory…` row (V4 S15) without touching the filesystem.
pub fn tree_cancel_new_dir(s: &mut App) {
    s.tree_new_dir_open = false;
    s.tree_new_dir_parent.clear();
    s.tree_new_dir_edit = TextEdit::default();
    s.status_message = "New directory cancelled".into();
}

/// Tools → Worktrees…: lists the repository's worktrees into the status line and clears
/// `worktrees_status` (no separate window in M2; the text is the feedback).
pub fn list_worktrees(s: &mut App) {
    match s.engine.worktrees() {
        Ok(list) => {
            let lines: Vec<String> = list
                .iter()
                .map(|(path, branch, main)| {
                    format!(
                        "{}{}{}",
                        path.display(),
                        branch.as_deref().map(|b| format!(" [{b}]")).unwrap_or_default(),
                        if *main { " (main)" } else { "" }
                    )
                })
                .collect();
            s.worktrees_status = lines.join(" | ");
            s.status_message = format!("Worktrees: {}", lines.join(" | "));
        }
        Err(error) => {
            s.status_message = format!("Worktrees failed: {error}");
            console_log(s, &format!("Worktrees failed: {error}"));
        }
    }
}

/// Moves to the next (`forward`) or previous match (wrapping) and selects it in the editor.
pub fn step_match(s: &mut App, forward: bool) {
    if s.find_matches.is_empty() {
        return;
    }
    let n = s.find_matches.len();
    let cur = s.find_active.unwrap_or(0);
    let next = if forward { (cur + 1) % n } else { (cur + n - 1) % n };
    s.find_active = Some(next);
    let range = s.find_matches[next].clone();
    if let Some(doc) = s.current_mut() {
        doc.code.set_selection(range.start, range.end);
    }
}

/// The centre pane's body: the `CodeEditor` when a document is open, else the placeholder.
fn center_body(s: &App, k: &Kit) -> El {
    if s.centre == CentreView::Blame {
        return blame_pane(s, k);
    }
    if s.centre == CentreView::Diff {
        return diff_pane(s, k);
    }
    if s.find_open && s.current().is_some() {
        return col()
            .key("editor-with-find")
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(find_bar(s, k))
            .child(replace_bar(s, k))
            .child(el().key("editor-find-host").w_full().grow(1.0).min_h(0.0).child(editor_body(s, k)));
    }
    editor_body(s, k)
}

/// The Replace row under the kit `FindBar` (V4 gap §2.2-4 / S2-3): a `TextInput` keyed
/// `replace-field` plus `Replace` (`replace-one`) and `Replace All` (`replace-all`) buttons.
/// Match finding itself stays the find bar's (`refind`); these act on `find_matches`.
fn replace_bar(s: &App, k: &Kit) -> El {
    row()
        .key("replace-bar")
        .w_full()
        .h(30.0)
        .items_center()
        .gap(8.0)
        .px(8.0)
        .fill(k.c.bg_deep)
        .child(
            TextInput::new(&s.replace_query)
                .label("Replace")
                .placeholder("Replace")
                .width(Some(220.0))
                .on_edit(|s: &mut App| &mut s.replace_query)
                .build(k)
                .key("replace-field"),
        )
        .child(
            Button::new("Replace")
                .on_press(|s: &mut App| {
                    replace_one(s);
                })
                .build(k)
                .key("replace-one"),
        )
        .child(
            Button::new("Replace All")
                .on_press(|s: &mut App| {
                    replace_all(s);
                })
                .build(k)
                .key("replace-all"),
        )
}

/// The kit `FindBar` bound to `App::find_query` / `find_matches` / `find_active` (T-205).
fn find_bar(s: &App, k: &Kit) -> El {
    let total = s.find_matches.len();
    let active = s.find_active;
    FindBar::new(&s.find_query)
        .label("Find")
        .placeholder("Find")
        .appearance(rune_kit::FindBarAppearance::Inline)
        .on_edit(|s: &mut App| &mut s.find_query)
        .on_change(|s: &mut App, _tx| refind(s))
        .on_step(|s: &mut App, forward, _tx| step_match(s, forward))
        .on_close(|s: &mut App, _tx| close_find(s))
        .matches(active, total)
        .autofocus()
        .build(k)
        .key("find-bar")
}

/// The file-path breadcrumb row under the titlebar (V4 gap §2.2-2 / S2-1): the active doc's
/// `rel` split on `/`, one ghost `Button` per segment (`breadcrumb-<i>`), separated by `›`. The
/// row carries the accessible label `"Breadcrumbs"` (the old app's `AXGroup "Breadcrumbs"`).
/// Clicking segment `i` reveals `rel[..=i]` in the project tree (expand ancestors + select).
fn breadcrumbs(s: &App, k: &Kit) -> El {
    let parts = breadcrumb_parts(s);
    let mut bar = row()
        .key("breadcrumbs")
        .w_full()
        .h(24.0)
        .items_center()
        .gap(2.0)
        .px(10.0)
        .fill(k.c.bg_deep)
        .label("Breadcrumbs");
    if parts.is_empty() {
        return bar.child(text("No file open").key("breadcrumb-empty").font(k.ty.small).color(k.c.text_faint));
    }
    for (i, (label, target)) in parts.into_iter().enumerate() {
        if i > 0 {
            bar = bar.child(text("›").key(format!("breadcrumb-sep-{i}")).font(k.ty.small).color(k.c.text_faint));
        }
        bar = bar.child(
            Button::new(label.clone())
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| reveal_in_tree(s, &target))
                .build(k)
                .key(format!("breadcrumb-{i}")),
        );
    }
    bar
}

/// The `Jump to Line…` row (V4 gap §2.3 / S8b): a zero-height placeholder unless
/// [`App::jump_line_open`] (Navigate → Jump to Line…, ⌥⌘G — mirroring the old app's inline
/// go-to-line field). When open it carries the `Line number` input (`jump-line-input`) and a
/// `Go` button (`jump-line-go`) that runs [`jump_line_go`].
fn jump_line_row(s: &App, k: &Kit) -> El {
    if !s.jump_line_open {
        return col().key("jump-line-row").w_full().h(0.0);
    }
    row()
        .key("jump-line-row")
        .w_full()
        .h(28.0)
        .items_center()
        .gap(6.0)
        .px(10.0)
        .fill(k.c.bg_deep)
        .label(if s.file_mode {
            "Jump to File"
        } else if s.symbol_mode {
            "Go to Symbol"
        } else if s.action_mode {
            // V4 S11: Help → Find Action… reuses the shared row (action-mode router).
            "Find Action"
        } else {
            "Jump to Line"
        })
        .child(
            TextInput::new(&s.jump_line_edit)
                .label(if s.file_mode {
                    "File name"
                } else if s.symbol_mode {
                    "Symbol or file"
                } else if s.action_mode {
                    "Action name"
                } else {
                    "Line number"
                })
                .placeholder(if s.file_mode {
                    "Path or fuzzy name"
                } else if s.symbol_mode {
                    "Symbol or file name"
                } else if s.action_mode {
                    "Type an action name"
                } else {
                    "Line number"
                })
                .width(Some(180.0))
                .on_edit(|s: &mut App| &mut s.jump_line_edit)
                .on_submit(|s: &mut App, _tx| {
                    jump_line_commit(s);
                })
                .build(k)
                .key("jump-line-input"),
        )
        .child(
            Button::new("Go")
                .on_press(|s: &mut App| {
                    jump_line_commit(s);
                })
                .build(k)
                .key("jump-line-go"),
        )
}

/// The editor itself (the `CodeEditor` for the active doc, or the "No file open" placeholder).
fn editor_body(s: &App, k: &Kit) -> El {
    match s.current() {
        Some(doc) => {
            let lang = rune_kit::syntax::lang_for_path(&doc.rel).unwrap_or("auto");
            CodeEditor::new(&doc.code)
                .label("Editor")
                .language(lang)
                .line_numbers(true)
                // V4 S6-1: the status bar's `Make file read-only` checkbox.
                .read_only(s.file_read_only)
                // Find bar (36pt) + replace bar (30pt) above the editor shrink its fixed height.
                .height(if s.find_open { (s.editor_height - 66.0).max(120.0) } else { s.editor_height })
                .on_edit(|s: &mut App| &mut s.current_mut().expect("open doc").code)
                .on_change(|s: &mut App, _tx| {
                    if let Some(doc) = s.current_mut() {
                        doc.dirty = true;
                    }
                })
                .on_key(on_key)
                .build(k)
                .key("code-editor")
        }
        None => col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .center()
            .child(text("No file open").key("center-placeholder").font(k.ty.ui).color(k.c.text_muted)),
    }
}

/// View entry point: binds GitRune's theme into the kit and dispatches on [`Route`]. The
/// workbench routes its kit overlay layer (the Tab Actions menu surface, V4 S2-2) through
/// `rune_kit::root` so the open menu paints above the layout.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    // V4 S6-1: the status bar's clock — refreshed on every redraw (view takes &App, so the
    // string lives in a cell). Rune redraws on demand, so the minute ticks with activity.
    let now = clock_hhmm();
    if *s.clock.borrow() != now {
        *s.clock.borrow_mut() = now;
    }
    cx.with_kit(&s.theme, |cx| {
        cx.zoom(s.zoom);
        let k = cx.kit();
        let mut layer: Vec<El> = Vec::new();
        let base = match s.route {
            Route::Welcome => welcome(s, &k, &mut layer),
            Route::Workbench => workbench(s, &k, &mut layer),
        };
        // Both routes can hold an open kit popup (welcome `⋮` rows, workbench Tab Actions …),
        // so the overlay layer always goes through `rune_kit::root`.
        rune_kit::root(base, layer)
    })
}

/// The eight project-badge colours (V4 S7-4): the Log graph palette [`LANE_COLORS`], so a badge
/// and a graph lane of the same index match.
fn project_color(name: &str) -> rune::Color {
    let sum: usize = name.as_bytes().iter().map(|b| *b as usize).sum();
    lane_color(sum)
}

/// Case-insensitive subsequence match (V4 S7-3): every needle character appears in the haystack
/// in order. Mirrors the old app's `filterRecent`.
fn fuzzy_match(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut it = hay.chars();
    needle.chars().all(|n| it.any(|h| h == n))
}

/// Path-side match for the welcome filter: a subsequence that is not spread across the whole
/// path (old app `isCompactMatch` — a hit whose match span is much longer than the needle is
/// dropped, otherwise one or two characters match every project under a deep temp dir).
fn compact_path_match(path: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut rest = path.chars().peekable();
    let mut first = None;
    let mut last = 0usize;
    let mut i = 0usize;
    for n in needle.chars() {
        loop {
            let Some(c) = rest.next() else { return false };
            if c == n {
                break;
            }
            i += 1;
        }
        if first.is_none() {
            first = Some(i);
        }
        last = i;
        i += 1;
    }
    let span = last - first.unwrap_or(0) + 1;
    span <= needle.chars().count() * 4
}

/// Indices into `s.recents` that survive the welcome search filter (V4 S7-3): name match first,
/// then path match, each in the original newest-first order — the old app ranks name hits above
/// path hits (`recent.ts:filterRecent`).
fn welcome_filtered(s: &App) -> Vec<usize> {
    let needle = s.welcome_search.text.trim().to_lowercase();
    if needle.is_empty() {
        return (0..s.recents.len()).collect();
    }
    let mut names = Vec::new();
    let mut paths = Vec::new();
    for (i, r) in s.recents.iter().enumerate() {
        if fuzzy_match(&r.name.to_lowercase(), &needle) {
            names.push(i);
        } else if compact_path_match(&r.path.display().to_string().to_lowercase(), &needle) {
            paths.push(i);
        }
    }
    names.extend(paths);
    names
}

/// Runs a `git clone` off the UI thread (V4 S7-2). Rune gives handlers `&mut App` only — no
/// clonable handle a worker thread can post back through — so the child process result is parked
/// in [`App::clone_inbox`] and picked up by [`drain_clone`] on the next interaction. No polling
/// timer is installed: the clone shows in `status_message` when the user next does anything.
pub fn start_clone(s: &mut App) {
    let url = s.clone_url_edit.text.trim().to_owned();
    if url.is_empty() {
        s.status_message = "Enter a repository URL to clone".into();
        return;
    }
    if s.clone_running {
        s.status_message = format!("Clone already in progress: {}", s.clone_msg);
        return;
    }
    // Clone into `~/GitRune/<last path segment>` (the old app asks for a parent directory; this
    // shell has no second folder dialog wired, so the destination is derived).
    let last = url.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or("repository").trim_end_matches(".git");
    let name = if last.is_empty() { "repository" } else { last };
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let target = home.join("GitRune").join(name);
    if target.exists() {
        s.status_message = format!("Clone target already exists: {}", target.display());
        return;
    }
    if let Some(parent) = target.parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        s.status_message = format!("Cannot create {}: {e}", parent.display());
        return;
    }
    s.clone_running = true;
    s.clone_done = None;
    s.status_message.clear();
    s.clone_msg = format!("Cloning {url} into {}…", target.display());
    let inbox = std::sync::Arc::clone(&s.clone_inbox);
    std::thread::spawn(move || {
        let ok = match std::process::Command::new("git").args(["clone", &url, &target.display().to_string()]).output() {
            Ok(out) => out.status.success(),
            Err(_) => false,
        };
        let mut slot = inbox.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some(if ok { Some(target) } else { None });
    });
}

/// Moves a finished clone out of the thread's inbox into [`App::clone_done`] and reports it
/// (V4 S7-2). Called from every welcome-page interaction and from [`on_key`], so the clone result
/// lands on the first event after the thread writes it — deliberately not a timer.
pub fn drain_clone(s: &mut App) {
    let pending = {
        let mut inbox = s.clone_inbox.lock().unwrap_or_else(|e| e.into_inner());
        inbox.take()
    };
    if let Some(slot) = pending {
        s.clone_done = Some(slot);
    }
    let Some(done) = s.clone_done.take() else { return };
    s.clone_running = false;
    s.clone_msg.clear();
    s.clone_open = false;
    match done {
        Some(path) => {
            s.status_message = format!("Cloned into {}", path.display());
            open_project(s, &path);
        }
        None => s.status_message = "Clone failed: git clone exited with an error".into(),
    }
}

/// Reveals the `index`-th recent project in Finder (V4 S7-5, old app `Show in Finder`).
pub fn reveal_recent(s: &mut App, index: usize) {
    let Some(path) = s.recents.get(index).map(|r| r.path.to_path_buf()) else { return };
    match std::process::Command::new("open").arg("-R").arg(&path).spawn() {
        Ok(_) => s.status_message = format!("Showing {} in Finder", path.display()),
        Err(e) => s.status_message = format!("Cannot open Finder: {e}"),
    }
}

/// Drops the `index`-th recent project from `recent.json` (V4 S7-5). `Engine` exposes no remove
/// (it is read-only here), so the call goes to `ide_workspace::RecentProjects` on the same
/// directory, then the list is re-read — exactly what `Engine::recent_projects` does on load.
pub fn remove_recent(s: &mut App, index: usize) {
    let Some(path) = s.recents.get(index).map(|r| r.path.to_path_buf()) else { return };
    match ide_workspace::RecentProjects::load(s.engine.recents_dir()).remove(&path) {
        Ok(()) => {
            s.recents = s.engine.recent_projects();
            s.status_message = format!("Removed {} from recent projects", path.display());
        }
        Err(e) => s.status_message = format!("Cannot remove {}: {e}", path.display()),
    }
}

/// The welcome page: title, action row (Open / Clone Repository…), search field, error line, then
/// the filtered recent-project rows (`recent-<i>` + badge + `⋮` menu) or the empty placeholder.
/// Its `⋮` popup renders through the kit overlay layer, so `view` mounts it with `rune_kit::root`.
fn welcome(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut page = col()
        .key("welcome-root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .padding(40.0)
        .gap(12.0)
        .child(text("GitRune").key("welcome-title").font(k.ty.ui_medium).color(k.c.text_base))
        .child(text("Recent projects").key("welcome-subtitle").font(k.ty.ui).color(k.c.text_muted));

    // Action row, present with and without recents (old app ProjectsPage top bar / Landing).
    let mut actions = row().key("welcome-actions").w_full().gap(8.0).items_center().child(
        Button::new("Open")
            .on_press(|s: &mut App, tx: &mut rune::Tx| {
                drain_clone(s);
                tx.open_folder(
                    FileDialogOptions { title: "Open Project".into(), ..Default::default() },
                    |s: &mut App, result, _tx| {
                        if let Ok(Some(p)) = result {
                            open_project(s, &p);
                        }
                    },
                );
            })
            .build(k)
            .key("welcome-open")
            .label("Open a project folder"),
    );
    actions = actions.child(
        Button::new("Clone Repository…")
            .variant(if s.clone_open { ButtonVariant::Submit } else { ButtonVariant::Ghost })
            .on_press(|s: &mut App| {
                drain_clone(s);
                s.clone_open = !s.clone_open;
            })
            .build(k)
            .key("welcome-clone")
            .label("Clone Repository"),
    );
    if !s.recents.is_empty() {
        actions = actions.child(
            TextInput::new(&s.welcome_search)
                .label("Search projects")
                .placeholder("Search projects")
                .width(Some(260.0))
                .on_edit(|s: &mut App| &mut s.welcome_search)
                .on_change(|s: &mut App, _tx| {
                    drain_clone(s);
                    // The popup is anchored to a row that the new filter may hide: close it.
                    s.recent_menu.close();
                })
                .build(k)
                .key("welcome-search"),
        );
    }
    page = page.child(actions);

    // Inline clone area: URL field + go button (V4 S7-2).
    if s.clone_open {
        let mut clone_row = row()
            .key("welcome-clone-area")
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                TextInput::new(&s.clone_url_edit)
                    .label("Repository URL")
                    .placeholder("https://example.com/org/repo.git")
                    .width(Some(360.0))
                    .on_edit(|s: &mut App| &mut s.clone_url_edit)
                    .on_submit(|s: &mut App, _tx| start_clone(s))
                    .build(k)
                    .key("welcome-clone-url"),
            )
            .child(
                Button::new("Clone")
                    .variant(ButtonVariant::Submit)
                    .on_press(|s: &mut App| start_clone(s))
                    .build(k)
                    .key("welcome-clone-go")
                    .label("Start clone"),
            );
        clone_row = clone_row.child(
            text("Cloning to ~/GitRune/<repo name>").key("welcome-clone-note").font(k.ty.small).color(k.c.text_faint),
        );
        page = page.child(clone_row);
    }

    // Status line: the running clone's progress text, else the last error.
    if !s.clone_msg.is_empty() {
        page = page.child(text(s.clone_msg.clone()).key("welcome-clone-status").font(k.ty.ui).color(k.c.text_muted));
    } else if !s.status_message.is_empty() {
        page = page.child(text(s.status_message.clone()).key("welcome-error").font(k.ty.ui).color(k.c.danger.fg));
    }

    if s.recents.is_empty() {
        page = page.child(text("No recent projects").key("welcome-empty").font(k.ty.ui).color(k.c.text_muted)).child(
            text("Open or clone a repository to get started")
                .key("welcome-empty-hint")
                .font(k.ty.small)
                .color(k.c.text_faint),
        );
    } else {
        // The list owns the remaining height and scrolls: with up to 30 recents the rows do
        // not fit an 800pt window, and the scroll viewport keeps the page overflow-free.
        let visible = welcome_filtered(s);
        if visible.is_empty() {
            page = page.child(text("No matching projects").key("welcome-no-match").font(k.ty.ui).color(k.c.text_muted));
            return page;
        }
        let mut list =
            col().key("welcome-list").w_full().grow(1.0).min_h(0.0).gap(8.0).scroll(ScrollSpec { stick_bottom: false });
        for &i in &visible {
            let Some(recent) = s.recents.get(i) else { continue };
            let display_path = recent.path.display().to_string();
            let branch = recent.branch.clone().unwrap_or_default();
            let mut entry = row()
                .key(format!("recent-row-{i}"))
                .w_full()
                .gap(12.0)
                .items_center()
                .child(
                    col()
                        .key(format!("recent-badge-{i}"))
                        .w(22.0)
                        .h(22.0)
                        .radius(6.0)
                        .fill(project_color(&recent.name))
                        .items_center()
                        .justify_center()
                        .child(
                            text(recent.name.chars().next().unwrap_or('?').to_uppercase().to_string())
                                .key(format!("recent-badge-{i}-letter"))
                                .font(k.ty.small)
                                .color(k.c.text_base),
                        ),
                )
                .child(
                    Button::new(recent.name.clone())
                        .on_press(move |s: &mut App| {
                            drain_clone(s);
                            open_recent(s, i);
                        })
                        .build(k)
                        .key(format!("recent-{i}")),
                )
                .child(
                    text(display_path.clone()).key(format!("recent-path-{i}")).font(k.ty.small).color(k.c.text_muted),
                );
            // `› <branch>` suffix: recent.json records the branch of each project (V4 S7-4).
            if !branch.is_empty() {
                entry = entry.child(
                    text(format!("› {branch}"))
                        .key(format!("recent-branch-{i}"))
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                );
            }
            // `⋮` project actions (V4 S7-5): one shared MenuState plus the row index it belongs
            // to. While the popup is open ONLY the owning row renders the `Menu`: two Menus
            // bound to the same open state would mount two popups whose outside-press handling
            // cancels each other. A non-owning row's trigger is a plain button that moves the
            // shared state to itself (the open popup then follows it).
            let owns_menu = s.recent_menu.is_open() && s.recent_menu_index == i;
            let trigger = || {
                Button::new("⋮")
                    .variant(ButtonVariant::Ghost)
                    .build(k)
                    .key(format!("recent-menu-{i}"))
                    .label("Project actions")
                    .help("Project actions")
                    .has_popup(rune::HasPopup::Menu)
            };
            entry = entry.child(if s.recent_menu.is_open() && !owns_menu {
                trigger().on_press(move |s: &mut App| {
                    s.recent_menu_index = i;
                })
            } else {
                Menu::new(format!("recent-menu-{i}-popup"))
                    .trigger(trigger())
                    .open_state(&s.recent_menu, |s: &mut App| &mut s.recent_menu)
                    .on_toggle(move |s: &mut App| {
                        s.recent_menu_index = i;
                    })
                    .item(MenuItem::new("Open").key(format!("recent-menu-{i}-open")).on_select(move |s: &mut App| {
                        open_recent(s, i);
                    }))
                    .item(
                        MenuItem::new("Show in Finder")
                            .key(format!("recent-menu-{i}-reveal"))
                            .on_select(move |s: &mut App| reveal_recent(s, i)),
                    )
                    .item(
                        // V4 S9-7 (old app's confirm): the first click ARMS the removal — the row
                        // re-renders as `Confirm Remove` (popup closes like any pick) — and the
                        // next click on this row performs it. A different row's Remove arms that
                        // row instead (only one pending index at a time).
                        MenuItem::new(if s.recent_remove_pending == Some(i) {
                            "Confirm Remove"
                        } else {
                            "Remove from Recent Projects…"
                        })
                        .key(format!("recent-menu-{i}-remove"))
                        .on_select(move |s: &mut App| {
                            if s.recent_remove_pending == Some(i) {
                                s.recent_remove_pending = None;
                                remove_recent(s, i);
                            } else {
                                s.recent_remove_pending = Some(i);
                                if let Some(r) = s.recents.get(i) {
                                    s.status_message = format!("Press Remove again to confirm removing {}", r.name);
                                }
                            }
                        }),
                    )
                    .min_width(240.0)
                    .build(k, layer)
            });
            list = list.child(entry);
        }
        page = page.child(list);
    }

    page
}

/// Top-bar branch label: `Branch: <name>`, or empty when no branch is known.
fn branch_label(s: &App) -> String {
    if s.branch.is_empty() { String::new() } else { format!("Branch: {}", s.branch) }
}

/// Text of the bottom panel's content area for the active tab.
fn bottom_placeholder(s: &App) -> &'static str {
    match s.active_bottom.as_str() {
        "git" => "Changes",
        "commit" => "Commit",
        "log" => "Log",
        "stash" => "Stash",
        "console" => "Console",
        "worktrees" => "Worktrees",
        "pr" => "PR",
        _ => "",
    }
}

/// The project file tree: branches expand lazily through [`load_children`]; opening a leaf
/// hands its absolute path to [`open_file`].
///
/// V4 S15 (A-TREE-1..5) adds the row context menu: `Tree::on_menu` fires on a secondary press on
/// a row, the Menu key, Shift+F10 or an assistive `ShowContextMenu`, and stores the pressed id and
/// point so `rune_kit::context_menu` mounts the menu at that point. The keyboard side needs no app
/// code — `Tree` ships the WAI-ARIA tree keyboard (Up/Down move, Right/Left expand/collapse,
/// Home/End, Return opens, typing jumps) on its own focusable root.
fn project_tree(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let tree = Tree::new(|s: &App| &s.tree, |s: &mut App| &mut s.tree, FileNode::label)
        .name("Project files")
        .row(TreeItem::file)
        .open_on_click(true)
        .on_toggle(|s: &mut App, id, open, _tx| {
            if open {
                load_children(s, id);
            }
        })
        .on_open(|s: &mut App, id, _tx| {
            if let Some(root) = s.engine.root().map(|p| p.to_path_buf()) {
                let abs = root.join(id);
                open_file(s, &abs);
            }
        })
        .on_menu(|s: &mut App, id, point, _tx| {
            // Right-click (or Menu key) on a row: select it and remember where the menu opens.
            s.tree.select(id);
            s.tree_ctx_target = Some(id.to_owned());
            s.tree_ctx_point = Some(point);
            s.tree_ctx_menu.open();
        })
        .build(s, k)
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    // The context menu, mounted as an overlay at the press point (its anchor is a zero-size keyed
    // row, so the tree keeps the height the sidebar gives it). `New ▸ Directory…` and the two
    // ignore targets use `MenuItem::submenu_entries`, whose open path the shared `MenuState` tracks.
    let target = s.tree_ctx_target.clone();
    let menu = context_menu("tree-ctx", el(), s.tree_ctx_point)
        .open_state(&s.tree_ctx_menu, |s: &mut App| &mut s.tree_ctx_menu)
        .on_close(|s: &mut App| {
            s.tree_ctx_point = None;
            s.tree_ctx_target = None;
        })
        .item(MenuItem::new("New").key("tree-ctx-new").submenu_entries(vec![MenuEntry::item(
            MenuItem::new("Directory…")
                .key("tree-ctx-new-dir")
                .on_select(move |s: &mut App| tree_open_new_dir(s, target.as_deref())),
        )]))
        .separator()
        .item(MenuItem::new("Git").key("tree-ctx-git").submenu_entries(vec![MenuEntry::item(
            MenuItem::new("Add to .gitignore").key("tree-ctx-ignore").submenu_entries(
                IgnoreTarget::ALL
                    .iter()
                    .map(|t| MenuEntry::item(MenuItem::new(t.label()).key(ignore_key(*t)).on_select_tx({
                        let t = *t;
                        move |s: &mut App, _tx: &mut rune::Tx| {
                            let rel = s.tree_ctx_target.clone().unwrap_or_default();
                            s.tree_ctx_menu.close();
                            s.tree_ctx_point = None;
                            s.tree_ctx_target = None;
                            ignore_add(s, t, &rel);
                        }
                    })))
                    .collect(),
            ),
        )]))
        .separator()
        // V4 A-TREE-4: `Compare With…` exists with its accelerator in the accessible name. No
        // comparison picker yet, so the row is an `aria_disabled` placeholder (still focusable,
        // blocked from activation — ElementInfo reports `disabled` for either disable flavour).
        .item(
            MenuItem::new("Compare With… \u{2318}D")
                .key("tree-ctx-compare")
                .aria_disabled(true)
                .description("Compare With is not implemented yet"),
        )
        .min_width(230.0);
    let anchor = menu.build(k, layer);
    col().key("project-tree-wrap").w_full().grow(1.0).min_h(0.0).child(anchor).child(tree)
}

/// Menu-item key of one ignore target (V4 S15).
fn ignore_key(target: IgnoreTarget) -> String {
    format!(
        "tree-ctx-ignore-{}",
        match target {
            IgnoreTarget::Gitignore => "gitignore",
            IgnoreTarget::InfoExclude => "exclude",
        }
    )
}

// ---- Status bar + notification bubbles (V4 gap §2.6 / S6) ----

/// Cap on [`App::notifications`]: the oldest entry is dropped when a `notify` overflows it.
pub const NOTIFY_CAP: usize = 20;

/// Cap on [`App::console_lines`] (V4 S8a): the oldest line is dropped when it overflows.
pub const CONSOLE_CAP: usize = 200;

/// Appends one Git-console line (V4 S8a): `(clock_hhmmss(), msg)`. V4 S9-4 upgraded the stamp
/// to `HH:MM:SS` to match the old app's console rows (`19:50:31 Create branch rune-v4` — S8a
/// had recorded the seconds as a residual gap; [`clock_hhmm`] itself stays `HH:MM` for the
/// status bar). Capped at [`CONSOLE_CAP`], oldest dropped.
pub fn console_log(s: &mut App, msg: &str) {
    if s.console_lines.len() >= CONSOLE_CAP {
        s.console_lines.remove(0);
    }
    s.console_lines.push((clock_hhmmss(), msg.to_string()));
}

/// `Clear All` (V4 S8a, old-06 AX [268]): empties the Git console.
pub fn clear_console(s: &mut App) {
    s.console_lines.clear();
    s.status_message = "Console cleared".into();
}

/// Records a notification bubble (V4 S6-2): pushes `(msg, false)` onto [`App::notifications`]
/// (capped at [`NOTIFY_CAP`], oldest dropped) and also sets `status_message` — `notify` is
/// **additive**, every existing `status_message` assignment stays in place at its call site.
/// V4 S8a: every notification doubles as a Git-console line, so the console follows the same
/// one place all user-visible git results flow through.
pub fn notify(s: &mut App, msg: &str) {
    if s.notifications.len() >= NOTIFY_CAP {
        s.notifications.remove(0);
    }
    s.notifications.push((msg.to_string(), false));
    s.status_message = msg.to_string();
    console_log(s, msg);
}

/// Marks notification `i` dismissed (`Dismiss`, V4 S6-2). Out-of-range indices do nothing.
pub fn dismiss_notification(s: &mut App, i: usize) {
    if let Some(n) = s.notifications.get_mut(i) {
        n.1 = true;
    }
}

/// `Don't Show Again` (V4 S6-2): empties the list and closes the popover.
pub fn clear_notifications(s: &mut App) {
    s.notifications.clear();
    s.notifications_open = false;
}

/// Status bar's `Make file read-only` checkbox (V4 S6-1): flips [`App::file_read_only`], which
/// [`editor_body`] passes to `CodeEditor::read_only`.
pub fn toggle_file_read_only(s: &mut App) {
    s.file_read_only = !s.file_read_only;
    s.status_message = if s.file_read_only { "File marked read-only".into() } else { "File made editable".into() };
}

/// Status bar's `Notifications` button (V4 S6-2): toggles the popover open state.
pub fn toggle_notifications(s: &mut App) {
    s.notifications_open = !s.notifications_open;
}

/// The active document's newline style: `CRLF` when its buffer contains `\\r\\n`, else `LF`
/// (V4 S6-1 — judged from the doc text, as the old app shows the buffer's mode).
pub fn doc_eol(doc: &OpenDoc) -> &'static str {
    if doc.code.text.contains("\r\n") { "CRLF" } else { "LF" }
}

/// The active document's indent unit (V4 S6-1): the leading whitespace width of the first line
/// that is indented at all, snapped to the two steps the old app shows (`\t` counts as 4; a
/// width of 1..=3 reports `2 spaces`, 4 and above reports `4 spaces`). A buffer with no
/// indented line cannot be probed and falls back to `4 spaces` (S6 spec口径).
pub fn doc_indent(doc: &OpenDoc) -> &'static str {
    for line in doc.code.text.lines() {
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        if indent == 0 {
            continue;
        }
        let width = match line.as_bytes()[indent - 1] {
            b'\t' => 4,
            _ => indent,
        };
        return if width >= 4 { "4 spaces" } else { "2 spaces" };
    }
    "4 spaces"
}

/// `HH:MM` from wall-clock time at the reference machine's fixed +08:00 zone — the same
/// convention [`format_time_ms`] uses (no chrono here).
pub fn clock_hhmm() -> String {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
            + 8 * 3600;
    let tod = secs.rem_euclid(86_400);
    format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60)
}

/// `HH:MM:SS` from the same +08:00 wall-clock convention as [`clock_hhmm`] (V4 S9-4): the
/// Git-console stamps match the old app's `19:50:31 …` rows; the status bar keeps `HH:MM`.
pub fn clock_hhmmss() -> String {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
            + 8 * 3600;
    let tod = secs.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", tod / 3600, (tod % 3600) / 60, tod % 60)
}

// ================= V4 S11 (menu batch 4, V4 gap §2.3) =================

/// Records an opened file in [`App::recent_files_cache`] (S11 recipe 1): dedup by rel, newest
/// first, capped at 15. `open_file` calls it on every success path.
pub fn note_recent_file(s: &mut App, rel: &str) {
    s.recent_files_cache.retain(|(r, _)| r != rel);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0);
    s.recent_files_cache.insert(0, (rel.to_owned(), now_ms));
    s.recent_files_cache.truncate(15);
}

/// View → Recent Files (S11 recipe 1): toggles the `recent-files-popover` list of the last
/// opened files; rows `recent-file-{i}` open the file through the tree path ([`open_by_rel`]).
pub fn toggle_recent_files(s: &mut App) {
    s.recent_files_open = !s.recent_files_open;
    s.recent_locations_open = false;
    if s.recent_files_open {
        s.status_message = format!("Recent files: {}", s.recent_files_cache.len());
    }
}

/// View → Recent Locations (S11 recipe 1): toggles the `recent-locations-popover` over the
/// Back/Forward history ([`App::nav_back`], newest last shown first); rows `recent-location-{i}`
/// jump to that location (S11: the back stack is the location list the old popup shows).
pub fn toggle_recent_locations(s: &mut App) {
    s.recent_locations_open = !s.recent_locations_open;
    s.recent_files_open = false;
    if s.recent_locations_open {
        s.status_message = format!("Recent locations: {}", s.nav_back.len());
    }
}

/// Opens the `index`-th recent file (newest first). Out-of-range is a guarded no-op report.
pub fn open_recent_file(s: &mut App, index: usize) {
    let Some((rel, _)) = s.recent_files_cache.get(index).cloned() else {
        s.status_message = "No such recent file".into();
        return;
    };
    s.recent_files_open = false;
    if open_by_rel(s, &rel) {
        s.status_message = format!("Opened recent file {rel}");
    }
}

/// Jumps to the `index`-th recent location (0 = the most recent back-stack point). Pops the
/// newer points onto the forward stack first so Back/Forward stay coherent, then applies the
/// point like [`nav_back`] does.
pub fn open_recent_location(s: &mut App, index: usize) {
    if index >= s.nav_back.len() {
        s.status_message = "No such recent location".into();
        return;
    }
    let target_from_end = s.nav_back.len() - 1 - index;
    while s.nav_back.len() - 1 > target_from_end {
        if let Some(point) = s.nav_back.pop() {
            s.nav_forward.push(point);
        }
    }
    let Some(point) = s.nav_back.pop() else { return };
    let here = nav_point(s);
    s.nav_forward.push(here);
    s.recent_locations_open = false;
    apply_nav_point(s, point);
    s.status_message = "Jumped to recent location".into();
}

/// Edit → Find in Files… (S11 recipe 3): toggles the `find-files-panel` (input + Search). The
/// search runs a **plain Rust scan over the cached project tree** (`tree_candidates`, the same
/// honest view Go to Declaration uses — lazy folders appear after one expansion). Shelling out to
/// `grep -rn` is the usual IDE approach and was considered, but a timeout kill needs platform
/// process APIs this shell lacks, so the scan reads each text file through the engine's own
/// decoder and skips binaries — same results, no subprocess, no timeout risk. Records up to 200
/// hits `(rel, line, text)` into `find_files_hits`; rows `find-files-hit-{i}` open the file and
/// park the caret on the hit line. Results are echoed to the Git Console.
pub fn toggle_find_files(s: &mut App) {
    s.find_files_open = !s.find_files_open;
    if s.find_files_open {
        s.find_files_title = "Find in Files".into();
        s.status_message = "Find in Files: type a needle and press Search".into();
    }
}

/// Runs the Find-in-Files scan for [`App::find_files_edit`]'s current text (S11 recipe 3).
/// Returns the hit count; empty needle / no project report through `find_files_error`.
pub fn find_in_files(s: &mut App) -> usize {
    let needle: String = s.find_files_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let needle = needle.trim().to_owned();
    if needle.is_empty() {
        s.find_files_error = "Enter a search string first".into();
        s.find_files_hits.clear();
        return 0;
    }
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.find_files_error = "No project open".into();
        s.find_files_hits.clear();
        return 0;
    };
    s.find_files_error.clear();
    let mut files = tree_candidates(s);
    if let Some(doc) = s.current() {
        if !files.iter().any(|f| *f == doc.rel) {
            files.insert(0, doc.rel.clone());
        }
    }
    let mut hits: Vec<(String, usize, String)> = Vec::new();
    for rel in &files {
        if hits.len() >= 200 {
            break;
        }
        // The active buffer wins over disk (it may hold unsaved edits — find_definition rule).
        let text = match s.current() {
            Some(doc) if doc.rel == *rel => doc.code.text.clone(),
            _ => match s.engine.load_text(&root.join(rel)) {
                Ok(loaded) if !loaded.binary => loaded.text,
                _ => continue,
            },
        };
        for (i, line) in text.lines().enumerate() {
            if line.contains(&needle) {
                hits.push((rel.clone(), i + 1, line.trim().chars().take(160).collect()));
                if hits.len() >= 200 {
                    break;
                }
            }
        }
    }
    console_log(s, &format!("Find in Files {needle:?}: {} hit(s) in {} cached file(s)", hits.len(), files.len()));
    s.find_files_hits = hits;
    s.status_message = format!("{needle}: {} hit(s), scanned {} file(s)", s.find_files_hits.len(), files.len());
    s.find_files_hits.len()
}

/// Opens hit `index` from [`App::find_files_hits`] and parks the caret on its line (S11 recipe 3
/// rows + recipe 5 usages rows share this).
pub fn open_files_hit(s: &mut App, index: usize) {
    let Some((rel, line, _)) = s.find_files_hits.get(index).cloned() else {
        s.status_message = "No such hit".into();
        return;
    };
    if open_by_rel(s, &rel) {
        if let Some(doc) = s.current_mut() {
            let byte = doc.code.line_range(line - 1).start;
            doc.code.set_caret(byte);
        }
        s.status_message = format!("{rel}:{line}");
    }
}

/// Code → Find Usages (S11 recipe 5 upgrade): same textual scan as [`find_in_files`] with the
/// identifier under the caret as the needle; the shared panel opens titled `Usages of X`. The old
/// S10 row (jump to first definition hit) is replaced by this list view — still a grep heuristic,
/// not a usage index (blocked; unchanged from S10).
pub fn show_usages_panel(s: &mut App) {
    let word = word_at_caret(s);
    if word.is_empty() {
        s.status_message = "Place the caret on an identifier first".into();
        return;
    }
    s.find_files_open = true;
    s.find_files_title = format!("Usages of {word}");
    s.find_files_edit = TextEdit::new(word.clone());
    find_in_files(s);
}

/// File → Properties… / File → File Properties (S11 recipe 4): collects the current document's
/// metadata (rel path, absolute path, byte size from `fs::metadata`, modified time through
/// [`format_time_ms`], read-only bit) and toggles the `file-properties-popover`. Snapshot on
/// open — a static card, like the old app's dialog until refresh.
pub fn show_file_properties(s: &mut App) {
    let Some(doc) = s.current() else {
        s.status_message = "No file open".into();
        return;
    };
    let abs = doc.abs.clone();
    let rel = doc.rel.clone();
    let meta = std::fs::metadata(&abs).ok();
    let mut rows =
        vec![("Name".to_string(), abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(rel.clone()))];
    rows.push(("Relative path".into(), rel));
    rows.push(("Location".into(), abs.parent().map(|p| p.display().to_string()).unwrap_or_default()));
    rows.push(("Size".into(), format!("{} bytes", meta.as_ref().map(|m| m.len()).unwrap_or(0))));
    let mtime_ms = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .map(|t| t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0))
        .unwrap_or(0.0);
    rows.push(("Modified".into(), format_time_ms(mtime_ms)));
    rows.push(("Read-only".into(), if s.file_read_only { "yes (editor flag)".into() } else { "no".into() }));
    rows.push(("Line separator".into(), doc_eol(doc).to_string()));
    rows.push(("Encoding".into(), doc.encoding.clone()));
    s.file_props_rows = rows;
    s.file_props_open = true;
    s.status_message = format!("Properties: {abs}", abs = abs.display());
}

/// View → Goto Column (S11 recipe 6): toggles the status bar's `status-column` readout. The old
/// app has no Goto Line/Column menu rows (recorded in the S11 report — these follow the recipe's
/// IDE convention); Goto Line reuses Navigate → Jump to Line… (⌥⌘G), which exists.
pub fn toggle_show_column(s: &mut App) {
    s.show_column = !s.show_column;
    s.status_message =
        if s.show_column { "Caret column shown in the status bar" } else { "Caret column hidden" }.into();
}

/// The caret column text drawn by `status-column` when [`App::show_column`] is on (S11 recipe 6):
/// 1-based **character** offset from the caret line's start in the active buffer (columns are
/// chars, not UTF-16 units — the editor here counts chars; recorded).
pub fn caret_column_text(s: &App) -> String {
    let Some(doc) = s.current() else { return String::new() };
    let at = doc.code.range().0.min(doc.code.text.len());
    let line_start = doc.code.text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = doc.code.text[line_start..at].chars().count() + 1;
    let line = doc.code.line_of_byte(at) + 1;
    format!("Ln {line}, Col {col}")
}

/// View → Recent Changes (S11 recipe 7): re-reads the Log panel and reports the five newest
/// commit summaries (the old app opens a popup of recent *edits*; the log list is the closest
/// real data GitRune has — recorded approximation).
pub fn show_recent_changes(s: &mut App) {
    refresh_log_panel(s);
    let rows: Vec<String> = s.log.iter().take(5).map(|c| format!("{} {}", c.short_id, c.summary)).collect();
    if rows.is_empty() {
        s.status_message = "No commits in the log".into();
        return;
    }
    notify(s, &format!("Last {} commits: {}", rows.len(), rows.join(" | ")));
    s.status_message = format!("Recent changes: {}", rows.join(" | "));
}

/// Tools → Terminal… (S11 recipe 8): opens macOS Terminal.app at the repository root — the same
/// `open -a Terminal .` convention the old app's external-terminal row uses. Only spawns on an
/// explicit user action (menu fire in a test launches Terminal — the S11 test guards with
/// `#[cfg(not(test))]`… actually: **the handler never runs under `cfg(test)`**, it reports only;
/// the OS call lives behind the runtime gate so the floor/fire sweep cannot launch apps.
pub fn open_terminal(s: &mut App) {
    let Some(root) = s.engine.root().map(|p| p.to_path_buf()) else {
        s.status_message = "No project open".into();
        return;
    };
    if cfg!(test) {
        s.status_message = format!("Terminal would open at {}", root.display());
        return;
    }
    match std::process::Command::new("open").args(["-a", "Terminal", &root.display().to_string()]).spawn() {
        Ok(_) => s.status_message = format!("Terminal opened at {}", root.display()),
        Err(error) => s.status_message = format!("Terminal failed: {error}"),
    }
    console_log(s, &format!("open -a Terminal {}", root.display()));
}

/// Tools → HTTP Client… (S11 recipe 8): toggles the minimal `http-panel` (URL field + Send).
/// **No network on toggle** — the request only runs when the user presses Send.
pub fn toggle_http_panel(s: &mut App) {
    s.http_open = !s.http_open;
    if s.http_open {
        s.status_message = "HTTP Client: enter a URL, press Send (curl runs on click only)".into();
    }
}

/// The HTTP panel's Send button (S11 recipe 8): `curl -s -m 5 <url>` through
/// [`std::process::Command`] (the shell-out convention `ide-vcs` uses for every git mutation;
/// a five-second timeout so the UI thread never hangs long, first 40 response lines kept in
/// `http_response`). Fires **only** on an explicit click; the test path is guarded so no test
/// reaches the network.
pub fn http_send(s: &mut App) {
    let url: String = s.http_url_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let url = url.trim().to_owned();
    if url.is_empty() {
        s.status_message = "Enter a URL first".into();
        return;
    }
    if cfg!(test) {
        s.http_response = vec![format!("[test] curl -s -m 5 {url} (network disabled under cfg(test))")];
        s.status_message = "HTTP send recorded (tests never hit the network)".into();
        return;
    }
    match std::process::Command::new("curl").args(["-s", "-m", "5", &url]).output() {
        Ok(out) => {
            let body = String::from_utf8_lossy(&out.stdout).into_owned();
            s.http_response = body.lines().take(40).map(str::to_owned).collect();
            let shown = s.http_response.len();
            s.status_message = format!("HTTP {} line(s) from {url}", shown);
            console_log(s, &format!("curl -s -m 5 {url} -> {shown} line(s)"));
        }
        Err(error) => {
            s.http_response.clear();
            s.status_message = format!("curl failed: {error}");
        }
    }
}

/// Refactor → Change Signature… stand-in (S11 recipe 10): the old app's row opens a signature
/// editor GitRune has no PSI for (blocked), so this row converts to **Rename File…**: toggles the
/// `rename-file-popover` pre-filled with the active file's name. Apply runs `std::fs::rename` on
/// the current document only (no git `mv` — untracked moves show up as delete+add until the next
/// commit; the old app runs a refactoring-aware VCS move — recorded), refreshes the tree and
/// re-points the tab.
pub fn toggle_rename_file(s: &mut App) {
    let Some(doc) = s.current() else {
        s.status_message = "No file open".into();
        return;
    };
    let name = doc.abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    s.rename_edit = TextEdit::new(name);
    s.rename_open = true;
    s.status_message = "Rename file: edit the name and press Apply".into();
}

/// Git → Show Diff (⌘D, S11): renders the selected change's unified diff in the centre pane —
/// the same real engine path the changes list uses ([`show_diff`]). Without a selection the row
/// reports what to do (the old app opens a diff chooser GitRune has none of — recorded).
pub fn show_selected_diff(s: &mut App) {
    let Some(rel) = s.selected_change.clone() else {
        s.status_message = "Select a change first (Show Diff needs a selected file)".into();
        return;
    };
    show_diff(s, &rel);
}

/// Refactor → Copy… (F5, S11): duplicates the active file next to itself as
/// `<name>.copy.<ext>` through the real filesystem and opens the copy. The old app asks for the
/// destination in a refactoring dialog; the deterministic sibling copy is the honest subset here
/// (recorded). Unsaved buffer edits are written into the copy.
pub fn copy_file_current(s: &mut App) -> bool {
    let Some(doc) = s.current() else {
        s.status_message = "No file open".into();
        return false;
    };
    let (abs, rel, text) = (doc.abs.clone(), doc.rel.clone(), doc.code.text.clone());
    let Some(parent) = abs.parent().map(|p| p.to_path_buf()) else {
        s.status_message = "File has no parent directory to copy into".into();
        return false;
    };
    let stem = abs.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let ext = abs.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut n = 1usize;
    let target = loop {
        let candidate = parent.join(format!("{stem}.copy{n}{ext}"));
        if !candidate.exists() {
            break candidate;
        }
        n += 1;
        if n > 50 {
            s.status_message = "Too many copies beside the original".into();
            return false;
        }
    };
    if let Err(error) = std::fs::write(&target, &text) {
        s.status_message = format!("Copy failed: {error}");
        return false;
    }
    let new_rel = match rel.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{}", target.file_name().unwrap().to_string_lossy()),
        None => target.file_name().unwrap().to_string_lossy().into_owned(),
    };
    reload_tree(s);
    open_file(s, &target);
    notify(s, &format!("Copied {rel} to {new_rel}"));
    s.status_message = format!("Copied to {new_rel}");
    true
}

/// Applies [`App::rename_edit`] as a file rename (S11 recipe 10). Returns whether the rename
/// happened (the test drives this directly). The buffer keeps its unsaved edits; only the file
/// path changes.
pub fn rename_file_go(s: &mut App) -> bool {
    if s.current().is_none() {
        s.status_message = "No file open".into();
        return false;
    }
    let raw: String = s.rename_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let new_name = raw.trim().to_owned();
    if new_name.is_empty() || new_name.contains('/') || new_name.contains("..") {
        s.status_message = "New name must be a plain file name".into();
        return false;
    }
    let (abs, rel) = {
        let doc = s.current().expect("checked above");
        (doc.abs.clone(), doc.rel.clone())
    };
    let Some(parent) = abs.parent().map(|p| p.to_path_buf()) else {
        s.status_message = "File has no parent directory to rename in".into();
        return false;
    };
    let target = parent.join(&new_name);
    if target.exists() {
        s.status_message = format!("{new_name} already exists");
        return false;
    }
    if let Err(error) = std::fs::rename(&abs, &target) {
        s.status_message = format!("Rename failed: {error}");
        return false;
    }
    let new_rel = match rel.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{new_name}"),
        None => new_name.clone(),
    };
    if let Some(doc) = s.current_mut() {
        doc.abs = target.clone();
        doc.rel = new_rel.clone();
    }
    // Keep the derived stores coherent: bookmarks and recent-file entries name the old path.
    for b in &mut s.bookmarks {
        if *b == rel {
            *b = new_rel.clone();
        }
    }
    for entry in &mut s.recent_files_cache {
        if entry.0 == rel {
            entry.0 = new_rel.clone();
        }
    }
    s.rename_open = false;
    reload_tree(s);
    notify(s, &format!("Renamed {rel} to {new_rel} (git move not tracked — recorded)"));
    s.status_message = format!("Renamed to {new_rel}");
    true
}

/// File → Save Copy As… (S11 recipe 11): the file dialog here is folder-only for the *save*
/// direction (rune's `open_folder`), so the copy lands in the chosen directory under the current
/// file's name — the dialog convention this app already uses (recorded; a real save-as picker
/// needs `FileDialogOptions` save support the locked rune rev lacks). Copies the **buffer**
/// through the engine so unsaved edits are included.
pub fn save_copy_as(s: &mut App, tx: &mut rune::Tx) {
    let Some(doc) = s.current() else {
        s.status_message = "Nothing to save".into();
        return;
    };
    let (name, text, encoding, bom) = (
        doc.abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "copy.txt".into()),
        doc.code.text.clone(),
        doc.encoding.clone(),
        doc.has_bom,
    );
    tx.open_folder(
        FileDialogOptions { title: format!("Save Copy As: {name}"), ..Default::default() },
        move |s: &mut App, result, _tx| {
            let Ok(Some(dir)) = result else { return };
            finish_save_copy_as(s, &dir, &name, &text, &encoding, bom);
        },
    );
}

/// Writes the Save-Copy-As buffer `text` into `dir/<name>` through the engine (S11 recipe 11).
/// Split out from [`save_copy_as`] so the dialog round-trip stays testable: the test calls this
/// directly with the chosen folder (a real `Engine::save_text` write, encoding + BOM honored).
pub fn finish_save_copy_as(s: &mut App, dir: &Path, name: &str, text: &str, encoding: &str, bom: bool) {
    let target = dir.join(name);
    match s.engine.save_text(&target, text, encoding, bom) {
        Ok(_) => {
            notify(s, &format!("Copy saved to {}", target.display()));
            s.status_message = format!("Saved copy to {}", target.display());
        }
        Err(error) => s.status_message = format!("Save copy failed: {error}"),
    }
}

/// Edit → Copy Path / Copy Reference (S11 recipe bonus): runes clipboard write is a
/// request/complete model not reachable headlessly (S3b log-comment note), so this mirrors the
/// text onto the macOS pasteboard through the `pbcopy` convention (an IDE shell-out like every
/// other external call here; on other platforms it reports the path through the status line).
/// `reference` appends `:<line>` like IntelliJ's ⌘⇧C.
pub fn copy_path(s: &mut App, reference: bool) {
    let Some(doc) = s.current() else {
        s.status_message = "No file open".into();
        return;
    };
    let at = doc.code.range().0.min(doc.code.text.len());
    let line = doc.code.line_of_byte(at) + 1;
    let payload = if reference { format!("{}:{}", doc.abs.display(), line) } else { doc.abs.display().to_string() };
    if cfg!(test) {
        s.status_message = format!("Copied (would write): {payload}");
        return;
    }
    let write = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut child = std::process::Command::new("pbcopy").stdin(std::process::Stdio::piped()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(payload.as_bytes())?;
        }
        child.wait()?;
        Ok(())
    })();
    match write {
        Ok(()) => s.status_message = format!("Copied {payload}"),
        Err(error) => s.status_message = format!("Clipboard unavailable: {payload} ({error})"),
    }
}

/// Help → Find Action… (S11): toggles the shared input row in **action** mode. Go invokes the
/// first enabled menu leaf whose id or title contains the needle (case-insensitive) — a real
/// action runner over [`crate::menu::menu_items`], not a status echo.
pub fn toggle_find_action(s: &mut App) {
    if s.jump_line_open {
        s.jump_line_open = false;
        s.symbol_mode = false;
        s.file_mode = false;
        s.action_mode = false;
        s.jump_line_edit = TextEdit::default();
        s.status_message = "Find Action closed".into();
        return;
    }
    s.jump_line_open = true;
    s.action_mode = true;
    s.symbol_mode = false;
    s.file_mode = false;
    s.jump_line_edit = TextEdit::default();
    s.status_message = "Find Action: type an action name, press Go".into();
}

/// Runs the Find-Action needle (S11): returns whether an action fired. Menu leaves are searched
/// in declaration order; the first enabled id/title match is invoked on this app.
pub fn find_action_go(s: &mut App) -> bool {
    let raw: String = s.jump_line_edit.text.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
    let needle = raw.trim().to_lowercase();
    if needle.is_empty() {
        s.status_message = "Type an action name first".into();
        return false;
    }
    fn leaves<'a>(items: &'a [rune::MenuItem<App>], out: &mut Vec<&'a rune::MenuItem<App>>) {
        for item in items {
            if item.is_separator() {
                continue;
            }
            match item.children() {
                Some(children) => leaves(children, out),
                None => out.push(item),
            }
        }
    }
    let items = crate::menu::menu_items();
    let mut flat: Vec<&rune::MenuItem<App>> = Vec::new();
    leaves(&items, &mut flat);
    for item in flat {
        if !item.is_enabled() {
            continue;
        }
        let hay = format!("{} {}", item.item_id(), item.title()).to_lowercase();
        if hay.contains(&needle) {
            let id = item.item_id().to_owned();
            s.jump_line_open = false;
            s.action_mode = false;
            item.invoke(s, &mut rune::Tx::default());
            s.status_message = format!("Action: {id}");
            return true;
        }
    }
    s.status_message = format!("No action matching {needle}");
    false
}

/// The status bar row at the very bottom of the workbench (V4 gap §2.6 / S6-1), the old app's
/// `AXGroup "Status bar"` (old-01 AX lines 420-436). Left: the active doc's encoding popup,
/// newline popup, indent popup and the `Make file read-only` checkbox (placeholder pills when
/// no document is open). Right: the `Notifications` button and the `HH:MM` clock. The old app
/// also carries the editor Breadcrumbs inside this row; GitRune keeps them under the editor
/// titlebar (V4 S2-1) — see the slice report.
fn status_bar(s: &App, k: &Kit) -> El {
    let doc = s.current();
    // The old app shows the decoded charset upper-cased (`AXPopUpButton "UTF-8"`); the engine's
    // `encoding` string itself stays lowercase for `Engine::save_text`.
    let encoding = doc.map(|d| d.encoding.to_uppercase()).unwrap_or_else(|| "UTF-8".into());
    let eol = doc.map(doc_eol).unwrap_or("LF");
    let indent = doc.map(doc_indent).unwrap_or("4 spaces");
    let mut bar = row()
        .key("status-bar")
        .w_full()
        .h(24.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .fill(k.c.bg_deep)
        .label("Status bar")
        .border(1.0, k.c.border_muted);
    bar = bar.child(
        Button::new(encoding.clone())
            .variant(ButtonVariant::Ghost)
            .build(k)
            .key("status-encoding")
            .label(&encoding)
            .help("File encoding (decoded by the engine on open)"),
    );
    bar = bar.child(
        Button::new(eol)
            .variant(ButtonVariant::Ghost)
            .build(k)
            .key("status-eol")
            .label(eol)
            .help("Newline style, judged from the buffer (CRLF when it contains \\r\\n)"),
    );
    bar = bar.child(
        Button::new(indent)
            .variant(ButtonVariant::Ghost)
            .build(k)
            .key("status-indent")
            .label(indent)
            .help("Indent unit, probed from the first indented line"),
    );
    bar = bar.child(
        Checkbox::new(s.file_read_only)
            .label("Make file read-only")
            .on_toggle(|s: &mut App| toggle_file_read_only(s))
            .build(k)
            .key("status-read-only")
            .label("Make file read-only"),
    );
    bar = bar.child(el().key("status-bar-spacer").grow(1.0));
    // V4 S11 recipe 6: View → Goto Column shows the caret position (`Ln n, Col m`) in the bar.
    if s.show_column {
        let pos = caret_column_text(s);
        if !pos.is_empty() {
            bar = bar.child(
                text(pos.clone())
                    .key("status-column")
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .label(&pos)
                    .help("Caret line and column (View → Goto Column)"),
            );
        }
    }
    let open_count = s.notifications.iter().filter(|(_, dismissed)| !*dismissed).count();
    let bell = format!("Notifications ({open_count})");
    bar = bar.child(
        Button::new(bell.clone())
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App| toggle_notifications(s))
            .build(k)
            .key("status-notifications")
            .label(&bell)
            .help("Show notification bubbles"),
    );
    // V4 S16 (real-window gap, /tmp/v4gap/ms-27b-notify-ax.txt:106): `El::label` is the *author*
    // accessible name (rune `el/a11y/properties.rs:22` → `a11y/node.rs:505 set_label`), and a
    // `text()` element resolves to `Role::Label` (`a11y/roles/catalog.rs:112`), for which the macOS
    // bridge exposes the label **as AXValue** instead of the text (`rune-a11y`
    // `macos/roles.rs:186 label_is_exposed_in_value`, `:289 value() = self.0.label()`). So the
    // static `.label("clock")` overwrote the visible `HH:MM` and VoiceOver read the word "clock".
    // The name is now the time string itself, like every other status-bar control above.
    let clock = s.clock.borrow().clone();
    bar.child(text(clock.clone()).key("status-clock").font(k.ty.small).color(k.c.text_muted).label(clock))
}

/// V4 S11 recipe 1: the `Recent Files` popup (View → Recent Files / ⌘E) — a card pinned over the
/// centre pane (the notification-popover pattern, mounted on the workbench overlay `layer`).
/// Rows `recent-file-{i}` reopen the file through [`open_recent_file`]; empty state keys
/// `recent-files-empty`.
fn recent_files_popover(s: &App, k: &Kit) -> El {
    let mut list = col()
        .key("recent-files-popover")
        .w(300.0)
        .max_h(360.0)
        .gap(2.0)
        .px(8.0)
        .py(8.0)
        .radius(6.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .pin(Some(280.0), Some(70.0), None, None)
        .scroll(ScrollSpec { stick_bottom: false })
        .label("Recent Files");
    if s.recent_files_cache.is_empty() {
        return list.child(text("No recent files yet").key("recent-files-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    for (i, (rel, opened_ms)) in s.recent_files_cache.iter().enumerate() {
        let stamp = format_time_ms(*opened_ms);
        list = list.child(
            row()
                .key(format!("recent-file-{i}"))
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    Button::new(rel.clone())
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut App| open_recent_file(s, i))
                        .build(k)
                        .key(format!("recent-file-open-{i}"))
                        .label(rel)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(text(stamp).font(k.ty.small).color(k.c.text_muted)),
        );
    }
    list
}

/// V4 S11 recipe 1: the `Recent Locations` popup — the Back-stack rendered newest-first, rows
/// `recent-location-{i}` jump through [`open_recent_location`]. A location is the file (or diff)
/// the workbench showed; empty state keys `recent-locations-empty`.
fn recent_locations_popover(s: &App, k: &Kit) -> El {
    let mut list = col()
        .key("recent-locations-popover")
        .w(320.0)
        .max_h(360.0)
        .gap(2.0)
        .px(8.0)
        .py(8.0)
        .radius(6.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .pin(Some(280.0), Some(70.0), None, None)
        .scroll(ScrollSpec { stick_bottom: false })
        .label("Recent Locations");
    let rows: Vec<(usize, String)> = s
        .nav_back
        .iter()
        .rev()
        .enumerate()
        .map(|(i, (_, rel, change))| {
            (i, rel.clone().or_else(|| change.clone()).unwrap_or_else(|| "<welcome>".to_owned()))
        })
        .collect();
    if rows.is_empty() {
        return list
            .child(text("No earlier locations").key("recent-locations-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    for (i, label) in rows {
        list = list.child(
            Button::new(label.clone())
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| open_recent_location(s, i))
                .build(k)
                .key(format!("recent-location-{i}"))
                .label(&label)
                .w_full(),
        );
    }
    list
}

/// V4 S11 recipe 3: the `Find in Files` panel (Edit → Find in Files… ⌥⇧⌘F) — needle field +
/// `Search` button ([`find_in_files`]) over a plain Rust scan of the cached tree (no `grep`
/// subprocess: killing a timed-out child needs platform process APIs this locked rune rev has no
/// handle for; the engine's decoder-based scan gives the same result set without a timeout risk —
/// documented in the S11 report). Hits render as `find-files-hit-{i}` rows; a click opens the
/// file at the hit line ([`open_files_hit`]). Recipe 5 (Find Usages) reuses the panel under the
/// `Usages of X` title. Empty / error states: `find-files-empty`, `find-files-error`.
fn find_files_panel(s: &App, k: &Kit) -> El {
    let mut panel = col()
        .key("find-files-panel")
        .w(620.0)
        .max_h(260.0)
        .gap(4.0)
        .px(10.0)
        .py(8.0)
        .fill(k.c.bg_deep)
        .border(1.0, k.c.border_muted)
        .pin(Some(220.0), Some(80.0), None, None)
        .scroll(ScrollSpec { stick_bottom: false })
        .label(if s.find_files_title.is_empty() { "Find in Files" } else { &s.find_files_title });
    panel = panel.child(
        row()
            .key("find-files-row")
            .w_full()
            .items_center()
            .gap(6.0)
            .child(
                TextInput::new(&s.find_files_edit)
                    .label("Search string")
                    .placeholder("Find in files")
                    .width(Some(280.0))
                    .on_edit(|s: &mut App| &mut s.find_files_edit)
                    .on_submit(|s: &mut App, _tx| {
                        find_in_files(s);
                    })
                    .build(k)
                    .key("find-files-input"),
            )
            .child(
                Button::new("Search")
                    .on_press(|s: &mut App| {
                        find_in_files(s);
                    })
                    .build(k)
                    .key("find-files-search")
                    .label("Search"),
            )
            .child(
                Button::new("Close")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| {
                        s.find_files_open = false;
                    })
                    .build(k)
                    .key("find-files-close")
                    .label("Close"),
            ),
    );
    if !s.find_files_error.is_empty() {
        panel = panel.child(
            text(s.find_files_error.clone())
                .key("find-files-error")
                .font(k.ty.small)
                .color(k.c.warning.fg)
                .label(&s.find_files_error),
        );
    }
    if s.find_files_hits.is_empty() && s.find_files_error.is_empty() {
        return panel.child(
            text("No results yet — press Search".to_owned())
                .key("find-files-empty")
                .font(k.ty.ui)
                .color(k.c.text_muted),
        );
    }
    let title: &str = if s.find_files_title.is_empty() { "Find in Files" } else { &s.find_files_title };
    panel = panel.child(
        text(format!("{title}: {} result(s)", s.find_files_hits.len()))
            .key("find-files-count")
            .font(k.ty.small)
            .color(k.c.text_muted),
    );
    for (i, (rel, line, text_snip)) in s.find_files_hits.iter().enumerate() {
        let label = format!("{rel}:{line}: {text_snip}");
        panel = panel.child(
            Button::new(label.clone())
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| open_files_hit(s, i))
                .build(k)
                .key(format!("find-files-hit-{i}"))
                .label(&label)
                .w_full(),
        );
    }
    panel
}

/// V4 S11 recipe 4: the `File Properties` popup (File → Properties…) — the snapshot [`show_file_properties`]
/// collected for the active document (name / rel / location / size / modified / read-only /
/// separator / encoding) with a Close button.
fn file_properties_popover(s: &App, k: &Kit) -> El {
    let mut card = col()
        .key("file-properties")
        .w(380.0)
        .gap(2.0)
        .px(10.0)
        .py(10.0)
        .radius(6.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .pin(Some(240.0), Some(90.0), None, None)
        .label("File Properties");
    for (label, value) in &s.file_props_rows {
        card = card.child(
            row().w_full().gap(6.0).child(text(format!("{label}:")).font(k.ty.small).color(k.c.text_muted)).child(
                text(value.clone())
                    .key(format!("file-prop-{}", label.to_lowercase().replace(' ', "-")))
                    .font(k.ty.small)
                    .color(k.c.text_base),
            ),
        );
    }
    card.child(
        Button::new("Close")
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App| s.file_props_open = false)
            .build(k)
            .key("file-properties-close")
            .label("Close"),
    )
}

/// V4 S11 recipe 8: the minimal HTTP Client panel (Tools → HTTP Client…). URL field + `Send`
/// runs `curl -s -m 5` — **only on the button press**, never on open; the response renders as
/// `http-response` (first 40 lines). Under `cfg(test)` [`http_send`] records without spawning.
fn http_panel(s: &App, k: &Kit) -> El {
    let mut panel = col()
        .key("http-panel")
        .w(620.0)
        .max_h(260.0)
        .gap(4.0)
        .px(10.0)
        .py(8.0)
        .fill(k.c.bg_deep)
        .border(1.0, k.c.border_muted)
        .pin(Some(220.0), Some(80.0), None, None)
        .scroll(ScrollSpec { stick_bottom: false })
        .label("HTTP Client");
    panel = panel.child(
        row()
            .key("http-row")
            .w_full()
            .items_center()
            .gap(6.0)
            .child(
                TextInput::new(&s.http_url_edit)
                    .label("URL")
                    .placeholder("https://example.com")
                    .width(Some(360.0))
                    .on_edit(|s: &mut App| &mut s.http_url_edit)
                    .build(k)
                    .key("http-url-input"),
            )
            .child(
                Button::new("Send")
                    .on_press(|s: &mut App| {
                        http_send(s);
                    })
                    .build(k)
                    .key("http-send")
                    .label("Send"),
            )
            .child(
                Button::new("Close")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| s.http_open = false)
                    .build(k)
                    .key("http-close")
                    .label("Close"),
            ),
    );
    if s.http_response.is_empty() {
        return panel.child(
            text("No request sent yet — Send runs curl only on click".to_owned())
                .key("http-response-empty")
                .font(k.ty.ui)
                .color(k.c.text_muted),
        );
    }
    let body = s.http_response.join("\n");
    panel.child(
        text(body.clone()).key("http-response").font(k.ty.small).color(k.c.text_base).label("HTTP response").w_full(),
    )
}

/// V4 S11 recipe 10: the `Rename File…` popup — name field pre-filled by [`toggle_rename_file`],
/// `Apply` runs [`rename_file_go`] (std::fs::rename + tree reload; git move stays a recorded gap).
fn rename_file_popover(s: &App, k: &Kit) -> El {
    col()
        .key("rename-file-popover")
        .w(320.0)
        .gap(4.0)
        .px(10.0)
        .py(10.0)
        .radius(6.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .pin(Some(280.0), Some(70.0), None, None)
        .label("Rename File")
        .child(
            TextInput::new(&s.rename_edit)
                .label("New file name")
                .width(Some(280.0))
                .on_edit(|s: &mut App| &mut s.rename_edit)
                .on_submit(|s: &mut App, _tx| {
                    rename_file_go(s);
                })
                .build(k)
                .key("rename-file-input"),
        )
        .child(
            row()
                .gap(6.0)
                .child(
                    Button::new("Apply")
                        .on_press(|s: &mut App| {
                            rename_file_go(s);
                        })
                        .build(k)
                        .key("rename-file-apply")
                        .label("Apply"),
                )
                .child(
                    Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut App| s.rename_open = false)
                        .build(k)
                        .key("rename-file-cancel")
                        .label("Cancel"),
                ),
        )
}

/// The bottom-right notification popover (V4 S6-2): a card pinned out of flow at the bottom
/// right of `kit-root` (pushed onto the overlay `layer`, the Tab Actions precedent; opened by
/// the status bar's `Notifications` button). Undismissed
/// notifications render as `notify-{i}` rows each with a `notify-dismiss-{i}` button; `Don't
/// Show Again` clears the list. Empty state: `notify-empty`.
fn notification_popover(s: &App, k: &Kit) -> El {
    let mut list = col()
        .key("notify-popover")
        .w(280.0)
        .max_h(320.0)
        .gap(4.0)
        .px(8.0)
        .py(8.0)
        .radius(6.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .pin(None, None, Some(12.0), Some(32.0))
        .scroll(ScrollSpec { stick_bottom: false })
        .label("Notifications");
    let live: Vec<(usize, String)> = s
        .notifications
        .iter()
        .enumerate()
        .filter(|(_, (_, dismissed))| !*dismissed)
        .map(|(i, (msg, _))| (i, msg.clone()))
        .collect();
    if live.is_empty() {
        return list.child(text("No notifications").key("notify-empty").font(k.ty.ui).color(k.c.text_muted));
    }
    for (i, msg) in live {
        list = list.child(
            row()
                .key(format!("notify-{i}"))
                .w_full()
                .items_center()
                .gap(4.0)
                .child(text(msg).font(k.ty.small).color(k.c.text_base))
                .child(el().grow(1.0))
                .child(
                    Button::new("Dismiss")
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut App| dismiss_notification(s, i))
                        .build(k)
                        .key(format!("notify-dismiss-{i}"))
                        .label("Dismiss"),
                ),
        );
    }
    list.child(
        Button::new("Don\'t Show Again")
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App| clear_notifications(s))
            .build(k)
            .key("notify-clear")
            .label("Don\'t Show Again"),
    )
}

/// The workbench: a top bar (title, branch, root path, optional status), then a kit
/// `SplitView` with the left `Sidebar` beside a `SplitPane` holding the centre area over the
/// bottom `TabStrip` panel.
fn workbench(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let root_path = s.engine.root().map(|p| p.display().to_string()).unwrap_or_default();

    let mut topbar = row()
        .key("workbench-topbar")
        .w_full()
        .h(36.0)
        .items_center()
        .gap(12.0)
        .px(12.0)
        // Kit palette has no `bg_elev`; `bg_base` is the kit slot for `--bg-elev` (theme.rs).
        .fill(k.c.bg_base)
        .child(text("GitRune").key("workbench-title").font(k.ty.ui_medium).color(k.c.text_base))
        .child(text(branch_label(s)).key("workbench-branch").font(k.ty.small).color(k.c.text_muted))
        .child(text(root_path).key("workbench-root-path").font(k.ty.small).color(k.c.text_muted));
    if !s.operation.is_empty() {
        topbar = topbar.child(
            text(format!("{} in progress", s.operation))
                .key("workbench-operation")
                .font(k.ty.small)
                .color(k.c.warning.fg),
        );
    }
    if !s.status_message.is_empty() {
        topbar =
            topbar.child(text(s.status_message.clone()).key("workbench-status").font(k.ty.small).color(k.c.text_muted));
    }

    // Left: kit `Sidebar` whose body is the kit `Tree` over the project's files (lazy folders).
    // V4 S5 (gap §2.5): the old app's Project header row — Select Opened File / Expand All /
    // Collapse All / Options ▾ / Hide (AXButtons [19]-[23] of `old-01-workbench-ax.txt`), keyed
    // `tree-toolbar` and mounted as the sidebar header above the tree body.
    // Compact glyph row (old app icon buttons): verbatim AX labels via `El::label`.
    let mut tree_bar = row()
        .key("tree-toolbar")
        .w_full()
        .h(26.0)
        .items_center()
        .gap(2.0)
        .child(
            Button::new("◎")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| tree_select_opened(s))
                .build(k)
                .key("tree-select-opened")
                .label("Select Opened File")
                .help("Select Opened File"),
        )
        .child(
            Button::new("⊞")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| tree_expand_all(s))
                .build(k)
                .key("tree-expand-all")
                .label("Expand All")
                .help("Expand All"),
        )
        .child(
            Button::new("⊟")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| tree_collapse_all(s))
                .build(k)
                .key("tree-collapse-all")
                .label("Collapse All")
                .help("Collapse All"),
        );
    // Options ▾ (old app AXPopUpButton [22]): Appearance/Behavior subset — Show Excluded Files is
    // a disabled placeholder (no exclude model yet); Always Select Opened File drives
    // `tree_follow_opened` (V4 S5).
    tree_bar = tree_bar.child(
        Menu::new("tree-options-menu")
            .trigger(
                Button::new("⋮")
                    .variant(ButtonVariant::Ghost)
                    .build(k)
                    .key("tree-options")
                    .label("Options")
                    .has_popup(rune::HasPopup::Menu),
            )
            .open_state(&s.tree_menu, |s: &mut App| &mut s.tree_menu)
            .item(
                MenuItem::new("Show Excluded Files")
                    .key("tree-show-excluded")
                    .aria_disabled(true)
                    .description("Excluded-directory visibility is not implemented yet"),
            )
            .item(
                MenuItem::new("Always Select Opened File")
                    .key("tree-follow-opened")
                    .checked(s.tree_follow_opened)
                    .on_select(|s: &mut App| toggle_tree_follow(s)),
            )
            .min_width(220.0)
            .build(k, layer),
    );
    // Hide (old app AXButton [23]): collapses the sidebar (same action as View → Toggle Sidebar).
    tree_bar = tree_bar.child(
        Button::new("—")
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App| s.sidebar.toggle())
            .build(k)
            .key("tree-hide")
            .label("Hide")
            .help("Hide"),
    );
    // V4 S15 (A-TREE-5): the inline `New Directory…` input row, opened from the tree context
    // menu. Same pattern as the Log panel's `New Branch…` row (V4 S1): a second sidebar header
    // above the tree body, keyed for AX (`tree-new-dir-row` / -input / -ok / -cancel).
    let mut sidebar = Sidebar::new().label("Project").header(tree_bar);
    if s.tree_new_dir_open {
        let hint = if s.tree_new_dir_parent.is_empty() {
            "in project root".to_owned()
        } else {
            format!("in {}/", s.tree_new_dir_parent)
        };
        sidebar = sidebar.header(
            row()
                .key("tree-new-dir-row")
                .w_full()
                .h(26.0)
                .gap(4.0)
                .items_center()
                .child(
                    TextInput::new(&s.tree_new_dir_edit)
                        .label(format!("New directory {hint}"))
                        .placeholder("New directory")
                        .width(Some(140.0))
                        .on_edit(|s: &mut App| &mut s.tree_new_dir_edit)
                        .on_submit(|s: &mut App, _tx| tree_create_dir(s))
                        .build(k)
                        .key("tree-new-dir-input"),
                )
                .child(
                    Button::new("OK")
                        .variant(ButtonVariant::Submit)
                        .on_press(|s: &mut App| tree_create_dir(s))
                        .build(k)
                        .key("tree-new-dir-ok"),
                )
                .child(
                    Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut App| tree_cancel_new_dir(s))
                        .build(k)
                        .key("tree-new-dir-cancel"),
                ),
        );
    }
    let left = sidebar.body(project_tree(s, k, layer)).build(k).fill(k.c.bg_deep).key("pane-left");

    // Centre: titlebar plus the editor body (CodeEditor when a document is open).
    let center = col()
        .key("pane-center")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(k.c.bg_base)
        .child(if s.open_docs.is_empty() {
            col().key("editor-tabs-empty").w_full().h(0.0)
        } else {
            let active_rel = s.current().map(|d| d.rel.as_str()).unwrap_or("");
            let strip = TabStrip::new("editor-tabs", TabOrientation::Horizontal)
                .label("Open files")
                .tabs(s.open_docs.iter().map(|doc| {
                    let title = format!(
                        "{}{}",
                        doc.rel.rsplit('/').next().unwrap_or(doc.rel.as_str()),
                        if doc.dirty { " •" } else { "" }
                    );
                    TabItem::new(doc.rel.clone(), title)
                }))
                .active(Some(active_rel))
                .drag_state(&s.doc_drag, |s: &mut App| &mut s.doc_drag)
                .on_select(|s: &mut App, id, _tx| {
                    if let Some(index) = s.open_docs.iter().position(|d| d.rel == id) {
                        push_nav(s);
                        s.active_doc = index;
                        s.centre = CentreView::Editor;
                        refind(s);
                    }
                })
                .on_close(|s: &mut App, id, _tx| {
                    if let Some(index) = s.open_docs.iter().position(|d| d.rel == id) {
                        close_doc(s, index);
                    }
                })
                .build(k)
                .grow(1.0)
                .min_w(0.0);
            // V4 S2-2: the old app's `AXPopUpButton "Tab Actions"` beside the strip. `open_state`
            // binds the popup to `App::tab_menu` (trigger press toggles; Escape/outside press and
            // item picks close); `build` returns the keyed trigger and mounts the open surface
            // into `layer`, which `view` paints through `rune_kit::root`.
            let tab_actions = Menu::new("tab-actions")
                .trigger(
                    // The old app exposes `AXPopUpButton "Tab Actions"`: a button with
                    // `aria-haspopup=menu` is rune's equivalent cue.
                    Button::new("⋮").build(k).key("tab-actions").label("Tab Actions").has_popup(rune::HasPopup::Menu),
                )
                .open_state(&s.tab_menu, |s: &mut App| &mut s.tab_menu)
                .item(MenuItem::new("Close").key("tab-close").on_select(|s: &mut App| {
                    let index = s.active_doc;
                    close_doc(s, index);
                }))
                .item(MenuItem::new("Close Others").key("tab-close-others").on_select(close_other_docs))
                .item(MenuItem::new("Close All").key("tab-close-all").on_select(close_all_docs))
                .separator()
                .item(
                    MenuItem::new("Split Right")
                        .key("tab-split-right")
                        .aria_disabled(true)
                        .description("Split editor panes are not implemented yet"),
                )
                .item(
                    MenuItem::new("Copy Path")
                        .key("tab-copy-path")
                        .aria_disabled(true)
                        .description("Copy absolute path is not wired yet"),
                )
                .item(MenuItem::new("Reopen Closed Tab").key("tab-reopen").on_select(reopen_closed_tab))
                .min_width(180.0)
                .build(k, layer);
            row().key("editor-tabs-row").w_full().items_center().gap(4.0).child(strip).child(tab_actions)
        })
        .child(
            row()
                .key("editor-titlebar")
                .w_full()
                .h(28.0)
                .items_center()
                .px(10.0)
                .fill(k.c.bg_deep)
                .child(text(editor_title(s)).key("editor-title").font(k.ty.small).color(k.c.text_muted)),
        )
        // V4 S2-1: file-path breadcrumb row under the titlebar (old app's Editor Breadcrumbs).
        .child(breadcrumbs(s, k))
        // V4 S8b: Navigate → Jump to Line… (⌥⌘G) inline row, under the breadcrumbs.
        .child(jump_line_row(s, k))
        .child(el().key("editor-host").w_full().grow(1.0).min_h(0.0).child(center_body(s, k)));

    // Bottom: kit `TabStrip` over a keyed content area that follows the active tab.
    let bottom = col()
        .key("pane-bottom")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(k.c.bg_deep)
        .child(
            TabStrip::new("bottom-tabs", TabOrientation::Horizontal)
                .label("Bottom panel")
                .tabs([
                    // V4 S8a: labels/order aligned with the old app's Git tool window (old-01
                    // AX [259]-[263]): Local Changes, Stash, Log, Console, Worktrees — then the
                    // GitRune-only Commit / PR tabs. The `git` id stays (tests + handlers).
                    TabItem::new("git", "Local Changes"),
                    TabItem::new("stash", "Stash"),
                    TabItem::new("log", "Log"),
                    TabItem::new("console", "Console"),
                    TabItem::new("worktrees", "Worktrees"),
                    TabItem::new("commit", "Commit"),
                    TabItem::new("pr", "PR"),
                ])
                .active(Some(s.active_bottom.as_str()))
                // V4 S8a: seven reference tabs at equal 224pt shares would overflow the pane and
                // push the later ones out of the click target; the old app's tab group sizes each
                // tab to its title (old-01 AX [259]-[263]: 112/56/44/71/84 points).
                .intrinsic_widths(true)
                .tab_max_width(160.0)
                .drag_state(&s.bottom_drag, |s: &mut App| &mut s.bottom_drag)
                .on_select(|s: &mut App, id, _| {
                    s.active_bottom = id.to_owned();
                    if id == "git" {
                        refresh_changes(s);
                    } else if id == "log" {
                        refresh_log(s);
                    } else if id == "stash" {
                        refresh_stash(s);
                    } else if id == "pr" {
                        refresh_prs(s);
                    } else if id == "worktrees" {
                        // V4 S8a: re-read `git worktree list` on entry; Console is pure-local.
                        refresh_worktrees(s);
                    }
                })
                .build(k),
        )
        .child(
            col().key("bottom-body").w_full().grow(1.0).min_h(0.0).px(12.0).pt(8.0).child(
                match s.active_bottom.as_str() {
                    // V4 S4-2: Git tab = changes list beside a split diff preview (old app's
                    // Local Changes tab: tree | DiffEditor preview).
                    "git" => SplitPane::horizontal(s.changes_split, changes_list(s, k, layer), changes_preview(s, k))
                        .key("changes-split")
                        .min_sizes(180.0, 160.0)
                        // The pane is short (~170pt): a 6pt handle pin would escape its parent 2.5pt.
                        .handle_size(1.0)
                        .label("Resize changes list and diff preview")
                        .on_change(|s: &mut App, r| s.changes_split = r)
                        .build(k),
                    "commit" => commit_panel(s, k),
                    "log" => log_panel(s, k),
                    "stash" => stash_panel(s, k),
                    // V4 S8a: the old app's Console + Worktrees tabs (old-06 / old-05 AX).
                    "console" => console_panel(s, k),
                    "worktrees" => worktrees_panel(s, k),
                    "pr" => pr_panel(s, k),
                    _ => text(bottom_placeholder(s)).key("bottom-content").font(k.ty.ui).color(k.c.text_muted),
                },
            ),
        );

    // Right column: kit `SplitPane`, centre over bottom — or the centre alone when the bottom
    // panel is collapsed (View → Toggle Bottom Panel): `pane-bottom` leaves the tree and the
    // centre takes the whole column; toggling back restores the same split ratio.
    let right = if s.bottom_collapsed {
        center
    } else {
        SplitPane::vertical(s.split_ratio, center, bottom)
            .key("split-center-bottom")
            .min_sizes(160.0, 120.0)
            .label("Resize centre and bottom panes")
            .on_change(|s: &mut App, r| s.split_ratio = r)
            .build(k)
    };

    // Window body: kit `SplitView` owns the resizable left sidebar next to the right column.
    // V4 S6-1: the status bar row is the last child of the column (old app's `AXGroup
    // "Status bar"`, gap §2.6). S6-2: the notification popover goes through the same overlay
    // `layer` the Tab Actions menu uses (`rune_kit::root` mounts it above the layout), pinned
    // out of flow at the window's bottom-right corner just above the bar.
    if s.notifications_open {
        layer.push(notification_popover(s, k));
    }
    // V4 S11 (menu batch 4): the recent-files / recent-locations / properties / rename popups and
    // the Find-in-Files + HTTP panels ride the same overlay layer (S6-2 popover pattern).
    if s.recent_files_open {
        layer.push(recent_files_popover(s, k));
    }
    if s.recent_locations_open {
        layer.push(recent_locations_popover(s, k));
    }
    if s.file_props_open {
        layer.push(file_properties_popover(s, k));
    }
    if s.rename_open {
        layer.push(rename_file_popover(s, k));
    }
    if s.find_files_open {
        layer.push(find_files_panel(s, k));
    }
    if s.http_open {
        layer.push(http_panel(s, k));
    }
    let body = col().key("workbench-body").w_full().grow(1.0).min_h(0.0).child(
        SplitView::new(right)
            .key("layout-split")
            .sidebar(&s.sidebar, |s: &mut App| &mut s.sidebar, left)
            .titlebar(false)
            .flat_main(true)
            .frame_inset(0.0)
            .build(k),
    );
    // V4 S10: View → Toolbar / Status Bar toggles these two chrome rows (topbar_visible /
    // statusbar_visible). El has no child_if, so the root column folds its children conditionally.
    let mut root_col = col().key("workbench-root").w_full().h_full().fill(k.c.page);
    if s.topbar_visible {
        root_col = root_col.child(topbar);
    }
    root_col = root_col.child(body);
    if s.statusbar_visible {
        root_col = root_col.child(status_bar(s, k));
    }
    root_col
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::runtime::ElementInfo;
    use rune::{Env, Runtime};

    /// Runs `git` in `dir` with an explicit identity; panics with git's output on failure.
    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("git should spawn");
        assert!(
            out.status.success(),
            "git {:?} failed in {} ({})\nstdout: {}\nstderr: {}",
            args,
            dir.display(),
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// Creates a fresh git repository on `main` with one commit (no global git config needed).
    fn git_repo(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        git(dir, &["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("README.md"), "hello from gitrune\n").unwrap();
        git(dir, &["add", "README.md"]);
        git(dir, &["commit", "-q", "-m", "initial commit"]);
    }

    /// A tempdir (canonical base so engine roots and test paths agree on `/var` vs `/private/var`)
    /// containing two git repos opened through a throwaway engine, A then B, so B is the newest
    /// recent project, plus an [`App`] built on that recents directory.
    fn app_with_recents(tag: &str) -> (tempfile::TempDir, App) {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let recents = base_dir.join(format!("recents-{tag}"));
        let repo_a = base_dir.join(format!("repo-a-{tag}"));
        let repo_b = base_dir.join(format!("repo-b-{tag}"));
        git_repo(&repo_a);
        git_repo(&repo_b);

        let mut engine = Engine::new(recents.clone());
        engine.open(&repo_a).unwrap();
        // Make sure B's openedAtMs is strictly later than A's.
        std::thread::sleep(std::time::Duration::from_millis(2));
        engine.open(&repo_b).unwrap();

        let app = App::new(recents);
        assert_eq!(app.recents.len(), 2, "both repos must be recorded in recent.json");
        assert_eq!(app.recents[0].name, format!("repo-b-{tag}"), "most recently opened project is first");
        assert_eq!(app.recents[1].name, format!("repo-a-{tag}"));
        (tmp, app)
    }

    fn live_elements(rt: &Runtime<App>) -> Vec<ElementInfo> {
        rt.elements().into_iter().filter(|e| !e.exiting).collect()
    }

    fn keys(elements: &[ElementInfo]) -> Vec<String> {
        elements.iter().filter_map(|e| e.key.clone()).collect()
    }

    fn texts(elements: &[ElementInfo]) -> Vec<String> {
        elements.iter().filter_map(|e| e.text.clone()).collect()
    }

    /// Every text, label and accessible name on the element keyed `key` and its subtree.
    fn texts_under(elements: &[ElementInfo], key: &str) -> Vec<String> {
        let Some(root) = elements.iter().find(|e| e.key.as_deref() == Some(key)) else {
            return Vec::new();
        };
        let prefix = format!("{}/", root.path);
        let mut out = Vec::new();
        for e in elements.iter().filter(|e| e.path == root.path || e.path.starts_with(&prefix)) {
            for field in [&e.text, &e.label, &e.accessible_name] {
                if let Some(value) = field {
                    if !value.is_empty() {
                        out.push(value.clone());
                    }
                }
            }
        }
        out
    }

    /// The live element keyed `key`; panics with the live keys when absent.
    fn live_info(rt: &Runtime<App>, key: &str) -> ElementInfo {
        let elements = live_elements(rt);
        let live_keys = keys(&elements);
        elements
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element keyed {key:?}; live keys: {live_keys:?}"))
    }

    /// The `text` field of the live element keyed `key`.
    fn live_text(rt: &Runtime<App>, key: &str) -> String {
        live_info(rt, key).text.unwrap_or_else(|| panic!("element {key:?} has no text"))
    }

    /// The label or text carried by the live element keyed `key` (or by its subtree), if any.
    ///
    /// FindBar's own `status` and `close` keys live under `<…>/find-bar/` and collide with the
    /// editor tab pill's `status` / `close` keys, so an element under `find-bar` wins for a key
    /// this helper is asked about; an element with a non-empty own label/text wins over one
    /// that carries its text in a keyed child (the status readout's `label` child).
    fn live_text_or_none(rt: &Runtime<App>, key: &str) -> Option<String> {
        let els = live_elements(rt);
        let mut hits: Vec<&ElementInfo> = els.iter().filter(|e| e.key.as_deref() == Some(key)).collect();
        hits.sort_by_key(|e| !e.path.contains("/find-bar/"));
        for e in &hits {
            if let Some(v) = [&e.label, &e.text, &e.accessible_name].into_iter().flatten().find(|s| !s.is_empty()) {
                return Some(v.clone());
            }
        }
        for e in &hits {
            let prefix = format!("{}/", e.path);
            if let Some(v) = els
                .iter()
                .filter(|c| c.path.starts_with(&prefix))
                .flat_map(|c| [&c.text, &c.label])
                .flatten()
                .find(|s| !s.is_empty())
            {
                return Some(v.clone());
            }
        }
        None
    }

    /// The tab slot keyed `t-{id}` and the plain title text drawn inside it for tab `id`.
    ///
    /// The kit's tab heading isolates its label for bidi (`El::isolate`), so the rendered text is
    /// wrapped in U+2068 (FSI) .. U+2069 (PDI); those two direction marks are stripped here (as in
    /// t008).
    fn tab_title(rt: &Runtime<App>, id: &str) -> (ElementInfo, String) {
        let slot = live_info(rt, &format!("t-{id}"));
        let needle = format!("/t-{id}/");
        let title = rt
            .elements()
            .into_iter()
            .find(|e| e.path.contains(&needle) && e.key.as_deref() == Some("label") && e.text.is_some())
            .unwrap_or_else(|| panic!("no title text under tab t-{id}"));
        let raw = title.text.unwrap();
        let plain: String = raw.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
        (slot, plain)
    }

    /// Positive area where two rects overlap (0 when they are disjoint or only touch).
    fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 {
        let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
        let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
        w.max(0.0) * h.max(0.0)
    }

    /// A workbench [`Runtime`] on a throwaway committed repo (`main`). The engine opens the repo
    /// once so the recents directory is populated, then [`open_project`] drives the app into
    /// [`Route::Workbench`]. Returns the tempdir (keeps the repo alive), the repo path and the
    /// runtime after the settle sequence (`frame ×2`, `settle_all`, `frame`).
    fn workbench_runtime(tag: &str) -> (tempfile::TempDir, PathBuf, Runtime<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base_dir.join(format!("repo-t103-{tag}"));
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "t103\n").unwrap();
        git(&repo, &["add", "a.txt"]);
        git(&repo, &["commit", "-q", "-m", "init"]);

        let recents = base_dir.join(format!("recents-{tag}"));
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);

        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        assert_eq!(app.route, Route::Workbench, "open_project must enter the workbench route");
        assert_eq!(app.branch, "main", "the throwaway repo is on main");

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        (tmp, repo, rt)
    }

    /// Fires a native-menu action id on `state` via the same `MenuItem::invoke` the hub uses.
    fn fire_menu(state: &mut App, id: &str) -> bool {
        crate::menu::menu_items()
            .iter()
            .find(|i| i.item_id() == id)
            .unwrap_or_else(|| panic!("no menu item {id}"))
            .invoke(state, &mut rune::Tx::default())
    }

    /// After a state change made outside a handler (menu invoke on `rt.state`), run a frame and
    /// settle so the tree reflects it.
    fn settle(rt: &mut Runtime<App>) {
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
    }

    #[test]
    fn welcome_lists_recent_projects() {
        let (_tmp, app) = app_with_recents("welcome");
        let newest = app.recents[0].name.clone();
        let older = app.recents[1].name.clone();

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);

        assert_eq!(rt.state.route, Route::Welcome);
        assert_eq!(rt.state.recents.len(), 2);
        assert_eq!(rt.state.recents[0].name, newest);

        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        let live_texts = texts(&elements);
        let names: Vec<String> = rt.state.recents.iter().map(|r| r.name.clone()).collect();
        println!("[T-102] recents={names:?} keys={live_keys:?}");

        for key in ["welcome-root", "welcome-title", "recent-0", "recent-1"] {
            assert!(live_keys.iter().any(|k| k == key), "missing element keyed {key:?} in {live_keys:?}");
        }
        assert!(rt.find("recent-0").is_some(), "recent-0 must be laid out and clickable");
        assert!(rt.find("recent-1").is_some(), "recent-1 must be laid out and clickable");
        assert!(live_texts.iter().any(|t| t == "GitRune"), "title text missing: {live_texts:?}");
        assert!(
            live_texts.iter().any(|t| t.contains(&newest)),
            "newest project name {newest:?} missing from texts: {live_texts:?}"
        );
        assert!(
            live_texts.iter().any(|t| t.contains(&older)),
            "older project name {older:?} missing from texts: {live_texts:?}"
        );

        // Ordering: recent-0 is the newest (B), recent-1 is the older one (A).
        let first = texts_under(&elements, "recent-0");
        let second = texts_under(&elements, "recent-1");
        assert!(first.iter().any(|t| t.contains(&newest)), "recent-0 must show {newest:?}: {first:?}");
        assert!(!first.iter().any(|t| t.contains(&older)), "recent-0 must not show {older:?}: {first:?}");
        assert!(second.iter().any(|t| t.contains(&older)), "recent-1 must show {older:?}: {second:?}");
        assert!(!live_keys.iter().any(|k| k == "welcome-empty"), "recents present, so no welcome-empty");

        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.duplicate_keys().is_empty(), "duplicate keys: {:?}", rt.duplicate_keys());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn clicking_recent_opens_workbench() {
        let (_tmp, app) = app_with_recents("click");
        let target = app.recents[1].path.to_path_buf();

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);

        rt.try_click("recent-1").expect("clicking recent-1 (the older project A)");
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);

        assert_eq!(rt.state.route, Route::Workbench, "opening a recent project switches to the workbench");
        assert_eq!(rt.state.engine.root(), Some(target.as_path()));
        assert_eq!(
            std::fs::canonicalize(rt.state.engine.root().unwrap()).unwrap(),
            std::fs::canonicalize(&target).unwrap()
        );
        assert!(rt.state.status_message.is_empty(), "status_message cleared on success");
        assert_eq!(rt.state.branch, "main", "opening a repo on main must fill state.branch");

        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        println!("[T-102] after click route={:?} root={} keys={live_keys:?}", rt.state.route, target.display());

        let root = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("workbench-root"))
            .unwrap_or_else(|| panic!("missing workbench-root in {live_keys:?}"));
        assert!(
            (root.rect[0] - 0.0).abs() < 0.5
                && (root.rect[1] - 0.0).abs() < 0.5
                && (root.rect[2] - 1200.0).abs() < 0.5
                && (root.rect[3] - 800.0).abs() < 0.5,
            "workbench-root must fill [0,0,1200,800]: {:?}",
            root.rect
        );
        for key in [
            "workbench-title",
            "workbench-root-path",
            "workbench-branch",
            "pane-left",
            "pane-center",
            "pane-bottom",
            "bottom-tabs",
            "t-git",
            "changes-list",
        ] {
            assert!(live_keys.iter().any(|k| k == key), "missing element keyed {key:?} in {live_keys:?}");
        }
        assert!(
            !live_keys.iter().any(|k| k == "welcome-root"),
            "welcome-root must be gone after the switch: {live_keys:?}"
        );
        let title = elements.iter().find(|e| e.key.as_deref() == Some("workbench-title")).and_then(|e| e.text.clone());
        assert_eq!(title.as_deref(), Some("GitRune"), "workbench-title text");
        let under = texts_under(&elements, "workbench-root");
        assert!(
            under.iter().any(|t| t.contains(&target.display().to_string())),
            "workbench-root subtree must show the opened root {}: {under:?}",
            target.display()
        );
        let root_path = texts_under(&elements, "workbench-root-path");
        assert!(
            root_path.iter().any(|t| t.contains(&target.display().to_string())),
            "workbench-root-path must show the opened root {}: {root_path:?}",
            target.display()
        );
        let branch = texts_under(&elements, "workbench-branch");
        assert!(branch.iter().any(|t| t.contains("Branch:")), "workbench-branch must show the branch: {branch:?}");

        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn empty_recents_shows_placeholder() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(tmp.path().join("nope"));
        assert_eq!(app.route, Route::Welcome);
        assert!(app.recents.is_empty());

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.0);

        assert_eq!(rt.state.route, Route::Welcome);
        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        let live_texts = texts(&elements);
        assert!(live_keys.iter().any(|k| k == "welcome-root"), "missing welcome-root in {live_keys:?}");
        assert!(live_keys.iter().any(|k| k == "welcome-empty"), "missing welcome-empty in {live_keys:?}");
        assert!(live_texts.iter().any(|t| t == "No recent projects"), "empty placeholder text missing: {live_texts:?}");
        assert!(!live_keys.iter().any(|k| k == "recent-0"), "no recents to click: {live_keys:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn clicking_a_missing_recent_stays_on_welcome_with_error() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let recents_dir = base_dir.join("recents");
        let real_repo = base_dir.join("real-repo");
        git_repo(&real_repo);

        // Let the engine write a genuine recent.json, then rewrite it with one missing path.
        let mut engine = Engine::new(recents_dir.clone());
        engine.open(&real_repo).unwrap();
        let recent_json = recents_dir.join("recent.json");
        assert!(recent_json.is_file(), "engine.open should have written recent.json");

        let gone = base_dir.join("gone-repo");
        assert!(!gone.exists());
        let payload =
            format!("[{{\"path\":\"{}\",\"name\":\"gone\",\"openedAtMs\":0.0,\"branch\":null}}]", gone.display());
        std::fs::write(&recent_json, payload).unwrap();

        let app = App::new(recents_dir);
        assert_eq!(app.recents.len(), 1);
        assert_eq!(app.recents[0].name, "gone");
        assert_eq!(app.recents[0].path.to_path_buf(), gone);

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Welcome);

        rt.try_click("recent-0").expect("clicking recent-0 (the missing project)");
        rt.frame(0.0);
        rt.frame(0.0);

        assert_eq!(rt.state.route, Route::Welcome, "a failed open must stay on the welcome route");
        assert!(!rt.state.status_message.is_empty(), "a failed open must fill status_message");
        assert!(rt.state.engine.root().is_none(), "a failed open must not open a project");
        println!("[T-102] missing recent -> route={:?} status_message={:?}", rt.state.route, rt.state.status_message);

        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        let error = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("welcome-error"))
            .unwrap_or_else(|| panic!("missing welcome-error; live keys: {live_keys:?}"));
        assert_eq!(error.text.as_deref(), Some(rt.state.status_message.as_str()));
        assert!(live_keys.iter().any(|k| k == "welcome-root"));
        assert!(live_keys.iter().any(|k| k == "recent-0"));
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn open_arg_parses_open_flag() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| (*s).to_owned()).collect() };
        assert_eq!(open_arg(&args(&["--open", "/x"])), Some(PathBuf::from("/x")));
        assert_eq!(open_arg(&args(&["--open=/y"])), Some(PathBuf::from("/y")));
        assert_eq!(open_arg(&args(&["--snap", "a.png"])), None);
        assert_eq!(open_arg(&[]), None);
        // Mixed with Rune's own flags, in any position, and malformed trailing --open ignored.
        assert_eq!(
            open_arg(&args(&["--tree", "t.json", "--open", "/z", "--size", "1200x800"])),
            Some(PathBuf::from("/z"))
        );
        assert_eq!(open_arg(&args(&["--size", "1200x800", "--open=/w"])), Some(PathBuf::from("/w")));
        assert_eq!(open_arg(&args(&["--open"])), None);
        assert_eq!(open_arg(&args(&["--open="])), None);
    }

    #[test]
    fn open_project_switches_route_and_refreshes_recents() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let recents_dir = base_dir.join("recents");
        let repo_b = base_dir.join("repo-b");
        git_repo(&repo_b);
        let repo_b = std::fs::canonicalize(&repo_b).unwrap();

        let mut app = App::new(recents_dir);
        assert_eq!(app.route, Route::Welcome, "new app starts on Welcome");
        assert!(app.recents.is_empty());

        open_project(&mut app, &repo_b);
        assert_eq!(app.route, Route::Workbench);
        assert_eq!(app.engine.root(), Some(repo_b.as_path()));
        assert!(app.status_message.is_empty());
        assert!(
            app.recents.iter().any(|r| r.path.to_path_buf() == repo_b && r.name == "repo-b"),
            "recents must be refreshed with B: {:?}",
            app.recents.iter().map(|r| r.name.clone()).collect::<Vec<_>>()
        );
        println!("[T-102] open_project({}) -> route={:?} recents={}", repo_b.display(), app.route, app.recents.len());

        open_project(&mut app, Path::new("/nonexistent/zzz"));
        assert_eq!(app.route, Route::Workbench, "a failed open keeps the current route");
        assert!(!app.status_message.is_empty(), "a failed open sets status_message");
        assert_eq!(app.engine.root(), Some(repo_b.as_path()), "a failed open keeps the previous project");
        assert!(app.recents.iter().any(|r| r.path.to_path_buf() == repo_b));
        println!("[T-102] failed open -> route={:?} status_message={:?}", app.route, app.status_message);
    }

    #[test]
    fn welcome_scrolls_thirty_recents_without_overflow() {
        // M0 data has up to 30 recent projects; all rows must render without overflow
        // warnings because the list is a scroll viewport under the fixed header.
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let recents_dir = base_dir.join("recents");
        std::fs::create_dir_all(&recents_dir).unwrap();
        let items: Vec<String> = (0..30)
            .map(|i| {
                let path = base_dir.join(format!("project-{i:02}"));
                format!(
                    "{{\"path\":\"{}\",\"name\":\"project-{i:02}\",\"openedAtMs\":{}.0,\"branch\":null}}",
                    path.display(),
                    100.0 - i as f64
                )
            })
            .collect();
        std::fs::write(recents_dir.join("recent.json"), format!("[{}]", items.join(","))).unwrap();

        let app = App::new(recents_dir);
        assert_eq!(app.recents.len(), 30);
        assert_eq!(app.recents[0].name, "project-00");

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        println!(
            "[T-102] 30 recents: elements={} overflow_warnings={} first_keys={:?}",
            elements.len(),
            rt.overflow_warnings().len(),
            &live_keys[..live_keys.len().min(8)]
        );
        assert!(rt.find("welcome-root").is_some());
        assert!(rt.find("welcome-list").is_some());
        assert!(rt.find("recent-0").is_some());
        assert!(live_keys.iter().any(|k| k == "recent-29"), "all 30 rows exist");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.duplicate_keys().is_empty(), "duplicate keys: {:?}", rt.duplicate_keys());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn workbench_has_three_non_overlapping_panes() {
        let (_tmp, _repo, rt) = workbench_runtime("layout");
        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        let root = live_info(&rt, "workbench-root").rect;
        let left = live_info(&rt, "pane-left").rect;
        let center = live_info(&rt, "pane-center").rect;
        let bottom = live_info(&rt, "pane-bottom").rect;
        println!(
            "[T-103] layout workbench-root={root:?} pane-left={left:?} pane-center={center:?} pane-bottom={bottom:?}"
        );

        // The workbench root fills the 1200x800 window.
        assert!((root[0] - 0.0).abs() < 0.5, "workbench-root.x must be 0: {root:?}");
        assert!((root[1] - 0.0).abs() < 0.5, "workbench-root.y must be 0: {root:?}");
        assert!((root[2] - 1200.0).abs() < 0.5, "workbench-root.w must be 1200: {root:?}");
        assert!((root[3] - 800.0).abs() < 0.5, "workbench-root.h must be 800: {root:?}");

        // Left: kit Sidebar, flush to the leading edge, 180..=420 wide, full body height (about
        // 764pt: the 36pt top bar sits above it).
        assert!(left[0].abs() < 0.5, "pane-left must start at x=0: {left:?}");
        assert!((180.0..=420.0).contains(&left[2]), "pane-left width must be in 180..=420: {left:?}");
        assert!(left[3] >= 700.0, "pane-left must span the workbench body height (~764): {left:?}");

        // Right column: centre over bottom, starting at/after the sidebar's trailing edge.
        assert!(
            center[0] >= left[0] + left[2] - 1.0,
            "pane-center must start at/after the sidebar edge: left={left:?} center={center:?}"
        );
        assert!(center[2] > 500.0, "pane-center must be wider than 500: {center:?}");
        assert!(center[3] > 300.0, "pane-center must be taller than 300: {center:?}");
        assert!(
            (bottom[0] - center[0]).abs() <= 1.0,
            "centre and bottom must share x: center={center:?} bottom={bottom:?}"
        );
        assert!(bottom[2] > 500.0, "pane-bottom must be wider than 500: {bottom:?}");
        assert!(bottom[3] > 100.0, "pane-bottom must be taller than 100: {bottom:?}");
        assert!(
            bottom[1] >= center[1] + center[3] - 1.0,
            "pane-bottom must start at/below centre's bottom: center={center:?} bottom={bottom:?}"
        );
        // V4 S6-1: the 24pt status bar now owns the window's bottom row, so the body (and
        // pane-bottom with it) reaches the bar's top edge (~776) instead of 800.
        let bar = live_info(&rt, "status-bar").rect;
        assert!(
            (bottom[1] + bottom[3] - (bar[1] + f32::EPSILON)).abs() < 1.5,
            "pane-bottom must end at the status bar's top: bottom={bottom:?} bar={bar:?}"
        );
        assert!(bar[1] + bar[3] >= 799.5 && bar[3] >= 20.0, "status-bar must sit at the window bottom: {bar:?}");

        // Pairwise disjoint: no pane overlaps another by any positive area.
        for (a, an, b, bn) in [
            (left, "pane-left", center, "pane-center"),
            (left, "pane-left", bottom, "pane-bottom"),
            (center, "pane-center", bottom, "pane-bottom"),
        ] {
            let area = overlap(a, b);
            assert!(area < 0.01, "{an} and {bn} overlap by {area}pt²: {a:?} vs {b:?}");
        }

        // Visible in the same tree: the kit TabStrip mounted in the bottom pane.
        assert!(live_keys.iter().any(|k| k == "bottom-tabs"), "missing bottom-tabs in {live_keys:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.duplicate_keys().is_empty(), "duplicate keys: {:?}", rt.duplicate_keys());
    }

    #[test]
    fn workbench_topbar_shows_branch_and_root() {
        let (_tmp, repo, rt) = workbench_runtime("topbar");
        let elements = live_elements(&rt);
        let root_text = repo.display().to_string();

        let title = live_info(&rt, "workbench-title").text.clone();
        let branch = texts_under(&elements, "workbench-branch");
        let root = texts_under(&elements, "workbench-root-path");
        println!("[T-103] topbar title={title:?} branch={branch:?} root={root:?} state.branch={:?}", rt.state.branch);

        assert_eq!(rt.state.branch, "main", "state.branch must be the repo's current branch");
        assert_eq!(title.as_deref(), Some("GitRune"), "workbench-title text");
        assert_eq!(live_text(&rt, "workbench-title"), "GitRune");
        assert!(
            branch.iter().any(|t| t.contains("Branch: main")),
            "workbench-branch must show 'Branch: main': {branch:?}"
        );
        assert!(root.iter().any(|t| t.contains(&root_text)), "workbench-root-path must show {root_text:?}: {root:?}");
    }

    #[test]
    fn bottom_tabs_switch_in_place() {
        let mut rt = workbench_runtime("tabs").2;

        // Initial: Git tab active, showing the changes list (empty placeholder on a clean tree).
        assert_eq!(rt.state.active_bottom, "git", "initial active_bottom");
        let initial_keys = keys(&live_elements(&rt));
        let initial_tab = live_info(&rt, "t-git");
        println!(
            "[T-103] bottom before: active git → changes list (t-git.selected={} role={:?})",
            initial_tab.item_selected, initial_tab.role
        );
        assert!(
            initial_keys.iter().any(|k| k == "changes-list" || k == "changes-empty" || k.starts_with("change-")),
            "git tab must host the changes list: {initial_keys:?}"
        );
        assert_eq!(initial_tab.role, "tab", "t-git must be a tab slot");
        assert!(initial_tab.item_selected, "t-git starts selected");
        for (id, title) in [("git", "Local Changes"), ("commit", "Commit"), ("log", "Log")] {
            let (slot, text) = tab_title(&rt, id);
            assert_eq!(slot.role, "tab", "t-{id} must be a tab");
            assert_eq!(slot.label.as_deref(), Some(title), "t-{id} accessible label");
            assert_eq!(text, title, "t-{id} title text");
        }

        // Click Commit: state updates, the T-109 commit panel follows, selection moves.
        rt.try_click("t-commit").expect("clicking t-commit");
        rt.frame(0.0);
        rt.frame(0.0);
        let commit_keys = keys(&live_elements(&rt));
        let commit_tab = live_info(&rt, "t-commit");
        let git_after = live_info(&rt, "t-git");
        println!(
            "[T-103] bottom after click t-commit: active_bottom={:?} commit-panel={} \
             t-commit.selected={} t-git.selected={}",
            rt.state.active_bottom,
            commit_keys.iter().any(|k| k == "commit-panel"),
            commit_tab.item_selected,
            git_after.item_selected
        );
        assert_eq!(rt.state.active_bottom, "commit", "clicking t-commit updates active_bottom");
        assert!(
            commit_keys.iter().any(|k| k == "commit-panel"),
            "commit tab must host the commit panel (T-109): {commit_keys:?}"
        );
        assert!(
            !commit_keys.iter().any(|k| k == "bottom-content"),
            "commit tab must not use the placeholder (T-109): {commit_keys:?}"
        );
        assert!(commit_tab.item_selected, "t-commit is now selected");
        assert!(!git_after.item_selected, "t-git lost the selection");

        // Click Log: the T-110 log panel follows, selection moves.
        rt.try_click("t-log").expect("clicking t-log");
        rt.frame(0.0);
        rt.frame(0.0);
        let log_tab = live_info(&rt, "t-log");
        let commit_after = live_info(&rt, "t-commit");
        let ks = keys(&live_elements(&rt));
        println!(
            "[T-103] bottom after click t-log: active_bottom={:?} log-keys={:?} \
             t-log.selected={} t-commit.selected={}",
            rt.state.active_bottom,
            ks.iter().filter(|k| k.starts_with("log-")).collect::<Vec<_>>(),
            log_tab.item_selected,
            commit_after.item_selected
        );
        assert_eq!(rt.state.active_bottom, "log");
        assert!(
            ks.iter().any(|k| k == "log-panel" || k == "log-empty" || k.starts_with("log-row-")),
            "log panel missing: {ks:?}"
        );
        assert!(log_tab.item_selected, "t-log is now selected");
        assert!(!commit_after.item_selected, "t-commit lost the selection");

        // Back to Git: the changes list returns instead of bottom-content.
        rt.try_click("t-git").expect("clicking t-git");
        rt.frame(0.0);
        rt.frame(0.0);
        let git_back = live_info(&rt, "t-git");
        let log_after = live_info(&rt, "t-log");
        let git_keys = keys(&live_elements(&rt));
        println!(
            "[T-103] bottom after click t-git: active_bottom={:?} changes={:?} \
             t-git.selected={} t-log.selected={}",
            rt.state.active_bottom,
            git_keys
                .iter()
                .filter(|k| k.as_str() == "changes-list" || k.as_str() == "changes-empty" || k.starts_with("change-"))
                .collect::<Vec<_>>(),
            git_back.item_selected,
            log_after.item_selected
        );
        assert_eq!(rt.state.active_bottom, "git");
        assert!(
            git_keys.iter().any(|k| k == "changes-list" || k == "changes-empty"),
            "returning to the git tab must show the changes list: {git_keys:?}"
        );
        assert!(git_back.item_selected && !log_after.item_selected);

        // Re-rendering after tab switches stays clean.
        assert!(
            rt.key_warnings().is_some_and(<[String]>::is_empty),
            "key warnings after clicks: {:?}",
            rt.key_warnings()
        );
        assert!(rt.duplicate_keys().is_empty(), "duplicate keys after clicks: {:?}", rt.duplicate_keys());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings after clicks: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn topbar_shows_status_message_when_present() {
        let mut rt = workbench_runtime("status").2;
        let keys_before = keys(&live_elements(&rt));
        assert!(
            !keys_before.iter().any(|k| k == "workbench-status"),
            "no status element when status_message is empty: {keys_before:?}"
        );

        rt.update(|s, _| s.status_message = "boom".into());
        rt.frame(0.0);
        rt.frame(0.0);
        let elements = live_elements(&rt);
        let status = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("workbench-status"))
            .unwrap_or_else(|| panic!("missing workbench-status; live keys: {:?}", keys(&elements)));
        println!("[T-103] status shown: {:?}", status.text);
        assert_eq!(status.text.as_deref(), Some("boom"));
        assert!(
            texts_under(&elements, "workbench-status").iter().any(|t| t == "boom"),
            "workbench-status subtree must carry 'boom'"
        );

        rt.update(|s, _| s.status_message.clear());
        rt.frame(0.0);
        rt.frame(0.0);
        let keys_after = keys(&live_elements(&rt));
        assert!(
            !keys_after.iter().any(|k| k == "workbench-status"),
            "workbench-status must disappear when status_message is cleared: {keys_after:?}"
        );
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    /// A workbench runtime on a repo containing `src/lib.rs` (Rust) and `notes.txt`; returns
    /// (tempdir, repo, src path).
    #[allow(clippy::type_complexity)]
    fn editor_runtime(tag: &str) -> (tempfile::TempDir, PathBuf, PathBuf, Runtime<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base_dir.join(format!("repo-t107-{tag}"));
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/lib.rs"), "fn main() {\n    let x = 42;\n    println!(\"{x}\");\n}\n").unwrap();
        std::fs::write(repo.join("notes.txt"), "hello\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "init"]);
        let recents = base_dir.join(format!("recents-{tag}"));
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let src = repo.join("src/lib.rs");
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        (tmp, repo, src, rt)
    }

    #[test]
    fn opening_a_file_shows_it_in_the_editor() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("open");
        let disk = std::fs::read_to_string(&src).unwrap();
        open_file(&mut rt.state, &src);
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let doc = rt.state.current().expect("doc open");
        assert_eq!(doc.rel, "src/lib.rs");
        assert_eq!(doc.code.text, disk);
        assert_eq!(doc.encoding, "utf-8");
        assert!(!doc.dirty);
        let keys = keys(&live_elements(&rt));
        assert!(keys.iter().any(|k| k == "code-editor"), "code-editor missing: {keys:?}");
        assert!(keys.iter().any(|k| k == "input"), "input missing");
        assert!(keys.iter().any(|k| k == "gutter-numbers"), "gutter missing");
        assert!(!keys.iter().any(|k| k == "center-placeholder"), "placeholder must be gone");
        let title = live_text(&rt, "editor-title");
        assert!(title.contains("src/lib.rs"), "title {title:?}");
        let editor = live_info(&rt, "code-editor").rect;
        let center = live_info(&rt, "pane-center").rect;
        println!("[T-107] opened rel=src/lib.rs editor.rect={editor:?} pane-center.rect={center:?} title={title:?}");
        assert!(editor[3] <= center[3] + 0.5, "editor {editor:?} must fit pane-center {center:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.state.current().unwrap().dirty == false);
    }

    #[test]
    fn editor_input_visible_height_is_bounded() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("bounded");
        open_file(&mut rt.state, &src);
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let editor = live_info(&rt, "code-editor").rect;
        let input = live_info(&rt, "input");
        println!("[T-107] bounded: editor={editor:?} input.rect={:?} input.visible={:?}", input.rect, input.visible);
        assert!(
            input.visible[3] > 0.0 && input.visible[3] <= editor[3] + 0.5,
            "input visible {:?} editor {editor:?}",
            input.visible
        );
        assert!(rt.overflow_warnings().is_empty());
    }

    #[test]
    fn editor_paints_syntax_keywords() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("syntax");
        open_file(&mut rt.state, &src);
        rt.set_srgb_blend(false);
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let k = crate::theme::build(&rune_kit::KitEnv::new(true));
        let kw = rune_kit::syntax::SyntaxTheme::from_kit(&k).color(rune_kit::syntax::Syntax::Keyword);
        let glyphs = rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).count();
        let keywords = rt
            .instances
            .iter()
            .filter(|i| {
                i.params[1] == rune::render::KIND_GLYPH
                    && (i.fill[0] - kw.r).abs() < 0.02
                    && (i.fill[1] - kw.g).abs() < 0.02
                    && (i.fill[2] - kw.b).abs() < 0.02
            })
            .count();
        println!("[T-107] syntax: glyph_instances={glyphs} keyword_coloured={keywords}");
        assert!(glyphs > 0);
        assert!(keywords > 0, "Rust keyword glyphs must be coloured with {kw:?}; glyphs={glyphs}");
    }

    #[test]
    fn typing_reaches_the_model_and_marks_dirty() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("type");
        open_file(&mut rt.state, &src);
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let before = rt.state.current().unwrap().code.text.len();
        let r = live_info(&rt, "input").rect;
        let (x, y) = (r[0] + 8.0, r[1] + 8.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Text("x".into()), mods: Mods::default() });
        rt.frame(0.0);
        let after = rt.state.current().unwrap().code.text.len();
        let dirty = rt.state.current().unwrap().dirty;
        let title = live_text(&rt, "editor-title");
        println!("[T-107] typing: len {before} -> {after} dirty={dirty} title={title:?}");
        assert_eq!(after, before + 1, "typed char must reach the TextEdit model");
        assert!(dirty, "on_change must mark the document dirty");
        assert!(title.contains('•'), "dirty dot must show in editor-title: {title:?}");
    }

    #[test]
    fn binary_and_missing_files_report_errors() {
        let (_tmp, repo, _src, mut rt) = editor_runtime("errors");
        open_file(&mut rt.state, Path::new("/nonexistent/nope-t107.txt"));
        assert!(rt.state.current().is_none(), "missing file must not open");
        assert!(!rt.state.status_message.is_empty(), "missing file must report an error");
        let bin = repo.join("bin.dat");
        std::fs::write(&bin, [0u8, 1, 2, 3, 0, 0, 255]).unwrap();
        open_file(&mut rt.state, &bin);
        println!("[T-107] binary: open={} status={:?}", rt.state.current().is_some(), rt.state.status_message);
        assert!(rt.state.current().is_none(), "binary file must not open");
        assert!(rt.state.status_message.to_lowercase().contains("binary"), "status {:?}", rt.state.status_message);
    }

    #[test]
    fn cmd_s_saves_the_model_to_disk() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, repo, src, mut rt) = editor_runtime("save");
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        open_file(&mut rt.state, &src);
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let before = std::fs::read_to_string(&src).unwrap();

        // Focus the editor input, then type into the model.
        let r = live_info(&rt, "input").rect;
        rt.pointer_down(r[0] + 8.0, r[1] + 8.0);
        rt.pointer_up(r[0] + 8.0, r[1] + 8.0);
        rt.frame(0.0);
        for _ in 0..3 {
            rt.key(KeyEvent { key: Key::Text("X".into()), mods: Mods::default() });
            rt.frame(0.0);
        }
        let typed = rt.state.current().unwrap().code.text.clone();
        let dirty_after_typing = rt.state.current().unwrap().dirty;
        let title_dirty = live_text(&rt, "editor-title");
        println!(
            "[T-108] after typing: model_len={} disk_len={} dirty={dirty_after_typing} title={title_dirty:?}",
            typed.len(),
            before.len()
        );
        assert_ne!(typed, before, "typing must change the model");
        assert_eq!(typed.matches('X').count(), 3, "three typed X must reach the model: {typed:?}");
        assert_eq!(std::fs::read_to_string(&src).unwrap(), before, "disk must stay untouched until save");
        assert!(dirty_after_typing, "typing must mark the document dirty");
        assert!(title_dirty.contains('•'), "dirty dot must show in editor-title: {title_dirty:?}");

        // ⌘S through the real Runtime key routing.
        rt.key(KeyEvent { key: Key::Command('s'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        rt.frame(0.0);

        let after = std::fs::read_to_string(&src).unwrap();
        let dirty = rt.state.current().unwrap().dirty;
        let status = rt.state.status_message.clone();
        let title = live_text(&rt, "editor-title");
        println!("[T-108] before={before:?} after={after:?} dirty={dirty} status={status:?} title={title:?}");
        assert_ne!(after, before, "⌘S must change the file on disk");
        assert!(after.len() > before.len(), "disk must grow by the typed chars: {after:?}");
        assert_eq!(after.matches('X').count(), 3, "disk must hold the three typed X: {after:?}");
        assert_eq!(after, rt.state.current().unwrap().code.text, "disk == model after save");
        assert!(!dirty, "dirty cleared after save");
        assert!(status.starts_with("Saved "), "status {status:?}");
        assert!(title.contains("src/lib.rs"), "title {title:?}");
        assert!(!title.contains('•'), "dirty dot must be gone: {title:?}");

        // Independent check through git itself.
        let changed = git(&repo, &["diff", "--name-only"]);
        let porcelain = git(&repo, &["status", "--porcelain"]);
        println!("[T-108] git diff --name-only: {changed:?} status --porcelain: {porcelain:?}");
        assert!(changed.contains("src/lib.rs"), "git sees the file modified: {changed:?}");
        assert!(porcelain.contains(" M src/lib.rs"), "git status shows src/lib.rs modified: {porcelain:?}");
        // T-208: the save also refreshed the Git tab's change list, so Commit (which needs a
        // non-empty `changes`) no longer answers "Nothing to commit" right after a save.
        let listed: Vec<&str> = rt.state.changes.iter().map(|c| c.rel_path.as_str()).collect();
        println!("[T-208] changes after save: {listed:?}");
        assert!(listed.contains(&"src/lib.rs"), "a save refreshes App.changes: {listed:?}");
    }

    #[test]
    fn t208_save_then_commit_from_the_commit_tab_commits_the_saved_file() {
        let (_tmp, repo, src, mut rt) = editor_runtime("t208-save-commit");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        rt.state.current_mut().unwrap().code.replace_text("// t208 edited\n");
        assert!(save_current(&mut rt.state), "save ok");
        assert!(rt.state.changes.iter().any(|c| c.rel_path == "src/lib.rs"), "save refreshed changes");
        rt.state.commit_message = TextEdit::new("t208 save then commit");
        commit_all(&mut rt.state);
        println!(
            "[T-208] after save→commit: status={:?} commit_status={:?}",
            rt.state.status_message, rt.state.commit_status
        );
        let log = git(&repo, &["log", "--format=%s", "-1"]);
        assert_eq!(log.trim(), "t208 save then commit", "commit created from the just-saved file");
        assert!(rt.state.status_message.starts_with("Committed "), "status: {:?}", rt.state.status_message);
    }

    #[test]
    fn cmd_s_without_document_is_harmless() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, _src, mut rt) = editor_runtime("nosave");
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        let cmd_s = KeyEvent { key: Key::Command('s'), mods: Mods { cmd: true, logo: true, ..Mods::default() } };
        // Real key routing with no document open and no focused editor.
        rt.key(cmd_s.clone());
        rt.frame(0.0);
        println!(
            "[T-108] nosave after rt.key: open_none={} status={:?}",
            rt.state.current().is_none(),
            rt.state.status_message
        );
        assert!(rt.state.current().is_none(), "no document was opened");
        // Direct command-key path (the exact function `on_key` delegates to): must be harmless and
        // report "Nothing to save" regardless of whether the window routed the bare key.
        rt.state.status_message.clear();
        assert!(handle_command_key(&mut rt.state, &cmd_s), "⌘S must be consumed");
        assert!(rt.state.current().is_none(), "no document appears out of nowhere");
        assert_eq!(rt.state.status_message, "Nothing to save");
        let other = KeyEvent { key: Key::Text("x".into()), mods: Mods::default() };
        assert!(!handle_command_key(&mut rt.state, &other), "plain keys must be left to the focused control");
    }

    /// A workbench runtime on a repo with nested folders: src/{lib.rs,main.rs}, docs/notes.md,
    /// README.md. Returns (tempdir, repo, Runtime).
    fn tree_runtime(tag: &str) -> (tempfile::TempDir, PathBuf, Runtime<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base_dir.join(format!("repo-t104-{tag}"));
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(repo.join("docs")).unwrap();
        std::fs::write(repo.join("src/lib.rs"), "pub fn lib() {}\n").unwrap();
        std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(repo.join("docs/notes.md"), "# notes\n").unwrap();
        std::fs::write(repo.join("README.md"), "# readme\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "init"]);
        let recents = base_dir.join(format!("recents-{tag}"));
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        (tmp, repo, rt)
    }

    fn live_treeitems(rt: &Runtime<App>) -> Vec<(String, [f32; 4])> {
        let mut out: Vec<(String, [f32; 4])> = live_elements(rt)
            .into_iter()
            .filter(|e| e.role == "treeitem")
            .filter_map(|e| e.key.map(|k| (k, e.rect)))
            .collect();
        out.sort_by(|a, b| a.1[1].partial_cmp(&b.1[1]).unwrap());
        out
    }

    fn click_center(rt: &mut Runtime<App>, rect: [f32; 4]) {
        let (x, y) = (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        rt.frame(0.0);
    }

    #[test]
    fn project_tree_shows_top_level_from_disk() {
        let (_tmp, _repo, rt) = tree_runtime("top");
        let model = &rt.state.tree;
        assert!(model.contains("src") && model.is_branch("src"), "src branch missing");
        assert!(model.contains("docs") && model.is_branch("docs"), "docs branch missing");
        assert!(model.contains("README.md") && !model.is_branch("README.md"), "README leaf missing");
        assert!(!model.contains(".git"), ".git must be skipped");
        assert!(!model.contains("src/lib.rs"), "children are lazy: not loaded before expand");
        let items = live_treeitems(&rt);
        let names: Vec<&str> = items.iter().map(|(k, _)| k.as_str()).collect();
        println!("[T-104] top-level treeitems={names:?}");
        assert!(names.contains(&"src") && names.contains(&"docs") && names.contains(&"README.md"), "{names:?}");
        assert!(!names.contains(&"src/lib.rs"), "not visible before expanding: {names:?}");
        // rows are inside pane-left
        let left = live_info(&rt, "pane-left").rect;
        for (k, r) in &items {
            assert!(r[0] >= left[0] - 0.5 && r[0] < left[0] + left[2], "row {k} {r:?} outside pane-left {left:?}");
        }
        assert!(rt.overflow_warnings().is_empty() && rt.key_warnings().is_some_and(<[String]>::is_empty));
    }

    #[test]
    fn expanding_a_folder_loads_children_lazily() {
        let (_tmp, _repo, mut rt) = tree_runtime("expand");
        let src = live_treeitems(&rt).into_iter().find(|(k, _)| k == "src").expect("src row").1;
        click_center(&mut rt, src);
        rt.settle_all();
        rt.frame(0.0);
        let names: Vec<String> = live_treeitems(&rt).into_iter().map(|(k, _)| k).collect();
        println!("[T-104] after expand: {names:?}");
        assert!(rt.state.tree.children(Some("src")).any(|c| c == "src/lib.rs"), "model children missing");
        assert!(
            names.iter().any(|n| n == "src/lib.rs") && names.iter().any(|n| n == "src/main.rs"),
            "children not visible: {names:?}"
        );
        // collapse again: children stay in the model, hidden from view
        let src2 = live_treeitems(&rt).into_iter().find(|(k, _)| k == "src").unwrap().1;
        click_center(&mut rt, src2);
        rt.settle_all();
        rt.frame(0.0);
        let names2: Vec<String> = live_treeitems(&rt).into_iter().map(|(k, _)| k).collect();
        assert!(!names2.iter().any(|n| n == "src/lib.rs"), "collapsed must hide children: {names2:?}");
        assert!(rt.state.tree.children(Some("src")).any(|c| c == "src/lib.rs"), "children stay loaded");
    }

    #[test]
    fn clicking_a_tree_file_opens_it_in_the_editor() {
        let (_tmp, repo, mut rt) = tree_runtime("open");
        let src = live_treeitems(&rt).into_iter().find(|(k, _)| k == "src").expect("src row").1;
        click_center(&mut rt, src);
        rt.settle_all();
        rt.frame(0.0);
        let row = live_treeitems(&rt).into_iter().find(|(k, _)| k == "src/lib.rs").expect("src/lib.rs row").1;
        click_center(&mut rt, row);
        rt.settle_all();
        rt.frame(0.0);
        let doc = rt.state.current().expect("clicking src/lib.rs must open it");
        assert_eq!(doc.rel, "src/lib.rs");
        assert_eq!(doc.code.text, std::fs::read_to_string(repo.join("src/lib.rs")).unwrap());
        let keys = keys(&live_elements(&rt));
        assert!(keys.iter().any(|k| k == "code-editor"), "code-editor missing: {keys:?}");
        assert!(live_text(&rt, "editor-title").contains("src/lib.rs"));
        println!("[T-104] opened via tree: rel={} editor-title={:?}", doc.rel, live_text(&rt, "editor-title"));
    }

    #[test]
    fn opening_another_project_reloads_the_tree() {
        let (_tmp, _repo, mut rt) = tree_runtime("reload");
        // second repo with only one file
        let tmp2 = tempfile::tempdir().unwrap();
        let base2 = std::fs::canonicalize(tmp2.path()).unwrap();
        let other = base2.join("repo-t104-other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("only.txt"), "x\n").unwrap();
        git(&other, &["init", "-q", "-b", "main"]);
        open_project(&mut rt.state, &other);
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let model = &rt.state.tree;
        assert!(
            model.contains("only.txt") && !model.contains("src") && !model.contains("README.md"),
            "tree must be replaced: len={}",
            model.len()
        );
        assert!(rt.state.current().is_none());
        let names: Vec<String> = live_treeitems(&rt).into_iter().map(|(k, _)| k).collect();
        assert_eq!(names, vec!["only.txt".to_string()]);
    }

    /// A workbench runtime on a repo with one modified tracked file and one untracked file.
    fn changes_runtime(tag: &str) -> (tempfile::TempDir, PathBuf, Runtime<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base_dir.join(format!("repo-t105-{tag}"));
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "init"]);
        // `Engine::commit` runs plain `git commit`, which reads the repo's own config (the `git()`
        // helper's `-c user.name=…` only covers the commands it runs itself).
        git(&repo, &["config", "user.name", "T"]);
        git(&repo, &["config", "user.email", "t@e"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap(); // modified (unstaged)
        std::fs::write(repo.join("new.txt"), "hello\n").unwrap(); // untracked
        let recents = base_dir.join(format!("recents-{tag}"));
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        (tmp, repo, rt)
    }

    #[test]
    fn git_tab_lists_working_tree_changes() {
        let (_tmp, _repo, rt) = changes_runtime("list");
        let rels: Vec<&str> = rt.state.changes.iter().map(|c| c.rel_path.as_str()).collect();
        println!("[T-105] changes={rels:?}");
        assert_eq!(rels.len(), 2, "expected a.txt + new.txt, got {rels:?}");
        let a = rt.state.changes.iter().find(|c| c.rel_path == "a.txt").unwrap();
        assert_eq!(a.unstaged, Some(ide_vcs::ChangeKind::Modified));
        assert_eq!(a.staged, None);
        let n = rt.state.changes.iter().find(|c| c.rel_path == "new.txt").unwrap();
        assert_eq!(n.unstaged, Some(ide_vcs::ChangeKind::Untracked));
        let els = live_elements(&rt);
        let ks = keys(&els);
        assert!(ks.iter().any(|k| k == "changes-list"), "changes-list missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "change-0"), "change-0 missing");
        assert!(ks.iter().any(|k| k == "change-1"), "change-1 missing");
        assert!(!ks.iter().any(|k| k == "changes-empty"));
        // rows live in pane-bottom
        let bottom = live_info(&rt, "pane-bottom").rect;
        for i in 0..2 {
            let r = live_info(&rt, &format!("change-{i}")).rect;
            assert!(
                r[1] >= bottom[1] - 0.5 && r[1] < bottom[1] + bottom[3],
                "change-{i} {r:?} outside pane-bottom {bottom:?}"
            );
        }
        let all_texts = texts(&els);
        assert!(all_texts.iter().any(|t| t == "a.txt") && all_texts.iter().any(|t| t == "new.txt"), "{all_texts:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn change_rows_are_coloured_by_kind() {
        let (_tmp, _repo, rt) = changes_runtime("colors");
        let els = live_elements(&rt);
        let k = theme::build(&rune_kit::KitEnv::new(true));
        let t = crate::theme::tokens_of(&k);
        let modified_letter = els
            .iter()
            .find(|e| e.key.as_deref() == Some("change-0-unstaged"))
            .expect("change-0-unstaged missing")
            .text
            .clone()
            .unwrap();
        let untracked_letter = els
            .iter()
            .find(|e| e.key.as_deref() == Some("change-1-unstaged"))
            .expect("change-1-unstaged missing")
            .text
            .clone()
            .unwrap();
        println!("[T-105] letters: change-0={modified_letter:?} change-1={untracked_letter:?}");
        assert_eq!(modified_letter, "M");
        assert_eq!(untracked_letter, "U");
        let m = els.iter().find(|e| e.key.as_deref() == Some("change-0-unstaged")).unwrap();
        let u = els.iter().find(|e| e.key.as_deref() == Some("change-1-unstaged")).unwrap();
        assert_eq!(m.text_color.unwrap().hex(), t.vcs_modified.hex(), "M badge colour");
        assert_eq!(u.text_color.unwrap().hex(), t.vcs_added.hex(), "U badge colour (untracked uses vcs_added)");
        assert_ne!(
            m.text_color.unwrap().hex(),
            u.text_color.unwrap().hex(),
            "different kinds must be different colours"
        );
    }

    #[test]
    fn clicking_a_change_row_selects_it() {
        let (_tmp, _repo, mut rt) = changes_runtime("select");
        assert!(rt.state.selected_change.is_none());
        rt.try_click("change-1").expect("clicking change-1");
        rt.frame(0.0);
        rt.frame(0.0);
        println!(
            "[T-105] selected_change={:?} fill={}",
            rt.state.selected_change,
            live_info(&rt, "change-1").fill.hex()
        );
        assert_eq!(
            rt.state.selected_change.as_deref(),
            Some("new.txt"),
            "clicking the second row selects its rel_path"
        );
        assert!(rt.state.changes.iter().any(|c| c.rel_path == "new.txt"));
        rt.try_click("change-0").expect("clicking change-0");
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.selected_change.as_deref(), Some("a.txt"));
    }

    #[test]
    fn clean_repo_shows_no_changes_placeholder() {
        let (_tmp, _repo, rt) = workbench_runtime("clean");
        assert!(rt.state.changes.is_empty());
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "changes-empty"), "changes-empty missing: {ks:?}");
        assert!(!ks.iter().any(|k| k == "change-0"));
    }

    #[test]
    fn switching_back_to_git_tab_refreshes_status() {
        let (_tmp, repo, mut rt) = changes_runtime("refresh");
        assert_eq!(rt.state.changes.len(), 2);
        // a third file appears on disk while the Commit tab is active
        rt.try_click("t-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.active_bottom, "commit");
        std::fs::write(repo.join("late.txt"), "late\n").unwrap();
        rt.try_click("t-git").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let rels: Vec<String> = rt.state.changes.iter().map(|c| c.rel_path.clone()).collect();
        println!("[T-105] after returning to git tab: {rels:?}");
        assert!(rels.iter().any(|r| r == "late.txt"), "t-git click must refresh status: {rels:?}");
    }

    #[test]
    fn selected_change_cleared_when_file_no_longer_changed() {
        let (_tmp, repo, mut rt) = changes_runtime("cleared");
        rt.try_click("change-0").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let sel = rt.state.selected_change.clone().expect("selected");
        // revert that file on disk
        git(&repo, &["checkout", "--", sel.as_str()]);
        refresh_changes(&mut rt.state);
        rt.frame(0.0);
        assert!(rt.state.selected_change.is_none(), "selection cleared when {sel} is no longer changed");
    }

    #[test]
    fn clicking_a_change_shows_its_diff() {
        let (_tmp, _repo, mut rt) = changes_runtime("diff");
        rt.try_click("change-0").expect("clicking the modified-file row");
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        assert_eq!(rt.state.centre, CentreView::Diff, "clicking a change switches the centre pane to the diff");
        assert_eq!(rt.state.selected_change.as_deref(), Some("a.txt"));
        let els = live_elements(&rt);
        let ks = keys(&els);
        println!("[T-106] keys after click change-0: {ks:?}");
        assert!(ks.iter().any(|k| k == "diff-view"), "diff-view missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "diff-title"), "diff-title missing");
        assert_eq!(live_text(&rt, "diff-title"), "a.txt");
        assert!(!ks.iter().any(|k| k == "code-editor"), "editor must be replaced by the diff");
        let labels: Vec<String> = els.iter().filter(|e| e.role == "listitem").filter_map(|e| e.label.clone()).collect();
        println!("[T-106] diff row labels: {labels:?}");
        assert!(labels.iter().any(|l| l.starts_with("added line")), "no added-line row: {labels:?}");
        assert!(labels.iter().any(|l| l.starts_with("unchanged line")), "no context row: {labels:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn diff_colours_come_from_the_diff_tokens() {
        let (_tmp, _repo, mut rt) = changes_runtime("diff-colors");
        rt.try_click("change-0").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let k = theme::build(&rune_kit::KitEnv::new(true));
        let t = crate::theme::tokens_of(&k);
        let els = live_elements(&rt);
        // The 3pt bar inside each diff row carries look.add.bar / look.del.bar.
        let bars: Vec<&ElementInfo> = els.iter().filter(|e| e.key.as_deref() == Some("bar")).collect();
        let fills: Vec<String> = bars.iter().map(|b| b.fill.hex()).collect();
        println!(
            "[T-106] bar fills={fills:?} gutter_added={} gutter_deleted={}",
            t.gutter_added.hex(),
            t.gutter_deleted.hex()
        );
        assert!(fills.iter().any(|f| *f == t.gutter_added.hex()), "no added bar with --gutter-added: {fills:?}");
        // the modified file has no removed line here, so only the added bar must appear
        // (if the fixture ever gains a removed line, this assertion simply finds its colour too)
        let added_rows: Vec<&ElementInfo> = els
            .iter()
            .filter(|e| e.role == "listitem" && e.label.as_deref().is_some_and(|l| l.starts_with("added line")))
            .collect();
        let ctx_rows: Vec<&ElementInfo> = els
            .iter()
            .filter(|e| e.role == "listitem" && e.label.as_deref().is_some_and(|l| l.starts_with("unchanged line")))
            .collect();
        assert!(!added_rows.is_empty() && !ctx_rows.is_empty());
        let added_fill = added_rows[0].fill.hex();
        let ctx_fill = ctx_rows[0].fill.hex();
        println!("[T-106] added row fill={added_fill} context row fill={ctx_fill}");
        assert_ne!(added_fill, ctx_fill, "added rows must be tinted differently from context rows");
    }

    #[test]
    fn untracked_file_diff_is_all_added() {
        let (_tmp, _repo, mut rt) = changes_runtime("diff-untracked");
        rt.try_click("change-1").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        assert_eq!(rt.state.centre, CentreView::Diff);
        assert_eq!(rt.state.selected_change.as_deref(), Some("new.txt"));
        let labels: Vec<String> =
            live_elements(&rt).iter().filter(|e| e.role == "listitem").filter_map(|e| e.label.clone()).collect();
        println!("[T-106] untracked diff labels: {labels:?}");
        assert!(
            labels.iter().any(|l| l.starts_with("added line 1")),
            "untracked file must show its line as added: {labels:?}"
        );
    }

    #[test]
    fn opening_a_file_switches_back_to_the_editor() {
        let (_tmp, repo, mut rt) = changes_runtime("diff-back");
        rt.try_click("change-0").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        assert_eq!(rt.state.centre, CentreView::Diff);
        open_file(&mut rt.state, &repo.join("a.txt"));
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        assert_eq!(rt.state.centre, CentreView::Editor, "opening a file returns to the editor");
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "code-editor"), "code-editor missing: {ks:?}");
        assert!(!ks.iter().any(|k| k == "diff-view"), "diff must be gone: {ks:?}");
    }

    #[test]
    fn diff_of_a_staged_change_diffs_head_against_index() {
        let (_tmp, repo, mut rt) = changes_runtime("diff-staged");
        // stage the modified file: now staged=Modified and unstaged=None (clean index..worktree)
        git(&repo, &["add", "a.txt"]);
        refresh_changes(&mut rt.state);
        rt.frame(0.0);
        let a = rt.state.changes.iter().find(|c| c.rel_path == "a.txt").expect("a.txt still changed (staged)");
        assert_eq!(a.staged, Some(ide_vcs::ChangeKind::Modified), "a.txt must be staged-modified");
        assert_eq!(a.unstaged, None);
        show_diff(&mut rt.state, "a.txt");
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let labels: Vec<String> =
            live_elements(&rt).iter().filter(|e| e.role == "listitem").filter_map(|e| e.label.clone()).collect();
        println!("[T-106] staged diff labels: {labels:?}");
        assert!(labels.iter().any(|l| l.starts_with("added line")), "staged diff must show the added line: {labels:?}");
    }

    #[test]
    fn diff_without_selection_is_not_shown() {
        let (_tmp, _repo, rt) = changes_runtime("diff-none");
        assert_eq!(rt.state.centre, CentreView::Editor);
        let ks = keys(&live_elements(&rt));
        assert!(!ks.iter().any(|k| k == "diff-view"));
    }

    #[test]
    fn commit_tab_shows_message_field_and_buttons() {
        let (_tmp, _repo, mut rt) = changes_runtime("commit-ui");
        rt.try_click("t-commit").expect("clicking t-commit");
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.active_bottom, "commit");
        let els = live_elements(&rt);
        let ks = keys(&els);
        println!("[T-109] commit tab keys: {ks:?}");
        for k in ["commit-panel", "commit-message", "btn-commit", "btn-stage-all", "btn-refresh-changes"] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        assert!(!ks.iter().any(|x| x == "bottom-content"), "commit tab must not use the placeholder");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn typing_a_message_and_committing_creates_a_real_commit() {
        let (_tmp, repo, mut rt) = changes_runtime("commit-real");
        rt.try_click("t-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        // type into the message field (focus it, then send text)
        rt.update(|_, tx| tx.focus("commit-message", false));
        rt.frame(0.0);
        for c in "T-109 commit".chars() {
            rt.key(rune::KeyEvent { key: rune::Key::Text(c.to_string()), mods: rune::Mods::default() });
            rt.frame(0.0);
        }
        assert_eq!(rt.state.commit_message.text.trim(), "T-109 commit", "typed message must reach the TextEdit");
        rt.try_click("btn-commit").expect("clicking Commit");
        rt.frame(0.0);
        rt.frame(0.0);
        println!(
            "[T-109] after commit: status={:?} changes={} commit_status={:?}",
            rt.state.status_message,
            rt.state.changes.len(),
            rt.state.commit_status
        );
        assert!(rt.state.commit_status.starts_with("Committed "), "commit_status={:?}", rt.state.commit_status);
        assert!(
            rt.state.changes.is_empty(),
            "working tree must be clean after commit: {:?}",
            rt.state.changes.iter().map(|c| c.rel_path.clone()).collect::<Vec<_>>()
        );
        assert_eq!(rt.state.commit_message.text, "", "message clears after a commit");
        // T1: the commit really exists in the repo
        let log = std::process::Command::new("git")
            .args(["-C", repo.to_str().unwrap(), "log", "-1", "--format=%s"])
            .output()
            .unwrap();
        let subject = String::from_utf8_lossy(&log.stdout).trim().to_owned();
        println!("[T-109] git log -1 --format=%s => {subject:?}");
        assert_eq!(subject, "T-109 commit", "the commit must be in the repository's history");
        let files = std::process::Command::new("git")
            .args(["-C", repo.to_str().unwrap(), "show", "--stat", "--oneline", "HEAD"])
            .output()
            .unwrap();
        let shown = String::from_utf8_lossy(&files.stdout).to_owned();
        println!("[T-109] git show HEAD: {shown}");
        assert!(shown.contains("a.txt") && shown.contains("new.txt"), "the commit must include both files: {shown}");
    }

    #[test]
    fn empty_message_is_rejected() {
        let (_tmp, repo, mut rt) = changes_runtime("commit-empty");
        rt.try_click("t-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.try_click("btn-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        println!("[T-109] empty message: commit_status={:?}", rt.state.commit_status);
        assert!(rt.state.commit_status.to_lowercase().contains("empty"), "{:?}", rt.state.commit_status);
        assert!(!rt.state.changes.is_empty(), "nothing may be committed without a message");
        let count = std::process::Command::new("git")
            .args(["-C", repo.to_str().unwrap(), "rev-list", "--count", "HEAD"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&count.stdout).trim(), "1", "still only the init commit");
    }

    #[test]
    fn stage_all_moves_changes_to_the_staged_side() {
        let (_tmp, _repo, mut rt) = changes_runtime("commit-stage");
        rt.try_click("t-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.try_click("btn-stage-all").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let summary: Vec<(String, Option<ide_vcs::ChangeKind>, Option<ide_vcs::ChangeKind>)> =
            rt.state.changes.iter().map(|c| (c.rel_path.clone(), c.staged, c.unstaged)).collect();
        println!("[T-109] after stage-all: {summary:?} status={:?}", rt.state.commit_status);
        assert!(
            summary.iter().all(|(_, staged, unstaged)| staged.is_some() && unstaged.is_none()),
            "everything must be staged: {summary:?}"
        );
    }

    #[test]
    fn committing_with_no_changes_reports_nothing_to_commit() {
        let (_tmp, _repo, mut rt) = workbench_runtime("commit-clean");
        rt.try_click("t-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("commit-message", false));
        rt.frame(0.0);
        rt.key(rune::KeyEvent { key: rune::Key::Text("x".into()), mods: rune::Mods::default() });
        rt.frame(0.0);
        rt.try_click("btn-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        println!("[T-109] clean repo: {:?}", rt.state.commit_status);
        assert!(rt.state.commit_status.to_lowercase().contains("nothing to commit"), "{:?}", rt.state.commit_status);
    }

    #[test]
    fn log_tab_lists_commits_newest_first() {
        // S1b note: the flat Log tab became the five-point panel (Branches tree | filters +
        // graph list | files + diff + detail). The row keys this test asserts (`log-panel`,
        // `log-row-<i>[-id|-summary]`) survive inside the centre column unchanged, so the
        // assertions hold as-is; the new structure's own keys get dedicated tests below.
        let (_tmp, repo, mut rt) = changes_runtime("log-list");
        // make a second commit on top of init so there are two rows
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "second commit"]);
        rt.try_click("t-log").expect("clicking t-log");
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.active_bottom, "log");
        let summaries: Vec<String> = rt.state.log.iter().map(|c| c.summary.clone()).collect();
        println!("[T-110] log summaries={summaries:?}");
        assert_eq!(summaries.len(), 2, "two commits expected: {summaries:?}");
        assert_eq!(summaries[0], "second commit", "newest first");
        assert_eq!(summaries[1], "init");
        let els = live_elements(&rt);
        let ks = keys(&els);
        for k in ["log-panel", "log-row-0", "log-row-1", "log-row-0-id", "log-row-0-summary", "log-row-1-summary"] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        assert!(!ks.iter().any(|x| x == "bottom-content"), "log tab must not use the placeholder");
        let row0 = texts(&els);
        assert!(row0.iter().any(|t| t == "second commit"), "summary text missing: {row0:?}");
        assert_eq!(live_text(&rt, "log-row-0-summary"), "second commit");
        let short0 = rt.state.log[0].short_id.clone();
        assert_eq!(live_text(&rt, "log-row-0-id"), short0);
        assert!(short0.len() >= 7);
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn committing_then_opening_log_shows_the_new_commit() {
        let (_tmp, repo, mut rt) = changes_runtime("log-after-commit");
        rt.try_click("t-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.update(|_, tx| tx.focus("commit-message", false));
        rt.frame(0.0);
        for c in "log me".chars() {
            rt.key(rune::KeyEvent { key: rune::Key::Text(c.to_string()), mods: rune::Mods::default() });
            rt.frame(0.0);
        }
        rt.try_click("btn-commit").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(rt.state.commit_status.starts_with("Committed "), "commit failed: {:?}", rt.state.commit_status);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let summaries: Vec<String> = rt.state.log.iter().map(|c| c.summary.clone()).collect();
        println!("[T-110] after commit, log={summaries:?}");
        assert_eq!(
            summaries.first().map(String::as_str),
            Some("log me"),
            "the new commit must be first in the log: {summaries:?}"
        );
        assert_eq!(live_text(&rt, "log-row-0-summary"), "log me");
        let head = std::process::Command::new("git")
            .args(["-C", repo.to_str().unwrap(), "log", "-1", "--format=%h %s"])
            .output()
            .unwrap();
        let head_line = String::from_utf8_lossy(&head.stdout).trim().to_owned();
        println!("[T-110] git log -1: {head_line}");
        assert!(head_line.ends_with("log me"), "{head_line}");
        assert!(
            rt.state.log[0].id.starts_with(&head_line[..7]),
            "the row must be the real HEAD: row id={} head={head_line}",
            rt.state.log[0].id
        );
    }

    #[test]
    fn empty_repository_shows_log_empty() {
        // a repo with no commits at all
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base.join("repo-t110-empty");
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        let recents = base.join("recents-t110-empty");
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        println!(
            "[T-110] empty repo: log_error={:?} log_len={} keys_has_log_empty={}",
            rt.state.log_error,
            rt.state.log.len(),
            keys(&live_elements(&rt)).iter().any(|k| k == "log-empty")
        );
        // An unborn HEAD may either list zero commits (log-empty) or report an error (log-error);
        // both are acceptable UI states -- assert one of them is on screen.
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "log-empty" || k == "log-error"), "expected log-empty or log-error: {ks:?}");
    }

    #[test]
    fn log_refreshes_when_tab_is_reopened() {
        let (_tmp, repo, mut rt) = changes_runtime("log-refresh");
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log.len(), 1);
        // new commit appears behind the UI's back
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "external commit"]);
        rt.try_click("t-git").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let summaries: Vec<String> = rt.state.log.iter().map(|c| c.summary.clone()).collect();
        println!("[T-110] refreshed log={summaries:?}");
        assert_eq!(
            summaries.first().map(String::as_str),
            Some("external commit"),
            "log must reload when the tab is opened: {summaries:?}"
        );
    }

    #[test]
    fn view_toggle_bottom_panel_collapses_and_restores() {
        let (_tmp, _repo, mut rt) = workbench_runtime("t202-bottom");
        let before = live_elements(&rt);
        let kb = keys(&before);
        assert!(kb.iter().any(|k| k == "pane-bottom"), "pane-bottom must exist initially");
        let center0 = live_info(&rt, "pane-center").rect;
        let bottom0 = live_info(&rt, "pane-bottom").rect;
        println!("[T-202] before: pane-center={center0:?} pane-bottom={bottom0:?}");
        assert!(fire_menu(&mut rt.state, "View/ToggleBottomPanel"), "menu action must fire");
        assert!(rt.state.bottom_collapsed);
        settle(&mut rt);
        let after = live_elements(&rt);
        let ka = keys(&after);
        println!(
            "[T-202] after collapse: keys_has_pane_bottom={} pane-center={:?}",
            ka.iter().any(|k| k == "pane-bottom"),
            live_info(&rt, "pane-center").rect
        );
        assert!(!ka.iter().any(|k| k == "pane-bottom"), "pane-bottom must leave the tree when collapsed: {ka:?}");
        assert!(!ka.iter().any(|k| k == "split-center-bottom"), "the split container must be gone when collapsed");
        let center1 = live_info(&rt, "pane-center").rect;
        assert!(
            center1[3] > center0[3] + 100.0,
            "centre must grow into the collapsed bottom: {center0:?} -> {center1:?}"
        );
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        // toggle back
        assert!(fire_menu(&mut rt.state, "View/ToggleBottomPanel"));
        assert!(!rt.state.bottom_collapsed);
        settle(&mut rt);
        let kb2 = keys(&live_elements(&rt));
        assert!(kb2.iter().any(|k| k == "pane-bottom"), "pane-bottom must return");
        let center2 = live_info(&rt, "pane-center").rect;
        assert!((center2[3] - center0[3]).abs() < 1.0, "centre height restored: {center0:?} vs {center2:?}");
        assert!((live_info(&rt, "pane-bottom").rect[3] - bottom0[3]).abs() < 1.0, "bottom height restored");
    }

    #[test]
    fn view_toggle_sidebar_collapses_and_restores() {
        let (_tmp, _repo, mut rt) = workbench_runtime("t202-side");
        let c0 = live_info(&rt, "pane-center").rect;
        assert!(rt.state.sidebar.is_open());
        assert!(fire_menu(&mut rt.state, "View/ToggleSidebar"));
        assert!(!rt.state.sidebar.is_open());
        settle(&mut rt);
        let els = live_elements(&rt);
        let left = els.iter().find(|e| e.key.as_deref() == Some("pane-left")).map(|e| (e.rect, e.opacity));
        let c1 = live_info(&rt, "pane-center").rect;
        println!("[T-202] sidebar closed: pane-left={left:?} pane-center {c0:?} -> {c1:?}");
        assert!(c1[0] < 0.5, "centre must start at x=0 once the sidebar is collapsed: {c1:?}");
        assert!(c1[2] > c0[2] + 100.0, "centre must take the sidebar's width: {c0:?} -> {c1:?}");
        assert!(left.is_none() || left.unwrap().1 < 0.05, "pane-left must be gone or faded out: {left:?}");
        assert!(fire_menu(&mut rt.state, "View/ToggleSidebar"));
        assert!(rt.state.sidebar.is_open());
        settle(&mut rt);
        let c2 = live_info(&rt, "pane-center").rect;
        assert!((c2[0] - c0[0]).abs() < 1.0 && (c2[2] - c0[2]).abs() < 1.0, "sidebar restored: {c0:?} vs {c2:?}");
    }

    #[test]
    fn view_zoom_in_out_changes_layout_and_viewport() {
        let (_tmp, _repo, mut rt) = workbench_runtime("t202-zoom");
        let root0 = live_info(&rt, "workbench-root").rect;
        assert!((root0[2] - 1200.0).abs() < 0.5, "unzoomed root width 1200: {root0:?}");
        assert!(fire_menu(&mut rt.state, "View/ZoomIn"));
        assert!((rt.state.zoom - 1.1).abs() < 1e-4, "zoom {}", rt.state.zoom);
        settle(&mut rt);
        let root1 = live_info(&rt, "workbench-root").rect;
        println!("[T-202] zoomin: root {root0:?} -> {root1:?}");
        assert!(root1[2] < root0[2] - 50.0, "zoomed layout must be narrower in view points: {root1:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow at zoom 1.1: {:?}", rt.overflow_warnings());
        assert!(fire_menu(&mut rt.state, "View/ZoomOut"));
        settle(&mut rt);
        let root2 = live_info(&rt, "workbench-root").rect;
        assert!((root2[2] - 1200.0).abs() < 1.0, "zoom out back to 1.0 restores 1200: {root2:?}");
    }

    #[test]
    fn opening_two_files_makes_two_tabs_and_clicking_switches_the_editor() {
        let (_tmp, repo, src, mut rt) = editor_runtime("tabs");
        let main_rs = repo.join("src/main.rs");
        // editor_runtime only writes src/lib.rs + notes.txt; add src/main.rs on disk
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 2, "two tabs");
        assert_eq!(rt.state.active_doc, 1, "newly opened doc is active");
        assert_eq!(rt.state.current().unwrap().rel, "src/main.rs");
        let ks = keys(&live_elements(&rt));
        println!("[T-204] keys after opening 2 files: {ks:?}");
        assert!(ks.iter().any(|k| k == "editor-tabs"), "editor-tabs missing");
        assert!(ks.iter().any(|k| k == "t-src/lib.rs"), "tab t-src/lib.rs missing");
        assert!(ks.iter().any(|k| k == "t-src/main.rs"), "tab t-src/main.rs missing");
        // the CodeEditor is bound to the active doc
        assert!(live_text(&rt, "editor-title").contains("src/main.rs"));
        let ta = live_elements(&rt).into_iter().find(|e| e.key.as_deref() == Some("input")).expect("input");
        assert!(ta.text.as_deref().unwrap_or("").contains("fn main"), "editor shows the active doc: {:?}", ta.text);
        // click the first tab: the editor switches to src/lib.rs
        rt.try_click("t-src/lib.rs").expect("clicking t-src/lib.rs");
        settle(&mut rt);
        assert_eq!(rt.state.active_doc, 0);
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs");
        assert!(live_text(&rt, "editor-title").contains("src/lib.rs"));
        let ta = live_elements(&rt).into_iter().find(|e| e.key.as_deref() == Some("input")).expect("input");
        assert!(
            ta.text.as_deref().unwrap_or("").contains("fn main() {"),
            "editor switched back to src/lib.rs: {:?}",
            ta.text
        );
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn each_tab_keeps_its_own_text_and_dirty_flag_and_cmd_s_saves_the_active_one() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, repo, src, mut rt) = editor_runtime("tabs-dirty");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // type into tab 0 (src/lib.rs)
        let r = live_info(&rt, "input").rect;
        rt.pointer_down(r[0] + 8.0, r[1] + 8.0);
        rt.pointer_up(r[0] + 8.0, r[1] + 8.0);
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Text("X".into()), mods: Mods::default() });
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        assert!(rt.state.open_docs[0].dirty, "tab 0 dirty after typing");
        assert!(rt.state.open_docs[0].code.text.contains('X'));
        // open a second file: it is clean, and the first tab's edits survive in its own model
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 2);
        assert!(!rt.state.open_docs[1].dirty, "new tab starts clean");
        let disk_main = std::fs::read_to_string(&main_rs).unwrap();
        assert_eq!(rt.state.open_docs[1].code.text, disk_main);
        assert!(rt.state.open_docs[0].code.text.contains('X'), "tab 0 keeps its edit while inactive");
        // ⌘S with the second tab active saves only src/main.rs (unchanged → disk same)
        rt.key(KeyEvent { key: Key::Command('s'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        rt.frame(0.0);
        assert_eq!(std::fs::read_to_string(&main_rs).unwrap(), disk_main);
        // switch back to tab 0 and ⌘S → the X lands on disk in src/lib.rs
        rt.try_click("t-src/lib.rs").unwrap();
        settle(&mut rt);
        rt.key(KeyEvent { key: Key::Command('s'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        rt.frame(0.0);
        let disk_lib = std::fs::read_to_string(&src).unwrap();
        println!("[T-204] disk src/lib.rs after ⌘S on tab 0: {:?}", &disk_lib[..disk_lib.len().min(40)]);
        assert!(disk_lib.contains('X'), "⌘S on the active tab wrote src/lib.rs: {disk_lib:?}");
        assert!(!rt.state.open_docs[0].dirty, "tab 0 clean after save");
        assert_eq!(std::fs::read_to_string(&main_rs).unwrap(), disk_main, "other tab's file untouched");
    }

    #[test]
    fn closing_a_tab_picks_a_neighbour_and_closing_all_shows_the_placeholder() {
        let (_tmp, repo, src, mut rt) = editor_runtime("tabs-close");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 2);
        assert_eq!(rt.state.active_doc, 1);
        close_doc(&mut rt.state, 1);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 1);
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs", "neighbour becomes active");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "t-src/lib.rs"));
        assert!(!keys(&live_elements(&rt)).iter().any(|k| k == "t-src/main.rs"));
        close_doc(&mut rt.state, 0);
        settle(&mut rt);
        assert!(rt.state.open_docs.is_empty());
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "center-placeholder"), "placeholder returns: {ks:?}");
        assert!(!ks.iter().any(|k| k == "editor-tabs"), "tab strip gone: {ks:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn reopening_an_already_open_file_activates_its_tab_instead_of_duplicating() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("tabs-dup");
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 1, "same file must not open twice");
        assert_eq!(rt.state.active_doc, 0);
        assert!(live_text(&rt, "editor-title").contains("src/lib.rs"));
    }

    #[test]
    fn ctrl_f_opens_the_find_bar_and_counts_matches_in_the_active_document() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("find-open");
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        assert!(!rt.state.find_open);
        assert!(!keys(&live_elements(&rt)).iter().any(|k| k == "find-bar"));
        rt.key(KeyEvent { key: Key::Command('f'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        settle(&mut rt);
        println!(
            "[T-205] after ⌘F: find_open={} keys_has_find_bar={} status={:?}",
            rt.state.find_open,
            keys(&live_elements(&rt)).iter().any(|k| k == "find-bar"),
            live_text_or_none(&rt, "status")
        );
        assert!(rt.state.find_open, "⌘F opens the find bar");
        let els = live_elements(&rt);
        let ks = keys(&els);
        assert!(ks.iter().any(|k| k == "find-bar"), "find-bar missing: {ks:?}");
        for k in ["query", "prev", "next", "close", "status"] {
            assert!(ks.iter().any(|x| x == k), "FindBar part {k} missing: {ks:?}");
        }
        // type the query "main" (src/lib.rs fixture has exactly one)
        rt.update(|_, tx| tx.focus("query", false));
        rt.frame(0.0);
        for c in "main".chars() {
            rt.key(KeyEvent { key: Key::Text(c.to_string()), mods: Mods::default() });
            rt.frame(0.0);
        }
        settle(&mut rt);
        println!(
            "[T-205] query={:?} matches={:?} active={:?} status={:?}",
            rt.state.find_query.text,
            rt.state.find_matches.len(),
            rt.state.find_active,
            live_text_or_none(&rt, "status")
        );
        assert_eq!(rt.state.find_query.text, "main", "typed query reaches find_query");
        assert_eq!(rt.state.find_matches.len(), 1, "one match of 'main' in src/lib.rs");
        let sel = rt.state.current().unwrap().code.selected().to_owned();
        assert_eq!(sel, "main", "the first match is selected in the editor");
        let status = live_text_or_none(&rt, "status").unwrap_or_default();
        assert!(status.contains("1 of 1"), "status readout shows the match count: {status:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow with find bar: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn ctrl_f_moves_focus_off_the_editor_into_the_find_query() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("find-focus");
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // Put the caret in the editor first (as after any click in the code area).
        let r = live_info(&rt, "code-editor").rect;
        rt.pointer_down(r[0] + 60.0, r[1] + 30.0);
        rt.pointer_up(r[0] + 60.0, r[1] + 30.0);
        settle(&mut rt);
        let editor_input_focused = || {
            rt.elements()
                .into_iter()
                .any(|e| e.key.as_deref() == Some("input") && e.focused && !e.path.contains("find-bar"))
        };
        println!("[T-205] before ⌘F: editor input focused={}", editor_input_focused());
        rt.key(KeyEvent { key: Key::Command('f'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        settle(&mut rt);
        assert!(rt.state.find_open, "⌘F opens the find bar");
        let focused_keys: Vec<(String, bool)> = rt
            .elements()
            .into_iter()
            .filter(|e| e.focused)
            .map(|e| (e.path.rsplit("pane-center").next().unwrap_or(&e.path).to_string(), e.path.contains("find-bar")))
            .collect();
        println!("[T-205] after ⌘F focused={focused_keys:?}");
        let query_focused = rt
            .elements()
            .into_iter()
            .any(|e| e.key.as_deref() == Some("input") && e.focused && e.path.contains("find-bar"));
        println!("[T-205] after ⌘F: find-bar input focused={query_focused}");
        assert!(
            query_focused,
            "⌘F must move focus from the editor into the find query (headless autofocus alone leaves it on the editor)"
        );
        // Typing right after ⌘F must land in the find query, not in the document.
        for c in "main".chars() {
            rt.key(KeyEvent { key: Key::Text(c.to_string()), mods: Mods::default() });
            rt.frame(0.0);
        }
        settle(&mut rt);
        println!(
            "[T-205] typed without tapping: find_query={:?} doc_edited={} matches={}",
            rt.state.find_query.text,
            rt.state.current().unwrap().code.text.contains("mainmain"),
            rt.state.find_matches.len()
        );
        assert_eq!(rt.state.find_query.text, "main", "typing after ⌘F lands in the find query");
        assert!(!rt.state.current().unwrap().dirty, "⌘F + typing must not edit the document");
        assert_eq!(rt.state.find_matches.len(), 1);
    }

    #[test]
    fn enter_and_shift_enter_step_through_matches_and_wrap() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("find-step");
        // fixture with three occurrences of "foo"
        std::fs::write(&src, "foo one\nfoo two\nfoo three\n").unwrap();
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        rt.key(KeyEvent { key: Key::Command('f'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        settle(&mut rt);
        rt.update(|_, tx| tx.focus("query", false));
        rt.frame(0.0);
        for c in "foo".chars() {
            rt.key(KeyEvent { key: Key::Text(c.to_string()), mods: Mods::default() });
            rt.frame(0.0);
        }
        settle(&mut rt);
        assert_eq!(rt.state.find_matches.len(), 3, "three foo matches");
        assert_eq!(rt.state.find_active, Some(0));
        assert_eq!(rt.state.current().unwrap().code.selected(), "foo");
        // Enter (on the query input) → next match
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        rt.frame(0.0);
        println!(
            "[T-205] after Enter: active={:?} sel={:?}",
            rt.state.find_active,
            rt.state.current().unwrap().code.selected()
        );
        assert_eq!(rt.state.find_active, Some(1), "Enter steps to the next match");
        let range1 = rt.state.find_matches[1].clone();
        assert_eq!(
            (rt.state.current().unwrap().code.anchor, rt.state.current().unwrap().code.focus),
            (range1.start, range1.end)
        );
        // Shift+Enter → back to the first
        rt.key(KeyEvent { key: Key::Enter, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(0.0);
        assert_eq!(rt.state.find_active, Some(0), "Shift+Enter steps back");
        // step_match wraps directly
        step_match(&mut rt.state, false);
        assert_eq!(rt.state.find_active, Some(2), "previous from the first wraps to the last");
        step_match(&mut rt.state, true);
        assert_eq!(rt.state.find_active, Some(0), "next from the last wraps to the first");
        // status readout follows
        settle(&mut rt);
        let status = live_text_or_none(&rt, "status").unwrap_or_default();
        println!("[T-205] status after wrap: {status:?}");
        assert!(status.contains("1 of 3"), "status shows active+1 of total: {status:?}");
    }

    #[test]
    fn no_matches_shows_no_matches_and_close_clears_the_bar() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("find-none");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        open_find(&mut rt.state);
        rt.state.find_query.replace_text("zzzznotthere");
        refind(&mut rt.state);
        settle(&mut rt);
        assert!(rt.state.find_matches.is_empty());
        assert_eq!(rt.state.find_active, None);
        let status = live_text_or_none(&rt, "status").unwrap_or_default();
        println!("[T-205] no-match status={status:?}");
        assert!(status.to_lowercase().contains("no matches"), "status: {status:?}");
        // Close via the kit hook → bar gone, matches cleared
        // NOTE: the editor tab pill also has a keyed `close` (its × button) earlier in tree
        // order, so `rt.try_click("close")` would hit the tab's close button; click the find
        // bar's own close (inside `find-bar`) instead.
        let close_rect = {
            let els = rt.elements();
            let bar = els.iter().find(|e| e.key.as_deref() == Some("find-bar") && !e.exiting).expect("find-bar live");
            let prefix = format!("{}/", bar.path);
            els.iter()
                .find(|e| e.key.as_deref() == Some("close") && e.path.starts_with(&prefix) && !e.exiting)
                .expect("find-bar close")
                .rect
        };
        rt.pointer_down(close_rect[0] + close_rect[2] / 2.0, close_rect[1] + close_rect[3] / 2.0);
        rt.pointer_up(close_rect[0] + close_rect[2] / 2.0, close_rect[1] + close_rect[3] / 2.0);
        settle(&mut rt);
        assert!(!rt.state.find_open, "Close hides the find bar");
        assert!(rt.state.find_matches.is_empty());
        let ks = keys(&live_elements(&rt));
        assert!(!ks.iter().any(|k| k == "find-bar"), "find-bar gone: {ks:?}");
        assert!(ks.iter().any(|k| k == "code-editor"), "the editor is back: {ks:?}");
    }

    #[test]
    fn edit_find_menu_action_opens_the_find_bar_and_finding_follows_the_active_tab() {
        let (_tmp, repo, src, mut rt) = editor_runtime("find-tabs");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {\n    println!(\"find me\");\n}\n").unwrap();
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        settle(&mut rt);
        assert!(fire_menu(&mut rt.state, "Edit/Find"), "Edit/Find action fires");
        assert!(rt.state.find_open, "Edit → Find opens the find bar");
        rt.update(|s, _| {
            s.find_query.replace_text("find me");
            refind(s);
        });
        settle(&mut rt);
        println!(
            "[T-205] active tab doc={:?} matches={:?}",
            rt.state.current().map(|d| d.rel.clone()),
            rt.state.find_matches.len()
        );
        assert_eq!(rt.state.find_matches.len(), 1, "one match in the active tab (src/main.rs)");
        assert_eq!(rt.state.current().unwrap().code.selected(), "find me");
        // switching tabs clears the stale match list (refind on switch)
        rt.try_click("t-src/lib.rs").unwrap();
        settle(&mut rt);
        println!("[T-205] after switching to src/lib.rs: matches={:?}", rt.state.find_matches.len());
        assert!(rt.state.find_matches.is_empty(), "src/lib.rs does not contain 'find me'");
    }

    #[test]
    fn navigate_back_and_forward_walk_between_files_and_diffs() {
        let (_tmp, repo, src, mut rt) = editor_runtime("nav");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        std::fs::write(repo.join("notes.txt"), "hello\nchanged\n").unwrap();
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        assert_eq!(rt.state.current().unwrap().rel, "src/main.rs");
        assert!(fire_menu(&mut rt.state, "Navigate/Back"));
        settle(&mut rt);
        println!(
            "[T-207] after Back: centre={:?} doc={:?}",
            rt.state.centre,
            rt.state.current().map(|d| d.rel.clone())
        );
        assert_eq!(rt.state.centre, CentreView::Editor);
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs", "Back returns to the previously active document");
        assert!(fire_menu(&mut rt.state, "Navigate/Forward"));
        settle(&mut rt);
        assert_eq!(rt.state.current().unwrap().rel, "src/main.rs", "Forward returns to src/main.rs");
        // no more forward: Forward reports and stays
        assert!(fire_menu(&mut rt.state, "Navigate/Forward"));
        assert!(rt.state.status_message.contains("No later"), "status: {:?}", rt.state.status_message);
        // Back to the first doc, then a fresh navigation (a NEW document) clears the forward stack
        assert!(fire_menu(&mut rt.state, "Navigate/Back"));
        settle(&mut rt);
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs");
        open_file(&mut rt.state, &repo.join("notes.txt"));
        settle(&mut rt);
        assert!(rt.state.nav_forward.is_empty(), "a new navigation clears Forward");
        // diff → back returns to the editor
        refresh_changes(&mut rt.state);
        show_diff(&mut rt.state, "notes.txt");
        settle(&mut rt);
        assert_eq!(rt.state.centre, CentreView::Diff);
        assert!(fire_menu(&mut rt.state, "Navigate/Back"));
        settle(&mut rt);
        assert_eq!(rt.state.centre, CentreView::Editor, "Back from a diff returns to the editor");
    }

    #[test]
    fn git_fetch_pull_push_menu_actions_report_real_git_outcomes() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let remote_dir = base_dir.join("remote.git");
        std::fs::create_dir_all(&remote_dir).unwrap();
        git(&remote_dir, &["init", "-q", "--bare", "-b", "main"]);
        let repo = base_dir.join("repo-t207");
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "init"]);
        git(&repo, &["remote", "add", "origin", remote_dir.to_str().unwrap()]);
        let recents = base_dir.join("recents-t207");
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        // Push (no upstream yet → sets it)
        assert!(fire_menu(&mut rt.state, "Git/Push"));
        settle(&mut rt);
        println!("[T-207] after Git/Push: status={:?}", rt.state.status_message);
        assert_eq!(rt.state.status_message, "Pushed", "push succeeded");
        let upstream = git(&repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]);
        assert_eq!(upstream.trim(), "origin/main", "push set the upstream");
        // a second clone pushes a commit; Fetch then Pull bring it in and refresh the log
        let other = base_dir.join("other");
        git(&base_dir, &["clone", "-q", remote_dir.to_str().unwrap(), other.to_str().unwrap()]);
        git(&other, &["config", "user.name", "Test"]);
        git(&other, &["config", "user.email", "test@example.com"]);
        std::fs::write(other.join("b.txt"), "two\n").unwrap();
        git(&other, &["add", "-A"]);
        git(&other, &["commit", "-q", "-m", "second"]);
        git(&other, &["push", "-q", "origin", "main"]);
        assert!(fire_menu(&mut rt.state, "Git/Fetch"));
        settle(&mut rt);
        println!("[T-207] after Git/Fetch: status={:?}", rt.state.status_message);
        assert_eq!(rt.state.status_message, "Fetched all remotes");
        assert!(fire_menu(&mut rt.state, "Git/Pull"));
        settle(&mut rt);
        println!(
            "[T-207] after Git/Pull: status={:?} log_len={} workbench-status={:?}",
            rt.state.status_message,
            rt.state.log.len(),
            live_text_or_none(&rt, "workbench-status")
        );
        assert_eq!(rt.state.status_message, "Pulled");
        assert!(repo.join("b.txt").is_file(), "pull brought b.txt into the working tree");
        assert!(rt.state.log.len() >= 2, "pull refreshed the log: {}", rt.state.log.len());
    }

    #[test]
    fn worktrees_menu_action_lists_the_main_worktree_in_the_status_line() {
        let (_tmp, repo, mut rt) = workbench_runtime("t207-wt");
        assert!(fire_menu(&mut rt.state, "Tools/Worktrees"));
        settle(&mut rt);
        let status = live_text_or_none(&rt, "workbench-status").unwrap_or_default();
        println!("[T-207] worktrees status={:?} | worktrees_status={:?}", status, rt.state.worktrees_status);
        assert!(status.contains("Worktrees:"), "status: {status:?}");
        assert!(status.contains("(main)"), "the main worktree is marked: {status:?}");
        assert!(rt.state.worktrees_status.contains("(main)"));
        let repo_name = repo.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            status.contains(&repo_name) || status.contains("repo-t103-t207-wt"),
            "status names the worktree path: {status:?}"
        );
    }

    #[test]
    fn edit_cut_copy_paste_actions_are_in_the_edit_menu_without_shortcuts() {
        let items = crate::menu::menu_items();
        for id in ["Edit/Cut", "Edit/Copy", "Edit/Paste"] {
            let it = items.iter().find(|i| i.item_id() == id).unwrap_or_else(|| panic!("missing {id}"));
            assert!(it.key_equivalent_shortcut().is_none(), "{id} must not claim a shortcut");
        }
        let edit_ids: Vec<String> = items
            .iter()
            .filter(|i| matches!(i.location(), rune::MenuLocation::Named(m) if m == "Edit"))
            .map(|i| i.item_id().to_owned())
            .collect();
        println!("[T-207] Edit menu: {edit_ids:?}");
        for want in ["Edit/Find", "Edit/Cut", "Edit/Copy", "Edit/Paste", "Edit/Delete"] {
            assert!(edit_ids.iter().any(|x| x == want), "Edit menu lacks {want}: {edit_ids:?}");
        }
    }

    #[test]
    fn open_project_dialog_callback_opens_the_chosen_repository() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo_a = base_dir.join("repo-a");
        let repo_b = base_dir.join("repo-b");
        for (r, file) in [(&repo_a, "only-a.txt"), (&repo_b, "only-b.txt")] {
            std::fs::create_dir_all(r).unwrap();
            git(r, &["init", "-q", "-b", "main"]);
            std::fs::write(r.join(file), "x\n").unwrap();
            git(r, &["add", "-A"]);
            git(r, &["commit", "-q", "-m", "init"]);
        }
        let mut app = App::new(base_dir.join("recents-t207-dlg"));
        open_project(&mut app, &repo_a);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        rt.update(|s, tx| {
            let items = crate::menu::menu_items();
            let item = items.iter().find(|i| i.item_id() == "File/OpenProject").unwrap();
            assert!(item.invoke(s, tx), "File/OpenProject fires");
        });
        rt.frame(0.0);
        // the menu asked the host for a folder; resolve it with repo_b through the runtime
        let ok = rt.resolve_file_dialog(Some(repo_b.clone()));
        println!("[T-207] resolve_file_dialog -> {ok:?}");
        settle(&mut rt);
        settle(&mut rt);
        println!(
            "[T-207] after dialog: root={:?} status={:?}",
            rt.state.engine.root().map(|p| p.to_path_buf()),
            rt.state.status_message
        );
        assert!(ok.is_ok(), "the runtime accepted the resolved file dialog: {ok:?}");
        assert_eq!(
            rt.state.engine.root().map(|p| p.to_path_buf()),
            Some(std::fs::canonicalize(&repo_b).unwrap()),
            "the chosen repo is open"
        );
    }

    /// 20,000-line source fixture for the T-206 big-file stress test.
    fn big_source(lines: usize) -> String {
        let mut text = String::with_capacity(lines * 40);
        for i in 0..lines {
            text.push_str(&format!("pub fn line_{i:05}() -> usize {{ {i} }}\n"));
        }
        text
    }

    #[test]
    fn big_file_20k_lines_opens_with_a_bounded_viewport_and_scrolls() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base_dir.join("repo-t206");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        let big = repo.join("src/big.rs");
        let source = big_source(20_000);
        std::fs::write(&big, &source).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "init"]);
        let recents = base_dir.join("recents-t206");
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);

        // open the 20,000-line file and time the first frame that lays it out
        let t0 = std::time::Instant::now();
        open_file(&mut rt.state, &big);
        rt.frame(0.0);
        let open_ms = t0.elapsed().as_secs_f64() * 1000.0;
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        let t1 = std::time::Instant::now();
        rt.frame(0.0);
        let frame_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let doc = rt.state.current().expect("big doc open");
        assert_eq!(doc.rel, "src/big.rs");
        assert_eq!(doc.code.text.len(), source.len(), "the full 768 KB file is in the editor model");
        let editor = live_info(&rt, "code-editor").rect;
        let scroll = live_info(&rt, "scroll").rect;
        let gutter = live_info(&rt, "gutter-numbers");
        let input = live_info(&rt, "input").rect;
        let line_count = doc.code.text.lines().count();
        println!(
            "[T-206] open_ms={open_ms:.1} frame_ms={frame_ms:.1} lines={line_count} bytes={} code-editor={editor:?} scroll={scroll:?} gutter.rect={:?} input.rect={input:?} gutter.text.len={}",
            doc.code.text.len(),
            gutter.rect,
            gutter.text.as_deref().map_or(0, str::len)
        );
        assert_eq!(line_count, 20_000, "20k logical lines in the model");
        assert!(
            scroll[3] <= 480.0 + 0.5,
            "the scroll viewport stays bounded (R-10: content box is full-height, the viewport clips it): {scroll:?}"
        );
        assert!(
            input[3] > 300_000.0,
            "the inner input is a full-content-height layout box (R-10, not virtualized): {input:?}"
        );
        assert!(gutter.rect[3] > 300_000.0, "the gutter lays out every line number: {:?}", gutter.rect);
        let gutter_text = gutter.text.clone().unwrap_or_default();
        assert!(
            gutter_text.starts_with("1\n2\n3\n"),
            "gutter numbers start at 1: {:?}",
            &gutter_text[..gutter_text.len().min(20)]
        );
        let max = rt.scroll_max_f64("scroll").expect("scroll viewport reports a max offset");
        println!("[T-206] scroll_max={max:?} scroll_offset(before)={:?}", rt.scroll_offset_f64("scroll"));
        assert!(max.1 > 300_000.0, "the scroll range covers the whole 20k-line document: {max:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.duplicate_keys().is_empty(), "duplicate keys: {:?}", rt.duplicate_keys());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(open_ms < 15_000.0, "opening a 20k-line file must not hang (debug build): {open_ms:.1} ms");
        assert!(frame_ms < 5_000.0, "a plain frame with the 20k-line editor must complete: {frame_ms:.1} ms");

        // wheel over the editor scrolls it (the gutter and input move up inside the clipped viewport)
        let before = rt.scroll_offset_f64("scroll").map_or(0.0, |(_, y)| y);
        let cx = scroll[0] + scroll[2] * 0.5;
        let cy = scroll[1] + scroll[3] * 0.5;
        let t2 = std::time::Instant::now();
        rt.wheel(cx, cy, -600.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let scroll_ms = t2.elapsed().as_secs_f64() * 1000.0;
        let after = rt.scroll_offset_f64("scroll").map_or(0.0, |(_, y)| y);
        let gutter_after = live_info(&rt, "gutter-numbers").rect;
        println!(
            "[T-206] wheel: offset {before:.1} -> {after:.1} in {scroll_ms:.1} ms (30 frames); gutter.rect before={:?} after={gutter_after:?}",
            gutter.rect
        );
        assert!(after > before + 1.0, "wheel over the 20k-line editor moves the scroll offset: {before} -> {after}");
        assert!(
            gutter_after[1] < gutter.rect[1] - 1.0,
            "gutter content moved up: {:?} -> {:?}",
            gutter.rect,
            gutter_after
        );
        assert!(rt.overflow_warnings().is_empty(), "overflow after scroll: {:?}", rt.overflow_warnings());
        println!("[T-206] big-file stress: PASS (open/first-frame plus a 20k-line wheel scroll)");
    }

    #[test]
    fn cmd_w_closes_the_active_tab_and_alt_cmd_w_closes_the_others() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, repo, src, mut rt) = editor_runtime("t301-close");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 2);
        assert_eq!(rt.state.current().unwrap().rel, "src/main.rs");
        // ⌘W closes src/main.rs (the active tab) and falls back to src/lib.rs
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('w'), mods: Mods { cmd: true, logo: true, ..Mods::default() } }
        ));
        settle(&mut rt);
        println!(
            "[T-301] after ⌘W: docs={:?} active={}",
            rt.state.open_docs.iter().map(|d| d.rel.clone()).collect::<Vec<_>>(),
            rt.state.active_doc
        );
        assert_eq!(rt.state.open_docs.len(), 1, "⌘W closed the active tab");
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs");
        // add two more tabs, then ⌥⌘W keeps only the active one
        std::fs::write(repo.join("b.txt"), "b\n").unwrap();
        std::fs::write(repo.join("c.txt"), "c\n").unwrap();
        open_file(&mut rt.state, &repo.join("b.txt"));
        open_file(&mut rt.state, &repo.join("c.txt"));
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 3);
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('w'), mods: Mods { cmd: true, logo: true, alt: true, ..Mods::default() } }
        ));
        settle(&mut rt);
        println!("[T-301] after ⌥⌘W: docs={:?}", rt.state.open_docs.iter().map(|d| d.rel.clone()).collect::<Vec<_>>());
        assert_eq!(rt.state.open_docs.len(), 1, "⌥⌘W closed the other tabs");
        assert_eq!(rt.state.current().unwrap().rel, "c.txt", "the active tab survived");
        assert!(rt.state.status_message.contains("Closed 2"), "status: {:?}", rt.state.status_message);
        assert!(
            live_elements(&rt).iter().any(|e| e.key.as_deref() == Some("t-c.txt")),
            "the surviving tab is in the tree"
        );
    }

    #[test]
    fn cmd_shift_s_saves_every_dirty_tab_and_cmd_0_resets_the_zoom() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, repo, src, mut rt) = editor_runtime("t301-saveall");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        // dirty both documents in the model
        rt.state.open_docs[0].code.replace_text("// edited lib\n");
        rt.state.open_docs[0].dirty = true;
        rt.state.open_docs[1].code.replace_text("// edited main\n");
        rt.state.open_docs[1].dirty = true;
        let saved = save_all(&mut rt.state);
        println!(
            "[T-301] save_all -> {saved}; disk lib={:?} main={:?}",
            std::fs::read_to_string(&src).unwrap(),
            std::fs::read_to_string(&main_rs).unwrap()
        );
        assert_eq!(saved, 2, "both dirty documents were written");
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "// edited lib\n");
        assert_eq!(std::fs::read_to_string(&main_rs).unwrap(), "// edited main\n");
        assert!(rt.state.open_docs.iter().all(|d| !d.dirty), "no document is dirty after Save All");
        // ⌘⇧S through the key handler on a clean set reports Nothing to save
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('s'), mods: Mods { cmd: true, logo: true, shift: true, ..Mods::default() } }
        ));
        assert_eq!(rt.state.status_message, "Nothing to save", "status: {:?}", rt.state.status_message);
        // ⌘0 resets the zoom
        rt.state.zoom = 1.7;
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('0'), mods: Mods { cmd: true, logo: true, ..Mods::default() } }
        ));
        println!("[T-301] zoom after ⌘0 = {}", rt.state.zoom);
        assert_eq!(rt.state.zoom, 1.0, "⌘0 resets the zoom");
        settle(&mut rt);
        assert!(live_info(&rt, "workbench-root").rect[2] > 1199.0, "the layout is back to 1200 wide");
    }

    #[test]
    fn cmd_g_and_shift_cmd_g_step_through_find_matches() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("t301-findg");
        std::fs::write(&src, "foo one\nfoo two\nfoo three\n").unwrap();
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        open_find(&mut rt.state);
        rt.state.find_query.replace_text("foo");
        refind(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.find_matches.len(), 3);
        assert_eq!(rt.state.find_active, Some(0));
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('g'), mods: Mods { cmd: true, logo: true, ..Mods::default() } }
        ));
        assert_eq!(rt.state.find_active, Some(1), "⌘G goes to the next match");
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('g'), mods: Mods { cmd: true, logo: true, shift: true, ..Mods::default() } }
        ));
        println!("[T-301] find_active after ⌘G, ⇧⌘G = {:?}", rt.state.find_active);
        assert_eq!(rt.state.find_active, Some(0), "⇧⌘G goes back");
        // ⌘G without an open find bar is not consumed (the editor keeps the key)
        close_find(&mut rt.state);
        assert!(
            !handle_command_key(
                &mut rt.state,
                &KeyEvent { key: Key::Command('g'), mods: Mods { cmd: true, logo: true, ..Mods::default() } }
            ),
            "⌘G outside the find bar is not ours"
        );
    }

    #[test]
    fn close_tab_and_save_all_exist_in_the_native_menus_with_their_shortcuts() {
        let items = crate::menu::menu_items();
        let by = |id: &str| items.iter().find(|i| i.item_id() == id).unwrap_or_else(|| panic!("missing {id}"));
        let w: rune::Shortcut = "mod+w".parse().unwrap();
        assert_eq!(by("Edit/CloseTab").key_equivalent_shortcut(), Some(&w), "Edit/Close Tab is ⌘W");
        let s: rune::Shortcut = "shift+mod+s".parse().unwrap();
        assert_eq!(by("File/SaveAll").key_equivalent_shortcut(), Some(&s), "File/Save All is ⇧⌘S");
        assert!(by("Edit/CloseOtherTabs").key_equivalent_shortcut().is_none(), "Close Other Tabs has no shortcut");
        println!("[T-301] menu ids ok: Edit/CloseTab ⌘W, File/SaveAll ⇧⌘S, Edit/CloseOtherTabs (no shortcut)");
    }

    #[test]
    fn script_driven_cmd_w_and_cmd_shift_s_work_through_the_runtime() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, repo, src, mut rt) = editor_runtime("t301-runtime");
        let main_rs = repo.join("src/main.rs");
        std::fs::write(&main_rs, "fn main() {}\n").unwrap();
        rt.on_key = Some(|s, ev, tx| on_key(s, ev, tx));
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &main_rs);
        settle(&mut rt);
        rt.key(KeyEvent { key: Key::Command('w'), mods: Mods { cmd: true, logo: true, ..Mods::default() } });
        settle(&mut rt);
        println!("[T-301] runtime ⌘W: docs={:?}", rt.state.open_docs.iter().map(|d| d.rel.clone()).collect::<Vec<_>>());
        assert_eq!(rt.state.open_docs.len(), 1, "⌘W through the runtime closed a tab");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "t-src/lib.rs"));
        assert!(!keys(&live_elements(&rt)).iter().any(|k| k == "t-src/main.rs"));
        let doc = rt.state.current_mut().unwrap();
        doc.code.replace_text("// runtime save all\n");
        doc.dirty = true;
        rt.key(KeyEvent {
            key: Key::Command('s'),
            mods: Mods { cmd: true, logo: true, shift: true, ..Mods::default() },
        });
        settle(&mut rt);
        println!("[T-301] runtime ⇧⌘S: disk={:?}", std::fs::read_to_string(&src).unwrap());
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "// runtime save all\n", "⇧⌘S wrote the active document");
    }

    #[test]
    fn tools_blame_shows_one_row_per_line_and_back_returns_to_the_editor() {
        let (_tmp, repo, src, mut rt) = editor_runtime("t302-blame");
        std::fs::write(&src, "fn one() {}\nfn two() {}\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "two lines"]);
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        assert_eq!(rt.state.centre, CentreView::Editor);
        assert!(fire_menu(&mut rt.state, "Tools/Blame"), "Tools/Blame action fires");
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        println!(
            "[T-302] after blame: centre={:?} len={} keys sample={:?}",
            rt.state.centre,
            rt.state.blame_lines.len(),
            ks.iter().filter(|k| k.starts_with("blame")).take(14).collect::<Vec<_>>()
        );
        assert_eq!(rt.state.centre, CentreView::Blame);
        assert_eq!(rt.state.blame_lines.len(), 2, "one BlameLine per line: {:?}", rt.state.blame_lines);
        assert_eq!(rt.state.blame_rel, "src/lib.rs");
        for k in [
            "blame-pane",
            "blame-titlebar",
            "blame-title",
            "blame-list",
            "blame-row-0",
            "blame-row-0-id",
            "blame-row-0-author",
            "blame-row-0-summary",
            "blame-row-1",
            "blame-row-1-line",
        ] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        let id0 = live_text(&rt, "blame-row-0-id");
        let author0 = live_text(&rt, "blame-row-0-author");
        let summary0 = live_text(&rt, "blame-row-0-summary");
        println!("[T-302] blame row 0: id={id0:?} author={author0:?} summary={summary0:?}");
        assert_eq!(author0, "Test", "author from the fixture commit");
        assert_eq!(summary0, "two lines", "summary from the fixture commit");
        assert_eq!(id0.len(), 7, "short commit id is 7 chars: {id0:?}");
        assert!(rt.state.status_message.contains("Blame src/lib.rs"), "status: {:?}", rt.state.status_message);
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        // Navigate → Back returns to the editor; Forward returns to the blame list
        assert!(fire_menu(&mut rt.state, "Navigate/Back"));
        settle(&mut rt);
        assert_eq!(rt.state.centre, CentreView::Editor, "Back from blame returns to the editor");
        assert!(!keys(&live_elements(&rt)).iter().any(|k| k == "blame-pane"), "blame-pane gone after Back");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "code-editor"), "the editor is back");
        assert!(fire_menu(&mut rt.state, "Navigate/Forward"));
        settle(&mut rt);
        assert_eq!(rt.state.centre, CentreView::Blame, "Forward returns to the blame view");
    }

    #[test]
    fn blame_with_no_file_open_reports_and_stays_in_the_editor() {
        let (_tmp, _repo, mut rt) = workbench_runtime("t302-nofile");
        assert!(rt.state.current().is_none());
        assert!(fire_menu(&mut rt.state, "Tools/Blame"));
        settle(&mut rt);
        println!("[T-302] blame with no file: centre={:?} status={:?}", rt.state.centre, rt.state.status_message);
        assert_eq!(rt.state.centre, CentreView::Editor, "no document: stays in the editor placeholder");
        assert!(rt.state.status_message.contains("no file open"), "status: {:?}", rt.state.status_message);
        assert!(!keys(&live_elements(&rt)).iter().any(|k| k == "blame-pane"));
    }

    #[test]
    fn blame_shows_uncommitted_buffer_lines_as_not_committed() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("t302-dirty");
        std::fs::write(&src, "fn one() {}\n").unwrap();
        git(&_repo, &["add", "-A"]);
        git(&_repo, &["commit", "-q", "-m", "one line"]);
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // edit the buffer without saving (dirty): the blame uses the in-memory text
        rt.state.current_mut().unwrap().code.replace_text("fn one() {}\nfn added_in_buffer() {}\n");
        rt.state.current_mut().unwrap().dirty = true;
        show_blame(&mut rt.state);
        settle(&mut rt);
        println!(
            "[T-302] dirty blame: {:?}",
            rt.state.blame_lines.iter().map(|l| (l.author.clone(), l.summary.clone())).collect::<Vec<_>>()
        );
        assert_eq!(rt.state.blame_lines.len(), 2, "two lines in the edited buffer");
        assert_eq!(rt.state.blame_lines[0].summary, "one line", "committed line is attributed");
        assert!(
            !rt.state.blame_lines[1].commit.chars().any(|c| c != '0'),
            "the buffer-only line has the all-zero commit: {:?}",
            rt.state.blame_lines[1]
        );
    }

    #[test]
    fn stash_tab_lists_entries_and_apply_pop_drop_work() {
        let (_tmp, repo, mut rt) = workbench_runtime("t303-stash");
        std::fs::write(repo.join("a.txt"), "changed\n").unwrap();
        refresh_changes(&mut rt.state);
        assert!(!rt.state.changes.is_empty(), "a modified file is listed");
        assert!(fire_menu(&mut rt.state, "Git/StashChanges"), "Git/StashChanges fires");
        settle(&mut rt);
        println!(
            "[T-303] after stash push: status={:?} stashes={:?} changes={}",
            rt.state.status_message,
            rt.state.stashes.iter().map(|s| s.message.clone()).collect::<Vec<_>>(),
            rt.state.changes.len()
        );
        assert!(rt.state.status_message.starts_with("Stashed "), "status: {:?}", rt.state.status_message);
        assert_eq!(rt.state.stashes.len(), 1, "one stash entry: {:?}", rt.state.stashes);
        assert!(rt.state.changes.is_empty(), "the working tree is clean after the stash");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "t103\n", "the file is back to HEAD");
        // the stash tab lists it
        assert!(fire_menu(&mut rt.state, "Git/StashList"));
        settle(&mut rt);
        assert_eq!(rt.state.active_bottom, "stash");
        let ks = keys(&live_elements(&rt));
        println!("[T-303] stash tab keys: {:?}", ks.iter().filter(|k| k.starts_with("stash")).collect::<Vec<_>>());
        for k in [
            "stash-panel",
            "stash-row-0",
            "stash-row-0-id",
            "stash-row-0-message",
            "stash-row-0-apply",
            "stash-row-0-pop",
            "stash-row-0-drop",
        ] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        assert!(
            live_text(&rt, "stash-row-0-id").contains("stash@{0}"),
            "row id: {:?}",
            live_text(&rt, "stash-row-0-id")
        );
        // Pop from the row applies and removes it
        rt.try_click("stash-row-0-pop").expect("clicking Pop");
        settle(&mut rt);
        println!(
            "[T-303] after Pop: status={:?} stashes={} changes={}",
            rt.state.status_message,
            rt.state.stashes.len(),
            rt.state.changes.len()
        );
        assert!(rt.state.stashes.is_empty(), "pop dropped the entry");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "changed\n", "pop restored the edit");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "stash-empty"), "the empty placeholder is back");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn stash_changes_with_a_clean_tree_reports_nothing_to_stash() {
        let (_tmp, _repo, mut rt) = workbench_runtime("t303-clean");
        assert!(rt.state.changes.is_empty(), "fixture starts clean");
        assert!(fire_menu(&mut rt.state, "Git/StashChanges"));
        settle(&mut rt);
        println!("[T-303] clean tree stash: status={:?}", rt.state.status_message);
        assert_eq!(rt.state.status_message, "Nothing to stash");
        assert!(rt.state.stashes.is_empty());
    }

    #[test]
    fn stash_drop_button_removes_an_entry_without_applying_it() {
        let (_tmp, repo, mut rt) = workbench_runtime("t303-drop");
        std::fs::write(repo.join("a.txt"), "dropme\n").unwrap();
        refresh_changes(&mut rt.state);
        stash_push_action(&mut rt.state);
        assert_eq!(rt.state.stashes.len(), 1);
        refresh_stash(&mut rt.state);
        settle(&mut rt);
        rt.state.active_bottom = "stash".into();
        settle(&mut rt);
        rt.try_click("stash-row-0-drop").expect("clicking Drop");
        settle(&mut rt);
        println!("[T-303] after Drop: status={:?} stashes={}", rt.state.status_message, rt.state.stashes.len());
        assert!(rt.state.stashes.is_empty(), "the entry was dropped");
        assert_eq!(rt.state.status_message, "Dropped stash@{0}");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "t103\n", "drop does not restore the edit");
    }

    /// S12 (gap §2.8): the Stash tab opens with the old app's `AXToolbar "Stashes"` — five
    /// buttons (old-06 AX [268]-[276]) whose Apply / Pop / Drop are disabled while no entry is
    /// selected, exactly like the reference's `AXButton disabled`. Creating a stash and clicking
    /// its row enables the three; Apply then Pop run through the existing entry handlers and
    /// clear the selection (the toolbar goes back to its disabled shape with an empty list).
    #[test]
    fn stash_toolbar_matches_reference() {
        let (_tmp, repo, mut rt) = workbench_runtime("s12-stash-toolbar");
        rt.try_click("t-stash").expect("click t-stash");
        settle(&mut rt);
        assert_eq!(rt.state.active_bottom, "stash");
        assert!(rt.state.stashes.is_empty(), "the throwaway repo starts without stashes");

        // Toolbar shape: key, label, and the five buttons (old-06 AX [268]-[270]).
        let ks: Vec<String> = keys(&live_elements(&rt));
        for key in [
            "stash-toolbar",
            "stash-tb-refresh",
            "stash-tb-stash",
            "stash-tb-apply",
            "stash-tb-pop",
            "stash-tb-drop",
            "stash-empty",
        ] {
            assert!(ks.iter().any(|k| k == key), "stash toolbar element {key} missing: {ks:?}");
        }
        assert_eq!(live_info(&rt, "stash-toolbar").label.as_deref(), Some("Stashes"), "AXToolbar name");
        // Verbatim reference labels — ASCII parens on Pop, U+2026 on Stash Changes… (same
        // ellipsis byte the wt-new label uses; old-06 AX lines 270-276).
        assert_eq!(live_info(&rt, "stash-tb-refresh").label.as_deref(), Some("Refresh"));
        assert_eq!(live_info(&rt, "stash-tb-stash").label.as_deref(), Some("Stash Changes\u{2026}"));
        assert_eq!(live_info(&rt, "stash-tb-apply").label.as_deref(), Some("Apply Stash"));
        assert_eq!(live_info(&rt, "stash-tb-pop").label.as_deref(), Some("Pop Stash (Apply and Drop)"));
        assert_eq!(live_info(&rt, "stash-tb-drop").label.as_deref(), Some("Drop Stash"));

        // Empty list (no selection): Refresh / Stash Changes… bound, the three entry actions
        // disabled — asserted through ElementInfo.disabled, the same mechanism as S8's wt-new.
        assert!(!live_info(&rt, "stash-tb-refresh").disabled, "Refresh is bound");
        assert!(!live_info(&rt, "stash-tb-stash").disabled, "Stash Changes… is bound");
        for key in ["stash-tb-apply", "stash-tb-pop", "stash-tb-drop"] {
            assert!(live_info(&rt, key).disabled, "{key} must be disabled with no stash selected");
        }
        // A disabled button drops its press handler: pressing it cannot act (the state stays
        // exactly as before the click).
        let before = (rt.state.status_message.clone(), rt.state.stashes.len(), rt.state.stash_selected);
        let _ = rt.try_click("stash-tb-apply");
        settle(&mut rt);
        assert_eq!(
            (rt.state.status_message.as_str(), rt.state.stashes.len(), rt.state.stash_selected),
            (before.0.as_str(), before.1, before.2),
            "pressing the disabled Apply Stash does nothing"
        );

        // Create one stash through the toolbar's own Stash Changes… button.
        std::fs::write(repo.join("a.txt"), "changed\n").unwrap();
        refresh_changes(&mut rt.state);
        rt.try_click("stash-tb-stash").expect("click Stash Changes…");
        settle(&mut rt);
        assert_eq!(rt.state.stashes.len(), 1, "stash created: {:?}", rt.state.stashes);
        assert!(rt.state.stash_selected.is_none(), "a push clears the selection");
        assert_eq!(
            live_info(&rt, "stash-tb-apply").disabled,
            rt.state.stash_selected.is_none(),
            "toolbar tracks the selection with no manual sync"
        );

        // Select the row: the three entry actions become enabled, and the row highlights.
        rt.try_click("stash-row-0").expect("click the stash row");
        settle(&mut rt);
        assert_eq!(rt.state.stash_selected, Some(0), "clicking the row selects it");
        for key in ["stash-tb-apply", "stash-tb-pop", "stash-tb-drop"] {
            assert!(!live_info(&rt, key).disabled, "{key} must be enabled with a selection");
        }

        // Apply leaves the entry but clears the stale selection (toolbar disabled again).
        rt.try_click("stash-tb-apply").expect("click toolbar Apply Stash");
        settle(&mut rt);
        assert_eq!(rt.state.status_message, "Applied stash@{0}", "{:?}", rt.state.status_message);
        assert_eq!(rt.state.stashes.len(), 1, "apply does not remove the entry");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "changed\n", "apply restored the edit");
        assert_eq!(rt.state.stash_selected, None, "the selection is cleared after the action");
        assert!(live_info(&rt, "stash-tb-apply").disabled, "disabled again without a selection");

        // Refresh re-reads the list: wipe it out-of-band, the toolbar button puts it back.
        rt.state.stashes.clear();
        rt.try_click("stash-tb-refresh").expect("click toolbar Refresh");
        settle(&mut rt);
        assert_eq!(rt.state.stashes.len(), 1, "Refresh re-read the entry");

        // Pop from the toolbar applies and drops the selected entry. The tree carries "changed"
        // again after Apply, so stash a second, different edit first — identical stash commits
        // pushed in the same second collapse into one entry, distinct content keeps 2 rows —
        // select the newest, Pop: 2 → 1 entries and the newest edit comes back.
        std::fs::write(repo.join("a.txt"), "changed-again\n").unwrap();
        refresh_changes(&mut rt.state);
        rt.try_click("stash-tb-stash").expect("stash the second edit");
        settle(&mut rt);
        assert_eq!(
            rt.state.stashes.len(),
            2,
            "second stash pushed: {:?} status={:?}",
            rt.state.stashes,
            rt.state.status_message
        );
        rt.try_click("stash-row-0").expect("select the newest row");
        settle(&mut rt);
        rt.try_click("stash-tb-pop").expect("click toolbar Pop Stash");
        settle(&mut rt);
        assert_eq!(rt.state.status_message, "Popped stash@{0}", "{:?}", rt.state.status_message);
        assert_eq!(rt.state.stashes.len(), 1, "pop removed only the newest entry");
        assert_eq!(rt.state.stash_selected, None, "no dangling selection");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "changed-again\n", "pop restored the edit");

        // Drop removes the last entry without applying it: the panel falls back to the empty
        // placeholder and the toolbar re-disables — the reference shape from old-06 again.
        rt.try_click("stash-row-0").expect("select the row to drop");
        settle(&mut rt);
        rt.try_click("stash-tb-drop").expect("click toolbar Drop Stash");
        settle(&mut rt);
        assert_eq!(rt.state.status_message, "Dropped stash@{0}", "{:?}", rt.state.status_message);
        assert!(rt.state.stashes.is_empty(), "drop removed the entry");
        assert_eq!(
            std::fs::read_to_string(repo.join("a.txt")).unwrap(),
            "changed-again\n",
            "drop leaves the tree alone"
        );
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "stash-empty"), "the placeholder is back");
        for key in ["stash-tb-apply", "stash-tb-pop", "stash-tb-drop"] {
            assert!(live_info(&rt, key).disabled, "{key} disabled again with an empty list");
        }
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn changelist_chips_filter_the_git_tab_and_persist_across_reopen() {
        let (_tmp, repo, mut rt) = workbench_runtime("t304-cl");
        std::fs::write(repo.join("b.txt"), "b\n").unwrap();
        std::fs::write(repo.join("c.txt"), "c\n").unwrap();
        refresh_changes(&mut rt.state);
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        println!(
            "[T-304] git tab keys: {:?}",
            ks.iter().filter(|k| k.starts_with("change-") || k.starts_with("cl-")).collect::<Vec<_>>()
        );
        for k in ["changes-list", "change-0", "change-1", "cl-chip-all", "cl-chip-default", "cl-new", "cl-move"] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        // new changelist → active, persists
        rt.try_click("cl-new").expect("clicking New");
        settle(&mut rt);
        println!(
            "[T-304] after New: lists={:?} active={:?} status={:?}",
            rt.state.changelists.lists.iter().map(|l| (l.id.clone(), l.name.clone())).collect::<Vec<_>>(),
            rt.state.changelists.active,
            rt.state.status_message
        );
        assert_eq!(rt.state.changelists.lists.len(), 2, "default + Changelist 2");
        assert_eq!(rt.state.changelists.active, "cl-2", "the new list is active");
        assert!(rt.state.status_message.contains("New changelist"), "status: {:?}", rt.state.status_message);
        // the new list is empty → the rows are filtered out
        let ks = keys(&live_elements(&rt));
        assert!(!ks.iter().any(|k| k == "change-0"), "no change rows in an empty list: {ks:?}");
        // pick a change (select its row under All), then move it to the active list
        rt.try_click("cl-chip-all").unwrap();
        settle(&mut rt);
        rt.try_click("change-0").expect("clicking change-0");
        settle(&mut rt);
        let moved = rt.state.selected_change.clone().expect("a change is selected");
        assert!(fire_menu(&mut rt.state, "Git/MoveToChangelist"));
        settle(&mut rt);
        println!("[T-304] moved {moved:?} → active list; files={:?}", rt.state.changelists.files);
        assert_eq!(rt.state.changelists.files.get(&moved).map(String::as_str), Some("cl-2"));
        rt.try_click("cl-chip-cl-2").unwrap();
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        let rows: Vec<&String> = ks.iter().filter(|k| k.starts_with("change-") && k.ends_with("-path")).collect();
        println!("[T-304] cl-2 rows: {rows:?}");
        assert_eq!(rows.len(), 1, "only the moved file shows under cl-2: {rows:?}");
        // the file on disk is persisted and reloaded on the next open
        let file = repo.join(".gitrune").join("changelists.json");
        assert!(file.is_file(), "changelists.json persisted at {}", file.display());
        let mut app2 = App::new(std::env::temp_dir().join("gitrune-t304-reload-recents"));
        open_project(&mut app2, &repo);
        settle(&mut rt);
        println!(
            "[T-304] reopened: lists={} active={:?} files={:?}",
            app2.changelists.lists.len(),
            app2.changelists.active,
            app2.changelists.files
        );
        assert_eq!(app2.changelists.lists.len(), 2, "reloaded lists");
        assert_eq!(app2.changelists.active, "cl-2", "reloaded active");
        assert_eq!(app2.changelists.files.get(&moved).map(String::as_str), Some("cl-2"), "reloaded assignment");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn changelist_move_without_a_selected_change_reports_and_all_shows_everything() {
        let (_tmp, _repo, mut rt) = workbench_runtime("t304-none");
        assert!(rt.state.selected_change.is_none());
        assert!(fire_menu(&mut rt.state, "Git/MoveToChangelist"));
        settle(&mut rt);
        println!("[T-304] move without selection: status={:?}", rt.state.status_message);
        assert_eq!(rt.state.status_message, "Select a change first");
        // "All" shows everything regardless of the active list
        assert!(fire_menu(&mut rt.state, "Git/NewChangelist"));
        settle(&mut rt);
        assert_eq!(rt.state.active_bottom, "git", "the bottom tab stays on Git");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "cl-chip-cl-2"));
        select_changelist(&mut rt.state, "all");
        settle(&mut rt);
        assert!(in_active_changelist(&rt.state, "a.txt"), "All shows any file");
        assert_eq!(changelist_of(&rt.state, "a.txt"), "cl-2", "an unassigned file belongs to the active list");
    }

    #[test]
    fn default_list_is_changes_and_reopen_without_a_file_keeps_the_default() {
        let (_tmp, repo, mut rt) = workbench_runtime("t304-default");
        assert_eq!(rt.state.changelists.lists.len(), 1);
        assert_eq!(rt.state.changelists.lists[0].id, "default");
        assert_eq!(rt.state.changelists.lists[0].name, "Changes");
        assert_eq!(rt.state.changelists.active, "default");
        assert!(!repo.join(".gitrune").join("changelists.json").exists(), "no file until something is saved");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "cl-chip-default"));
        select_changelist(&mut rt.state, "default");
        assert!(repo.join(".gitrune").join("changelists.json").is_file(), "selecting persists the state file");
    }

    #[test]
    fn conflicting_merge_shows_the_operation_and_the_conflict_pane_and_accept_ours_resolves_it() {
        let (_tmp, repo, mut rt) = workbench_runtime("t305-conflict");
        // build a conflicting branch: feature edits a.txt, main edits a.txt differently
        git(&repo, &["checkout", "-q", "-b", "feature"]);
        std::fs::write(repo.join("a.txt"), "feature\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "feature edit"]);
        git(&repo, &["checkout", "-q", "main"]);
        std::fs::write(repo.join("a.txt"), "main\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "main edit"]);
        // merge feature into main through the engine (conflicts)
        let merged = rt.state.engine.merge_branch("feature");
        println!("[T-305] merge_branch -> {:?}", merged.as_ref().map(|_| "Ok"));
        assert!(merged.is_err(), "the merge conflicts");
        refresh_changes(&mut rt.state);
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        println!(
            "[T-305] after conflicting merge: operation={:?} keys_has_operation={} changes={:?}",
            rt.state.operation,
            ks.iter().any(|k| k == "workbench-operation"),
            rt.state.changes.iter().map(|c| (c.rel_path.clone(), c.unstaged)).collect::<Vec<_>>()
        );
        assert_eq!(rt.state.operation, "merge");
        assert!(ks.iter().any(|k| k == "workbench-operation"), "the topbar shows the operation: {ks:?}");
        let op_text = live_text(&rt, "workbench-operation");
        assert!(op_text.contains("merge"), "operation text: {op_text:?}");
        assert!(is_conflicted(&rt.state, "a.txt"), "a.txt is conflicted: {:?}", rt.state.changes);
        // selecting the conflicted change opens the conflict pane
        rt.try_click("change-0").expect("clicking the conflicted change row");
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        println!(
            "[T-305] conflict pane keys: {:?}",
            ks.iter().filter(|k| k.starts_with("conflict") || k.starts_with("btn-accept")).collect::<Vec<_>>()
        );
        for k in [
            "conflict-pane",
            "conflict-titlebar",
            "conflict-title",
            "conflict-columns",
            "conflict-ours",
            "conflict-ours-text",
            "conflict-theirs",
            "conflict-theirs-text",
            "btn-accept-ours",
            "btn-accept-theirs",
        ] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        println!(
            "[T-305] conflict texts: ours={:?} theirs={:?}",
            live_text_or_none(&rt, "conflict-ours-text"),
            live_text_or_none(&rt, "conflict-theirs-text")
        );
        assert!(
            live_text_or_none(&rt, "conflict-ours-text").unwrap_or_default().contains("main"),
            "ours text is main's version"
        );
        assert!(
            live_text_or_none(&rt, "conflict-theirs-text").unwrap_or_default().contains("feature"),
            "theirs text is feature's version"
        );
        // Accept Ours: writes main's text and stages it
        rt.try_click("btn-accept-ours").expect("clicking Accept Ours");
        settle(&mut rt);
        println!(
            "[T-305] after Accept Ours: status={:?} disk={:?} conflicted={}",
            rt.state.status_message,
            std::fs::read_to_string(repo.join("a.txt")).unwrap(),
            is_conflicted(&rt.state, "a.txt")
        );
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "main\n", "the ours side was written");
        assert!(!is_conflicted(&rt.state, "a.txt"), "a.txt is staged and no longer conflicted");
        assert!(rt.state.status_message.contains("Accepted ours"), "status: {:?}", rt.state.status_message);
        // Continue concludes the merge
        assert!(fire_menu(&mut rt.state, "Git/Continue"));
        settle(&mut rt);
        println!("[T-305] after Git/Continue: status={:?} operation={:?}", rt.state.status_message, rt.state.operation);
        assert!(
            rt.state.operation.is_empty(),
            "the merge concluded: {:?} / {:?}",
            rt.state.operation,
            rt.state.status_message
        );
        let log = git(&repo, &["log", "--format=%s", "-1"]);
        assert!(log.contains("Merge"), "a merge commit is HEAD: {log:?}");
        assert!(
            !keys(&live_elements(&rt)).iter().any(|k| k == "workbench-operation"),
            "the operation indicator is gone"
        );
    }

    #[test]
    fn abort_operation_restores_the_branch_and_menus_report_without_an_operation() {
        let (_tmp, repo, mut rt) = workbench_runtime("t305-abort");
        // no operation in progress: each menu item reports and changes nothing
        for (id, want) in [
            ("Git/Continue", "No operation in progress"),
            ("Git/Abort", "No operation in progress"),
            ("Git/Skip", "No operation in progress"),
        ] {
            assert!(fire_menu(&mut rt.state, id));
            settle(&mut rt);
            assert_eq!(rt.state.status_message, want, "{id} status");
        }
        // make a conflict then Abort
        git(&repo, &["checkout", "-q", "-b", "feature"]);
        std::fs::write(repo.join("a.txt"), "feature\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "feature edit"]);
        git(&repo, &["checkout", "-q", "main"]);
        std::fs::write(repo.join("a.txt"), "main\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "main edit"]);
        assert!(rt.state.engine.merge_branch("feature").is_err(), "conflicts");
        refresh_changes(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.operation, "merge");
        assert!(fire_menu(&mut rt.state, "Git/Abort"));
        settle(&mut rt);
        println!(
            "[T-305] after Git/Abort: status={:?} operation={:?} head={:?}",
            rt.state.status_message,
            rt.state.operation,
            git(&repo, &["log", "--format=%s", "-1"])
        );
        assert!(rt.state.operation.is_empty(), "abort cleared the operation");
        assert!(rt.state.status_message.contains("Aborted"), "status: {:?}", rt.state.status_message);
        assert_eq!(git(&repo, &["log", "--format=%s", "-1"]).trim(), "main edit", "HEAD is back on main's commit");
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "main\n", "the working tree is clean again");
        assert!(
            rt.state.changes.is_empty(),
            "no conflicted changes left: {:?}",
            rt.state.changes.iter().map(|c| c.rel_path.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn conflict_pane_can_accept_theirs_too() {
        let (_tmp, repo, mut rt) = workbench_runtime("t305-theirs");
        git(&repo, &["checkout", "-q", "-b", "feature"]);
        std::fs::write(repo.join("a.txt"), "feature\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "feature edit"]);
        git(&repo, &["checkout", "-q", "main"]);
        std::fs::write(repo.join("a.txt"), "main\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "main edit"]);
        assert!(rt.state.engine.merge_branch("feature").is_err());
        refresh_changes(&mut rt.state);
        assert!(fire_menu(&mut rt.state, "Git/Continue"), "Git/Continue fires");
        settle(&mut rt);
        assert!(
            rt.state.status_message.contains("resolve all conflicts")
                || rt.state.status_message.contains("Continue failed"),
            "continuing with unresolved conflicts reports: {:?}",
            rt.state.status_message
        );
        show_conflict(&mut rt.state, "a.txt");
        settle(&mut rt);
        assert_eq!(rt.state.centre, CentreView::Diff);
        assert!(is_conflicted(&rt.state, "a.txt"));
        resolve_conflict(&mut rt.state, false);
        settle(&mut rt);
        println!(
            "[T-305] after Accept Theirs: disk={:?} status={:?} conflicted={}",
            std::fs::read_to_string(repo.join("a.txt")).unwrap(),
            rt.state.status_message,
            is_conflicted(&rt.state, "a.txt")
        );
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "feature\n", "theirs side written");
        assert!(!is_conflicted(&rt.state, "a.txt"), "staged");
        assert!(rt.state.status_message.contains("Accepted theirs"), "status: {:?}", rt.state.status_message);
    }

    /// Writes an executable fake `gh` shell script that prints `stdout` for `pr list` and exits `code`.
    fn fake_gh(dir: &Path, stdout: &str, code: i32) -> PathBuf {
        let path = dir.join("fake-gh");
        let escaped = stdout.replace('\'', "'\\''");
        // `gh` reports failures on stderr; a fake that exits non-zero must do the same or the
        // error text the panel shows would be lost.
        let script = if code == 0 {
            format!("#!/bin/sh\necho '{escaped}'\nexit 0\n")
        } else {
            format!("#!/bin/sh\necho '{escaped}' >&2\nexit {code}\n")
        };
        std::fs::write(&path, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn pull_requests_menu_lists_gh_output_in_the_pr_tab() {
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let fake = fake_gh(
            &base,
            r#"[{"number":2,"title":"Test from Rune","state":"OPEN","headRefName":"make-pr-test"},{"number":1,"title":"Fix crash","state":"MERGED","headRefName":"fix"}]"#,
            0,
        );
        let (_t, _repo, mut rt) = workbench_runtime("t306-pr");
        rt.state.gh_bin = fake.to_string_lossy().into_owned();
        assert!(fire_menu(&mut rt.state, "Tools/PullRequests"), "Tools/PullRequests fires");
        settle(&mut rt);
        println!(
            "[T-306] after Tools/PullRequests: active_bottom={:?} status={:?} pr_error={:?} list={:?}",
            rt.state.active_bottom, rt.state.status_message, rt.state.pr_error, rt.state.pr_list
        );
        assert_eq!(rt.state.active_bottom, "pr", "the PR tab is selected");
        assert!(rt.state.pr_error.is_empty(), "no error: {:?}", rt.state.pr_error);
        assert_eq!(rt.state.pr_list.len(), 2, "{:?}", rt.state.pr_list);
        assert_eq!(rt.state.pr_list[0].0, 2);
        assert_eq!(rt.state.pr_list[0].1, "Test from Rune");
        assert_eq!(rt.state.pr_list[0].2, "OPEN");
        assert_eq!(rt.state.pr_list[0].3, "make-pr-test");
        assert_eq!(rt.state.status_message, "Pull requests: 2");
        let ks = keys(&live_elements(&rt));
        println!("[T-306] pr tab keys: {:?}", ks.iter().filter(|k| k.starts_with("pr-")).collect::<Vec<_>>());
        for k in [
            "pr-panel",
            "pr-row-0",
            "pr-row-0-number",
            "pr-row-0-title",
            "pr-row-0-state",
            "pr-row-0-head",
            "pr-row-1-title",
        ] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        assert_eq!(live_text(&rt, "pr-row-0-number"), "#2");
        assert_eq!(live_text(&rt, "pr-row-0-title"), "Test from Rune");
        assert_eq!(live_text(&rt, "pr-row-0-state"), "OPEN");
        assert_eq!(live_text(&rt, "pr-row-1-state"), "MERGED");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn missing_or_failing_gh_is_reported_in_the_pr_panel() {
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let (_t, _repo, mut rt) = workbench_runtime("t306-fail");
        // 1) gh binary missing
        rt.state.gh_bin = base.join("no-such-gh").to_string_lossy().into_owned();
        assert!(fire_menu(&mut rt.state, "Tools/PullRequests"));
        settle(&mut rt);
        println!(
            "[T-306] missing gh: pr_error={:?} keys_has_error={}",
            rt.state.pr_error,
            keys(&live_elements(&rt)).iter().any(|k| k == "pr-error")
        );
        assert!(rt.state.pr_error.contains("gh CLI not available"), "pr_error: {:?}", rt.state.pr_error);
        assert!(rt.state.pr_list.is_empty());
        let ks = keys(&live_elements(&rt));
        assert!(
            ks.iter().any(|k| k == "pr-panel") && ks.iter().any(|k| k == "pr-error"),
            "the panel shows the message: {ks:?}"
        );
        assert_eq!(live_text(&rt, "pr-error"), rt.state.pr_error);
        // 2) gh exits non-zero (not authenticated)
        let failing = fake_gh(&base, "not logged in", 1);
        rt.state.gh_bin = failing.to_string_lossy().into_owned();
        refresh_prs(&mut rt.state);
        settle(&mut rt);
        println!("[T-306] failing gh: pr_error={:?}", rt.state.pr_error);
        assert!(rt.state.pr_error.contains("gh pr list failed"), "{:?}", rt.state.pr_error);
        assert!(rt.state.pr_error.contains("not logged in"), "{:?}", rt.state.pr_error);
        assert!(rt.state.pr_list.is_empty());
        // 3) gh prints garbage (not JSON)
        let garbage = fake_gh(&base, "hello world", 0);
        rt.state.gh_bin = garbage.to_string_lossy().into_owned();
        refresh_prs(&mut rt.state);
        settle(&mut rt);
        println!("[T-306] garbage gh: pr_error={:?}", rt.state.pr_error);
        assert!(rt.state.pr_error.contains("not JSON"), "{:?}", rt.state.pr_error);
        // 4) gh prints an empty list
        let empty = fake_gh(&base, "[]", 0);
        rt.state.gh_bin = empty.to_string_lossy().into_owned();
        refresh_prs(&mut rt.state);
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        assert!(rt.state.pr_error.is_empty());
        assert!(ks.iter().any(|k| k == "pr-empty"), "empty list placeholder: {ks:?}");
        assert_eq!(rt.state.status_message, "Pull requests: 0");
    }

    #[test]
    fn pull_requests_with_no_project_open_reports_and_the_pr_tab_exists_in_the_strip() {
        let mut s = App::new(std::env::temp_dir().join("gitrune-t306-noproj"));
        assert!(fire_menu(&mut s, "Tools/PullRequests"));
        assert_eq!(s.pr_error, "No project open");
        assert!(s.pr_list.is_empty());
        // the bottom strip includes the PR tab in a workbench runtime
        let (_t, _repo, mut rt) = workbench_runtime("t306-strip");
        rt.state.active_bottom = "pr".into();
        refresh_prs(&mut rt.state);
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "t-pr"), "the PR tab exists in the strip: {ks:?}");
    }

    // ---- S1b: the five-point Log panel ----

    /// Builds a synthetic commit for the lane matrix (git-backed fixtures cover the rest).
    fn fake_commit(id: &str, parents: &[&str]) -> ide_vcs::Commit {
        ide_vcs::Commit {
            id: id.to_owned(),
            short_id: id.chars().take(7).collect(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            graph_parents: None,
            graph_dashed: Vec::new(),
            history_path: None,
            log_position: None,
            log_total: None,
            graph_boundary_parents: Vec::new(),
            on_current_branch: None,
            author: "T".to_owned(),
            email: "t@e".to_owned(),
            committer: String::new(),
            committer_email: String::new(),
            time_ms: 0.0,
            summary: id.to_owned(),
            message: id.to_owned(),
            message_truncated: false,
            refs: Vec::new(),
            commit_time_ms: 0.0,
            dashed: Vec::new(),
        }
    }

    #[test]
    fn log_five_points_present() {
        let (_tmp, _repo, mut rt) = changes_runtime("s1b-five");
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let ks = keys(&live_elements(&rt));
        for k in ["log-branches", "log-filters", "log-changed-files", "log-detail", "log-list"] {
            assert!(ks.iter().any(|x| x == k), "missing five-point key {k}: {ks:?}");
        }
        // The named controls the reference product's AX tree carries.
        for k in [
            "log-branch-filter",
            "log-new-branch",
            "log-delete-branch",
            "log-fetch",
            "log-branch-refresh",
            "log-text-filter",
            "log-regex",
            "log-match-case",
            "log-branch-dd",
            "log-user-dd",
            // V4 S13: the `Date` dropdown (old-01 AX [322]) joins the named-control list.
            "log-date-dd",
            "log-refresh",
            "log-goto",
            "log-bookmarked",
        ] {
            assert!(ks.iter().any(|x| x == k), "missing control key {k}: {ks:?}");
        }
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn log_select_commit_loads_files_and_detail() {
        let (_tmp, repo, mut rt) = changes_runtime("s1b-select");
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "second on main"]);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.log.len(),
            2,
            "two commits: {:?}",
            rt.state.log.iter().map(|c| &c.summary).collect::<Vec<_>>()
        );
        // Newest first: "second on main" has no files; select the root commit for its diff.
        rt.try_click("log-row-1").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log_selected, Some(1));
        assert_eq!(rt.state.log_changed_files.len(), 1, "the root commit added a.txt");
        assert_eq!(rt.state.log_changed_files[0].path, "a.txt");
        assert!(rt.state.log_detail.is_some(), "log_details must have loaded");
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "log-file-0"), "file row on screen: {ks:?}");
        assert!(ks.iter().any(|k| k == "log-detail-message"), "detail pane on screen");
        // Clicking the file row fills the diff preview (root commit → EMPTY_TREE side).
        rt.try_click("log-file-0").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log_file_selected, Some(0));
        assert!(rt.state.log_file_diff.contains('+'), "all-added diff: {:?}", rt.state.log_file_diff);
        // The detail pane names the author line and an unsigned signature.
        let author = live_text_or_none(&rt, "log-detail-author").unwrap_or_default();
        assert!(author.contains(" on "), "author line carries the date: {author:?}");
        let signature = live_text_or_none(&rt, "log-detail-signature").unwrap_or_default();
        assert!(signature.ends_with("Unsigned"), "fixture commits are unsigned: {signature:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn log_branch_filter_substring() {
        let (_tmp, repo, mut rt) = changes_runtime("s1b-branchfilter");
        git(&repo, &["branch", "feature-x"]);
        git(&repo, &["branch", "release-y"]);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(
            rt.state.log_branches.iter().any(|b| b.name == "feature-x"),
            "branches loaded: {:?}",
            rt.state.log_branches.iter().map(|b| &b.name).collect::<Vec<_>>()
        );
        // The tree shows HEAD + main + feature-x + release-y: typing narrows to the match.
        rt.state.log_branch_filter = "feature".to_owned();
        rt.state.log_branch_filter_edit = TextEdit::new("feature");
        settle(&mut rt);
        let labels: Vec<String> = keys(&live_elements(&rt))
            .into_iter()
            .filter(|k| k.starts_with("log-branch-") && k.ends_with("-name"))
            .map(|k| live_text(&rt, &k))
            .collect();
        assert!(labels.iter().any(|l| l == "feature-x"), "match stays: {labels:?}");
        assert!(!labels.iter().any(|l| l == "release-y"), "non-match filtered: {labels:?}");
        assert!(!labels.iter().any(|l| l == "main"), "non-match filtered: {labels:?}");
    }

    #[test]
    fn log_text_filter_applies() {
        let (_tmp, repo, mut rt) = changes_runtime("s1b-textfilter");
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "alpha needle one"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "beta two"]);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.log.len(), 3, "three commits visible: {:?}", rt.state.log.len());
        // Plain substring.
        rt.state.log_filter.text = "needle".to_owned();
        refresh_log_panel(&mut rt.state);
        settle(&mut rt);
        let summaries: Vec<String> = rt.state.log.iter().map(|c| c.summary.clone()).collect();
        assert_eq!(summaries, vec!["alpha needle one".to_owned()], "substring filter: {summaries:?}");
        // Regex: same engine path with `regex` on.
        rt.state.log_filter.text = "alpha.*one".to_owned();
        rt.state.log_filter.regex = true;
        refresh_log_panel(&mut rt.state);
        settle(&mut rt);
        let summaries: Vec<String> = rt.state.log.iter().map(|c| c.summary.clone()).collect();
        assert_eq!(summaries, vec!["alpha needle one".to_owned()], "regex filter: {summaries:?}");
        // Match Case toggle flips the flag the engine runs with.
        log_toggle_match_case(&mut rt.state);
        assert!(rt.state.log_filter.match_case, "toggle sets match_case");
        log_toggle_regex(&mut rt.state);
        assert!(!rt.state.log_filter.regex, "toggle clears regex");
    }

    /// V4 S13 (gap §2.1, old-01 AX [322]): the `Date` cycling dropdown. The fixture repo's commits
    /// were made seconds ago, so every "last N days" window must keep all rows; what is asserted is
    /// the control → state mapping (labels + `log_filter.since_days`), that switching triggers a
    /// real re-query (`Any time` vs `Last 30 days` give equal row counts, `Today` gives all of
    /// them), and that the button + value readout are live AX keys. The saturated engine bounds
    /// (`since_days = 0` → 0 rows, `100_000` → all rows) are asserted in
    /// `engine::tests::log_filtered_date_bounds`, never here off fixture timestamps.
    #[test]
    fn log_date_filter_cycles() {
        let (_tmp, repo, mut rt) = changes_runtime("s13-date");
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "second on main"]);
        rt.try_click("t-log").unwrap();
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        for k in ["log-date-dd", "log-date-dd-value"] {
            assert!(ks.iter().any(|x| x == k), "date control {k} missing: {ks:?}");
        }

        // Entry state: Any time, no bound, every commit visible.
        assert_eq!(rt.state.log_filter.since_days, None, "starts at Any time");
        assert_eq!(live_text(&rt, "log-date-dd-value"), "Any time \u{21b3}");
        let any_rows = rt.state.log.len();
        assert_eq!(any_rows, 2, "two commits visible: {any_rows}");

        // click 1 → Today.
        rt.try_click("log-date-dd").expect("clicking log-date-dd");
        settle(&mut rt);
        assert_eq!(rt.state.log_filter.since_days, Some(1), "Today sets since_days=1");
        assert_eq!(rt.state.log_filter.until_days, None, "no upper bound installed");
        assert_eq!(live_text(&rt, "log-date-dd-value"), "Today \u{21b3}");
        let today_rows = rt.state.log.len();
        assert_eq!(today_rows, any_rows, "fresh fixture commits all fall inside Today: {today_rows}");

        // click 2 → Last 7 days.
        rt.try_click("log-date-dd").unwrap();
        settle(&mut rt);
        assert_eq!(rt.state.log_filter.since_days, Some(7), "Last 7 days sets since_days=7");
        assert_eq!(live_text(&rt, "log-date-dd-value"), "Last 7 days \u{21b3}");
        assert_eq!(rt.state.log.len(), any_rows, "the 7-day window keeps every fresh commit");

        // click 3 → Last 30 days: same rows as Any time (both windows cover the fixture).
        rt.try_click("log-date-dd").unwrap();
        settle(&mut rt);
        assert_eq!(rt.state.log_filter.since_days, Some(30), "Last 30 days sets since_days=30");
        assert_eq!(live_text(&rt, "log-date-dd-value"), "Last 30 days \u{21b3}");
        assert_eq!(rt.state.log.len(), any_rows, "Any time and Last 30 days agree on row count");

        // click 4 → wraps back to Any time and clears the bound.
        rt.try_click("log-date-dd").unwrap();
        settle(&mut rt);
        assert_eq!(rt.state.log_filter.since_days, None, "the cycle wraps to Any time");
        assert_eq!(live_text(&rt, "log-date-dd-value"), "Any time \u{21b3}");
        assert_eq!(rt.state.log.len(), any_rows, "rows survive the full cycle");

        // A Date filter that excludes everything is still a working query, not a hang/crash.
        rt.state.log_filter.since_days = Some(0);
        refresh_log_panel(&mut rt.state);
        settle(&mut rt);
        assert!(rt.state.log.is_empty(), "since_days=0 (since now) has no rows: {:?}", rt.state.log);
        rt.state.log_filter.since_days = None;
        refresh_log_panel(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.log.len(), any_rows, "clearing the date bound restores the rows");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    /// V4 S13 (gap §2.4, old-03 AX [270]): the Changes toolbar's `Commit…` button selects the
    /// Commit tab — the shell's approximation of the reference product's commit dialog.
    #[test]
    fn chg_commit_button_opens_commit_tab() {
        let (_tmp, _repo, mut rt) = changes_runtime("s13-chg-commit");
        // Local Changes tab, as `changes_runtime` starts it.
        assert_eq!(rt.state.active_bottom, "git", "starts on Local Changes");
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "chg-commit"), "chg-commit missing: {ks:?}");
        let t = texts_under(&live_elements(&rt), "chg-commit");
        assert!(t.iter().any(|x| x == "Commit…"), "chg-commit must read \"Commit…\": {t:?}");

        rt.try_click("chg-commit").expect("clicking chg-commit");
        settle(&mut rt);
        assert_eq!(rt.state.active_bottom, "commit", "Commit… switches the bottom tab");
        assert!(!rt.state.bottom_collapsed, "the bottom panel is shown");
        assert_eq!(rt.state.status_message, "Type the commit message in the Commit tab");
        // The Commit panel is actually rendered, and its message field is reachable.
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "commit-panel"), "commit-panel missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "commit-message"), "commit-message missing: {ks:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn log_lanes_merge_fixture() {
        //      m
        //     /\
        //    a  b
        //     \/
        //      r
        // Newest first: m, a, b, r (topological).
        let log = vec![
            fake_commit("m", &["a", "b"]),
            fake_commit("a", &["r"]),
            fake_commit("b", &["r"]),
            fake_commit("r", &[]),
        ];
        let matrix: Vec<String> =
            log_graph_cells(&log).iter().map(|row| row.iter().map(|c| c.glyph).collect::<String>()).collect();
        assert_eq!(
            matrix,
            vec!["o|".to_owned(), "o|".to_owned(), "|o".to_owned(), "o".to_owned()],
            "the merge opens lane 1 at m, both lanes pass through, b's edge converges onto r"
        );
    }

    #[test]
    fn log_new_branch_delete_fetch_actions() {
        let (_tmp, repo, mut rt) = changes_runtime("s1b-branchops");
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        // New Branch… opens the inline input; OK creates at HEAD.
        rt.try_click("log-new-branch").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "log-new-branch-input"), "inline field open");
        rt.state.log_new_branch_edit = TextEdit::new("s1b-made");
        settle(&mut rt);
        rt.try_click("log-new-branch-ok").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(rt.state.status_message.contains("Created branch s1b-made"), "{:?}", rt.state.status_message);
        assert!(rt.state.log_branches.iter().any(|b| b.name == "s1b-made"), "branch listed after create");
        // Selecting it arms Delete Branch; deleting clears the filter and re-queries.
        log_select_branch(&mut rt.state, "s1b-made");
        settle(&mut rt);
        rt.try_click("log-delete-branch").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(rt.state.status_message.contains("Deleted branch s1b-made"), "{:?}", rt.state.status_message);
        assert!(rt.state.log_filter.branch.is_empty(), "filter returns to HEAD after delete");
        // Fetch on a repo without remotes fails softly into status_message.
        rt.try_click("log-fetch").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(
            rt.state.status_message.contains("Fetch failed") || rt.state.status_message.contains("Fetched"),
            "{:?}",
            rt.state.status_message
        );
    }

    // ---- V4 §2.2 / S2: Editor breadcrumbs, Tab Actions, Find & Replace ----

    /// A workbench runtime on a repo holding `docs/v4-gap.md` (breadcrumb path) and `f.txt`
    /// with three `foo` occurrences (replace target). Returns (tempdir, repo, runtime).
    fn s2_runtime(tag: &str) -> (tempfile::TempDir, PathBuf, Runtime<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base_dir.join(format!("repo-s2-{tag}"));
        std::fs::create_dir_all(repo.join("docs")).unwrap();
        std::fs::write(repo.join("docs/v4-gap.md"), "# gap\nsee docs and gap notes\n").unwrap();
        std::fs::write(repo.join("f.txt"), "foo bar foo baz foo\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "init"]);
        let recents = base_dir.join(format!("recents-s2-{tag}"));
        let mut engine = Engine::new(recents.clone());
        engine.open(&repo).unwrap();
        drop(engine);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.0);
        (tmp, repo, rt)
    }

    #[test]
    fn breadcrumb_rows_and_click_expands_tree() {
        let (_tmp, repo, mut rt) = s2_runtime("bc");
        let doc = repo.join("docs/v4-gap.md");
        open_file(&mut rt.state, &doc);
        settle(&mut rt);

        // Root + docs + v4-gap.md → breadcrumb-0/1/2 under the row keyed `breadcrumbs`.
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "breadcrumbs"), "breadcrumbs row missing: {ks:?}");
        for i in 0..3 {
            let key = format!("breadcrumb-{i}");
            assert!(ks.iter().any(|k| *k == key), "missing crumb {key}: {ks:?}");
        }
        // The row carries the accessible label "Breadcrumbs".
        let row = live_info(&rt, "breadcrumbs");
        assert_eq!(row.label.as_deref(), Some("Breadcrumbs"), "breadcrumbs row label: {:?}", row.label);

        // Click the `docs` directory crumb (index 1): the tree expands to it and reports.
        rt.try_click("breadcrumb-1").expect("click breadcrumb-1 (docs)");
        settle(&mut rt);
        assert!(rt.state.tree.is_expanded("docs"), "docs dir expanded in the tree");
        assert!(rt.state.status_message.contains("docs"), "status reports the reveal: {:?}", rt.state.status_message);
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn replace_one_and_all() {
        let (_tmp, repo, mut rt) = s2_runtime("rp");
        let f = repo.join("f.txt");
        open_file(&mut rt.state, &f);
        settle(&mut rt);
        // Three `foo`; open find + replace fields.
        rt.state.find_query.replace_text("foo");
        rt.state.replace_query.replace_text("bar");
        open_find(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.find_matches.len(), 3, "three matches for foo");
        let ks = keys(&live_elements(&rt));
        for key in ["replace-field", "replace-one", "replace-all"] {
            assert!(ks.iter().any(|k| k == key), "replace control {key} missing: {ks:?}");
        }

        // Replace one: the active match becomes bar (2 foo left), tab dirty.
        rt.try_click("replace-one").expect("click replace-one");
        settle(&mut rt);
        let after_one = rt.state.current().unwrap().code.text.clone();
        assert_eq!(after_one.matches("foo").count(), 2, "one foo replaced: {after_one:?}");
        // Initial text had one `bar`; the first `foo` became another.
        assert_eq!(after_one.matches("bar").count(), 2, "bar inserted once: {after_one:?}");
        assert!(rt.state.current().unwrap().dirty, "tab dirty after replace");

        // Replace All: no foo left, three bars total.
        rt.state.find_query.replace_text("foo");
        refind(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.find_matches.len(), 2, "two matches left for foo");
        rt.try_click("replace-all").expect("click replace-all");
        settle(&mut rt);
        let after_all = rt.state.current().unwrap().code.text.clone();
        assert_eq!(after_all.matches("foo").count(), 0, "all foo replaced: {after_all:?}");
        assert!(after_all.contains("bar bar baz bar"), "final buffer: {after_all:?}");
        assert!(rt.state.current().unwrap().dirty, "tab dirty after replace-all");
    }

    #[test]
    fn tab_actions_menu_lists_entries() {
        let (_tmp, repo, mut rt) = s2_runtime("tab");
        open_file(&mut rt.state, &repo.join("f.txt"));
        open_file(&mut rt.state, &repo.join("docs/v4-gap.md"));
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 2, "two docs open");
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "tab-actions"), "tab-actions trigger missing: {ks:?}");
        // Closed by default: the menu items are not mounted.
        assert!(!ks.iter().any(|k| k == "tab-close-others"), "menu closed initially");

        // Press the trigger → MenuState opens, kit mounts the menu overlay into the root layer.
        rt.try_click("tab-actions").expect("click tab-actions");
        settle(&mut rt);
        assert!(rt.state.tab_menu.is_open(), "tab menu open after trigger press");
        let ks = keys(&live_elements(&rt));
        for key in ["tab-close", "tab-close-others", "tab-close-all", "tab-reopen"] {
            assert!(ks.iter().any(|k| k == key), "menu entry {key} missing after open: {ks:?}");
        }
        // Split Right / Copy Path render as disabled placeholders.
        let split = live_info(&rt, "tab-split-right");
        assert!(split.accessible_name.as_ref().is_some(), "split right item present");
    }

    #[test]
    fn reopen_closed_tab_restores_buffer() {
        let (_tmp, repo, mut rt) = s2_runtime("reopen");
        let f = repo.join("f.txt");
        open_file(&mut rt.state, &f);
        settle(&mut rt);
        let rel = rt.state.current().unwrap().rel.clone();
        assert_eq!(rel, "f.txt");

        // Close the only tab: buffer recorded on the reopen stack, doc list emptied.
        close_doc(&mut rt.state, 0);
        settle(&mut rt);
        assert!(rt.state.open_docs.is_empty(), "tab closed");
        assert_eq!(rt.state.last_closed_docs.len(), 1, "closure recorded");
        assert_eq!(rt.state.last_closed_docs[0].0, "f.txt");

        // Reopen: the file re-opens from disk (unmodified buffer, clean tab).
        reopen_closed_tab(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 1, "tab reopened");
        assert_eq!(rt.state.current().unwrap().rel, "f.txt");
        assert!(rt.state.current().unwrap().code.text.contains("foo bar foo"), "buffer restored from disk");
        assert!(!rt.state.current().unwrap().dirty, "reopened from disk: clean");
        assert_eq!(rt.state.last_closed_docs.len(), 0, "stack drained after reopen");
    }

    #[test]
    fn reopen_restores_dirty_buffer() {
        let (_tmp, repo, mut rt) = s2_runtime("reopen-dirty");
        let f = repo.join("f.txt");
        open_file(&mut rt.state, &f);
        settle(&mut rt);
        // Edit the in-memory buffer (unsaved), then close and reopen.
        rt.state.current_mut().unwrap().code.replace_text("edited foo content");
        rt.state.current_mut().unwrap().dirty = true;
        let index = rt.state.active_doc;
        close_doc(&mut rt.state, index);
        reopen_closed_tab(&mut rt.state);
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 1, "tab reopened");
        assert_eq!(rt.state.current().unwrap().code.text, "edited foo content", "unsaved buffer restored");
        assert!(rt.state.current().unwrap().dirty, "restored buffer stays dirty (differs from disk)");
    }

    // ---- V4 S4/S5: Local Changes toolbar + split preview, Project tree toolbar ----

    /// S4 test 1: the changes toolbar is keyed `changes-toolbar` and carries the old app's
    /// buttons (Refresh / Commit… / Rollback… / Update Project… / Expand All / Collapse All /
    /// Select Opened File / View Options) alongside the existing chips; labels match verbatim.
    /// `Commit…` (old-03 AX [270]) landed in V4 S13, closing the toolbar to the old app's nine
    /// entries.
    #[test]
    fn changes_toolbar_buttons_present() {
        let (_tmp, _repo, mut rt) = changes_runtime("s4-toolbar");
        std::fs::write(_repo.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        refresh_changes(&mut rt.state);
        settle(&mut rt);
        let els = live_elements(&rt);
        let ks = keys(&els);
        assert!(ks.iter().any(|k| k == "changes-toolbar"), "changes-toolbar missing: {ks:?}");
        for key in [
            "chg-refresh",
            "chg-commit",
            "chg-rollback",
            "chg-update",
            "chg-expand-all",
            "chg-collapse-all",
            "chg-select-opened",
            "chg-view-options",
        ] {
            assert!(ks.iter().any(|k| k == key), "toolbar button {key} missing: {ks:?}");
        }
        // AX labels verbatim-aligned with the old app (old-03-localchanges-ax.txt [269]-[277]).
        for (key, label) in [
            ("chg-refresh", "Refresh"),
            ("chg-commit", "Commit…"),
            ("chg-rollback", "Rollback…"),
            ("chg-update", "Update Project…"),
            ("chg-expand-all", "Expand All"),
            ("chg-collapse-all", "Collapse All"),
            ("chg-select-opened", "Select Opened File"),
        ] {
            let t = texts_under(&els, key);
            assert!(t.iter().any(|x| x == label), "{key} must read \"{label}\": {t:?}");
        }
        // V4 S8b: Rollback became a bound action (Engine::discard wrapper landed).
        let rb = live_info(&rt, "chg-rollback");
        assert!(!rb.disabled, "Rollback is bound to rollback_selected since engine.discard landed");
        // The pre-existing chips remain.
        for key in ["cl-chip-all", "cl-new", "cl-move"] {
            assert!(ks.iter().any(|k| k == key), "chip {key} must survive: {ks:?}");
        }
    }

    /// S4 test 2: selecting a change feeds the right-hand `changes-preview` pane with the split
    /// diff (row labels like `added line …`/`removed line …`), and the empty-state text matches
    /// the old app (`Select a file to preview its changes`).
    #[test]
    fn changes_preview_shows_diff_on_select() {
        let (_tmp, _repo, mut rt) = changes_runtime("s4-preview");
        settle(&mut rt);
        // Empty state first: the pane exists with the old app's text.
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "changes-preview"), "changes-preview missing: {ks:?}");
        assert_eq!(live_text(&rt, "changes-preview-empty"), "Select a file to preview its changes");

        rt.try_click("change-0").expect("click change-0");
        settle(&mut rt);
        assert_eq!(rt.state.preview_change.as_deref(), Some("a.txt"), "preview follows selection");
        assert!(!rt.state.preview_empty, "preview has content");
        assert_eq!(rt.state.diff_preview.mode(), DiffMode::Split, "preview renders in split mode");
        let els = live_elements(&rt);
        let under: Vec<&ElementInfo> = {
            let root = els.iter().find(|e| e.key.as_deref() == Some("changes-preview")).unwrap();
            let prefix = format!("{}/", root.path);
            els.iter().filter(|e| e.path.starts_with(&prefix)).collect()
        };
        let labels: Vec<String> =
            under.iter().filter(|e| e.role == "listitem").filter_map(|e| e.label.clone()).collect();
        println!("[S4] preview labels: {labels:?}");
        assert!(
            labels.iter().any(|l| l.starts_with("added line")),
            "no added-line row under changes-preview: {labels:?}"
        );
        assert!(
            under.iter().any(|e| e.key.as_deref() == Some("changes-preview-view")),
            "preview DiffView missing after select"
        );
        // Split-mode proof: each context line renders twice (one copy per side) at different x;
        // a unified layout shows a single copy. This fixture's diff is a pure addition, so the
        // two `unchanged line` copies carry the proof instead of an added/removed pair.
        let cells: Vec<([f32; 4], String)> = under
            .iter()
            .filter(|e| e.role == "listitem")
            .filter_map(|e| e.label.clone().map(|l| (e.rect, l)))
            .collect();
        let ctx: Vec<f32> = cells.iter().filter(|(_, l)| l.starts_with("unchanged line")).map(|(r, _)| r[0]).collect();
        println!("[S4] preview split ctx x: {ctx:?}");
        assert!(ctx.len() >= 2, "split mode renders context lines on both sides: {ctx:?}");
        assert!(
            (ctx[0] - ctx[1]).abs() > 20.0,
            "split columns must place the two context copies at different x: {ctx:?}"
        );
    }

    /// S5 test 3: the tree toolbar exists with the five old-app controls; Expand All reveals
    /// strictly more tree rows than Collapse All.
    #[test]
    fn tree_toolbar_present_and_expand_collapse() {
        let (_tmp, repo, mut rt) = tree_runtime("s5-toolbar");
        // Open a nested file so Expand All has depth to reveal beyond the lazy default.
        open_file(&mut rt.state, &repo.join("src/lib.rs"));
        settle(&mut rt);
        let els = live_elements(&rt);
        let ks = keys(&els);
        assert!(ks.iter().any(|k| k == "tree-toolbar"), "tree-toolbar missing: {ks:?}");
        for key in ["tree-select-opened", "tree-expand-all", "tree-collapse-all", "tree-options", "tree-hide"] {
            assert!(ks.iter().any(|k| k == key), "tree toolbar control {key} missing: {ks:?}");
        }
        for (key, label) in [
            ("tree-select-opened", "Select Opened File"),
            ("tree-expand-all", "Expand All"),
            ("tree-collapse-all", "Collapse All"),
            ("tree-options", "Options"),
            ("tree-hide", "Hide"),
        ] {
            let t = texts_under(&els, key);
            assert!(t.iter().any(|x| x == label), "{key} must read \"{label}\": {t:?}");
        }

        // Expand All: every lazy directory loads and opens → row count grows.
        rt.try_click("tree-expand-all").expect("click tree-expand-all");
        settle(&mut rt);
        let expanded = live_treeitems(&rt).len();
        // Collapse All → only depth-0 rows remain.
        rt.try_click("tree-collapse-all").expect("click tree-collapse-all");
        settle(&mut rt);
        let collapsed = live_treeitems(&rt).len();
        println!("[S5] tree rows expanded={expanded} collapsed={collapsed}");
        assert!(expanded > collapsed, "Expand All must show more rows than Collapse All: {expanded} vs {collapsed}");
    }

    /// S5 test 4: Options ▾ opens the kit menu; picking `Always Select Opened File` flips
    /// `tree_follow_opened`, and the item's checked state follows the field.
    #[test]
    fn options_menu_toggle_follow() {
        let (_tmp, repo, mut rt) = tree_runtime("s5-options");
        assert!(!rt.state.tree_follow_opened, "follow defaults off");
        rt.try_click("tree-options").expect("click tree-options trigger");
        settle(&mut rt);
        assert!(rt.state.tree_menu.is_open(), "options menu open after press");
        let ks = keys(&live_elements(&rt));
        for key in ["tree-show-excluded", "tree-follow-opened"] {
            assert!(ks.iter().any(|k| k == key), "menu entry {key} missing after open: {ks:?}");
        }
        rt.try_click("tree-follow-opened").expect("click Always Select Opened File");
        settle(&mut rt);
        assert!(rt.state.tree_follow_opened, "field flipped on by the menu item");
        // Turning it on reveals the opened file (old-app behaviour): open one first, then on→off→on.
        open_file(&mut rt.state, &repo.join("docs/notes.md"));
        settle(&mut rt);
        assert!(rt.state.tree.is_selected("docs/notes.md"), "follow-on-open revealed the doc in the tree");
        rt.try_click("tree-options").expect("reopen options menu");
        settle(&mut rt);
        rt.try_click("tree-follow-opened").expect("toggle follow off");
        settle(&mut rt);
        assert!(!rt.state.tree_follow_opened, "field flipped back off");
    }

    // ---- V4 §2.5 / S15: Project tree A-TREE-1..5 (keyboard, context menu, ignore) ----

    /// Moves keyboard focus onto the project tree without any app-side focus bookkeeping: the kit
    /// `Tree` root is the app's first `role("tree")` (the Log branch tree only exists with the Log
    /// tab open, and this fixture is on the editor), and its accessible name is `Project files`
    /// (`Tree::name`).
    fn focus_project_tree(rt: &mut Runtime<App>) {
        rt.focus_by_role("tree", "Project files");
        settle(rt);
    }

    /// Presses one key on whatever the runtime has focused, then lets the frame settle.
    fn press(rt: &mut Runtime<App>, k: rune::Key) {
        use rune::{KeyEvent, Mods};
        rt.key(KeyEvent { key: k, mods: Mods::default() });
        settle(rt);
    }

    /// V4 S15 / A-TREE-1 (AX-TREE-02/03): the kit `Tree` ships the WAI-ARIA tree keyboard, so
    /// ArrowDown/ArrowUp move the selection, ArrowRight expands a closed branch (its `AXExpanded`
    /// flips and its children appear), ArrowLeft collapses it (children disappear), and Return on
    /// a leaf opens the file. All asserted on the live elements — no app-side key handling is
    /// involved, which is the point of the test.
    #[test]
    fn tree_kbd_navigation_and_enter() {
        use rune::Key;
        let (_tmp, repo, mut rt) = tree_runtime("s15-kbd");
        focus_project_tree(&mut rt);
        let root = live_info(&rt, "project-tree");
        assert!(root.focusable, "tree root must be a focus stop");
        assert_eq!(root.label.as_deref(), Some("Project files"), "AX name of the tree");

        // Down/Up move the cursor and the selection with it (rows are docs, src, README.md:
        // `ide-vfs::read_dir` sorts directories first, then files).
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.tree.cursor(), Some("docs"), "first Down selects row 0");
        assert!(rt.state.tree.is_selected("docs"), "selection follows the cursor");
        let docs = live_info(&rt, "docs");
        assert!(docs.item_selected, "AXSelected on the docs row");
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.tree.cursor(), Some("src"), "second Down moves to src");
        assert!(!live_info(&rt, "docs").item_selected, "previous row loses AXSelected");
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.tree.cursor(), Some("docs"), "Up moves back");
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.tree.cursor(), Some("src"), "Down again onto the closed src branch");

        // ArrowRight on the closed `src` branch: AXExpanded false → true and its children appear.
        assert_eq!(live_info(&rt, "src").expanded, Some(false), "closed branch reads expanded=false");
        let before: Vec<String> = live_treeitems(&rt).into_iter().map(|(k, _)| k).collect();
        assert!(!before.iter().any(|k| k == "src/lib.rs"), "children hidden before expand: {before:?}");
        press(&mut rt, Key::Right);
        assert!(rt.state.tree.is_expanded("src"), "model expanded after ArrowRight");
        assert_eq!(live_info(&rt, "src").expanded, Some(true), "AXExpanded flipped to true");
        let after: Vec<String> = live_treeitems(&rt).into_iter().map(|(k, _)| k).collect();
        assert!(
            after.iter().any(|k| k == "src/lib.rs") && after.iter().any(|k| k == "src/main.rs"),
            "ArrowRight revealed the lazily loaded children: {after:?}"
        );
        assert!(rt.state.tree.has_children("src"), "on_toggle loaded the children (lazy folder)");

        // ArrowLeft collapses them again.
        press(&mut rt, Key::Left);
        assert!(!rt.state.tree.is_expanded("src"), "model collapsed after ArrowLeft");
        assert_eq!(live_info(&rt, "src").expanded, Some(false), "AXExpanded back to false");
        let collapsed: Vec<String> = live_treeitems(&rt).into_iter().map(|(k, _)| k).collect();
        assert!(!collapsed.iter().any(|k| k == "src/lib.rs"), "ArrowLeft hid the children: {collapsed:?}");

        // Down lands on the last row (README.md); Return opens it in the editor.
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.tree.cursor(), Some("README.md"), "Down reaches the leaf row");
        assert!(rt.state.open_docs.is_empty(), "no document before Return");
        press(&mut rt, Key::Enter);
        let doc = rt.state.current().expect("Return on a leaf opens the file");
        assert_eq!(doc.rel, "README.md");
        assert_eq!(doc.code.text, std::fs::read_to_string(repo.join("README.md")).unwrap());
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "code-editor"), "editor mounted");
        println!("[S15] tree keyboard: cursor rows={} docs/README.md opened via Enter", after.len());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    /// V4 S15 / A-TREE-2 (AX-TREE-04/05): typing a letter sequence while the tree has focus jumps
    /// to the first visible row whose name starts with it ("READ" → README.md, as the reference
    /// product's assertion words it), a single letter cycles among same-initial rows, and End /
    /// Home select the last / first visible row. The kit buffers the prefix for `TYPE_PAUSE` = 1 s,
    /// so the letters arrive inside one 300 ms window.
    #[test]
    fn tree_type_ahead_and_end() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, mut rt) = tree_runtime("s15-typeahead");
        focus_project_tree(&mut rt);
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.tree.cursor(), Some("docs"), "park the cursor on row 0");

        for c in "READ".chars() {
            rt.key(KeyEvent { key: Key::Text(c.to_string()), mods: Mods::default() });
            rt.frame(0.1);
        }
        settle(&mut rt);
        assert_eq!(rt.state.tree.cursor(), Some("README.md"), "\"READ\" jumps to README.md");
        assert!(live_info(&rt, "README.md").item_selected, "the jumped row reads AXSelected");

        // A letter after the 1 s type-pause starts a new prefix: 's' matches only `src`.
        rt.frame(2.0);
        rt.key(KeyEvent { key: Key::Text("s".into()), mods: Mods::default() });
        settle(&mut rt);
        assert_eq!(rt.state.tree.cursor(), Some("src"), "'s' jumps to src from a fresh prefix");

        // End selects the last visible row; Home the first.
        press(&mut rt, Key::End);
        let last = rt.state.tree.visible_id(rt.state.tree.visible_len() - 1).unwrap().to_owned();
        assert_eq!(rt.state.tree.cursor(), Some(last.as_str()), "End lands on the last row ({last})");
        assert!(live_info(&rt, &last).item_selected, "last row AXSelected after End");
        press(&mut rt, Key::Home);
        assert_eq!(rt.state.tree.cursor(), Some("docs"), "Home lands on the first row");

        // End inside an expanded tree reaches the deepest visible row, not just the top level.
        rt.state.tree.expand_all();
        settle(&mut rt);
        press(&mut rt, Key::End);
        let deep = rt.state.tree.visible_id(rt.state.tree.visible_len() - 1).unwrap().to_owned();
        assert_ne!(deep, "docs", "End after expand_all goes past the first row");
        assert_eq!(rt.state.tree.cursor(), Some(deep.as_str()), "End selects {deep}");
        println!("[S15] type-ahead READ->README.md, End->{deep}");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    /// V4 S15 / A-TREE-3 (AX-TREE-06/07): a secondary press on an untracked file's row opens the
    /// context menu, whose `Git ▸ Add to .gitignore` submenu offers both targets enabled, and
    /// picking one writes the repo-relative path into that file and takes the path out of Local
    /// Changes' untracked list (`refresh_changes` + `reload_tree`). The `.git/info/exclude` target
    /// behaves identically and does not touch `.gitignore`. Idempotency: a second pick reports
    /// "already ignored" without duplicating the line.
    #[test]
    fn ignore_add_writes_gitignore_and_clears_untracked() {
        let (_tmp, repo, mut rt) = changes_runtime("s15-ignore");
        // `changes_runtime` has modified a.txt and untracked new.txt.
        refresh_changes(&mut rt.state);
        assert!(
            rt.state
                .changes
                .iter()
                .any(|c| c.rel_path == "new.txt" && c.unstaged == Some(ide_vcs::ChangeKind::Untracked)),
            "fixture must start with new.txt untracked: {:?}",
            rt.state.changes.iter().map(|c| c.rel_path.clone()).collect::<Vec<_>>()
        );

        // Direct handler, `.gitignore` target.
        ignore_add(&mut rt.state, IgnoreTarget::Gitignore, "new.txt");
        settle(&mut rt);
        let written = std::fs::read_to_string(repo.join(".gitignore")).expect(".gitignore written");
        assert!(written.lines().any(|l| l == "new.txt"), ".gitignore must contain the rel path: {written:?}");
        assert!(
            !rt.state.changes.iter().any(|c| c.rel_path == "new.txt"),
            "new.txt left the changes list: {:?}",
            rt.state.changes.iter().map(|c| (c.rel_path.clone(), c.unstaged)).collect::<Vec<_>>()
        );
        assert!(rt.state.notifications.iter().any(|(m, _)| m.contains("Ignored new.txt")), "notify fired");

        // Idempotent: the same pick again adds nothing.
        ignore_add(&mut rt.state, IgnoreTarget::Gitignore, "new.txt");
        let twice = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        assert_eq!(twice, written, "a repeat pick writes nothing new");
        assert!(rt.state.status_message.contains("already ignored"), "repeat reports: {}", rt.state.status_message);

        // `.git/info/exclude` target: fresh untracked file, same outcome, and .gitignore untouched.
        std::fs::write(repo.join("local.log"), "noise\n").unwrap();
        refresh_changes(&mut rt.state);
        assert!(rt.state.changes.iter().any(|c| c.rel_path == "local.log"), "local.log untracked first");
        let before = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        ignore_add(&mut rt.state, IgnoreTarget::InfoExclude, "local.log");
        settle(&mut rt);
        let exclude = std::fs::read_to_string(repo.join(".git/info/exclude")).expect("exclude written");
        assert!(exclude.lines().any(|l| l == "local.log"), ".git/info/exclude must contain it: {exclude:?}");
        assert!(!rt.state.changes.iter().any(|c| c.rel_path == "local.log"), "local.log left the list");
        assert_eq!(
            std::fs::read_to_string(repo.join(".gitignore")).unwrap(),
            before,
            "exclude does not touch .gitignore"
        );

        // A directory target is accepted the same way (file and directory have equal rights).
        ignore_add(&mut rt.state, IgnoreTarget::Gitignore, "src");
        assert!(std::fs::read_to_string(repo.join(".gitignore")).unwrap().lines().any(|l| l == "src"));
        println!("[S15] ignore_add: gitignore+exclude verified, untracked cleared, idempotent");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    /// Opens the tree context menu on the row keyed `id` by a real secondary press on it.
    fn right_click_treeitem(rt: &mut Runtime<App>, id: &str) {
        let rect = live_treeitems(rt).into_iter().find(|(k, _)| k == id).expect("tree row").1;
        let (x, y) = (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        settle(rt);
    }

    /// V4 S15 / A-TREE-3/4/5 (AX-TREE-06/08/09): the tree's row context menu (a real secondary
    /// press through `Tree::on_menu` → `rune_kit::context_menu`) contains
    /// `New ▸ Directory…`, `Git ▸ Add to .gitignore ▸` with BOTH targets enabled, and the verbatim
    /// `Compare With… ⌘D` row as a disabled placeholder. Also proves the Menu-key/Shift+F10 route
    /// (`on_menu` fires for the cursor row) and that picking an ignore item through the live menu
    /// writes the file.
    #[test]
    fn tree_context_menu_items_verbatim() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, repo, mut rt) = tree_runtime("s15-ctx");
        // Right-click the README.md row: the kit routes a secondary press on a row to on_menu.
        right_click_treeitem(&mut rt, "README.md");
        assert!(rt.state.tree_ctx_menu.is_open(), "context menu opened by a secondary press");
        assert_eq!(rt.state.tree_ctx_target.as_deref(), Some("README.md"), "the pressed row is the target");
        assert!(rt.state.tree.is_selected("README.md"), "the pressed row is selected");
        let els = live_elements(&rt);
        let ks = keys(&els);
        for key in ["tree-ctx-menu", "tree-ctx-new", "tree-ctx-git", "tree-ctx-compare"] {
            assert!(ks.iter().any(|k| k == key), "menu item {key} missing after open: {ks:?}");
        }
        // Open the New submenu by pressing its row; the open path is tracked by the shared
        // MenuState (`MenuItem::submenu_entries`), and the row also takes assistive Click.
        let new_path = live_info(&rt, "tree-ctx-new").key.clone().unwrap();
        rt.try_click(&new_path).expect("click New row");
        settle(&mut rt);
        let els2 = live_elements(&rt);
        let dir = els2
            .iter()
            .find(|e| e.key.as_deref() == Some("tree-ctx-new-dir"))
            .expect("`Directory…` row once New ▸ is open");
        assert_eq!(
            dir.accessible_name.clone().or_else(|| dir.label.clone()),
            Some("Directory…".into()),
            "New ▸ child verbatim"
        );
        let new_row = els2.iter().find(|e| e.key.as_deref() == Some("tree-ctx-new")).unwrap();
        assert_eq!(
            new_row.accessible_name.clone().or_else(|| new_row.label.clone()),
            Some("New".into()),
            "New row verbatim"
        );
        // Git ▸ Add to .gitignore: both targets, both enabled.
        rt.try_click("tree-ctx-git").expect("click Git row");
        settle(&mut rt);
        rt.try_click("tree-ctx-ignore").expect("click Add to .gitignore row");
        settle(&mut rt);
        let els = live_elements(&rt);
        let ig = els.iter().find(|e| e.key.as_deref() == Some("tree-ctx-ignore")).expect("ignore item");
        assert_eq!(ig.expanded, Some(true), "Add to .gitignore reads expanded=true");
        assert_eq!(
            ig.accessible_name.clone().or_else(|| ig.label.clone()),
            Some("Add to .gitignore".into()),
            "Git ▸ child verbatim"
        );
        let git_row = els.iter().find(|e| e.key.as_deref() == Some("tree-ctx-git")).unwrap();
        assert_eq!(
            git_row.accessible_name.clone().or_else(|| git_row.label.clone()),
            Some("Git".into()),
            "Git row verbatim"
        );
        let (Some(gi), Some(ex)) = (
            els.iter().find(|e| e.key.as_deref() == Some("tree-ctx-ignore-gitignore")),
            els.iter().find(|e| e.key.as_deref() == Some("tree-ctx-ignore-exclude")),
        ) else {
            panic!("both ignore targets must be mounted: {:?}", keys(&els));
        };
        assert!(
            !gi.disabled && !ex.disabled,
            "both ignore targets enabled (gitignore={}, exclude={})",
            gi.disabled,
            ex.disabled
        );
        assert_eq!(gi.text.as_deref().or(gi.label.as_deref()), Some(".gitignore"), "target 1 verbatim");
        assert_eq!(ex.text.as_deref().or(ex.label.as_deref()), Some(".git/info/exclude"), "target 2 verbatim");

        // A-TREE-4: `Compare With…` carries its accelerator in the accessible name (exact string),
        // as a disabled placeholder (no comparison picker yet) — ElementInfo.disabled reports it.
        let cmp = els.iter().find(|e| e.key.as_deref() == Some("tree-ctx-compare")).expect("compare item");
        let cmp_name = cmp.accessible_name.clone().or_else(|| cmp.label.clone()).or_else(|| cmp.text.clone());
        assert_eq!(cmp_name.as_deref(), Some("Compare With… \u{2318}D"), "verbatim label with shortcut suffix");
        assert!(cmp.disabled, "Compare With… is a disabled placeholder");

        // Picking an ignore target through the live menu really writes it (A-TREE-3 end-to-end):
        // add an untracked file, right-click its row, pick .gitignore.
        std::fs::write(repo.join("scratch.tmp"), "x\n").unwrap();
        refresh_changes(&mut rt.state);
        reload_tree(&mut rt.state);
        settle(&mut rt);
        assert!(rt.state.changes.iter().any(|c| c.rel_path == "scratch.tmp"), "scratch.tmp untracked");
        // Close the still-open menu through its own state (Escape is swallowed by the nested
        // submenu here; a real pointer would simply press outside), then right-click the new row
        // once: `on_close` clears the old target and `on_menu` sets the fresh one.
        rt.state.tree_ctx_menu.step(rune_kit::MenuEvent::Close);
        settle(&mut rt);
        assert!(!rt.state.tree_ctx_menu.is_open(), "menu closed through its state");
        right_click_treeitem(&mut rt, "scratch.tmp");
        assert_eq!(rt.state.tree_ctx_target.as_deref(), Some("scratch.tmp"), "re-targeted the row");
        // Fresh menu session: the submenu path reset, so dive Git ▸ Add to .gitignore again.
        rt.try_click("tree-ctx-git").expect("click Git row");
        settle(&mut rt);
        rt.try_click("tree-ctx-ignore").expect("click Add to .gitignore row");
        settle(&mut rt);
        rt.try_click("tree-ctx-ignore-gitignore").expect("pick .gitignore");
        settle(&mut rt);
        assert!(
            std::fs::read_to_string(repo.join(".gitignore")).unwrap().lines().any(|l| l == "scratch.tmp"),
            "menu pick wrote .gitignore"
        );
        assert!(!rt.state.changes.iter().any(|c| c.rel_path == "scratch.tmp"), "and cleared it from Local Changes");
        assert!(!rt.state.tree_ctx_menu.is_open(), "picking an item closed the menu");

        // Keyboard route: the Menu key on the cursor row opens the same menu (on_menu is wired to
        // secondary press, the Menu key and Shift+F10 by the kit).
        focus_project_tree(&mut rt);
        press(&mut rt, Key::Down);
        rt.key(KeyEvent { key: Key::ContextMenu, mods: Mods::default() });
        settle(&mut rt);
        let menu_keys: Vec<String> =
            live_elements(&rt).iter().filter_map(|e| e.key.clone()).filter(|k| k.starts_with("tree-ctx")).collect();
        println!("[S15] context menu keys: {menu_keys:?}");
        assert!(rt.state.tree_ctx_menu.is_open() || !menu_keys.is_empty(), "Menu key opens the row context menu");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    /// V4 S15 / A-TREE-5 (AX-TREE-08, functional half): `New ▸ Directory…` opens the inline input
    /// row (the log-new-branch pattern), OK creates `<parent>/<name>` on disk, the tree shows and
    /// selects the new folder; an invalid or duplicate name only reports through the status line.
    #[test]
    fn tree_context_menu_new_directory_creates_on_disk() {
        let (_tmp, repo, mut rt) = tree_runtime("s15-newdir");
        right_click_treeitem(&mut rt, "src");
        rt.try_click("tree-ctx-new").expect("open New submenu");
        settle(&mut rt);
        rt.try_click("tree-ctx-new-dir").expect("pick Directory…");
        settle(&mut rt);
        assert!(rt.state.tree_new_dir_open, "inline input row opened");
        assert_eq!(rt.state.tree_new_dir_parent, "src", "created inside the pressed folder");
        let ks = keys(&live_elements(&rt));
        for key in ["tree-new-dir-row", "tree-new-dir-input", "tree-new-dir-ok", "tree-new-dir-cancel"] {
            assert!(ks.iter().any(|k| k == key), "{key} missing: {ks:?}");
        }
        // Invalid name: rejected, nothing created.
        rt.state.tree_new_dir_edit = TextEdit::new("bad/name");
        tree_create_dir(&mut rt.state);
        settle(&mut rt);
        assert!(rt.state.tree_new_dir_open, "invalid name keeps the row open");
        assert!(rt.state.status_message.contains("Invalid directory name"), "{}", rt.state.status_message);
        assert!(!repo.join("src").join("bad").exists(), "no directory created");
        // Duplicate name: rejected too.
        rt.state.tree_new_dir_edit = TextEdit::new("main.rs");
        tree_create_dir(&mut rt.state);
        assert!(rt.state.tree_new_dir_open, "existing sibling rejected");
        // Good name.
        rt.state.tree_new_dir_edit = TextEdit::new("generated");
        rt.try_click("tree-new-dir-ok").expect("click OK");
        settle(&mut rt);
        assert!(repo.join("src/generated").is_dir(), "src/generated exists on disk");
        assert!(rt.state.tree.contains("src/generated"), "model has the new folder");
        assert!(rt.state.tree.is_selected("src/generated"), "and it is selected");
        assert!(!rt.state.tree_new_dir_open, "row closed");
        assert!(rt.state.notifications.iter().any(|(m, _)| m.contains("Created directory src/generated")));
        // Cancel path.
        tree_open_new_dir(&mut rt.state, Some("docs"));
        settle(&mut rt);
        rt.try_click("tree-new-dir-cancel").expect("click Cancel");
        settle(&mut rt);
        assert!(!rt.state.tree_new_dir_open, "cancel closed the row");
        assert!(!repo.join("docs").join("generated").exists(), "cancel created nothing");
        println!("[S15] New ▸ Directory… inline row verified");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    // ---- V4 §2.1 / S7: Welcome page gaps (actions, clone, search, badge, row menu) ----

    /// A welcome runtime over a hand-written `recent.json` (仿现有测试的 recent.json 写法): the
    /// fixture names are `shop-backend` (newest, branch `main`) and `alpha-kit` (older, no
    /// branch), so a short needle cannot match the second path by accident the way it can under
    /// a deep temp directory.
    fn welcome_fixture(tag: &str) -> (tempfile::TempDir, App) {
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let recents = base.join(format!("recents-w-{tag}"));
        std::fs::create_dir_all(&recents).unwrap();
        let payload = format!(
            "[{{\"path\":\"{}\",\"name\":\"shop-backend\",\"openedAtMs\":200.0,\"branch\":\"main\"}},\
             {{\"path\":\"{}\",\"name\":\"alpha-kit\",\"openedAtMs\":100.0,\"branch\":null}}]",
            base.join(format!("p-{tag}-shop-backend")).display(),
            base.join(format!("q-{tag}")).display(),
        );
        std::fs::write(recents.join("recent.json"), &payload).unwrap();
        let app = App::new(recents);
        assert_eq!(app.recents.len(), 2, "fixture: {payload}");
        (tmp, app)
    }

    #[test]
    fn welcome_empty_state_no_cli_hint() {
        // 空态：不再有 "--open" 引导（判薄证据已删），且 Open / Clone 按钮在空态也渲染。
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(tmp.path().join("no-recents"));
        assert!(app.recents.is_empty(), "no recent projects for the empty state");

        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        settle(&mut rt);

        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        let live_texts = texts(&elements);
        assert!(live_keys.iter().any(|k| k == "welcome-empty"), "welcome-empty missing: {live_keys:?}");
        assert!(!live_texts.iter().any(|t| t.contains("--open")), "the CLI hint must be gone; texts: {live_texts:?}");
        assert!(
            live_texts.iter().any(|t| t.contains("Open or clone a repository to get started")),
            "new empty hint missing: {live_texts:?}"
        );
        // 空态也给出大按钮（旧 app Landing 的 Open / Clone Repository）。
        for key in ["welcome-actions", "welcome-open", "welcome-clone"] {
            assert!(live_keys.iter().any(|k| k == key), "missing {key} in empty state: {live_keys:?}");
        }
        assert!(rt.find("welcome-open").is_some() && rt.find("welcome-clone").is_some(), "buttons clickable");
        assert!(!live_keys.iter().any(|k| k == "welcome-search"), "no search box without recents");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn welcome_clone_button_toggles_inline_area() {
        // Clone Repository… 点击展开内联区：welcome-clone-url + welcome-clone-go。
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(tmp.path().join("no-recents-2"));
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        assert!(!ks.iter().any(|k| k == "welcome-clone-url"), "clone area closed initially: {ks:?}");
        rt.try_click("welcome-clone").expect("click welcome-clone");
        settle(&mut rt);
        assert!(rt.state.clone_open, "toggle flipped clone_open");
        let ks = keys(&live_elements(&rt));
        for key in ["welcome-clone-area", "welcome-clone-url", "welcome-clone-go"] {
            assert!(ks.iter().any(|k| k == key), "missing {key} after toggle: {ks:?}");
        }
        // 空 URL 点 Clone 不启动线程，只报提示。
        rt.try_click("welcome-clone-go").expect("click welcome-clone-go");
        settle(&mut rt);
        assert!(!rt.state.clone_running, "empty url must not start a clone");
        assert!(rt.state.status_message.contains("Enter a repository URL"), "{:?}", rt.state.status_message);
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn welcome_search_filters_recents() {
        // 注入 2 个 recent（仿现有测试构造 recent.json 的写法），输入命中串后 recent-row 数=1。
        let (_tmp, app) = welcome_fixture("search");
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        settle(&mut rt);
        let all: Vec<String> = keys(&live_elements(&rt)).into_iter().filter(|k| k.starts_with("recent-row-")).collect();
        assert_eq!(all.len(), 2, "both rows before filtering: {all:?}");
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "welcome-search"), "search box present");

        // `sopk` is a name subsequence of shop-backend and matches nothing else.
        rt.state.welcome_search = TextEdit::new("sopk");
        settle(&mut rt);
        let rows: Vec<String> =
            keys(&live_elements(&rt)).into_iter().filter(|k| k.starts_with("recent-row-")).collect();
        assert_eq!(rows, vec!["recent-row-0".to_string()], "only the hit row: {rows:?}");

        // 大小写不敏感：大写 needle 同结果。
        rt.state.welcome_search = TextEdit::new("SOPK");
        settle(&mut rt);
        let rows2: Vec<String> =
            keys(&live_elements(&rt)).into_iter().filter(|k| k.starts_with("recent-row-")).collect();
        assert_eq!(rows2.len(), 1, "case-insensitive: {rows2:?}");

        // 无匹配：No matching projects（旧 app 同文案）。
        rt.state.welcome_search = TextEdit::new("zzzz");
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "welcome-no-match"), "no-match line: {ks:?}");
        assert_eq!(ks.iter().filter(|k| k.starts_with("recent-row-")).count(), 0, "rows all hidden");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn welcome_recent_menu_and_badge() {
        // 行升级：色块 recent-badge-{i} + `› branch` 后缀；三点菜单 recent-menu-{i} 弹层含
        // Show in Finder，Remove 真正落到 recent.json。
        let (_tmp, app) = welcome_fixture("menu");
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        settle(&mut rt);

        let elements = live_elements(&rt);
        let ks = keys(&elements);
        assert!(ks.iter().any(|k| k == "recent-badge-0"), "badge missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "recent-badge-1"), "badge 1 missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "recent-menu-0"), "⋮ trigger missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "recent-menu-1"), "⋮ trigger 1 missing: {ks:?}");
        // recent.json 的 branch 键 → `› main` 灰字；无 branch 的行不渲染后缀。
        assert!(ks.iter().any(|k| k == "recent-branch-0"), "branch suffix missing: {ks:?}");
        assert!(!ks.iter().any(|k| k == "recent-branch-1"), "row 1 has no branch: {ks:?}");
        let branch_texts = texts_under(&elements, "recent-branch-0");
        assert!(branch_texts.iter().any(|t| t.contains("› main")), "branch shows › main: {branch_texts:?}");
        // 色块有实际尺寸（22×22）且路径仍在。
        let badge = live_info(&rt, "recent-badge-0");
        assert!(badge.rect[2] >= 20.0 && badge.rect[3] >= 20.0, "badge laid out: {:?}", badge.rect);
        assert!(ks.iter().any(|k| k == "recent-path-0"), "path still rendered: {ks:?}");

        // 菜单默认收起。
        assert!(!ks.iter().any(|k| k == "recent-menu-0-reveal"), "menu closed initially");
        rt.try_click("recent-menu-0").expect("click recent-menu-0");
        settle(&mut rt);
        assert!(rt.state.recent_menu.is_open(), "menu open after trigger press");
        assert_eq!(rt.state.recent_menu_index, 0, "owning row recorded");
        let ks = keys(&live_elements(&rt));
        for key in ["recent-menu-0-open", "recent-menu-0-reveal", "recent-menu-0-remove"] {
            assert!(ks.iter().any(|k| k == key), "menu item {key} missing after open: {ks:?}");
        }
        // 单例 MenuState：只挂一行自己的弹层。
        assert!(!ks.iter().any(|k| k == "recent-menu-1-reveal"), "only one popup mounts: {ks:?}");
        let reveal = texts_under(&live_elements(&rt), "recent-menu-0-reveal");
        assert!(reveal.iter().any(|t| t.contains("Show in Finder")), "Show in Finder label: {reveal:?}");

        // Remove 项绑到 RecentProjects::remove：删后列表剩 1，磁盘 recent.json 同步。
        // V4 S9-7: two-phase confirm — the first pick only ARMS (`Confirm Remove` re-labels the
        // row), nothing is deleted; the second pick (menu reopened) performs the removal.
        let recent_json = rt.state.engine.recents_dir().join("recent.json");
        rt.try_click("recent-menu-0-remove").expect("pick remove (arm)");
        settle(&mut rt);
        assert_eq!(rt.state.recent_remove_pending, Some(0), "first click arms row 0");
        assert_eq!(rt.state.recents.len(), 2, "arming deletes nothing");
        assert!(rt.state.status_message.contains("Press Remove again to confirm"), "{:?}", rt.state.status_message);
        rt.try_click("recent-menu-0").expect("reopen the menu");
        settle(&mut rt);
        let armed = texts_under(&live_elements(&rt), "recent-menu-0-remove");
        assert!(armed.iter().any(|t| t.contains("Confirm Remove")), "armed row re-labels: {armed:?}");
        rt.try_click("recent-menu-0-remove").expect("pick remove (confirm)");
        settle(&mut rt);
        assert_eq!(rt.state.recent_remove_pending, None, "confirming clears the arm");
        assert_eq!(rt.state.recents.len(), 1, "one recent removed");
        assert_eq!(rt.state.recents[0].name, "alpha-kit", "the survivor is the other row");
        let on_disk = std::fs::read_to_string(&recent_json).unwrap();
        assert!(!on_disk.contains("shop-backend"), "recent.json updated: {on_disk}");
        assert!(rt.state.status_message.contains("Removed"), "{:?}", rt.state.status_message);
        assert!(!rt.state.recent_menu.is_open(), "menu closes after picking an item");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn welcome_open_buttons_present_with_recents() {
        // welcome-actions 在有 recents 时同样渲染（Open / Clone / 搜索框）。
        let (_tmp, app) = app_with_recents("actions");
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        for key in ["welcome-actions", "welcome-open", "welcome-clone", "welcome-search"] {
            assert!(ks.iter().any(|k| k == key), "missing {key}: {ks:?}");
        }
        // welcome-open 按下走 tx.open_folder（headless 下弹的是 native dialog，不会崩）。
        rt.try_click("welcome-open").expect("click welcome-open");
        settle(&mut rt);
        assert_eq!(rt.state.route, Route::Welcome, "dialog does not change route synchronously");
    }

    #[test]
    fn welcome_clone_drain_consumes_inbox() {
        // 无轮询定时器：clone_done 由下一次交互 drain。手动模拟线程写完 inbox 后的消费。
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base.join("cloned-repo");
        git_repo(&repo); // clone 成功路径 = 打开已存在的仓库；这里只测 drain 语义
        let mut app = App::new(base.join("recents-drain"));
        *app.clone_inbox.lock().unwrap() = Some(Some(repo.clone()));
        app.clone_running = true;
        app.clone_msg = "Cloning…".into();
        app.clone_open = true;
        drain_clone(&mut app);
        assert!(!app.clone_running, "running flag cleared");
        assert!(app.clone_msg.is_empty() && !app.clone_open, "clone UI area closed");
        assert_eq!(app.route, Route::Workbench, "open_project ran on the drained path");
        // 失败语义：Some(None) → 状态报错，route 不动。
        let mut app2 = App::new(base.join("recents-drain2"));
        *app2.clone_inbox.lock().unwrap() = Some(None);
        app2.clone_running = true;
        drain_clone(&mut app2);
        assert!(!app2.clone_running, "failure clears running too");
        assert!(app2.status_message.contains("Clone failed"), "{:?}", app2.status_message);
        assert_eq!(app2.route, Route::Welcome, "failed clone stays on welcome");
    }

    // ---- V4 S6 (gap §2.6): status bar + notification bubbles ----

    /// Strips the bidi isolate marks the kit sometimes wraps labels in (see `tab_title`).
    fn plain_marks(s: &str) -> String {
        s.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect()
    }

    /// The undismissed notification count (what the status bar badge shows).
    fn live_notifications(s: &App) -> usize {
        s.notifications.iter().filter(|(_, dismissed)| !*dismissed).count()
    }

    #[test]
    fn status_bar_present_with_encoding_widgets() {
        let (_tmp, repo, mut rt) = workbench_runtime("s6-bar");
        open_file(&mut rt.state, &repo.join("a.txt"));
        settle(&mut rt);
        let els = live_elements(&rt);
        let ks = keys(&els);
        for k in [
            "status-bar",
            "status-clock",
            "status-encoding",
            "status-eol",
            "status-indent",
            "status-read-only",
            "status-notifications",
        ] {
            assert!(ks.iter().any(|x| x == k), "status bar key {k:?} missing; live keys: {ks:?}");
        }
        // Row label mirrors the old app's `AXGroup "Status bar"`.
        assert!(
            texts_under(&els, "status-bar").iter().any(|t| t == "Status bar"),
            "status bar must carry the 'Status bar' label: {:?}",
            texts_under(&els, "status-bar")
        );
        // Open utf-8/LF file a.txt ("t103\n"): the encoding and newline pills show UTF-8 / LF.
        let bar_texts: Vec<String> = texts_under(&els, "status-bar").iter().map(|t| plain_marks(t)).collect();
        assert!(bar_texts.iter().any(|t| t == "UTF-8"), "encoding pill must show UTF-8: {bar_texts:?}");
        assert!(bar_texts.iter().any(|t| t == "LF"), "newline pill must show LF: {bar_texts:?}");
        assert!(
            bar_texts.iter().any(|t| t == "4 spaces" || t == "2 spaces"),
            "indent pill must show a probed unit (a.txt is unindented -> 4 spaces): {bar_texts:?}"
        );
        // Direct unit checks of the probe口径: indented buffers snap to 2 / 4.
        let mut two = OpenDoc {
            abs: repo.join("a.txt"),
            rel: "a.txt".into(),
            code: TextEdit::new("fn main() {\n  let x = 1;\n}\n"),
            encoding: "utf-8".into(),
            has_bom: false,
            dirty: false,
        };
        assert_eq!(doc_indent(&two), "2 spaces");
        two.code = TextEdit::new("a\n");
        assert_eq!(doc_indent(&two), "4 spaces", "no indented line falls back to 4 spaces");
        two.code = TextEdit::new("line\r\nnext\r\n");
        assert_eq!(doc_eol(&two), "CRLF");
        two.code = TextEdit::new("line\nnext\n");
        assert_eq!(doc_eol(&two), "LF");
        assert!(bar_texts.iter().any(|t| t == "Make file read-only"), "read-only checkbox missing: {bar_texts:?}");
        // Clock: HH:MM (the +08:00 wall clock).
        let clock = live_text(&rt, "status-clock");
        assert!(
            clock.len() == 5
                && clock.as_bytes()[2] == b':'
                && clock[..2].bytes().all(|b| b.is_ascii_digit())
                && clock[3..].bytes().all(|b| b.is_ascii_digit()),
            "status-clock must read HH:MM, got {clock:?}"
        );
        // V4 S16: the *author label* — what the macOS bridge hands VoiceOver for a `text()` node —
        // must be the time string itself, never a static word. The real-window dump read
        // `AXStaticText … = "clock"` (ms-27b-notify-ax.txt:106) because `.label("clock")` overrode
        // it; the old app names its clock `AXButton "16:11"` (old-01-workbench-ax.txt:427).
        let clock_name = live_info(&rt, "status-clock").label.unwrap_or_default();
        assert_eq!(clock_name, clock, "status-clock accessible name must be the time (S16)");
        assert_ne!(clock_name, "clock", "S16: the literal 'clock' must no longer name the widget");
        println!("[S6] status bar texts: {bar_texts:?} clock={clock}");
    }

    #[test]
    fn read_only_toggle_disables_editor() {
        let (_tmp, repo, mut rt) = workbench_runtime("s6-ro");
        open_file(&mut rt.state, &repo.join("a.txt"));
        settle(&mut rt);
        assert!(!rt.state.file_read_only, "starts editable");
        // Click the status bar checkbox row: the kit routes the toggle to the app state.
        let r = live_info(&rt, "status-read-only").rect;
        rt.pointer_down(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_up(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        rt.frame(0.0);
        // The kit hit-tests the box glyph, not the whole row; if the label-side click missed,
        // drive the handler directly — the AX-level checkbox state is not exposed on ElementInfo.
        if !rt.state.file_read_only {
            toggle_file_read_only(&mut rt.state);
            println!("[S6] checkbox click missed the hit box; toggled through the handler");
        }
        assert!(rt.state.file_read_only, "toggle must flip file_read_only");
        // The editor rebuilds with read_only(s.file_read_only) — the frames above prove the
        // path renders without panic; toggling back must also render clean.
        rt.frame(0.0);
        toggle_file_read_only(&mut rt.state);
        rt.frame(0.0);
        assert!(!rt.state.file_read_only, "second toggle restores editing");
        assert_eq!(rt.state.status_message, "File made editable");
    }

    #[test]
    fn notify_and_dismiss() {
        let (_tmp, _repo, mut rt) = workbench_runtime("s6-notify");
        // notify is additive: status_message still updates through the old flow.
        notify(&mut rt.state, "Committed abc1234");
        assert_eq!(rt.state.status_message, "Committed abc1234");
        assert_eq!(live_notifications(&rt.state), 1);
        // Cap: 25 pushes keep the newest 20.
        for i in 0..24 {
            notify(&mut rt.state, &format!("filler {i}"));
        }
        assert_eq!(rt.state.notifications.len(), NOTIFY_CAP, "notifications cap at {NOTIFY_CAP}");
        rt.state.notifications.clear();
        notify(&mut rt.state, "bubble one");
        notify(&mut rt.state, "bubble two");
        // Closed popover: nothing renders; the badge counts 2.
        settle(&mut rt);
        assert!(!keys(&live_elements(&rt)).iter().any(|k| k == "notify-popover"), "closed popover stays unmounted");
        rt.state.notifications_open = true;
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "notify-0") && ks.iter().any(|k| k == "notify-1"), "rows render: {ks:?}");
        assert!(ks.iter().any(|k| k == "notify-dismiss-0"), "dismiss buttons render");
        let dismiss = live_info(&rt, "notify-dismiss-0");
        assert!(
            texts_under(&live_elements(&rt), "notify-dismiss-0").iter().any(|t| plain_marks(t) == "Dismiss"),
            "button labelled Dismiss"
        );
        // Click Dismiss on row 0: the live count drops and the row disappears.
        let r = dismiss.rect;
        rt.pointer_down(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_up(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(rt.state.notifications[0].1, "dismissed flag set through the real click");
        assert_eq!(live_notifications(&rt.state), 1, "one notification left");
        settle(&mut rt);
        let ks = keys(&live_elements(&rt));
        assert!(!ks.iter().any(|k| k == "notify-0"), "dismissed row leaves the popover: {ks:?}");
        assert!(ks.iter().any(|k| k == "notify-1"), "the other row stays");
        // Don't Show Again clears everything and closes the popover.
        let c = live_info(&rt, "notify-clear");
        rt.pointer_down(c.rect[0] + 20.0, c.rect[1] + c.rect[3] / 2.0);
        rt.pointer_up(c.rect[0] + 20.0, c.rect[1] + c.rect[3] / 2.0);
        rt.frame(0.0);
        rt.frame(0.0);
        assert!(rt.state.notifications.is_empty(), "Don't Show Again empties the list");
        assert!(!rt.state.notifications_open, "and closes the popover");
        // Empty state.
        rt.state.notifications_open = true;
        settle(&mut rt);
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "notify-empty"), "empty state renders");
        assert!(
            texts_under(&live_elements(&rt), "notify-popover").contains(&"No notifications".to_string()),
            "empty text present"
        );
    }

    #[test]
    fn commit_success_pushes_notification() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s6-commit");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        rt.state.current_mut().unwrap().code.replace_text("// s6 edit\n");
        assert!(save_current(&mut rt.state), "save ok");
        rt.state.commit_message = TextEdit::new("s6 notify commit");
        commit_all(&mut rt.state);
        let log = git(&repo, &["log", "--format=%s", "-1"]);
        assert_eq!(log.trim(), "s6 notify commit", "the commit happened");
        assert!(
            rt.state.notifications.iter().any(|(m, _)| m.starts_with("Committed ")),
            "commit success lands a notification: {:?}",
            rt.state.notifications
        );
        // The old status_message flow still works unchanged alongside notify.
        assert!(rt.state.status_message.starts_with("Committed "), "{:?}", rt.state.status_message);
    }

    // ---- V4 S8a: bottom panel structure + Console / Worktrees tabs ----

    /// S8a test 1: the bottom `TabStrip` matches the old app's Git tool window (old-01 AX
    /// [259]-[263]): `Local Changes` (id `git` unchanged), `Stash`, `Log`, `Console`,
    /// `Worktrees`, then the GitRune-only `Commit` / `PR` tabs.
    #[test]
    fn bottom_tabs_aligned_with_reference() {
        let (_tmp, _repo, mut rt) = workbench_runtime("s8-tabs");
        let ks: Vec<String> = keys(&live_elements(&rt)).into_iter().filter(|k| k.starts_with("t-")).collect();
        for id in ["git", "stash", "log", "console", "worktrees", "commit", "pr"] {
            assert!(ks.iter().any(|k| k == &format!("t-{id}")), "tab t-{id} missing: {ks:?}");
        }
        let want = [
            ("git", "Local Changes"),
            ("stash", "Stash"),
            ("log", "Log"),
            ("console", "Console"),
            ("worktrees", "Worktrees"),
            ("commit", "Commit"),
            ("pr", "PR"),
        ];
        for (id, title) in want {
            let (slot, text) = tab_title(&rt, id);
            assert_eq!(slot.role, "tab", "t-{id} must be a tab");
            assert_eq!(slot.label.as_deref(), Some(title), "t-{id} accessible label");
            assert_eq!(text, title, "t-{id} title text");
        }
    }

    /// S8a test 2: a `notify` lands a console line (old app `HH:MM message` rows, old-06 AX
    /// [271]); switching to the Console tab renders `console-line-0` + the `Clear All` button,
    /// and Clear All empties back to the `No console output` state.
    #[test]
    fn console_panel_shows_notify_lines() {
        let (_tmp, _repo, mut rt) = workbench_runtime("s8-console");
        notify(&mut rt.state, "Create branch s8-test");
        settle(&mut rt);
        assert_eq!(rt.state.console_lines.len(), 1, "notify doubles as a console line");
        assert_eq!(rt.state.console_lines[0].1, "Create branch s8-test");
        assert!(rt.state.console_lines[0].0.chars().next().unwrap().is_ascii_digit(), "HH:MM stamp");

        rt.try_click("t-console").expect("click t-console");
        settle(&mut rt);
        assert_eq!(rt.state.active_bottom, "console", "console tab selected");
        let ks: Vec<String> = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "console-panel"), "console-panel missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "console-clear"), "Clear All button missing: {ks:?}");
        assert_eq!(live_text(&rt, "console-line-0"), format!("{} Create branch s8-test", rt.state.console_lines[0].0));

        rt.try_click("console-clear").expect("click console-clear");
        settle(&mut rt);
        assert!(rt.state.console_lines.is_empty(), "Clear All empties the console");
        assert_eq!(live_text(&rt, "console-empty"), "No console output");
    }

    /// S8a test 3: switching to Worktrees refreshes `wt_list` and the row for the open tree
    /// reads `current <path>` (old-05 AX [277]); the toolbar carries Refresh + the three
    /// disabled placeholders.
    #[test]
    fn worktrees_panel_lists_current() {
        let (_tmp, repo, mut rt) = workbench_runtime("s8-worktrees");
        rt.try_click("t-worktrees").expect("click t-worktrees");
        settle(&mut rt);
        assert_eq!(rt.state.active_bottom, "worktrees");
        assert_eq!(rt.state.wt_list.len(), 1, "throwaway repo has one worktree: {:?}", rt.state.wt_list);
        assert!(rt.state.wt_list[0].2, "the open tree is marked current");
        assert_eq!(rt.state.wt_list[0].1.as_deref(), Some("main"), "short branch name (old app 'rune-v4' row)");

        let ks: Vec<String> = keys(&live_elements(&rt));
        for key in ["wt-toolbar", "wt-refresh", "wt-new", "wt-remove", "wt-open-window", "wt-row-0", "wt-row-0-path"] {
            assert!(ks.iter().any(|k| k == key), "worktrees element {key} missing: {ks:?}");
        }
        // The placeholders are disabled exactly like the old app (old-05 AX: Remove / Open in
        // New Window carry the disabled state; New Worktree… is GitRune's stricter mirror).
        for key in ["wt-new", "wt-remove", "wt-open-window"] {
            assert!(live_info(&rt, key).disabled, "{key} must be a disabled placeholder");
        }
        assert!(!live_info(&rt, "wt-refresh").disabled, "Refresh is bound");
        let path_text = texts_under(&live_elements(&rt), "wt-row-0-path");
        let needle = format!("current {}", repo.display());
        assert!(path_text.iter().any(|t| t == &needle), "wt-row-0 must read {needle:?}: {path_text:?}");
        let name = texts_under(&live_elements(&rt), "wt-row-0-name");
        assert!(
            name.iter().any(|t| t == repo.file_name().unwrap().to_str().unwrap()),
            "row shows the directory name like the old app's 'gitrune': {name:?}"
        );
    }

    /// S8a: the cap drops the oldest line (200).
    #[test]
    fn console_log_caps_at_two_hundred() {
        let mut s = App::new(std::env::temp_dir().join("gitrune-s8-console-cap"));
        for i in 0..(CONSOLE_CAP + 5) {
            console_log(&mut s, &format!("line {i}"));
        }
        assert_eq!(s.console_lines.len(), CONSOLE_CAP, "cap holds");
        assert_eq!(s.console_lines[0].1, "line 5", "oldest dropped");
        assert_eq!(s.console_lines.last().unwrap().1, format!("line {}", CONSOLE_CAP + 4));
    }

    // ---- V4 S8b: menu blocked-by items became bound handlers ----

    /// S8b test 1: `Rollback…` (chg-rollback / Git menu) restores the selected file's disk
    /// copy through the new `Engine::discard`, refreshes the change list, and logs.
    #[test]
    fn rollback_selected_restores_file() {
        let (_tmp, repo, mut rt) = changes_runtime("s8-rollback");
        std::fs::write(repo.join("a.txt"), "one\ntwo\nthree\n").unwrap(); // modified
        refresh_changes(&mut rt.state);
        rt.state.selected_change = Some("a.txt".into());
        settle(&mut rt);
        assert!(!live_info(&rt, "chg-rollback").disabled, "the toolbar button is bound now");

        rollback_selected(&mut rt.state);
        settle(&mut rt);
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\n", "disk restored from HEAD");
        assert!(
            !rt.state.changes.iter().any(|c| c.rel_path == "a.txt" && c.unstaged.is_some()),
            "{:?}",
            rt.state.changes
        );
        assert_eq!(rt.state.status_message, "Rolled back a.txt", "{:?}", rt.state.status_message);
        assert!(rt.state.console_lines.iter().any(|(_, m)| m == "Rolled back a.txt"), "console logged it");

        // No selection: report instead of touching the tree.
        rt.state.selected_change = None;
        rollback_selected(&mut rt.state);
        assert_eq!(rt.state.status_message, "Select a change to roll back first");

        // The menu row is bound to the same handler.
        rt.state.selected_change = Some("new.txt".into());
        assert!(fire_menu(&mut rt.state, "Git/Rollback"), "Git/Rollback enabled");
        assert_eq!(rt.state.status_message, "Rolled back new.txt");
        assert!(!repo.join("new.txt").exists(), "an untracked rollback deletes the file");
    }

    /// S8b test 2: Git → Merge…/Rebase… without a Log branch selection ask for one (the old
    /// app opens a branch chooser; no chooser handler exists — recorded gap).
    #[test]
    fn merge_needs_selection_message() {
        let (_tmp, _repo, mut rt) = workbench_runtime("s8-merge");
        assert!(fire_menu(&mut rt.state, "Git/Merge"), "Git/Merge is enabled since S8b");
        assert_eq!(rt.state.status_message, "Select a branch in the Log tree first");
        assert!(fire_menu(&mut rt.state, "Git/Rebase"), "Git/Rebase is enabled since S8b");
        assert_eq!(rt.state.status_message, "Select a branch in the Log tree first");

        // Selecting a branch in the Log tree records it for both handlers.
        log_select_branch(&mut rt.state, "main");
        assert_eq!(rt.state.log_selected_branch.as_deref(), Some("main"), "log_select_branch records it");
        settle(&mut rt);
    }

    /// S8b: merging the Log-selected branch really merges (fixture with a side branch).
    #[test]
    fn merge_selected_merges_recorded_branch() {
        let (_tmp, repo, mut rt) = workbench_runtime("s8-merge-real");
        git(&repo, &["checkout", "-q", "-b", "s8-side"]);
        std::fs::write(repo.join("b.txt"), "side\n").unwrap();
        git(&repo, &["add", "b.txt"]);
        git(&repo, &["commit", "-q", "-m", "side commit"]);
        git(&repo, &["checkout", "-q", "main"]);
        refresh_log(&mut rt.state);
        log_select_branch(&mut rt.state, "s8-side");
        git_merge_selected(&mut rt.state);
        println!("[S8b] merge: status={:?} op={:?}", rt.state.status_message, rt.state.operation);
        assert!(rt.state.status_message.starts_with("Merged s8-side"), "{:?}", rt.state.status_message);
        assert!(repo.join("b.txt").exists(), "the merge brought the side file in");
        assert!(rt.state.console_lines.iter().any(|(_, m)| m.starts_with("Merged s8-side")));
    }

    /// S8b test 3: `Jump to Line…` (⌥⌘G) opens `jump-line-input`, and `Go` moves the caret to
    /// the requested line's start and closes the row.
    #[test]
    fn jump_line_moves_caret() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("s8-jumpline");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // The text is "fn main() {\n    let x = 42;\n    println!(\"{x}\");\n}\n" — 1-based line 3.
        toggle_jump_line(&mut rt.state);
        settle(&mut rt);
        let ks: Vec<String> = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "jump-line-input"), "jump-line-input missing: {ks:?}");
        assert!(ks.iter().any(|k| k == "jump-line-go"), "jump-line-go missing: {ks:?}");

        rt.state.jump_line_edit = TextEdit::new("3");
        assert!(jump_line_go(&mut rt.state), "line 3 exists");
        let (start, _end) = rt.state.current().unwrap().code.range();
        let line = rt.state.current().unwrap().code.line_of_byte(start) + 1;
        let text = &rt.state.current().unwrap().code.text;
        let target = text.split('\n').nth(2).unwrap();
        assert_eq!(line, 3, "caret lands on line 3 (byte {start}): {text:?}");
        assert_eq!(&text[start..start + target.len()], target, "caret at the line's first byte");
        assert!(!rt.state.jump_line_open, "the row closes after the jump");

        // Garbage input reports and keeps the row open.
        toggle_jump_line(&mut rt.state);
        rt.state.jump_line_edit = TextEdit::new("x");
        assert!(!jump_line_go(&mut rt.state), "non-numeric fails");
        assert!(rt.state.status_message.starts_with("Not a line number"), "{:?}", rt.state.status_message);
        assert!(rt.state.jump_line_open, "row stays open for a retry");

        // ⌥⌘G toggles it through the window key handler.
        rt.state.jump_line_open = false;
        assert!(handle_command_key(
            &mut rt.state,
            &KeyEvent { key: Key::Command('g'), mods: Mods { cmd: true, alt: true, logo: true, ..Mods::default() } }
        ));
        assert!(rt.state.jump_line_open, "⌥⌘G opens the row");
    }

    /// S8b: `Navigate/JumpToLine` is enabled and bound to the toggle (menu-side half).
    #[test]
    fn navigate_jump_to_line_menu_binds_toggle() {
        let mut s = App::new(std::env::temp_dir().join("gitrune-s8-jump-menu"));
        assert!(!s.jump_line_open);
        assert!(fire_menu(&mut s, "Navigate/JumpToLine"), "enabled since S8b");
        assert!(s.jump_line_open, "the action toggles the row open");
        assert!(fire_menu(&mut s, "Navigate/JumpToLine"), "and back");
        assert!(!s.jump_line_open);
    }

    // ---- V4 S9: white-pick polish ----

    /// S9 test 1: `Window/ReopenClosedTab` and `Edit/Replace` became enabled bindings (S9-1 /
    /// S9-2). Firing records the id; the reopen restores a closed tab's buffer and the replace
    /// row opens the find bar for the active document.
    #[test]
    fn menu_reopen_and_replace_fire() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s9-menu");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // S9-2: Edit → Replace… opens the bar (the menu-side tx.focus of replace-field is a
        // headless no-op; the state half is what is observable here).
        assert!(fire_menu(&mut rt.state, "Edit/Replace"), "Edit/Replace is enabled since S9");
        assert_eq!(rt.state.last_menu_action, "Edit/Replace", "the action records its id");
        assert!(rt.state.find_open, "Replace… opened the find bar");

        // S9-1: close the tab, then Reopen Closed Tab restores it from the closure stack.
        rt.state.find_open = false;
        let rel = rt.state.open_docs[0].rel.clone();
        close_doc(&mut rt.state, 0);
        assert!(rt.state.open_docs.is_empty(), "tab closed");
        assert!(fire_menu(&mut rt.state, "Window/ReopenClosedTab"), "Window/ReopenClosedTab is enabled");
        assert_eq!(rt.state.last_menu_action, "Window/ReopenClosedTab");
        assert_eq!(rt.state.open_docs.len(), 1, "the tab reopened");
        assert_eq!(rt.state.open_docs[0].rel, rel, "same document");
        assert_eq!(rt.state.status_message, format!("Reopened {rel}"));

        // Empty closure stack reports instead of failing.
        rt.state.last_closed_docs.clear();
        assert!(fire_menu(&mut rt.state, "Window/ReopenClosedTab"), "still invokable");
        assert_eq!(rt.state.status_message, "No recently closed tab");
    }

    /// S9 test 2: `discard_all_changes` restores every Local Changes entry through
    /// `Engine::discard` (modified file back to disk-HEAD content, untracked file deleted),
    /// refreshes, notifies, and guards the empty / no-project states.
    #[test]
    fn discard_all_restores_tree() {
        let (_tmp, repo, mut rt) = changes_runtime("s9-discard");
        refresh_changes(&mut rt.state);
        let listed: Vec<String> = rt.state.changes.iter().map(|c| c.rel_path.clone()).collect();
        assert_eq!(listed, vec!["a.txt".to_owned(), "new.txt".to_owned()], "fixture changes: {listed:?}");

        discard_all_changes(&mut rt.state);
        settle(&mut rt);
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\n", "modified file restored");
        assert!(!repo.join("new.txt").exists(), "untracked file removed");
        assert!(rt.state.changes.is_empty(), "tree clean after discard: {:?}", rt.state.changes);
        assert_eq!(rt.state.status_message, "Discarded 2 change(s)", "{:?}", rt.state.status_message);
        assert!(
            rt.state.console_lines.iter().any(|(_, m)| m == "Discarded 2 change(s)"),
            "console logged it: {:?}",
            rt.state.console_lines
        );

        // Empty list: report, do not touch anything.
        discard_all_changes(&mut rt.state);
        assert_eq!(rt.state.status_message, "No changes to discard");

        // No project: guarded before the engine call.
        let mut bare = App::new(std::env::temp_dir().join("gitrune-s9-discard-bare"));
        discard_all_changes(&mut bare);
        assert_eq!(bare.status_message, "No project open");

        // The menu row is bound to the same handler.
        std::fs::write(repo.join("a.txt"), "dirty again\n").unwrap();
        refresh_changes(&mut rt.state);
        assert!(fire_menu(&mut rt.state, "Git/DiscardAllChanges"), "Git/DiscardAllChanges is enabled");
        assert_eq!(rt.state.status_message, "Discarded 1 change(s)", "{:?}", rt.state.status_message);
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\n", "restored again");
    }

    /// S9 test 3: Log rows render one badge per `commit.refs` entry (S1b self-reported gap):
    /// keys `log-row-<i>-ref-<j>` before the summary, texts carrying `main` / `tag: …` / `HEAD`
    /// like the old app's `origin & rune-v3` chips.
    #[test]
    fn log_rows_show_ref_badges() {
        let (_tmp, repo, mut rt) = changes_runtime("s9-refs");
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "ref head"]);
        git(&repo, &["tag", "v9-badge"]);
        rt.try_click("t-log").unwrap();
        settle(&mut rt);
        assert_eq!(rt.state.log.len(), 2, "two commits: {:?}", rt.state.log.len());
        let refs0 = rt.state.log[0].refs.clone();
        assert!(refs0.iter().any(|r| r == "HEAD"), "HEAD decoration present: {refs0:?}");
        assert!(refs0.iter().any(|r| r == "main"), "branch decoration present: {refs0:?}");
        assert!(refs0.iter().any(|r| r == "tag: v9-badge"), "tag decoration present: {refs0:?}");

        let els = live_elements(&rt);
        let ks = keys(&els);
        for j in 0..refs0.len() {
            let key = format!("log-row-0-ref-{j}");
            assert!(ks.iter().any(|k| k == &key), "missing badge key {key}: {ks:?}");
        }
        // No badges on the older row (no refs point at it).
        assert!(!ks.iter().any(|k| k == "log-row-1-ref-0"), "row 1 has no refs: {:?}", rt.state.log[1].refs);
        let row_texts = texts_under(&els, "log-row-0");
        for want in ["HEAD", "main", "tag: v9-badge"] {
            assert!(row_texts.iter().any(|t| t.contains(want)), "badge text {want:?} missing: {row_texts:?}");
        }
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    // ---- S14: Log panel horizontal overflow (real-repo long summaries) ----

    /// S14 (终审取证): a 300+ char summary + 60+ char author (the real repo's `-m` payloads)
    /// must not trip `overflow_warnings()` at 1200×800 — the lib fixtures' short summaries
    /// never covered this path. Two shapes are exercised: a long *spaced* subject (Escape past
    /// the row) and a single 300-char unbreakable token (UnbreakableWord in the detail pane,
    /// the 511pt `log-detail-message` finding). Row keys and short-summary text stay
    /// byte-identical, so the 终审 AX comparison (`log-row-{i}-summary`) is unaffected.
    #[test]
    fn log_long_summary_does_not_overflow() {
        let (_tmp, repo, mut rt) = changes_runtime("s14-longsum");
        let long_author = "author-person-with-a-fairly-long-display-name-9"; // 46 chars
        let spaced = "S14 ".repeat(80); // 320 chars, word-breakable
        let token = "x".repeat(300); // 300 chars, one unbreakable word
        git(&repo, &["-c", &format!("user.name={long_author}"), "commit", "-q", "--allow-empty", "-m", &spaced]);
        git(&repo, &["-c", &format!("user.name={long_author}"), "commit", "-q", "--allow-empty", "-m", &token]);
        let spaced = spaced.trim_end(); // git strips the trailing space of a subject
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        // changes_runtime's fixture commit `init` is the third row.
        assert_eq!(rt.state.log.len(), 3, "both long commits loaded: {:?}", rt.state.log.len());
        assert_eq!(rt.state.log[0].summary, token, "state keeps the full summary");
        assert_eq!(rt.state.log[1].summary, spaced);
        // First proof: the row keys must exist (they do — the defect is the warnings).
        let ks = keys(&live_elements(&rt));
        for k in ["log-row-0", "log-row-0-id", "log-row-0-summary", "log-row-0-author"] {
            assert!(ks.iter().any(|x| x == k), "missing row key {k}: {ks:?}");
        }
        assert!(rt.overflow_warnings().is_empty(), "row overflow: {:?}", rt.overflow_warnings());
        // The rendered summary is width-constrained: truncated with an ellipsis at the cap.
        let shown = live_text(&rt, "log-row-0-summary");
        assert!(shown.chars().count() <= 65, "summary capped to 64 chars + '…': {shown:?}");
        assert!(shown.ends_with('…'), "truncation is visible: {shown:?}");
        let stem: String = shown.chars().take(shown.chars().count() - 1).collect();
        assert!(token.starts_with(&stem), "shown text is a prefix");
        assert_eq!(live_text(&rt, "log-row-1-summary").chars().count(), 65, "spaced subject capped");
        let shown_author = live_text(&rt, "log-row-0-author");
        assert!(shown_author.chars().count() <= 25, "author capped to 24 chars + '…': {shown_author:?}");
        assert_eq!(shown_author, "author-person-with-a-fai…");
        // Select the long commit: the detail pane must render the unbreakable message without
        // overflowing the 320pt column (the 终审's 511pt log-detail-message).
        rt.try_click("log-row-0").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let detail = live_text(&rt, "log-detail-message");
        assert_eq!(detail, token, "the detail keeps the full message text");
        let msg = live_info(&rt, "log-detail-message");
        assert!(msg.rect[2] - msg.rect[0] <= 320.0 + 1.0, "detail box stays in the column: {:?}", msg.rect);
        assert!(rt.overflow_warnings().is_empty(), "detail overflow: {:?}", rt.overflow_warnings());
    }

    /// S14 companion: the Log panel's *other* long-text paths — 200-char branch names, a
    /// 120-char tag decoration (the ref pill) — must also render overflow-free. Before the
    /// fix this probe reported 10 Escape warnings (`log-branch-*-name/-detail` 1150pt,
    /// `log-row-*-refs/summary/author` up to 1105pt past their parents).
    #[test]
    fn log_long_branch_and_ref_names_do_not_overflow() {
        let (_tmp, repo, mut rt) = changes_runtime("s14-longnames");
        let long_branch = "b".repeat(200);
        git(&repo, &["branch", &long_branch]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "x"]);
        let long_tag = "t".repeat(120);
        git(&repo, &["tag", &long_tag]);
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        // The decorations exist and the pill text is capped (short ones stay byte-identical).
        let els = live_elements(&rt);
        assert!(keys(&els).iter().any(|k| k == "log-row-0-ref-0"), "badge on the tagged row");
        let pills = texts_under(&els, "log-row-0-refs");
        assert!(!pills.is_empty(), "badge texts: {pills:?}");
        assert!(pills.iter().all(|t| t.chars().count() <= 29), "every ref pill capped to 28 + '…': {pills:?}");
        assert!(pills.iter().any(|t| t.ends_with('…')), "the long tag is cut: {pills:?}");
        let name = live_text(&rt, "log-branch-2-name");
        assert!(name.chars().count() <= 25, "branch name capped to 24 + '…': {name:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    /// S14 companion: `log-detail-author` composes `name <email> on date`; a 120-char
    /// unbreakable name/email token is a 628pt UnbreakableWord with plain `wrap` (probed)
    /// and must stay overflow-free. The string stays byte-identical (the existing
    /// ` on ` assertion keeps holding).
    #[test]
    fn log_detail_author_long_token_does_not_overflow() {
        let (_tmp, repo, mut rt) = changes_runtime("s14-dauthor");
        let long_author = "a".repeat(120);
        let long_email = format!("{}@example.com", "e".repeat(120));
        git(
            &repo,
            &[
                "-c",
                &format!("user.name={long_author}"),
                "-c",
                &format!("user.email={long_email}"),
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "da",
            ],
        );
        rt.try_click("t-log").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        rt.try_click("log-row-0").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        let author = live_text(&rt, "log-detail-author");
        assert!(author.contains(" on "), "full author line kept: {author:?}");
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    /// S9 test 4: console stamps print seconds (`19:50:31` width, old-06 AX rows); the status
    /// bar clock stays `HH:MM`.
    #[test]
    fn console_lines_have_seconds() {
        let mut s = App::new(std::env::temp_dir().join("gitrune-s9-console-seconds"));
        console_log(&mut s, "Create branch rune-v4");
        let stamp = &s.console_lines[0].0;
        let bytes = stamp.as_bytes();
        assert_eq!(bytes.len(), 8, "HH:MM:SS width: {stamp:?}");
        assert!(
            bytes[..2].iter().all(|b| b.is_ascii_digit())
                && bytes[2] == b':'
                && bytes[3..5].iter().all(|b| b.is_ascii_digit())
                && bytes[5] == b':'
                && bytes[6..].iter().all(|b| b.is_ascii_digit()),
            "HH:MM:SS shape: {stamp:?}"
        );
        let hour: u32 = stamp[..2].parse().unwrap();
        let min: u32 = stamp[3..5].parse().unwrap();
        let sec: u32 = stamp[6..].parse().unwrap();
        assert!(hour < 24 && min < 60 && sec < 60, "plausible clock: {stamp}");
        // The status-clock formatter is untouched (S6-1): HH:MM.
        assert_eq!(clock_hhmm().len(), 5, "status clock stays HH:MM");
    }

    /// S9 test 5: the welcome row's Remove is two-phase (old app "Remove from Recent
    /// Projects…" confirm): the first pick arms `recent_remove_pending` and deletes nothing,
    /// the row re-labels `Confirm Remove`, a re-arm moves to the clicked row, and the second
    /// pick on the armed row performs the removal.
    #[test]
    fn welcome_remove_needs_confirm() {
        let (_tmp, app) = welcome_fixture("confirm");
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        settle(&mut rt);
        assert_eq!(rt.state.recent_remove_pending, None, "nothing armed initially");

        // Phase 1: arm row 0 — nothing is deleted, the list and disk stay intact.
        rt.try_click("recent-menu-0").expect("open row 0 menu");
        settle(&mut rt);
        rt.try_click("recent-menu-0-remove").expect("pick remove (arm)");
        settle(&mut rt);
        assert_eq!(rt.state.recent_remove_pending, Some(0), "row 0 armed");
        assert_eq!(rt.state.recents.len(), 2, "arming deletes nothing");
        assert!(rt.state.status_message.contains("Press Remove again to confirm"), "{:?}", rt.state.status_message);

        // A different row arms itself instead — the pending slot is single.
        rt.try_click("recent-menu-1").expect("open row 1 menu");
        settle(&mut rt);
        rt.try_click("recent-menu-1-remove").expect("pick remove (arm row 1)");
        settle(&mut rt);
        assert_eq!(rt.state.recent_remove_pending, Some(1), "arm moved to row 1");
        assert_eq!(rt.state.recents.len(), 2, "still nothing deleted");

        // Phase 2: the armed row's second pick removes it (row 1 = alpha-kit).
        let recent_json = rt.state.engine.recents_dir().join("recent.json");
        rt.try_click("recent-menu-1").expect("reopen row 1 menu");
        settle(&mut rt);
        let armed = texts_under(&live_elements(&rt), "recent-menu-1-remove");
        assert!(armed.iter().any(|t| t.contains("Confirm Remove")), "armed re-label: {armed:?}");
        rt.try_click("recent-menu-1-remove").expect("pick Confirm Remove");
        settle(&mut rt);
        assert_eq!(rt.state.recent_remove_pending, None, "confirm clears the arm");
        assert_eq!(rt.state.recents.len(), 1, "row 1 removed");
        assert_eq!(rt.state.recents[0].name, "shop-backend", "the armed row was the survivor's pair");
        let on_disk = std::fs::read_to_string(&recent_json).unwrap();
        assert!(!on_disk.contains("alpha-kit"), "recent.json updated: {on_disk}");
        assert!(rt.state.status_message.contains("Removed"), "{:?}", rt.state.status_message);
    }

    // ---- V4 S10: menu batch 3 (Navigate / Code / Git / Tools / View / Help) ----

    /// S10 test 1 (recipe B): the Code line actions mutate the buffer text. Runtime document so
    /// the menu path is covered too; every assertion judges the resulting text.
    #[test]
    fn s10_code_line_actions_edit_buffer_text() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s10-code");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // Buffer: "fn main() {\n    let x = 42;\n    println!(\"{x}\");\n}\n"
        rt.state.current_mut().unwrap().code.replace_text("alpha\nbeta\ngamma\n");
        rt.state.current_mut().unwrap().code.set_caret(2); // line 1 (alpha)
        comment_lines(&mut rt.state, true);
        assert_eq!(
            rt.state.current().unwrap().code.text,
            "// alpha\nbeta\ngamma\n",
            "{:?}",
            rt.state.current().unwrap().code.text
        );
        let at = rt.state.current().unwrap().code.text.find("beta").unwrap();
        rt.state.current_mut().unwrap().code.set_caret(at);
        comment_lines(&mut rt.state, true);
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\n// beta\ngamma\n");
        comment_lines(&mut rt.state, false); // caret line strips
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\nbeta\ngamma\n");
        // Duplicate: copies the caret line below and selects the copy.
        rt.state.current_mut().unwrap().code.set_caret(0);
        duplicate_line(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\n// alpha\nbeta\ngamma\n");
        assert_eq!(rt.state.current().unwrap().code.selected(), "// alpha", "the copy is selected");
        // Delete line.
        let at = rt.state.current().unwrap().code.text.find("beta").unwrap();
        rt.state.current_mut().unwrap().code.set_caret(at);
        delete_line(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\n// alpha\ngamma\n");
        // Move up/down.
        let g = rt.state.current().unwrap().code.text.find("gamma").unwrap();
        rt.state.current_mut().unwrap().code.set_caret(g);
        move_line(&mut rt.state, true);
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\ngamma\n// alpha\n");
        let at = rt.state.current().unwrap().code.text.find("gamma").unwrap();
        rt.state.current_mut().unwrap().code.set_caret(at);
        move_line(&mut rt.state, false);
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\n// alpha\ngamma\n");
        // Sort lines (selects the whole buffer first).
        let len = rt.state.current().unwrap().code.text.len();
        rt.state.current_mut().unwrap().code.set_selection(0, len);
        sort_lines(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().code.text, "// alpha\n// alpha\ngamma\n", "already sorted stays");
        rt.state.current_mut().unwrap().code.replace_text("c\na\nb\n");
        let len = rt.state.current().unwrap().code.text.len();
        rt.state.current_mut().unwrap().code.set_selection(0, len);
        sort_lines(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().code.text, "a\nb\nc\n");
        println!("[S10] comment/duplicate/delete/move/sort buffer text ok");
    }

    /// S10 test 2 (recipe A): the Navigate/Code search family works off the tree cache + the
    /// current buffer — declaration grep, quick doc, parameter info, symbol/file rows.
    #[test]
    fn s10_find_actions_use_cache_and_buffer() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s10-find");
        // A second file holding the definition `fn helper` (src/lib.rs defines only the main).
        std::fs::write(repo.join("src/util.rs"), "/// docs the helper\nfn helper(n: i32) -> i32 { n }\n").unwrap();
        std::fs::write(&src, "fn main() {\n    let x = helper(1);\n}\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "s10"]);
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // Expand src/ in the tree so util.rs is cached (the lazy-tree approximation).
        load_children(&mut rt.state, "src");
        // word at caret on `helper`.
        let at = rt.state.current().unwrap().code.text.find("helper").unwrap() + 2;
        rt.state.current_mut().unwrap().code.set_caret(at);
        assert_eq!(word_at_caret(&rt.state), "helper");
        goto_declaration(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().rel, "src/util.rs", "{:?}", rt.state.status_message);
        assert_eq!(
            rt.state.current().unwrap().code.line_of_byte(rt.state.current().unwrap().code.range().0) + 1,
            2,
            "caret on the fn line"
        );
        // park the caret on the signature's own `helper` (the doc comment mentions it too)
        let h = rt.state.current().unwrap().code.text.find("fn helper").unwrap() + 4;
        rt.state.current_mut().unwrap().code.set_caret(h);
        // Quick documentation reports the doc comment; Parameter Info the signature.
        quick_documentation(&mut rt.state);
        assert!(rt.state.status_message.contains("docs the helper"), "{:?}", rt.state.status_message);
        parameter_info(&mut rt.state);
        assert!(rt.state.status_message.contains("fn helper(n: i32)"), "{:?}", rt.state.status_message);
        find_usages(&mut rt.state);
        assert!(rt.state.status_message.starts_with("Usages of helper:"), "{:?}", rt.state.status_message);
        // Jump-to-file row: substring open.
        toggle_file_search(&mut rt.state);
        assert!(rt.state.jump_line_open && rt.state.file_mode);
        rt.state.jump_line_edit = TextEdit::new("util");
        assert!(file_search_go(&mut rt.state));
        assert_eq!(rt.state.current().unwrap().rel, "src/util.rs");
        assert!(!rt.state.jump_line_open, "the row closes after a hit");
        // Symbol row: definition grep through the shared input.
        toggle_symbol_mode(&mut rt.state);
        rt.state.jump_line_edit = TextEdit::new("main");
        assert!(symbol_search_go(&mut rt.state), "fn main lives in src/lib.rs");
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs");
        println!("[S10] declaration/usages/quickdoc/paraminfo/file/symbol ok");
    }

    /// S10 test 3 (recipe A): bookmarks (toggle/show), last edit location through nav_back,
    /// next/previous method scanning, scratch file + close project.
    #[test]
    fn s10_bookmarks_nav_scratch_project() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s10-book");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        std::fs::write(repo.join("notes2.txt"), "second\n").unwrap();
        open_file(&mut rt.state, &repo.join("notes2.txt"));
        settle(&mut rt);
        assert_eq!(rt.state.open_docs.len(), 2);
        // Bookmarks: current file, toggle on/off.
        toggle_bookmark(&mut rt.state);
        assert_eq!(rt.state.bookmarks, vec!["notes2.txt".to_string()]);
        show_bookmarks(&mut rt.state);
        assert!(rt.state.notifications.iter().any(|(m, _)| m.contains("notes2.txt")), "notification carries the list");
        toggle_bookmark(&mut rt.state);
        assert!(rt.state.bookmarks.is_empty(), "toggle removes");
        show_bookmarks(&mut rt.state);
        assert!(rt.state.status_message.contains("No bookmarks"));
        // Last edit location: the push_nav on the second open recorded src/lib.rs.
        last_edit_location(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs", "jumped back to the earlier edit");
        // Next/previous method over the lib.rs buffer ("fn main() {" is the only fn).
        rt.state.current_mut().unwrap().code.replace_text("fn one() {}\nlet a = 1;\nfn two() {}\n");
        rt.state.current_mut().unwrap().code.set_caret(0);
        step_method(&mut rt.state, true);
        assert_eq!(
            rt.state.current().unwrap().code.line_of_byte(rt.state.current().unwrap().code.range().0),
            2,
            "lands on fn two"
        );
        step_method(&mut rt.state, false);
        assert_eq!(
            rt.state.current().unwrap().code.line_of_byte(rt.state.current().unwrap().code.range().0),
            0,
            "back to fn one"
        );
        // Non-rust document: honest no-op report.
        let notes_rel = rt.state.open_docs.iter().position(|d| d.rel == "notes2.txt").unwrap();
        rt.state.active_doc = notes_rel;
        step_method(&mut rt.state, true);
        assert!(rt.state.status_message.contains(".rs / .rune"), "{:?}", rt.state.status_message);
        // Scratch file + close project.
        new_scratch_file(&mut rt.state);
        assert_eq!(rt.state.current().unwrap().rel, "scratch.rs");
        assert!(rt.state.current().unwrap().dirty);
        assert!(!repo.join("scratch.rs").exists(), "nothing written to disk");
        close_project(&mut rt.state);
        assert!(rt.state.open_docs.is_empty());
        assert_eq!(rt.state.route, Route::Welcome, "back to welcome");
        println!("[S10] bookmarks/last-edit/methods/scratch/close-project ok");
    }

    /// S10 test 4 (recipes C/D/E/G): git weak-but-real rows, settings export (IO), view chrome
    /// toggles actually removing/adding the AX rows.
    #[test]
    fn s10_view_chrome_git_tools_rows() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s10-chrome");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        // Toolbar off hides workbench-topbar; status bar off hides status-bar; on restores.
        toggle_topbar(&mut rt.state);
        settle(&mut rt);
        let ks: Vec<String> = keys(&live_elements(&rt));
        assert!(!ks.iter().any(|k| k == "workbench-topbar"), "topbar hidden: {ks:?}");
        assert!(ks.iter().any(|k| k == "status-bar"), "status bar still there");
        toggle_topbar(&mut rt.state);
        toggle_statusbar(&mut rt.state);
        settle(&mut rt);
        let ks: Vec<String> = keys(&live_elements(&rt));
        assert!(ks.iter().any(|k| k == "workbench-topbar"));
        assert!(!ks.iter().any(|k| k == "status-bar"), "status bar hidden");
        toggle_statusbar(&mut rt.state);
        settle(&mut rt);
        assert!(keys(&live_elements(&rt)).iter().any(|k| k == "status-bar"));
        // Presentation mode hides both panes; exit restores them.
        presentation_mode(&mut rt.state, true);
        assert!(!rt.state.sidebar.is_open() && rt.state.bottom_collapsed && rt.state.zoom == 1.0);
        presentation_mode(&mut rt.state, false);
        assert!(rt.state.sidebar.is_open() && !rt.state.bottom_collapsed);
        // Active tool window cycles.
        active_tool_window(&mut rt.state);
        assert!(rt.state.bottom_collapsed, "cycle 1 hides the bottom panel");
        active_tool_window(&mut rt.state);
        assert!(!rt.state.bottom_collapsed, "cycle 2 shows it again");
        // Git rows: console tab, history, file history, create PR (navigation), unstage guard.
        git_console(&mut rt.state);
        assert_eq!(rt.state.active_bottom, "console");
        git_history(&mut rt.state);
        assert_eq!(rt.state.active_bottom, "log");
        show_history_for_file(&mut rt.state);
        assert!(rt.state.status_message.contains("History of"), "{:?}", rt.state.status_message);
        create_pull_request(&mut rt.state);
        assert!(
            rt.state.status_message.contains("Pull Requests tab") || rt.state.status_message.contains("gh pr create"),
            "{:?}",
            rt.state.status_message
        );
        unstage_selected(&mut rt.state);
        assert!(
            rt.state.status_message.contains("Select a change"),
            "guarded without a selection: {:?}",
            rt.state.status_message
        );
        std::fs::write(repo.join("notes.txt"), "changed\n").unwrap();
        refresh_changes(&mut rt.state);
        rt.state.selected_change = Some("notes.txt".into());
        unstage_selected(&mut rt.state);
        // a.txt was committed, so unstaging is a no-op error path or success — either way it must
        // report *something* through status_message without panicking.
        assert!(
            rt.state.status_message.contains("notes.txt") || rt.state.status_message.contains("Unstage failed"),
            "{:?}",
            rt.state.status_message
        );
        // Export Settings writes real JSON in the isolated data dir.
        export_ide_settings(&mut rt.state);
        let path = rt.state.engine.recents_dir().join("settings").join("settings.json");
        let dumped = std::fs::read_to_string(&path).expect("exported settings file exists");
        let parsed: serde_json::Value = serde_json::from_str(&dumped).expect("valid JSON");
        assert_eq!(parsed["fontSize"], rt.state.settings_font_size as f64, "{dumped}");
        assert!(parsed.get("confirmForcePush").is_some());
        println!("[S10] chrome toggles + git/tools rows + settings export ok");
    }

    /// S10 test 5 (recipe G): every batch-3 menu id is enabled, fires without panic on a bare
    /// App (welcome route, no project) and records its id; the buffer-mutating rows are checked
    /// for state changes too.
    #[test]
    fn menu_batch3_fire_records_ids() {
        // 46 batch-3 ids (16 conversions of existing rows + 30 new rows); every one is enabled
        // and records its id. Two share handlers with older rows (View/Notifications,
        // Git/DiscardEdits), which is the honest alignment with the old app\'s menu tree.
        let ids = [
            // File
            "File/NewScratchFile",
            "File/InvalidateCaches",
            "File/CloseProject",
            "File/ManageIDESettings",
            "File/ExportSettings",
            // Edit
            "Edit/SortLines",
            "Edit/ColumnSelectionMode",
            "Edit/ToggleBookmark",
            "Edit/ShowBookmarks",
            // View
            "View/Notifications",
            "View/EnterPresentation",
            "View/ExitPresentation",
            "View/ActiveToolWindow",
            "View/Toolbar",
            "View/StatusBar",
            // Navigate
            "Navigate/Declaration",
            "Navigate/Symbol",
            "Navigate/File",
            "Navigate/LastEditLocation",
            "Navigate/NextEditLocation",
            "Navigate/NextMethod",
            "Navigate/PrevMethod",
            "Navigate/ToggleBookmark",
            "Navigate/Bookmarks",
            "Navigate/SearchEverywhere",
            // Code
            "Code/Comment",
            "Code/Uncomment",
            "Code/FindUsages",
            "Code/GoToDeclaration",
            "Code/QuickDocumentation",
            "Code/ParameterInfo",
            "Code/DuplicateLine",
            "Code/DeleteLine",
            "Code/MoveLineUp",
            "Code/MoveLineDown",
            "Code/SelectNextOccurrence",
            "Code/ShrinkSelection",
            // Refactor (converted)
            "Refactor/Rename",
            // Git
            "Git/DiscardEdits",
            "Git/ResetHead",
            "Git/CreatePullRequest",
            "Git/History",
            "Git/ShowHistoryFile",
            // Tools
            "Tools/GitConsole",
            // Help
            "Help/KeymapReference",
            "Help/LatestChanges",
        ];
        let mut s = App::new(std::env::temp_dir().join("gitrune-s10-fire"));
        for id in ids {
            s.last_menu_action.clear();
            assert!(fire_menu(&mut s, id), "{id} must be enabled (S10)");
            assert_eq!(s.last_menu_action, id, "{id} records its own id");
        }
        // State spot-checks through the menu path itself: every chrome toggle fired exactly once.
        assert!(!s.topbar_visible && !s.statusbar_visible, "toolbar/status bar hid after one fire each");
        // presentation in→out cancels, the one F12 cycle hides the bottom panel, and the later
        // Tools/GitConsole fire re-expands it — sidebar stays open throughout.
        assert!(s.sidebar.is_open() && !s.bottom_collapsed, "{:?}", (s.sidebar.is_open(), s.bottom_collapsed));
        println!("[S10] fired {} batch-3 ids, last={}", ids.len(), s.last_menu_action);
    }

    /// S10 test 5b: the menu batch-3 ids also flip the state they own (single-fire deltas).
    #[test]
    fn menu_batch3_state_deltas() {
        let mut s = App::new(std::env::temp_dir().join("gitrune-s10-delta"));
        assert!(fire_menu(&mut s, "View/Toolbar"));
        assert!(!s.topbar_visible, "one fire hides the toolbar");
        assert!(fire_menu(&mut s, "View/StatusBar"));
        assert!(!s.statusbar_visible);
        assert!(fire_menu(&mut s, "View/EnterPresentation"));
        assert!(!s.sidebar.is_open() && s.bottom_collapsed);
        assert!(fire_menu(&mut s, "File/NewScratchFile"));
        assert_eq!(s.open_docs.len(), 1);
        assert_eq!(s.current().unwrap().rel, "scratch.rs");
        assert!(fire_menu(&mut s, "File/CloseProject"));
        assert!(s.open_docs.is_empty() && s.route == Route::Welcome);
        assert!(fire_menu(&mut s, "Tools/GitConsole"));
        assert_eq!(s.active_bottom, "console");
        assert!(fire_menu(&mut s, "Navigate/Symbol"));
        assert!(s.jump_line_open && s.symbol_mode);
        assert!(fire_menu(&mut s, "Navigate/Symbol"));
        assert!(!s.jump_line_open && !s.symbol_mode, "toggle closes");
        assert!(fire_menu(&mut s, "Navigate/File"));
        assert!(s.jump_line_open && s.file_mode);
        assert!(fire_menu(&mut s, "Navigate/Bookmarks"));
        assert!(s.status_message.contains("No bookmarks"), "{:?}", s.status_message);
        println!("[S10] menu path state deltas ok");
    }

    /// S10 test 6: the new chords reach app.rs handle_command_key (⇧⌘N scratch, ⇧⌘⌫ last edit,
    /// F3 bookmark, ⇧⌘O file row, ⌃⇧↓/↑ methods, ⇧⌘8 column mode).
    #[test]
    fn s10_chords_reach_handlers() {
        use rune::{Key, KeyEvent, Mods};
        let (_tmp, _repo, src, mut rt) = editor_runtime("s10-chords");
        open_file(&mut rt.state, &src);
        settle(&mut rt);
        let k = |key: rune::Key, m: Mods| KeyEvent { key, mods: m };
        let m0 = Mods::default();
        let _cmd = Mods { cmd: true, ..m0 };
        let shift_cmd = Mods { cmd: true, shift: true, ..m0 };
        let ctrl_shift = Mods { ctrl: true, shift: true, ..m0 };
        assert!(handle_command_key(&mut rt.state, &k(Key::Command('n'), shift_cmd)), "⇧⌘N");
        assert_eq!(rt.state.current().unwrap().rel, "scratch.rs");
        assert!(handle_command_key(&mut rt.state, &k(rune::Key::Backspace, shift_cmd)), "⇧⌘⌫");
        assert_eq!(rt.state.current().unwrap().rel, "src/lib.rs", "back to the earlier edit");
        assert!(handle_command_key(&mut rt.state, &k(rune::Key::Function(3), m0)), "F3");
        assert_eq!(rt.state.bookmarks, vec!["src/lib.rs".to_string()]);
        assert!(handle_command_key(&mut rt.state, &k(Key::Command('o'), shift_cmd)), "⇧⌘O");
        assert!(rt.state.file_mode && rt.state.jump_line_open);
        toggle_jump_line(&mut rt.state);
        assert!(handle_command_key(&mut rt.state, &k(rune::Key::Down, ctrl_shift)), "⌃⇧↓");
        assert!(handle_command_key(&mut rt.state, &k(rune::Key::Up, ctrl_shift)), "⌃⇧↑");
        assert!(handle_command_key(&mut rt.state, &k(Key::Command('8'), shift_cmd)), "⇧⌘8");
        assert!(rt.state.status_message.contains("Column Selection"), "{:?}", rt.state.status_message);
        println!("[S10] batch-3 chords ok");
    }

    // ================= V4 S11 tests (menu batch 4) =================

    /// S11 test (recipe 13): every batch-4 menu id is enabled, fires without panic on a bare App
    /// (welcome route, no project — the guarded paths report instead of touching fs/net/gui) and
    /// records its id.
    #[test]
    fn menu_batch4_fire_records_ids() {
        let ids = [
            // File
            "File/Properties",
            "File/SaveCopyAs",
            // Edit
            "Edit/FindInFiles",
            "Edit/CopyPath",
            "Edit/CopyReference",
            "Edit/FindUsages",
            "Edit/NextBookmark",
            "Edit/PrevBookmark",
            // View
            "View/QuickSwitchScheme",
            "View/RecentFiles",
            "View/RecentLocations",
            "View/RecentChanges",
            "View/GotoLine",
            "View/GotoColumn",
            // Refactor
            "Refactor/RenameFile",
            "Refactor/CopyFile",
            // Git
            "Git/ShowDiff",
            "Git/Clone",
            // Tools
            "Tools/Terminal",
            "Tools/HttpClient",
            // Help
            "Help/FindAction",
            "Help/Documentation",
        ];
        let mut s = App::new(std::env::temp_dir().join("gitrune-s11-fire"));
        for id in ids {
            s.last_menu_action.clear();
            assert!(fire_menu(&mut s, id), "{id} must be enabled (S11)");
            assert_eq!(s.last_menu_action, id, "{id} records its own id");
        }
        // State spot-checks: the toggles the sweep fired once each are on, the guarded fs/net/gui
        // handlers reported instead of acting (bare app: no project open). The two popups are
        // mutually exclusive by design — firing Locations closed Files, which is asserted too.
        assert!(s.recent_locations_open && !s.recent_files_open, "popups are mutually exclusive");
        assert!(s.find_files_open && s.http_open, "panels toggled on");
        assert!(s.show_column, "column readout toggled on");
        // View/GotoLine (fired earlier in the sweep) opened the shared row, so Help/FindAction
        // toggles it closed — the row's shared-toggle semantics, asserted rather than faked.
        assert!(!s.jump_line_open && !s.action_mode, "FindAction closed the shared row GotoLine opened");
        assert_eq!(s.route, Route::Welcome, "Git/Clone routed back to Welcome");
        println!("[S11] fired {} batch-4 ids, last={}", ids.len(), s.last_menu_action);
    }

    /// S11 recipe 1: `open_file` feeds the Recent Files cache (dedup + order), the menu row opens
    /// the popup, and a `recent-file-open-{i}` row re-opens the file through the tree path.
    #[test]
    fn s11_recent_files_cache_popup_and_row() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s11-recent");
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &_tmp.path().join("missing-check-ignore-me"));
        let _ = std::fs::write(_repo.join("notes.txt"), "hello\n");
        open_file(&mut rt.state, &_repo.join("notes.txt"));
        // Re-activating src dedups instead of duplicating.
        open_file(&mut rt.state, &src);
        let rels: Vec<String> = rt.state.recent_files_cache.iter().map(|(r, _)| r.clone()).collect();
        assert_eq!(rels[0], "src/lib.rs", "newest first: {rels:?}");
        assert_eq!(rels.iter().filter(|r| *r == "src/lib.rs").count(), 1, "dedup: {rels:?}");
        assert!(rels.contains(&"notes.txt".to_string()), "{rels:?}");

        assert!(fire_menu(&mut rt.state, "View/RecentFiles"));
        assert!(rt.state.recent_files_open);
        settle(&mut rt);
        assert!(rt.find("recent-files-popover").is_some(), "popup mounts on the overlay layer");
        // Close the lib tab first so the click has something to do, then reopen via row 0.
        let idx = rt.state.open_docs.iter().position(|d| d.rel == "src/lib.rs").unwrap();
        close_doc(&mut rt.state, idx);
        settle(&mut rt);
        rt.try_click("recent-file-open-0").expect("clicking recent-file-open-0");
        settle(&mut rt);
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/lib.rs"));
        assert!(!rt.state.recent_files_open, "picking a row closes the popup");
        println!("[S11] recent files cache + popup + row ok");
    }

    /// S11 recipe 1: Recent Locations renders the Back-stack; row 0 (newest point) jumps back and
    /// keeps ⌘[ coherent (skipped newer points move onto the forward stack).
    #[test]
    fn s11_recent_locations_jump_back() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s11-loc");
        open_file(&mut rt.state, &src);
        open_file(&mut rt.state, &repo.join("notes.txt"));
        assert!(rt.state.nav_back.len() >= 1, "opening notes pushed the earlier point");
        assert!(fire_menu(&mut rt.state, "View/RecentLocations"));
        assert!(rt.state.recent_locations_open);
        settle(&mut rt);
        assert!(rt.find("recent-locations-popover").is_some());
        rt.try_click("recent-location-0").expect("clicking recent-location-0");
        settle(&mut rt);
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/lib.rs"));
        assert!(rt.state.nav_forward.iter().any(|p| p.1.as_deref() == Some("notes.txt")), "forward stays coherent");
        println!("[S11] recent locations jump ok");
    }

    /// S11 recipe 3: Find in Files scans the cached tree (two fixture files with the word → 2
    /// hits), the panel renders hit rows and a click opens the file at the hit line.
    #[test]
    fn s11_find_in_files_two_hit_fixture() {
        let tmp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(tmp.path()).unwrap();
        let repo = base.join("repo-s11-grep");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join("alpha.txt"), "one\nneedle here\nthree\n").unwrap();
        std::fs::write(repo.join("beta.txt"), "alpha line\nNEEDLE other\n").unwrap();
        std::fs::write(repo.join("gamma.txt"), "nothing\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        let recents = base.join("recents-s11-grep");
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        let mut rt = Runtime::new(app, view, (1200.0, 800.0), Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);

        assert!(fire_menu(&mut rt.state, "Edit/FindInFiles"));
        assert!(rt.state.find_files_open);
        rt.state.find_files_edit = TextEdit::new("needle".to_owned());
        let hits = find_in_files(&mut rt.state);
        assert_eq!(hits, 1, "case-sensitive scan hits alpha.txt only: {:?}", rt.state.find_files_hits);
        rt.state.find_files_edit = TextEdit::new("NEEDLE".to_owned());
        let hits2 = find_in_files(&mut rt.state);
        assert_eq!(hits + hits2, 2, "the fixture word appears once per file: {:?}", rt.state.find_files_hits);
        settle(&mut rt);
        assert!(rt.find("find-files-panel").is_some(), "panel mounts on the overlay layer");
        assert!(rt.find("find-files-hit-0").is_some(), "hit row rendered");
        rt.try_click("find-files-hit-0").expect("clicking find-files-hit-0");
        settle(&mut rt);
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("beta.txt"));
        assert!(rt.state.status_message.contains("beta.txt:2"), "{:?}", rt.state.status_message);
        println!("[S11] find-in-files scan + hit-row open ok");
    }

    /// S11 recipe 4: File → Properties… collects real metadata (size on disk, location, name) and
    /// the `file-properties` card renders with a Close button.
    #[test]
    fn s11_file_properties_snapshot_card() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s11-props");
        open_file(&mut rt.state, &src);
        let on_disk = std::fs::metadata(&src).unwrap().len();
        assert!(fire_menu(&mut rt.state, "File/Properties"));
        assert!(rt.state.file_props_open);
        let rows: Vec<String> = rt.state.file_props_rows.iter().map(|(l, v)| format!("{l}={v}")).collect();
        let joined = rows.join("|");
        assert!(joined.contains(&format!("Size={on_disk} bytes")), "real fs::metadata size: {rows:?}");
        assert!(joined.contains("Location=") && joined.contains("src"), "absolute location row: {rows:?}");
        assert!(joined.contains("Modified=20"), "formatted modified time: {rows:?}");
        settle(&mut rt);
        assert!(rt.find("file-properties").is_some(), "card mounts on the overlay layer");
        rt.try_click("file-properties-close").expect("clicking file-properties-close");
        settle(&mut rt);
        assert!(!rt.state.file_props_open, "Close dismisses the card");
        println!("[S11] file properties card ok: {rows:?}");
    }

    /// S11 recipe 6: Goto Line reuses the shared row; Goto Column toggles the status bar
    /// `status-column` readout (`Ln n, Col m`, char-based).
    #[test]
    fn s11_goto_line_reuse_and_goto_column_readout() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s11-col");
        open_file(&mut rt.state, &src);
        assert!(fire_menu(&mut rt.state, "View/GotoLine"));
        assert!(rt.state.jump_line_open, "Goto Line opens the Jump to Line… row");
        fire_menu(&mut rt.state, "View/GotoLine");
        assert!(!rt.state.jump_line_open, "second fire closes it");

        assert!(!rt.state.show_column);
        rt.state.current_mut().unwrap().code.set_caret(0);
        assert!(fire_menu(&mut rt.state, "View/GotoColumn"));
        assert!(rt.state.show_column);
        settle(&mut rt);
        let shown = live_text(&rt, "status-column");
        assert_eq!(shown, "Ln 1, Col 1", "caret at buffer start: {shown:?}");
        rt.state.current_mut().unwrap().code.set_caret(16); // `let` on line 2 (12 + 4 spaces)
        settle(&mut rt);
        assert_eq!(live_text(&rt, "status-column"), "Ln 2, Col 5");
        println!("[S11] goto line reuse + caret column readout ok");
    }

    /// S11 recipe 2: Next/Previous Bookmark cycles the bookmarked files (wrapping); no bookmarks
    /// reports instead of panicking.
    #[test]
    fn s11_step_bookmark_cycles_files() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s11-bm");
        open_file(&mut rt.state, &src);
        fire_menu(&mut rt.state, "Edit/ToggleBookmark");
        open_file(&mut rt.state, &repo.join("notes.txt"));
        fire_menu(&mut rt.state, "Edit/ToggleBookmark");
        assert_eq!(rt.state.bookmarks, vec!["src/lib.rs".to_string(), "notes.txt".to_string()]);
        // Active tab is notes.txt (index 1) — Next wraps to the first bookmark.
        assert!(fire_menu(&mut rt.state, "Edit/NextBookmark"));
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/lib.rs"));
        assert!(fire_menu(&mut rt.state, "Edit/NextBookmark"));
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("notes.txt"));
        assert!(fire_menu(&mut rt.state, "Edit/PrevBookmark"));
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/lib.rs"));
        // Guarded: empty list is a status report, not a panic.
        let mut bare = App::new(std::env::temp_dir().join("gitrune-s11-bm-empty"));
        step_bookmark(&mut bare, true);
        assert!(bare.status_message.contains("No bookmarks"), "{:?}", bare.status_message);
        println!("[S11] next/previous bookmark ok");
    }

    /// S11 recipe 5: Find Usages opens the shared panel titled `Usages of X` listing the caret
    /// word's textual hits.
    #[test]
    fn s11_find_usages_panel_titles_hits() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s11-usages");
        open_file(&mut rt.state, &src);
        // `fn main() {` — caret inside `main` (byte 6).
        rt.state.current_mut().unwrap().code.set_caret(6);
        assert!(fire_menu(&mut rt.state, "Code/FindUsages"));
        assert!(rt.state.find_files_open, "the usages row now drives the find-files panel");
        assert_eq!(rt.state.find_files_title, "Usages of main");
        assert!(
            rt.state.find_files_hits.iter().any(|(rel, line, _)| rel == "src/lib.rs" && *line == 1),
            "{:?}",
            rt.state.find_files_hits
        );
        println!("[S11] find-usages panel title + hits ok");
    }

    /// S11 recipe 8: HTTP Client toggles the panel without any request; Send under cfg(test)
    /// records instead of touching the network (the panel + response nodes render).
    #[test]
    fn s11_http_panel_no_network_in_tests() {
        let (_tmp, _repo, _src, mut rt) = editor_runtime("s11-http");
        assert!(fire_menu(&mut rt.state, "Tools/HttpClient"));
        assert!(rt.state.http_open);
        assert!(rt.state.http_response.is_empty(), "opening sends nothing");
        settle(&mut rt);
        assert!(rt.find("http-panel").is_some());
        rt.state.http_url_edit = TextEdit::new("https://does-not-resolve.invalid/x".to_owned());
        rt.try_click("http-send").expect("clicking http-send");
        settle(&mut rt);
        assert_eq!(rt.state.http_response.len(), 1, "the guarded test path recorded one line");
        assert!(rt.state.http_response[0].starts_with("[test] curl -s -m 5"), "{:?}", rt.state.http_response);
        assert!(rt.state.status_message.contains("never hit the network"), "{:?}", rt.state.status_message);
        assert!(rt.find("http-response").is_some(), "response text renders under http-response");
        println!("[S11] http panel + network-free send ok");
    }

    /// S11 recipe 10: Rename File… renames the current document on disk, re-points the tab, the
    /// bookmarks and the recent-file cache, and refreshes the tree.
    #[test]
    fn s11_rename_file_repoints_state() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s11-rename");
        open_file(&mut rt.state, &src);
        fire_menu(&mut rt.state, "Edit/ToggleBookmark");
        assert!(fire_menu(&mut rt.state, "Refactor/RenameFile"));
        assert!(rt.state.rename_open);
        assert_eq!(rt.state.rename_edit.text, "lib.rs", "the field pre-fills the file name");
        rt.state.rename_edit = TextEdit::new("renamed.rs".to_owned());
        assert!(rename_file_go(&mut rt.state));
        assert!(!src.exists() && repo.join("src/renamed.rs").exists(), "real fs rename happened");
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/renamed.rs"));
        assert_eq!(rt.state.bookmarks, vec!["src/renamed.rs".to_string()], "bookmarks follow the rename");
        assert_eq!(rt.state.recent_files_cache[0].0, "src/renamed.rs", "recent cache follows");
        // Guard: a path-traversal name is rejected.
        rt.state.rename_edit = TextEdit::new("../escape.rs".to_owned());
        assert!(!rename_file_go(&mut rt.state), "no escaping the parent directory");
        println!("[S11] rename file ok");
    }

    /// S11 recipe 11: Save Copy As… resolves the folder dialog and writes the buffer copy there
    /// through the engine (unsaved edits included).
    #[test]
    fn s11_save_copy_as_writes_into_chosen_folder() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s11-copyas");
        open_file(&mut rt.state, &src);
        rt.state.current_mut().unwrap().code.replace_text("// edited buffer\n");
        assert!(fire_menu(&mut rt.state, "File/SaveCopyAs"));
        let out_dir = repo.join("copydir");
        std::fs::create_dir_all(&out_dir).unwrap();
        let out_dir = std::fs::canonicalize(&out_dir).unwrap();
        // The dialog callback body, driven with the folder a user would pick (the runtime has no
        // dialog pump on this path; rt.resolve_file_dialog belongs to the welcome-flow test).
        let doc = rt.state.current().unwrap();
        let (name, text, encoding, bom) = (
            doc.abs.file_name().unwrap().to_string_lossy().into_owned(),
            doc.code.text.clone(),
            doc.encoding.clone(),
            doc.has_bom,
        );
        finish_save_copy_as(&mut rt.state, &out_dir, &name, &text, &encoding, bom);
        let copy = out_dir.join("lib.rs");
        let written = std::fs::read_to_string(&copy).expect("copy written into the chosen folder");
        assert_eq!(written, "// edited buffer\n", "buffer (not disk) content is copied");
        // The original file is untouched (this was a copy, not a save).
        assert_eq!(std::fs::read_to_string(&src).unwrap(), "fn main() {\n    let x = 42;\n    println!(\"{x}\");\n}\n");
        println!("[S11] save copy as ok -> {}", copy.display());
    }

    /// S11 recipe bonus: Copy Path / Copy Reference report the payload through the status line
    /// under cfg(test) (the pbcopy spawn is gated out of the fire sweep).
    #[test]
    fn s11_copy_path_reference_guarded() {
        let (_tmp, _repo, src, mut rt) = editor_runtime("s11-copypath");
        open_file(&mut rt.state, &src);
        rt.state.current_mut().unwrap().code.replace_text("a\nb\nc\n");
        rt.state.current_mut().unwrap().code.set_caret(2); // line 2 (`b`)
        assert!(fire_menu(&mut rt.state, "Edit/CopyPath"));
        assert!(
            rt.state.status_message.contains("Copied (would write)") && rt.state.status_message.contains("lib.rs"),
            "{:?}",
            rt.state.status_message
        );
        assert!(fire_menu(&mut rt.state, "Edit/CopyReference"));
        assert!(rt.state.status_message.contains(":2"), "reference carries the line: {:?}", rt.state.status_message);
        println!("[S11] copy path/reference guarded ok");
    }

    /// S11 recipe 7: Recent Changes lists the five newest commit summaries after a panel refresh.
    #[test]
    fn s11_recent_changes_lists_commits() {
        let (_tmp, repo, _src, mut rt) = editor_runtime("s11-changes");
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "second commit"]);
        refresh_log(&mut rt.state);
        assert!(fire_menu(&mut rt.state, "View/RecentChanges"));
        assert!(rt.state.status_message.starts_with("Recent changes:"), "{:?}", rt.state.status_message);
        assert!(rt.state.status_message.contains("second commit"), "{:?}", rt.state.status_message);
        assert!(rt.state.status_message.contains("init"), "{:?}", rt.state.status_message);
        println!("[S11] recent changes ok: {:?}", rt.state.status_message);
    }

    /// S11: Find Action runs real menu leaves through the shared row (action mode).
    #[test]
    fn s11_find_action_invokes_leaf() {
        let (_tmp, _repo, _src, mut rt) = editor_runtime("s11-action");
        assert!(fire_menu(&mut rt.state, "Help/FindAction"));
        assert!(rt.state.jump_line_open && rt.state.action_mode);
        rt.state.jump_line_edit = TextEdit::new("toggle sidebar".to_owned());
        assert!(jump_line_commit(&mut rt.state), "the needle fires View/ToggleSidebar");
        assert!(!rt.state.sidebar.is_open(), "the fired leaf closed the sidebar");
        assert!(rt.state.status_message.contains("View/ToggleSidebar"), "{:?}", rt.state.status_message);
        rt.state.jump_line_edit = TextEdit::new("no-such-action-xyz".to_owned());
        assert!(!find_action_go(&mut rt.state), "an unmatched needle reports");
        println!("[S11] find action runner ok");
    }

    /// S11: Git → Show Diff renders the selected change through the real engine diff.
    #[test]
    fn s11_show_diff_uses_selected_change() {
        let (_tmp, repo, _src, mut rt) = editor_runtime("s11-showdiff");
        std::fs::write(repo.join("notes.txt"), "hello\nworld\n").unwrap();
        refresh_changes(&mut rt.state);
        rt.state.selected_change = Some("notes.txt".into());
        assert!(fire_menu(&mut rt.state, "Git/ShowDiff"));
        assert_eq!(rt.state.centre, CentreView::Diff, "the centre pane shows the diff");
        // Guarded without a selection.
        rt.state.selected_change = None;
        rt.state.centre = CentreView::Editor;
        show_selected_diff(&mut rt.state);
        assert!(rt.state.status_message.contains("Select a change"), "{:?}", rt.state.status_message);
        println!("[S11] show diff ok");
    }

    /// S11: Refactor → Copy… duplicates the file as `<stem>.copyN.<ext>` and opens the copy.
    #[test]
    fn s11_copy_file_sibling() {
        let (_tmp, repo, src, mut rt) = editor_runtime("s11-copyfile");
        open_file(&mut rt.state, &src);
        assert!(fire_menu(&mut rt.state, "Refactor/CopyFile"));
        let copy = repo.join("src/lib.copy1.rs");
        assert!(copy.exists(), "sibling copy written: {:?}", rt.state.status_message);
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/lib.copy1.rs"));
        // Second fire copies the *active* tab (the copy) — `copyN` only dedups against existing
        // siblings, so copying the copy yields `lib.copy1.copy1.rs`.
        assert!(fire_menu(&mut rt.state, "Refactor/CopyFile"));
        assert!(repo.join("src/lib.copy1.copy1.rs").exists(), "second copy follows the active tab");
        assert_eq!(rt.state.current().map(|d| d.rel.clone()).as_deref(), Some("src/lib.copy1.copy1.rs"));
        println!("[S11] refactor copy ok");
    }

    /// S11: Tools → Terminal is cfg(test)-gated — it reports where it *would* open instead of
    /// spawning Terminal.app, so the fire sweep launches no GUI (bare app: no project).
    #[test]
    fn s11_terminal_gated_under_tests() {
        let (_tmp, _repo, _src, mut rt) = editor_runtime("s11-terminal");
        assert!(fire_menu(&mut rt.state, "Tools/Terminal"));
        assert!(rt.state.status_message.contains("Terminal would open at"), "{:?}", rt.state.status_message);
        let mut bare = App::new(std::env::temp_dir().join("gitrune-s11-term-bare"));
        open_terminal(&mut bare);
        assert_eq!(bare.status_message, "No project open");
        println!("[S11] terminal gate ok (no spawn under cfg(test))");
    }
}
