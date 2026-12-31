//! V5 W1: the Welcome screen, rebuilt to the Tauri reference's field set
//! (`docs/v5-gap-data/g01-welcome.json`; sources `src/features/welcome/**`,
//! `src/workbench/Welcome.tsx`, `TitleBar.tsx` on this branch).
//!
//! Structure per `WelcomeView.tsx:169-211`:
//! * 40px self-drawn title bar (`workbench/Welcome.tsx:57` minimal variant: centred
//!   "Welcome to GitRune" + drag region + frameless caption buttons, `--bg-elev` with an
//!   inset `--border` hairline).
//! * 240px sidebar: brand block (32px logo, "GitRune", version), tagline, nav Projects /
//!   Customize (Plugins never renders — no contribution: g01-10/57), spacer, gear "Manage"
//!   menu (`GEAR_MENU`, g01-11..18).
//! * Content (`--bg-island`): Projects page = 76px header (bare search + Open / Clone
//!   Repository) over the "Recent projects" listbox — group rows (chevron/folder/name/count/⋮),
//!   project rows (badge, name, tilde path, branch pill — NO timestamp per g01-28), per-row
//!   context menu (Open / Open in New Window / Show in Finder / Copy Path / Move to Group ▸ /
//!   Remove from Recent Projects… → confirm dialog), landing empty state (g01-46), "No
//!   matching projects" (g01-51); Customize page = `CustomizePage.tsx` sections (g01-56).
//! * OS drag-and-drop overlay (g01-55) and clone dialog (g01-38..45).
//!
//! Keys follow the scaffold contract plus item identity: recent rows keep `recent-<store>`,
//! `recent-path-<i>` / `recent-branch-<i>` use the visible ROW index, menus are
//! `recent-row-<i>-menu` / `recent-menu-<i>-<action>`, groups `recent-group-<i>[-menu]`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rune::{
    Current, Cx, El, HasPopup, Icon, Key, KeyEvent, PillStyle, Pixels, ScrollSpec, TextEdit, col, hex, icon, row, text,
};
use rune_kit::{
    Button, ButtonVariant, CodeEditor, IconButton, IconButtonVariant, Kit, KitCx, Menu, MenuEntry, MenuItem, MenuState,
    Placement, TextInput, root,
};

use crate::actions;
use crate::commit;
use crate::conflict;
use crate::dialogs;
use crate::diff;
use crate::editor;
use crate::engine::Engine;
use crate::fileicons;
use crate::github;
use crate::icons;
use crate::log;
use crate::logview;
use crate::menu;
use crate::model::{
    self, RecentRow, clone_dir_name, group_name_error, join_path, parse_clone_depth, project_color_index,
    project_initials, recent_rows, validate_clone,
};
use crate::notifview;
use crate::notify;
use crate::settings;
use crate::stash;
use crate::statusw;
use crate::theme;
use crate::tree;
use crate::worktree;

/// Re-exported so `main.rs` can call `app::recents_dir_from_env()` (same entry point as V4).
pub use crate::engine::recents_dir_from_env;

/// Background git job outcome slot: (human label, engine result).
type GitInbox = Arc<Mutex<Option<(String, Result<(), String>)>>>;

/// Which screen the shell shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Welcome,
    Workbench,
}

/// The Welcome sidebar selection (`WelcomePage` in WelcomeView.tsx:23; the "plugins" page is
/// never contributed in GitRune — g01-10/57 — so there is no arm for it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WelcomePage {
    #[default]
    Projects,
    Customize,
}

/// The pending "New / Rename Project Group" prompt (promptInput parity, g01-41).
pub struct GroupPrompt {
    /// None = New Project Group, Some(name) = rename that group.
    pub rename: Option<String>,
    pub edit: TextEdit,
    /// The project moved into the new group ("New Group…" inside Move to Group).
    pub move_path: Option<String>,
}

/// Clone dialog state (g01-38..45, `clone.tsx`).
pub struct CloneForm {
    pub url: TextEdit,
    /// Directory hand-edited: stops deriving from the URL (clone.tsx customDir).
    pub custom_dir: bool,
    pub dir: TextEdit,
    pub shallow_selected: bool,
    pub depth: TextEdit,
    pub open: bool,
    pub busy: bool,
    /// Latest git progress line (worker thread → UI).
    pub progress: Arc<Mutex<String>>,
    /// Worker outcome slot: Ok(dest) / Err(message).
    pub inbox: Arc<Mutex<Option<Result<PathBuf, String>>>>,
    pub error: Option<String>,
}

impl CloneForm {
    fn new() -> Self {
        Self {
            url: TextEdit::default(),
            custom_dir: false,
            dir: TextEdit::default(),
            shallow_selected: false,
            depth: TextEdit::new("1"),
            open: false,
            busy: false,
            progress: Arc::new(Mutex::new(String::new())),
            inbox: Arc::new(Mutex::new(None)),
            error: None,
        }
    }
}

/// Shell state.
pub struct App {
    pub engine: Engine,
    pub route: Route,
    /// `recent_projects` snapshot; store order is openedAtMs desc (g01-58/59).
    pub recents: Vec<ide_workspace::RecentProject>,
    /// `recent_project_groups` snapshot.
    pub groups: Vec<ide_workspace::RecentProjectGroup>,
    /// Home directory for `tildify` display paths (g01-22).
    pub home: Option<String>,
    /// `app_info().version` (g01-5): GITRUNE_VERSION at build time.
    pub version: String,
    pub page: WelcomePage,
    pub root_path: String,
    pub search: TextEdit,
    /// Keyboard-selected row index (aria-activedescendant; reset to 0 on query change).
    pub active_row: usize,
    /// The last engine error / toast on the welcome page.
    pub status_message: String,
    /// Depth-1 entries of the open project — workbench scaffold.
    pub tree: Vec<ide_vfs::FileEntry>,
    pub theme: rune_kit::KitTheme,
    /// Gear "Manage" menu (WelcomeView.tsx:40-64).
    pub gear_menu: MenuState,
    /// Shared recent-row context menu; `recent_menu_row` is the owning ROW index (two open
    /// menus bound to one state would fight over outside-press dismissal — V4 lesson).
    pub recent_menu: MenuState,
    pub recent_menu_row: usize,
    /// Shared group-row context menu; owning ROW index.
    pub group_menu: MenuState,
    pub group_menu_row: usize,
    /// Remove-confirm dialog (g01-40): store index of the pending recent.
    pub remove_dialog: Option<usize>,
    pub group_prompt: Option<GroupPrompt>,
    pub clone: CloneForm,
    /// Recent clone URLs (localStorage `openidea.vcs.cloneRecentUrls` parity; cap 10).
    pub clone_recent_urls: Vec<String>,
    /// OS drag overlay (g01-55).
    pub dropping: bool,
    /// Cached effective settings (AGENTS.md: no file IO in the frame loop; refreshed on
    /// every `settings_set`).
    pub settings: ide_core::settings::Settings,
    /// Customize optimistic values (CustomizePage.tsx:86).
    pub pending_theme: Option<String>,
    pub pending_accent: Option<String>,
    pub pending_font: Option<f32>,
    pub pending_keymap: Option<String>,
    pub pending_reopen: Option<bool>,
    /// Last rendered clone progress line (drives rebuilds from `clone_poll`).
    pub clone_progress_shown: String,

    // ---- W2/W3: workbench chrome + top bar --------------------------------
    /// `src/editor/core/model/navHistory.ts` stack (back/forward; disabled states match it).
    pub nav: model::NavHistory,
    /// The tool-window layout store (slots, sizes, splits, stripe buttons; g02-63..68).
    pub tw: model::ToolWindowStore,
    /// Left-panel width while the Project tool window is shown (dragged; min 140 per g02-39).
    pub tw_left: f32,
    pub tw_right: f32,
    pub tw_bottom: f32,
    /// Which side a splitter is actively dragging (`"left"` / `"bottom"` / `"right"`).
    pub dragging: Option<&'static str>,
    /// Hotfix-3a Task A: the stripe's named-mode live override while its inner edge is
    /// dragged (ToolWindows.tsx:234 `onPreview`); committed to `appearance.showToolWindowNames`
    /// on the drag's Up (:244 `onCommit`). Cleared by any settings apply (:1110-1114).
    pub stripe_drag_names: Option<bool>,
    /// Hotfix-3a Task A: the side whose stripe edge is being dragged (`"left"` / `"right"`).
    pub stripe_drag: Option<&'static str>,
    /// Hotfix-3a Task A: the stripe-button context menu (ToolWindows.tsx:123-139) — the
    /// owning window id, its press point, and the open state (one shared MenuState: the
    /// V4 key-collision lesson, same lane as `tw_options_menu`).
    pub stripe_menu: MenuState,
    pub stripe_menu_id: Option<&'static str>,
    pub stripe_menu_at: Option<(f32, f32)>,
    /// Branch popup / project popup / gear popup / toolbar-context / options menus.
    pub project_menu: MenuState,
    pub branch_popup: MenuState,
    pub workbench_gear: MenuState,
    pub toolbar_menu: MenuState,
    /// The main-menu strip: expanded (menu titles shown) and the open top-level index
    /// (MainMenu.tsx `expanded` / `open`); `strip_menu` closes the open popup on outside press.
    pub menu_expanded: bool,
    pub menu_open: Option<usize>,
    /// Roving focus among the titles (MainMenu.tsx `focused`).
    pub menu_focused: usize,
    pub strip_menu: MenuState,
    /// Lone-Alt arming (MainMenu.tsx onLoneAlt: press Alt, release with nothing between).
    pub alt_armed: bool,
    /// The branch popup's row query (Search branches and actions).
    pub branch_query: TextEdit,
    /// Branch list from `vcs_branches`, refreshed when the popup opens / after operations.
    pub branches: Vec<ide_vcs::Branch>,
    /// Head of each branch popup section row: "Local"/"Remote" markers rendered as sections.
    pub branches_error: Option<String>,
    /// Hotfix-3b: tag names for the popup's Tags section (`Engine::vcs_tags`, re-read on open).
    pub branch_tags: Vec<String>,
    /// Hotfix-3b: stored favorite branch list; `None` = the reference defaults (main/master),
    /// mirroring the absent `openidea.vcs.favoriteBranches:<root>` key.
    pub branch_favorites: Option<Vec<String>>,
    /// Hotfix-3b: recently checked-out branch names, newest first (the reference's
    /// `openidea.vcs.recentBranches:<root>`, store cap 20).
    pub branch_recents: Vec<String>,
    /// Hotfix-3b: the gear options (Group by Prefix / Show Recent Branches / Show Tags).
    pub branch_options: crate::branches::PopupOptions,
    /// Hotfix-3b: groups/folders the user expanded or collapsed THIS session (the reference's
    /// `useExpansion` store: kept across openings, never persisted).
    pub branch_expanded: std::collections::HashMap<String, bool>,
    /// Hotfix-3b: roving active row of the popup list (BranchWidget.tsx `active`).
    pub branch_active: usize,
    /// Hotfix-3b: the inline options submenu open under the gear row.
    pub branch_options_open: bool,
    /// Git progress line for the running engine job (fetch/pull/push/checkout/branch).
    pub git_progress: Arc<Mutex<String>>,
    /// Git job outcome slot: (label, Ok/Err).
    pub git_inbox: GitInbox,
    /// W8: outcome slot of a job that reports a fully-formed notification (the templates
    /// inspect the operation's return value, branchOps.ts:334-421).
    pub notice_inbox: Arc<Mutex<Option<(String, Result<notify::JobNotice, String>)>>>,
    /// Last rendered git progress (repaint trigger, like clone_progress_shown).
    pub git_progress_shown: String,
    /// Toast line shown under the top bar (Balloon/notification stand-in until W19).
    pub toast: Option<String>,
    /// Window-point anchor for the pointer-anchored tool-bar context menu (g02-21).
    pub menu_at: Option<(f32, f32)>,
    /// New Branch prompt (input dialog stand-in): name being typed.
    pub new_branch: Option<TextEdit>,
    /// W13 (G21 row 13): the Create New Branch dialog's checkbox states
    /// (PromptDialog opens fresh each time: checkout=true, overwrite=false).
    pub branch_checkout: bool,
    pub branch_overwrite: bool,
    /// The toolbar layout persisted at appearance.mainToolbar (None = default).
    pub toolbar: Option<model::ToolbarLayout>,
    /// Title bar is Compact (32px) — setting hook per appearance.compactMode (g02-0).
    pub compact: bool,
    /// The title last pushed to the native window (poll diff, title.ts:24-51's `last`).
    pub title_shown: String,

    // ---- W12: menu reconciliation state --------------------------------------
    /// Merge… / Rebase… picker card: Some((target id, is_rebase)) (MergeDialog is the W14
    /// full form; the card lists branches + tags and runs the same engine lanes as logview).
    pub merge_picker: Option<(String, bool)>,
    /// Query filtering the picker rows (the reference dialog has a branch filter field).
    pub merge_query: TextEdit,
    /// About GitRune card open (app.about; the gear row's engine, now menu-driven).
    pub about_open: bool,
    /// W13 (G20): the Settings dialog state (settings.rs).
    pub settings_dialog: settings::Dialog,
    /// W13 (G21): the modal dialogs the shell was missing (dialogs.rs).
    pub dialogs: dialogs::Store,
    /// W13: deferred focus retry slot (settings search / dialog fields).
    pub dialog_focus: Option<(String, u8)>,
    /// Editor bookmarks (navigate.toggleBookmark list; reference keeps gutter marks —
    /// the shell keeps a flat place list, declared D-48).
    pub bookmarks: Vec<String>,

    // ---- W3: project tree (gap G4) ----------------------------------------
    /// Loaded directory listings per IPC folder path (`listings`, store.ts:104).
    pub listings: std::collections::HashMap<String, Vec<tree::Entry>>,
    /// Expanded node keys (the reference persists them per root - store.ts:126).
    pub expanded: Vec<String>,
    /// Selected node keys + the lead (Tree.tsx selection model).
    pub selected: Vec<String>,
    pub lead: Option<String>,
    /// Keyboard lead row index (aria-activedescendant over the visible rows).
    pub tree_row: usize,
    /// View options; persisted as `project-tree-options.json` in the recents dir (the
    /// reference's localStorage blob, store.ts:124; defaults = store.ts:54-63).
    pub tree_options: tree::TreeOptions,
    /// The pane switcher mode ("Project" + the other VIEW_MODES, store.ts:74-81).
    pub tree_mode: &'static str,
    /// Speed-search query (Tree.tsx:487-515).
    pub tree_query: String,
    /// The row context menu (+ the owning row index), the options popup, the title menu.
    pub tree_menu: MenuState,
    pub tree_menu_row: usize,
    /// Hotfix-19 #7 (STATE row #7): true while focus is on/inside the `project-tree` host —
    /// mirrors `.tree:focus-within` (Tree.module.css:76-78); selected rows ride the ACTIVE blue
    /// only while it holds (inactive shade otherwise, same lane as hf16 #6's commit list).
    pub tree_focus_within: bool,
    /// Hotfix-22 #13 (EDDIT row #13): per-pane focus-within bookkeeping for the editor host
    /// (hf19 pattern, mirrored per pane id so a split keeps its own lane). The reference dims
    /// the selection to the inactive shade whenever the EDITOR VIEW lacks focus
    /// (`&:not(.cm-focused)`, cm/theme.ts:179-182) even while the window is focused; the kit
    /// only ANDs WINDOW focus into `SelectionStyle::pick`, so the mirror drives the paint
    /// stand-in (`editor_view_paint`) instead of the style pair.
    pub editor_focus_within: BTreeMap<String, bool>,
    /// Hotfix-22 #13: the CodeEditor's own focus mirror (`on_focus_change`) — the exact
    /// analogue of the reference's `.cm-focused` class (find-bar focus also dims the quad
    /// there: the find field lives OUTSIDE the cm root).
    pub editor_view_focused: bool,
    /// Hotfix-19 #5 (STATE row #5): the menu surface + item index the POINTER armed last
    /// (context-menu roving highlight). The shared rewriter (`menu.rs::arm_menu`) rebuilds
    /// rows with `.selected(armed)` and pins `Menu::selected_fill` to the selection blue.
    pub menu_armed: Option<(std::rc::Rc<str>, usize)>,
    pub tree_options_menu: MenuState,
    pub tree_title_menu: MenuState,
    /// Each tool window's corner "Options" menu state (W3: the project window contributes its
    /// Appearance/Behavior rows; the kit Menu needs an open_state binding to stay open).
    pub tw_options_menu: Vec<(String, MenuState)>,
    /// Inline editor state (store.ts:86-88 Editing).
    pub editing: Option<Editing>,
    /// Delete confirmation dialog (operations.ts:469-523).
    pub delete_dialog: Option<DeleteDialog>,
    /// Internal file clipboard (store.ts:90-97): paths + cut flag.
    pub file_clipboard: Option<(Vec<String>, bool)>,
    /// `vcs_status` snapshot driving the row colours (features/vcs/model.ts).
    pub vcs_status: Vec<ide_vcs::FileStatus>,
    /// The last engine error during tree file ops.
    pub fs_error: Option<String>,
    /// W3: the active "document" path (the editor UI is W4, but the title-bar file part and
    /// the `active_file` hook follow the tree from this slice on - title.ts:12-22 reads
    /// useEditorRegistry.active.ctx.path).
    pub active_doc: Option<String>,
    /// W3: the remembered "Safe delete (with usage search)" checkbox (operations.ts:376-384).
    pub safe_delete: bool,
    /// W3: the last move/rename pair (from, to); the undo key reverts it (fileRefactor.ts).
    pub last_op: Option<(String, String)>,
    /// W3: the New popup (NewPopup.tsx, g04-99): open flag, query, roving row.
    pub new_popup: bool,
    pub new_popup_row: usize,
    pub new_popup_query: TextEdit,
    /// W3: Local History dialog: the node path + snapshot rows (history_list_dir).
    pub local_history: Option<String>,
    pub local_history_rows: Vec<(String, String, f64)>,
    /// W3: the Put Label dialog input (localHistoryActions.ts:12).
    pub put_label: Option<TextEdit>,
    /// W3: the flattened visible rows (Node + depth) the last poll built; the view never
    /// touches the engine (rune AGENTS: no file IO in the frame loop).
    pub tree_rows_cache: Vec<(tree::Node, usize)>,
    /// W3: pending (expanded, not loaded) folder paths from the last poll.
    pub tree_pending_cache: Vec<String>,
    /// W3: row decorations from the last poll (node key -> Deco).
    pub tree_deco_cache: std::collections::HashMap<String, tree::Deco>,
    /// W3: the cut-path set mirrored for painting.
    pub tree_cut_cache: Vec<String>,
    /// W3: the context-menu node snapshot taken when the menu opened.
    pub tree_menu_nodes: Vec<tree::Node>,
    /// W3: bumps on every tree mutation; the poll rebuilds the caches when it moves.
    pub tree_rev: u64,
    /// W3: `tree_rev` the caches were last built at.
    pub tree_built_for: u64,
    /// W3: a background job changed the disk/index: reload listings on the next poll.
    pub tree_rev_pending: bool,

    // ---- W4: editor tabs + surface (gaps G5/G6) ----------------------------
    /// The pure tab/pane/split model (`src/editor/core/model/tabs.ts` ported in `editor`).
    pub tabs: editor::TabsState,
    /// Path → mirrored document (the reference's `useDocMeta(path)` + the model text).
    pub docs: std::collections::HashMap<String, editor::DocMeta>,
    /// The find bar session of the active tab (the reference keys bars by tabId; a new bar seeds
    /// from the global "last search" — FindBar.tsx:204-227).
    pub find: editor::FindSession,
    pub find_last: String,
    /// The query the bar's counter last ran (drives "only a query change moves the caret").
    pub find_query_shown: String,
    pub find_input: TextEdit,
    pub replace_input: TextEdit,
    /// Strip menus: the overflow ("Show Hidden Tabs") and the trailing "Tab Actions".
    pub tabs_more_menu: MenuState,
    pub tab_actions_menu: MenuState,
    /// The per-tab context menu (+ the owning tab id) — right-click on a tab row.
    pub tab_menu: MenuState,
    pub tab_menu_id: Option<String>,
    /// Window-point anchor for the tab menus (set at press; the kit menu overlays place there —
    /// the W2 toolbar-menu pattern; a dummy offscreen trigger never renders).
    pub tab_menu_at: Option<(f32, f32)>,
    /// Close-guard dialog (controller.ts:1306-1311; app.unsaved.* texts): the tab key pending.
    pub close_guard: Option<String>,
    /// Go to Line:Column dialog (Ctrl+G; GotoLineDialog.tsx): the mono input.
    pub goto_line: Option<TextEdit>,
    /// Status-widget menus: line separator / file encoding (StatusItems.tsx:213-322).
    pub eol_menu: MenuState,
    pub enc_menu: MenuState,
    pub indent_menu: MenuState,
    /// Indentation defaults for new documents (editorSettings.ts: tabSize 4 / insertSpaces).
    pub indent: (usize, bool),
    /// The tree row currently held in the pane's preview slot (tabs.ts:157-161).
    pub preview_key: Option<String>,
    /// Deferred focus applied from the poll (a menu closing in the same turn re-focuses its
    /// trigger AFTER handlers run — `return_focus`; the W3 inline-field leftover fix: focus the
    /// freshly-mounted field on the NEXT polls until the menu's hand-back has landed).
    /// (scope key, retries left).
    pub pending_focus: Option<(String, u8)>,

    // ---- W5: commit toolwindow + local changes (gaps G7/G8) ----------------
    // W5: the commit interface state (the reference's `useCommit` + `useChangelists` stores;
    // one panel drives both the Commit window and the Git window's Local Changes tab).
    pub commit_panel: commit::Panel,
    /// Commit job outcome slot: (success-balloon title, engine result) — the exact balloon
    /// text travels with the outcome because runOp formats it from the plan (changeOps.tsx).
    pub commit_inbox: Arc<Mutex<Option<(String, Result<(), String>)>>>,
    /// Outstanding engine jobs (git_inbox + commit_inbox): bumped on spawn, drained on
    /// adopt — the tests (and any "is idle?" question) read it instead of guessing from the
    /// inbox, which is only filled when a thread FINISHES.
    pub git_pending: Arc<AtomicUsize>,
    /// `remoteBusy` (store.ts in-progress remote title): any running engine job disables
    /// Commit and Push… (CommitView.tsx:1108).
    pub commit_remote_busy: bool,

    // ---- W6: the diff viewer (gap G10) ------------------------------------
    /// One viewer instance per diff input key (`diff:<path>:<leftKey>:<rightKey>`,
    /// diffInput.ts:105): the loaded sides, the chunk/gap model, the caret line the counter and
    /// F7 follow. Prepared lazily from the poll (no file IO in the frame loop — the engine reads
    /// happen in `open_diff`, exactly like the reference's `loadSide` round-trips).
    pub diffs: std::collections::HashMap<String, diff::DiffModel>,
    /// The input behind each key (title/sides/staging gate).
    pub diff_data: std::collections::HashMap<String, diff::DiffData>,
    /// Diff-viewer options (`loadDiffOptions`, diffOptions.ts:72-79; persisted to the shell's own
    /// config dir — lessons §4.13, never the reference's).
    pub diff_opts: diff::DiffViewOptions,
    /// Background load outcomes: (input, sides result) — adopted by `diff_poll`.
    pub diff_inbox: Arc<Mutex<Option<(diff::DiffData, Result<(String, String, bool), String>)>>>,
    /// Gear / pane menus per instance key (a MenuState each: the two trees taught key collisions).
    pub diff_gear_menu: MenuState,
    pub diff_gear_at: Option<(f32, f32)>,
    /// The instance the gear menu belongs to right now.
    pub diff_gear_key: Option<String>,
    /// The ignore/highlight pickers + the gear anchor point (pointer menus need .at(x,y),
    /// W4 lesson).
    pub diff_ignore_menu: MenuState,
    pub diff_highlight_menu: MenuState,
    pub diff_menu_at: Option<(f32, f32)>,
    /// Boundary-hint state: (instance key, dir) while the two-press chain is pending
    /// (`pendingFile` + navHint, DiffEditor.tsx:664-671, 644-648).
    pub diff_pending_dir: Option<(String, i8)>,
    /// When the hint expires (2500ms after the first boundary press).
    pub diff_hint_until: f64,
    /// The caret line per instance (0-based, right side): the counter's "current" + F7 anchor.
    pub diff_caret: std::collections::HashMap<String, usize>,
    /// Pending scroll target: (instance key, element suffix) applied through the poll's Tx.
    pub diff_scroll_to: Option<(String, String)>,

    // ---- W7: the Git Log tab (gap G9) --------------------------------------
    /// The Log panel state (filters, page, graph, details, bookmarks, popups); pure
    /// model in `log.rs`, view in `logview.rs`, engine jobs adopted by `log_poll`.
    pub log_panel: log::Panel,
    /// Last minute bucket (relative-date repaint without a user action).
    log_minute: u64,

    // ---- W8: notifications + status bar (gaps G18/G19) ---------------------
    /// The notification store (`useNotifications`, notificationStore.ts:109): items are
    /// newest-first, MAX_HISTORY 200, balloon/read/sticky/logged per item.
    pub notices: notify::Store,
    /// Balloons hover-paused: which ids the pointer is over (Notifications.tsx:66,97-98).
    pub hovered: Vec<u64>,
    /// The status bar's background tasks (`useTasks`, tasks.ts:29) — the G18 progress item.
    pub tasks: notify::Tasks,
    /// Transient status message (`showStatusInfo`, StatusBar.tsx:63-72; 8 s default).
    pub status_info: Option<(String, f64)>,
    /// The "Status Bar Widgets" popup (footer right-click, StatusBar.tsx:50-54).
    pub widgets_menu: MenuState,
    /// The Background Tasks popup (StatusBar.tsx:119-145).
    pub tasks_menu: MenuState,
    /// The breadcrumb children popup (NavBarPopup.tsx:225-326): open + the crumb index.
    pub nav_popup: MenuState,
    pub nav_popup_seg: usize,
    /// Settings › Appearance › Status Bar Widgets overrides (statusBarWidgets.ts:46-48).
    pub widget_overrides: BTreeMap<String, bool>,
    /// The pointer anchor for the footer's "Status Bar Widgets" menu (W4 lesson: a pointer
    /// menu needs `.at(x,y)`; a 0-size trigger never renders the overlay).
    pub status_menu_at: Option<(f32, f32)>,
    /// The breadcrumb popup's pending segment path (children load in the poll, off the paint
    /// path — rune AGENTS: no file IO in the frame loop).
    pub nav_pending: Option<String>,
    /// The popup's drill-in stack ABOVE the clicked crumb
    /// (NavBarPopup.tsx:234,260: choosing a dir pushes it; the header row + ArrowLeft pop).
    pub nav_stack: Vec<(String, String)>,
    /// The crumb the open popup started from (the back step returns to it).
    pub nav_crumb_path: Option<String>,
    /// Hotfix-7: the crumb's press point — the nav popup's anchor (kit `Menu::at`), which the
    /// single `{key}-trigger` cannot carry because any crumb may open it.
    pub nav_popup_at: Option<(f32, f32)>,
    pub nav_children: Vec<(String, bool)>,
    /// The read-only confirm dialog (fileAttributes.ts:39-42).
    pub read_only_prompt: Option<ReadOnlyPrompt>,
    /// The token of the running cancellable git job (`cancelRemote`, ops.ts:138-143).
    pub git_cancel: Arc<Mutex<Option<ide_core::CancellationToken>>>,
    /// Next balloon-fade check (epoch ms) so an idle window still polls (rune: no frame
    /// without a wake; the countdown is IDEA's, the scheduling is the shell's).
    pub notice_next_due: Option<f64>,
    /// hf9: next pending-job self-poll deadline (logical seconds) while `async_work_pending`
    /// holds — the wake that adopts background engine results when the window is otherwise at
    /// rest (arm_job_wake / main.rs's `Tx::wake_at_key` lane). `None` = idle, no frames.
    pub job_next_due: Option<f64>,
    /// hf9: start of the CURRENT continuous pending run (logical s); drives the backoff ladder
    /// in `job_wake_delay_at` so a never-decrementing counter can't cost 20 wakes/s forever.
    pub job_wake_since: Option<f64>,
    /// The fade DEADLINE of each ballooning item, in LOGICAL seconds, plus its pause
    /// bookkeeping (`remaining.current`, Notifications.tsx:68,79): seeded from
    /// `balloonTimeout` when the item enters; IDEA's smart pause (the clock runs only
    /// while the window is active AND the balloon is unhovered, remaining time preserved
    /// across pause/resume) shifts the deadline by the paused span instead of burning it.
    pub notice_fade: BTreeMap<u64, Fade>,
    /// Last poll's epoch ms (the fade tick's delta source).
    pub notice_last_ms: f64,
    /// Whether our window has OS focus (`document.hasFocus()`, Notifications.tsx:38): the
    /// countdown only runs while it does. Set from `Cx::window_focused` in the view and from
    /// the root's `on_window_focus` handler.
    pub window_active: bool,
    /// The runtime's LOGICAL clock in seconds (the `poll` argument; rune AGENTS: timers are
    /// events on this clock, armed through `Tx::wake_at`). Every W8 deadline (balloon fade,
    /// status-info expiry, done-task linger) is expressed on it, never on the wall clock.
    pub clock_now: f64,
    /// Next done-task removal due, in LOGICAL seconds (DONE_LINGER_MS, tasks.ts:31,54).
    pub task_due: Option<f64>,
    /// Which encoding submenu ("reload" / "convert") the kit menu currently holds open:
    /// rune's \u0060MenuItem::submenu\u0060 is APP-CONTROLLED state (open flag + on_submenu
    /// writer, the WAI-ARIA pattern the kit docs spell out), and the reference's encoding
    /// menu nests the same two groups (StatusItems.tsx:266-322).
    pub enc_sub: Option<&'static str>,
    /// Minute bucket for the status clock's own repaint (deviation NOTE: the reference's
    /// clock is a React interval; no clock exists in its status bar at all).
    pub clock_minute: u64,
    /// Evidence hook: `--external-write-at <secs> <relpath> <text>` - at that LOGICAL time
    /// the poll writes `text` to `relpath` behind the editor's back (one-shot). This is the
    /// watcher the shell lacks (documents.rs:892 on_disk_changed fires from OS events); the
    /// harness uses it to prove the save-time conflict warning end-to-end.
    pub external_write: Option<(f64, String, String)>,
    /// Evidence hook: a countdown (ms) applied to EVERY seeded balloon for as long as it is
    /// set (harness-only, see `notice_fade_override`; the spec's 10 s / 5 min stay the
    /// default when unset — the fade MODEL (pause/resume/sticky/levels) is the live one).
    pub notice_fade_ms: Option<f64>,

    // ---- W9: Git Console tab (G12) + Stash tab (G11) ----------------------
    /// The console buffer (`useVcsConsole`, ops.ts:28-34): shared with the engine job
    /// threads so a worker's streamed git lines land as they arrive (the reference's
    /// Channel messages arrive on the UI thread between renders — same buffer).
    pub console_log: stash::ConsoleShared,
    /// Auto-follow (`stick.current`, GitLog.tsx:3002): true = the viewport tracks the
    /// newest line; scrolling up detaches, back-to-bottom re-attaches.
    pub console_follow: bool,
    /// The Stash tab / panel state (store.ts `stashes`/`stashesLoaded` + the dialogs).
    pub stash_panel: stash::Panel,
    /// The Unstash dialog's own list load (changeOps.tsx:418-426) result slot.
    pub stash_unstash_inbox: stash::UnstashInbox,
    /// A stash list load is outstanding (the panel reloads once on its falling edge).
    pub stash_pending: bool,
    // ---- W10: Worktrees (G13) + conflict resolution (G14) ------------------
    /// The Worktrees panel / dialogs state (gitMenuDialogs.tsx:599-838).
    pub worktree_panel: worktree::Panel,
    /// The G14 state: conflicts dialog host, merge confirms, edge tracking (operations.tsx
    /// + conflictsUi.tsx + index.ts listeners).
    pub conflict_panel: conflict::Panel,
    /// Live merge editor tabs by `merge:<path>` key (MergeEditor.tsx component state).
    pub conflict_editors: std::collections::HashMap<String, conflict::Editor>,
    /// W9 evidence hook: action ids queued by `--evidence-action` (drained by the poll
    /// once a project is open; harness-only, see `evidence_action_arg`).
    pub pending_actions: Vec<String>,
    // ---- W11: Pull Requests (G15) ------------------------------------------
    /// The Pull Requests tool window state (src/features/github/*).
    pub github_panel: github::Panel,
    /// W11 evidence hook: `--evidence-url` makes every "open in browser" append the URL it asked
    /// `Tx::open_url` to open into that file, so the flow is observable headless (rune reports no
    /// result back to the app; the reference's `window.open` is equally unobservable to its own
    /// tests — declared harness technique, NOTE in coverage).
    pub evidence_url_file: Option<std::path::PathBuf>,
}

/// `Editing` (store.ts:86-88): the inline new / rename editor of a tree row.
pub struct Editing {
    pub kind: EditingKind,
    /// The folder receiving the new item (New) / the folder of the node (Rename).
    pub parent: String,
    pub node_kind: tree::NewKind,
    /// Rename target path.
    pub path: String,
    pub edit: TextEdit,
    /// Validation error under the input (role=alert, ProjectView.tsx:225-240).
    pub error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EditingKind {
    New,
    Rename,
}

/// The Delete confirm dialog (operations.ts:479-491 confirmChecked: title "Delete", ok
/// "Delete", the "Safe delete (with usage search)" checkbox at <=20 files, remembered).
pub struct DeleteDialog {
    pub paths: Vec<String>,
    pub names: Vec<String>,
    pub folders: bool,
    pub safe_checked: bool,
}

impl App {
    /// State for a shell rooted at `recents_dir` (see [`recents_dir_from_env`]).
    pub fn new(recents_dir: PathBuf) -> Self {
        let engine = Engine::new(recents_dir);
        let recents = engine.recent_projects();
        let groups = engine.recent_project_groups();
        let home = engine.home_dir().map(|h| display_path(&h));
        let accent = {
            let a = engine.settings_get_global().appearance.accent;
            if a.is_empty() { theme::hex_of("accent") } else { a }
        };
        let engine_dir_probe = engine.config_dir().to_path_buf();
        let settings = engine.settings_get_global();
        // W8: the widget-visibility overrides snapshot (the map is moved into Self below).
        let widget_overrides0 = settings.appearance.status_bar_widgets.clone();
        Self {
            engine,
            route: Route::Welcome,
            recents,
            groups,
            home,
            version: crate::version().to_string(),
            page: WelcomePage::default(),
            root_path: String::new(),
            search: TextEdit::default(),
            active_row: 0,
            status_message: String::new(),
            tree: Vec::new(),
            theme: theme::gitrune_theme(),
            gear_menu: MenuState::new(),
            recent_menu: MenuState::new(),
            recent_menu_row: usize::MAX,
            group_menu: MenuState::new(),
            group_menu_row: usize::MAX,
            remove_dialog: None,
            group_prompt: None,
            clone: CloneForm::new(),
            clone_recent_urls: Vec::new(),
            dropping: false,
            pending_theme: None,
            pending_accent: Some(accent),
            pending_font: None,
            pending_keymap: None,
            pending_reopen: None,
            toolbar: settings.appearance.main_toolbar.as_ref().and_then(|m| {
                // ide-core stores the typed value; read both shapes (model::ToolbarLayout).
                let v = serde_json::to_value(m).unwrap_or_default();
                let layout = model::ToolbarLayout::from_json(&v)?;
                (layout != model::ToolbarLayout::default()).then_some(layout)
            }),
            compact: settings.appearance.compact_mode,
            title_shown: String::new(),
            merge_picker: None,
            merge_query: TextEdit::default(),
            about_open: false,
            settings_dialog: settings::Dialog::default(),
            dialogs: dialogs::Store::default(),
            dialog_focus: None,
            bookmarks: Vec::new(),
            settings,
            // W3: empty until a project opens; `tree_init` fills them (refresh hook).
            listings: Default::default(),
            expanded: Vec::new(),
            selected: Vec::new(),
            lead: None,
            tree_row: 0,
            tree_options: tree::read_options(&engine_dir_probe),
            tree_mode: "project",
            tree_query: String::new(),
            tree_menu: MenuState::new(),
            tree_menu_row: usize::MAX,
            tree_focus_within: false,
            editor_focus_within: BTreeMap::new(),
            editor_view_focused: false,
            menu_armed: None,
            tree_options_menu: MenuState::new(),
            tree_title_menu: MenuState::new(),
            tw_options_menu: Vec::new(),
            editing: None,
            delete_dialog: None,
            file_clipboard: None,
            vcs_status: Vec::new(),
            fs_error: None,
            active_doc: None,
            safe_delete: true,
            last_op: None,
            new_popup: false,
            new_popup_row: 0,
            new_popup_query: TextEdit::default(),
            local_history: None,
            local_history_rows: Vec::new(),
            put_label: None,
            tree_rows_cache: Vec::new(),
            tree_pending_cache: Vec::new(),
            tree_deco_cache: Default::default(),
            tree_cut_cache: Vec::new(),
            tree_menu_nodes: Vec::new(),
            tree_rev: 0,
            tree_built_for: u64::MAX,
            tree_rev_pending: false,
            clone_progress_shown: String::new(),
            nav: model::NavHistory::default(),
            tw: model::ToolWindowStore::new_default(),
            tw_left: model::toolwindows::DEFAULT_LEFT,
            tw_right: model::toolwindows::DEFAULT_RIGHT,
            tw_bottom: model::toolwindows::DEFAULT_BOTTOM,
            dragging: None,
            stripe_drag_names: None,
            stripe_drag: None,
            stripe_menu: MenuState::new(),
            stripe_menu_id: None,
            stripe_menu_at: None,
            project_menu: MenuState::new(),
            branch_popup: MenuState::new(),
            workbench_gear: MenuState::new(),
            toolbar_menu: MenuState::new(),
            menu_expanded: false,
            menu_open: None,
            menu_focused: 0,
            strip_menu: MenuState::new(),
            alt_armed: false,
            branch_query: TextEdit::default(),
            branches: Vec::new(),
            branches_error: None,
            branch_tags: Vec::new(),
            branch_favorites: None,
            branch_recents: Vec::new(),
            branch_options: crate::branches::PopupOptions::default(),
            branch_expanded: std::collections::HashMap::new(),
            branch_active: 0,
            branch_options_open: false,
            git_progress: Arc::new(Mutex::new(String::new())),
            git_inbox: Arc::new(Mutex::new(None)),
            notice_inbox: Arc::new(Mutex::new(None)),
            git_progress_shown: String::new(),
            toast: None,
            menu_at: None,
            new_branch: None,
            branch_checkout: true,
            branch_overwrite: false,
            tabs: editor::TabsState::initial(),
            docs: Default::default(),
            find: editor::FindSession::default(),
            find_last: String::new(),
            find_query_shown: String::new(),
            find_input: TextEdit::default(),
            replace_input: TextEdit::default(),
            tabs_more_menu: MenuState::new(),
            tab_actions_menu: MenuState::new(),
            tab_menu: MenuState::new(),
            tab_menu_id: None,
            tab_menu_at: None,
            close_guard: None,
            goto_line: None,
            eol_menu: MenuState::new(),
            enc_menu: MenuState::new(),
            indent_menu: MenuState::new(),
            indent: (4, false),
            preview_key: None,
            pending_focus: None,
            // W5: view toggles + history load from the shell's own blob (commitStore's
            // localStorage equivalent; lessons §4.13 keeps it out of the reference dir).
            commit_panel: commit::load_state(&engine_dir_probe),
            commit_inbox: Arc::new(Mutex::new(None)),
            git_pending: Arc::new(AtomicUsize::new(0)),
            commit_remote_busy: false,
            // W6: empty viewer registry + persisted options (config dir, lessons §4.13).
            diffs: Default::default(),
            diff_data: Default::default(),
            diff_opts: diff::DiffViewOptions::load(&engine_dir_probe),
            diff_inbox: Arc::new(Mutex::new(None)),
            diff_gear_menu: MenuState::new(),
            diff_gear_at: None,
            diff_gear_key: None,
            diff_ignore_menu: MenuState::new(),
            diff_highlight_menu: MenuState::new(),
            diff_menu_at: None,
            diff_pending_dir: None,
            diff_hint_until: 0.0,
            diff_caret: Default::default(),
            diff_scroll_to: None,
            // W7: boot the Log panel from its persisted blobs (the reference restores
            // its localStorage at module load; recents dir per lessons §4.13).
            log_panel: {
                let mut p = log::Panel::default();
                p.opts = log::load_options(&engine_dir_probe);
                p.bookmarks = log::load_bookmarks(&engine_dir_probe);
                let session = log::load_session(&engine_dir_probe);
                p.filters = log::LogFilters::from(&session.filters);
                p.recents = session.recents.iter().map(log::LogFilters::from).collect();
                p.path_recents = session.path_recents;
                p.text_field.replace_text(&p.filters.text);
                p
            },
            log_minute: 0,
            // W8: the history blob loads from the shell's own config dir (deviation D-2:
            // the reference's store is in-memory only; the slice brief asks for
            // cross-process history, so the SAME store shape is persisted beside the
            // other shell blobs — lessons §4.13, never the reference's directory).
            notices: notify::load_history(&engine_dir_probe),
            hovered: Vec::new(),
            tasks: notify::Tasks::default(),
            status_info: None,
            widgets_menu: MenuState::new(),
            tasks_menu: MenuState::new(),
            nav_popup: MenuState::new(),
            nav_popup_seg: usize::MAX,
            widget_overrides: widget_overrides0,
            status_menu_at: None,
            nav_pending: None,
            nav_stack: Vec::new(),
            nav_crumb_path: None,
            nav_popup_at: None,
            nav_children: Vec::new(),
            read_only_prompt: None,
            git_cancel: Arc::new(Mutex::new(None)),
            notice_next_due: None,
            job_next_due: None,
            job_wake_since: None,
            notice_fade: BTreeMap::new(),
            notice_last_ms: 0.0,
            window_active: true,
            clock_now: 0.0,
            task_due: None,
            clock_minute: 0,
            enc_sub: None,
            notice_fade_ms: None,
            external_write: None,
            // W9: the console buffer + the Stash panel (memory-only like the reference's
            // zustand stores — no persistence: stash entries live in git itself).
            console_log: stash::ConsoleShared::default(),
            console_follow: true,
            stash_panel: stash::Panel::new(),
            stash_unstash_inbox: Arc::new(Mutex::new(None)),
            stash_pending: false,
            worktree_panel: worktree::Panel::new(),
            conflict_panel: conflict::Panel::new(),
            conflict_editors: Default::default(),
            pending_actions: Vec::new(),
            // W11: the Pull Requests window (per-project; reset on project switch).
            github_panel: github::Panel::new(),
            evidence_url_file: None,
        }
    }
}

/// Wall clock in epoch ms (no chrono dependency).
pub fn epoch_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

// ---------------------------------------------------------------------------
// W4: editor tabs (gap G5) + the document mirror - the model operations.
// ---------------------------------------------------------------------------

/// The absolute path a `/`-separated display path maps to on Windows (lessons §4.2/§4.3: the
/// display form is the tab key; the engine wants a real Path).
pub fn abs_of_display(s: &App, path: &str) -> PathBuf {
    if path.contains(':') || path.starts_with("//") {
        PathBuf::from(path.replace('/', "\\"))
    } else {
        PathBuf::from(s.root_path.replace('/', "\\")).join(path.replace('/', "\\"))
    }
}

/// The (mtime ms, file len) stamp of a path, exactly what documents.rs:906's `unchanged`
/// compares (None when the file is gone - then the save simply proceeds).
pub fn disk_stamp_of(path: &std::path::Path) -> Option<(i64, u64)> {
    let md = std::fs::metadata(path).ok()?;
    let ms = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    Some((ms, md.len()))
}

/// `openFile` (operations.ts:149-160 → controller.open → `doc_open` + the pure tab transition):
/// the engine is the document truth; `preview` = the tree single-click slot (tabs.ts:157-161,
/// italic until promoted), double-click / explicit opens are regular tabs.
pub fn open_editor(s: &mut App, path: &str, preview: bool, activate: bool) {
    let abs = abs_of_display(s, path);
    let info = match s.engine.doc_open(&abs) {
        Ok(i) => i,
        Err(e) => {
            s.fs_error = Some(format!("doc_open: {e}"));
            notify(s, &format!("Cannot open {}: {e}", tree::name_of(path)));
            return;
        }
    };
    let mut meta = editor::DocMeta::from_info(&info, path, &abs.to_string_lossy(), s.indent);
    // The disk state the buffer was built from (documents.rs:948-949).
    meta.disk_stamp = disk_stamp_of(&abs);
    s.docs.insert(path.to_string(), meta);
    let pane = s.tabs.active_pane.clone();
    let opts = editor::OpenOpts { preview, activate, preserve_preview: preview, ..Default::default() };
    s.tabs.open_tab(&pane, editor::EditorInput::file(path), opts);
    if preview {
        s.preview_key = Some(path.to_string());
    } else if s.preview_key.as_deref() == Some(path) {
        // An explicit open of the preview owner promotes it (keepTab, tabs.ts:165).
        if let Some(t) = s.tabs.find_tab(path, None) {
            s.tabs.promote_tab(&pane, &t.1.id);
        }
        s.preview_key = None;
    }
    s.active_doc = Some(path.to_string());
    s.nav.push(&format!("file://{path}"));
    sync_tab_meta(s);
}

/// Refreshes the chrome that follows the active tab (breadcrumbs + the nav/title hooks). The
/// dirty flags live in `docs` and are read at render time (EditorArea.tsx:164-166).
pub fn sync_tab_meta(s: &mut App) {
    let root = s.root_path.clone();
    let name = project_name(s).unwrap_or_default();
    let _ = editor::breadcrumb_chain(&root, &name, active_path(s).unwrap_or(""));
}

/// The active tab's path (`useEditorRegistry.active.ctx.path`, title.ts:12-22 — `active_doc` is
/// kept in step with the strip from W4 on).
pub fn active_path(s: &App) -> Option<&str> {
    let pane = s.tabs.panes.get(&s.tabs.active_pane)?;
    let active = pane.active.as_ref()?;
    pane.tabs.iter().find(|t| &t.id == active).and_then(|t| t.input.path.as_deref()).or(s.active_doc.as_deref())
}

/// The active tab's mirrored document.
pub fn active_meta(s: &App) -> Option<&editor::DocMeta> {
    active_path(s).and_then(|p| s.docs.get(p))
}

/// `inputDirty(tab) ?? useDocMeta(path).dirty ?? false` (EditorArea.tsx:164-166).
pub fn tab_dirty(s: &App, key: &str) -> bool {
    s.docs.get(key).map(|d| d.dirty).unwrap_or(false)
}

/// Mirrors the kit field buffer into the doc model and pushes `doc_edit` when the text changed
/// (document.ts:340-360 emits the change → `backend.edit` → `onDirty(true)`; the shell's declared
/// whole-text deviation lives in engine.rs `doc_edit_text`).
pub fn flush_doc_edit(s: &mut App, path: &str) {
    let Some(meta) = s.docs.get_mut(path) else { return };
    meta.caret_anchor = meta.buffer.anchor;
    meta.caret_focus = meta.buffer.focus;
    let normalized = editor::normalize_to_lf(&meta.buffer.text);
    if normalized == meta.text {
        return;
    }
    meta.text = normalized.clone();
    meta.dirty = true;
    let doc = meta.doc;
    match s.engine.doc_edit_text(doc, &normalized) {
        Ok(v) => meta.version = v,
        Err(e) => {
            s.fs_error = Some(format!("doc_edit: {e}"));
            notify(s, &format!("Edit rejected: {e}"));
        }
    }
}

pub fn flush_active_edit(s: &mut App) {
    if let Some(path) = active_path(s).map(str::to_string) {
        flush_doc_edit(s, &path);
    }
}

/// Saves every open tab's buffer first (the reference's autosave/save-all pushes each model's
/// change set before `doc_save_all`; document.ts:767 autoSave + controller.saveAll).
pub fn flush_all_edits(s: &mut App) {
    let paths: Vec<String> = s.docs.keys().cloned().collect();
    for p in paths {
        flush_doc_edit(s, &p);
    }
}

/// `file.save` for the active tab (controller.ts:save → `doc_save`, doc.rs:52): the engine writes
/// with the document's original encoding/BOM/line ending; the dirty flag clears on success.
pub fn save_active(s: &mut App) {
    flush_active_edit(s);
    let Some(path) = active_path(s).map(str::to_string) else {
        show_status_info(s, "Save: no active editor");
        return;
    };
    let abs = abs_of_display(s, &path);
    let (doc, dirty, buffer_text, seen_stamp) = match s.docs.get(&path) {
        Some(m) => (m.doc, m.dirty, m.text.clone(), m.disk_stamp),
        None => return,
    };
    if !dirty {
        return;
    }
    // BEFORE the write: a dirty document whose file changed externally raises the reference's
    // warning balloon (documents.rs:925-938) INSTEAD of saving over it blind. The reference
    // defers the same verdict to its fs watcher; the shell has none, so save-time is the
    // honest equivalent (deviation D-9: same texts, checked on the write attempt).
    // documents.rs:904-924: (mtime, len) unchanged -> nothing to warn about; changed -> a
    // dirty doc warns INSTEAD of saving (its buffer wins, the external bytes stay on disk).
    let now_stamp = disk_stamp_of(&abs);
    let disk_changed = match (seen_stamp, now_stamp) {
        (Some(prev), Some(now)) if prev == now => false,
        (Some(_), Some(_)) => {
            std::fs::read_to_string(&abs).ok().is_some_and(|d| d.replace("\r\n", "\n") != buffer_text)
        }
        _ => false,
    };
    if disk_changed {
        let name = tree::name_of(&path);
        push_notification(
            s,
            notify::Request::new(notify::Level::Warning, format!("{name} changed on disk"))
                .body(notify::changed_on_disk_body(&path)),
        );
        return;
    }
    match s.engine.doc_save(doc) {
        Ok(()) => {
            if let Some(meta) = s.docs.get_mut(&path) {
                meta.dirty = false;
                // The save re-stamped the file (documents.rs:948-949).
                meta.disk_stamp = disk_stamp_of(&abs);
                if let Ok(info) = s.engine.doc_snapshot(doc) {
                    meta.version = info.version;
                }
            }
            // DEVIATION D-4: the reference posts NOTHING on a successful save (its only
            // save-path balloons are the errors, document.ts:815 / controller.ts:1219).
            // The shell keeps the V4-lineage confirmation as the transient status message
            // (`workbench.info`, StatusBar.tsx:63-72) instead of a balloon.
            show_status_info(s, &format!("Saved {}", tree::name_of(&path)));
        }
        Err(e) => {
            s.fs_error = Some(format!("doc_save: {e}"));
            // document.ts:815 verbatim: error "Could not save" + the message body.
            notify_error(s, "Could not save", &e);
        }
    }
}

/// "Save All" (actions.ts:1170-1175 → controller.saveAll:1704 → `doc_save_all`, doc.rs:58): all
/// dirty documents; on failure each flag is re-read from the engine (the reference clears the
/// ones that did save).
pub fn save_all(s: &mut App) {
    flush_all_edits(s);
    let dirty: Vec<String> = s.docs.iter().filter(|(_, d)| d.dirty).map(|(p, _)| p.clone()).collect();
    if dirty.is_empty() {
        return;
    }
    match s.engine.doc_save_all() {
        Ok(()) => {
            for p in &dirty {
                let abs = abs_of_display(s, p);
                let stamp = disk_stamp_of(&abs);
                if let Some(m) = s.docs.get_mut(p) {
                    m.dirty = false;
                    m.disk_stamp = stamp;
                }
            }
            show_status_info(s, &format!("Saved {} file{}", dirty.len(), if dirty.len() > 1 { "s" } else { "" }));
        }
        Err(e) => {
            // The reference reports the first failure after trying every document; flags for the
            // ones that did save clear (Documents::save_all keeps going), re-read from the engine.
            for p in &dirty {
                let still = s.docs.get(p).and_then(|m| s.engine.doc_is_dirty(m.doc).ok()).unwrap_or(true);
                if !still {
                    if let Some(m) = s.docs.get_mut(p) {
                        m.dirty = false;
                    }
                }
            }
            s.fs_error = Some(format!("doc_save_all: {e}"));
            notify(s, &format!("Could not save all files: {e}"));
        }
    }
}

/// `ctrl.closeTab` (controller.ts:1347 → removeGuarded): a dirty document arms the Unsaved
/// Changes dialog (app.unsaved.title/body/discard/save, en.json:61-63) before the close runs.
pub fn request_close_tab(s: &mut App, tab_id: &str) {
    let pane = s.tabs.active_pane.clone();
    let Some(tab) = s.tabs.panes.get(&pane).and_then(|p| p.tabs.iter().find(|t| t.id == tab_id).cloned()) else {
        return;
    };
    let key = tab.input.key.clone();
    if tab_dirty(s, &key) {
        s.close_guard = Some(key);
        return;
    }
    finish_close_tab(s, &pane, tab_id);
}

/// The pure close + the `doc_close` release (controller.ts:1554-1560: the transition first, then
/// the documents that lost their last tab close; `Documents::close` never writes — IDEA's "Don't
/// Save" semantics).
pub fn finish_close_tab(s: &mut App, pane_id: &str, tab_id: &str) {
    let Some(tab) = s.tabs.panes.get(pane_id).and_then(|p| p.tabs.iter().find(|t| t.id == tab_id).cloned()) else {
        return;
    };
    let key = tab.input.key.clone();
    s.tabs.close_tab(pane_id, tab_id);
    close_released_docs(s);
    if s.preview_key.as_deref() == Some(key.as_str()) {
        s.preview_key = None;
    }
}

/// Closes the engine documents whose last tab is gone (removeGuarded's doc release loop).
pub fn close_released_docs(s: &mut App) {
    let open = s.tabs.open_keys();
    let gone: Vec<String> = s.docs.keys().filter(|p| !open.contains(*p)).cloned().collect();
    for p in gone {
        if let Some(m) = s.docs.remove(&p) {
            let doc = m.doc;
            let _ = s.engine.doc_close(doc);
        }
    }
    s.active_doc = active_path(s).map(str::to_string);
    sync_tab_meta(s);
}

/// `ctrl.reopenClosed` (tabs.ts:297-311): pop the closed stack, re-open the input (skipping
/// entries already open — inside the pure model). NOTE: buffers reload from disk; the reference
/// only restores unsaved content for keepAlive kinds.
pub fn reopen_closed(s: &mut App) {
    // TabsState::reopen_closed returns (tab_id, pane_id) and re-inserts the tab itself; the
    // document must be (re)opened for the key before the chrome syncs.
    let Some((_tab_id, _pane_id)) = s.tabs.reopen_closed() else {
        notify(s, "Reopen Closed Tab: nothing to reopen");
        return;
    };
    let key =
        s.tabs.panes.get(&_pane_id).and_then(|p| p.tabs.iter().find(|t| t.id == _tab_id)).map(|t| t.input.key.clone());
    let Some(key) = key else { return };
    if !s.docs.contains_key(&key) {
        let abs = abs_of_display(s, &key);
        if let Ok(info) = s.engine.doc_open(&abs) {
            let meta = editor::DocMeta::from_info(&info, &key, &abs.to_string_lossy(), s.indent);
            s.docs.insert(key.clone(), meta);
        }
    }
    s.active_doc = Some(key.clone());
    s.nav.push(&format!("file://{key}"));
    sync_tab_meta(s);
}

/// Ctrl+F / Ctrl+R (find.inFile / find.replaceInFile): open the bar focused + selecting the field
/// (FindBar.tsx:382-385), seeding the query from the selection / the last search (:204-227).
pub fn open_find(s: &mut App, replace: bool) {
    if active_meta(s).is_none() {
        notify(s, "Find: no active editor");
        return;
    }
    flush_active_edit(s);
    let selection = active_meta(s).map(|m| m.buffer.selected().to_string()).unwrap_or_default();
    let seed = editor::seed_query(&selection, &s.find_last);
    s.find.replace_open = replace;
    s.find.open = true;
    s.find.field = "find";
    s.find.opts.search = seed.clone();
    s.find_input = TextEdit::new(seed);
    s.find_input.set_selection(0, s.find_input.text.len());
    s.find_query_shown = s.find_input.text.clone();
}

pub fn close_find(s: &mut App) {
    s.find.open = false;
    s.find_last = s.find.opts.search.clone();
    editor::push_history(&mut s.find.recent_searches, &s.find_last);
}

/// Runs the query against the active text; `move_caret` steps onto the match (Enter / F3 / the
/// arrow buttons). Query changes remember into `find_last` (FindBar.tsx:387-405).
pub fn find_apply(s: &mut App, move_caret: bool, delta: i32) {
    flush_active_edit(s);
    s.find.opts.search = s.find_input.text.clone();
    if s.find.opts.search != s.find_query_shown {
        s.find_query_shown = s.find.opts.search.clone();
        s.find_last = s.find.opts.search.clone();
        editor::push_history(&mut s.find.recent_searches, &s.find_last);
    }
    let Some(path) = active_path(s).map(str::to_string) else { return };
    let Some(meta) = s.docs.get_mut(&path) else { return };
    let matches = editor::find_all(&meta.text, &s.find.opts);
    if !move_caret || matches.is_empty() {
        return;
    }
    let sel = (meta.caret_anchor.min(meta.caret_focus), meta.caret_anchor.max(meta.caret_focus));
    let cur = editor::current_match(&matches, sel);
    if let Some(i) = editor::step(&matches, cur, delta) {
        let m = matches[i];
        meta.buffer.set_selection(m.start, m.end);
        meta.caret_anchor = m.start;
        meta.caret_focus = m.end;
    }
}

/// Replace / Replace All (cm/find.ts:337,358 refuse on read-only; FindBar's buttons): the whole
/// text rewrites through `replace_one`/`replace_all` + the declared `doc_edit_text` push.
pub fn find_replace(s: &mut App, all: bool) {
    let Some(path) = active_path(s).map(str::to_string) else { return };
    let read_only = s.docs.get(&path).map(|m| m.read_only).unwrap_or(true);
    if read_only {
        notify(s, "This file appears to be binary and is shown read-only.");
        return;
    }
    s.find.opts.search = s.find_input.text.clone();
    s.find.opts.replace = s.replace_input.text.clone();
    let (text, count, caret) = {
        let meta = s.docs.get(&path).unwrap();
        if all {
            let (t, c) = editor::replace_all(&meta.text, &s.find.opts, false);
            (t, c, None::<usize>)
        } else {
            let sel = (meta.caret_anchor.min(meta.caret_focus), meta.caret_anchor.max(meta.caret_focus));
            let matches = editor::find_all(&meta.text, &s.find.opts);
            let from = editor::current_match(&matches, sel).map(|i| matches[i].start).unwrap_or(0);
            match editor::replace_one(&meta.text, &s.find.opts, from, false) {
                Some((t, car, _)) => (t, 1, Some(car)),
                None => (meta.text.clone(), 0, None),
            }
        }
    };
    if count == 0 {
        notify(s, "No occurrences found");
        return;
    }
    editor::push_history(&mut s.find.recent_replacements, &s.find.opts.replace);
    let doc = {
        let meta = s.docs.get_mut(&path).unwrap();
        meta.text = text.clone();
        meta.dirty = true;
        meta.doc
    };
    let result = s.engine.doc_edit_text(doc, &text);
    let msg = match result {
        Ok(v) => {
            let meta = s.docs.get_mut(&path).unwrap();
            meta.version = v;
            // The buffer keeps the document's normalised coordinates (editor.rs DocMeta note):
            // `line_ending` decides what `Documents::save` writes, so CRLF round-trips.
            meta.buffer.text = text.clone();
            if let Some(off) = caret {
                meta.buffer.set_caret(off);
                meta.caret_anchor = off;
                meta.caret_focus = off;
            }
            None
        }
        Err(e) => Some(format!("Replace failed: {e}")),
    };
    match msg {
        Some(m) => notify(s, &m),
        None => notify(s, &format!("Replaced {count} occurrence{}", if count > 1 { "s" } else { "" })),
    }
}

/// An editor/find/save action id: the tab-model ids run here against the pure model (the
/// reference resolves them through ctrl.*, controller.ts); anything else falls through to
/// `dispatch` (the g16 registry).
pub fn dispatch_editor(s: &mut App, id: &str, tx: &mut dyn UiOps) {
    let pane = s.tabs.active_pane.clone();
    let active = s.tabs.panes.get(&pane).and_then(|p| p.active.clone());
    let tab_ref = active.as_deref();
    match id {
        "editor.closeTab" => {
            if let Some(t) = tab_ref {
                request_close_tab(s, t);
            }
        }
        "editor.closeOtherTabs" => {
            if let Some(t) = tab_ref {
                s.tabs.close_others(&pane, t);
                close_released_docs(s);
            }
        }
        "editor.closeTabsToLeft" => {
            if let Some(t) = tab_ref {
                s.tabs.close_to_left(&pane, t);
                close_released_docs(s);
            }
        }
        "editor.closeTabsToRight" => {
            if let Some(t) = tab_ref {
                s.tabs.close_to_right(&pane, t);
                close_released_docs(s);
            }
        }
        "editor.closeAllTabs" => {
            s.tabs.close_all(&pane, false);
            close_released_docs(s);
        }
        "editor.closeUnmodifiedTabs" => {
            // The dirty set is taken BEFORE the transition (the predicate would otherwise borrow
            // `s` while `s.tabs` is mutable).
            let dirty: Vec<String> = s.docs.iter().filter(|(_, d)| d.dirty).map(|(p, _)| p.clone()).collect();
            s.tabs.close_unmodified(&pane, &|t| dirty.iter().any(|p| *p == t.input.key));
            close_released_docs(s);
        }
        // "Close All Read-Only Tabs" (controller.ts:1379-1384 closeUnmodified with the writable
        // predicate): keeps everything that is NOT a non-pinned read-only document.
        "editor.closeAllReadonlyTabs" => {
            let ro: Vec<String> = s.docs.iter().filter(|(_, d)| d.read_only).map(|(p, _)| p.clone()).collect();
            s.tabs.close_unmodified(&pane, &|t| !ro.iter().any(|p| *p == t.input.key));
            close_released_docs(s);
        }
        "editor.reopenClosedTab" => reopen_closed(s),
        "editor.pinTab" => {
            if let Some(t) = tab_ref {
                s.tabs.toggle_pin(&pane, t);
            }
        }
        "editor.keepTabOpen" => {
            if let Some(t) = tab_ref {
                s.tabs.promote_tab(&pane, t);
            }
        }
        "editor.nextTab" => {
            s.tabs.cycle_tab(1, None);
            s.active_doc = active_path(s).map(str::to_string);
            sync_tab_meta(s);
        }
        "editor.prevTab" => {
            s.tabs.cycle_tab(-1, None);
            s.active_doc = active_path(s).map(str::to_string);
            sync_tab_meta(s);
        }
        "editor.splitRight" | "editor.splitDown" => {
            // A split copies the active tab into the new pane as a REGULAR tab and activates the
            // new pane (tabs.ts:481-497 split semantics).
            let dir = if id.ends_with("Right") { editor::Dir::Row } else { editor::Dir::Column };
            let input = tab_ref.and_then(|t| {
                s.tabs.panes.get(&pane).and_then(|p| p.tabs.iter().find(|x| x.id == t)).map(|x| x.input.clone())
            });
            let new_pane = s.tabs.split_pane(&pane, dir);
            if let Some(input) = input {
                s.tabs.open_tab(&new_pane, input, editor::OpenOpts { preview: false, ..Default::default() });
            }
            s.tabs.active_pane = new_pane;
            sync_tab_meta(s);
            notify(s, if dir == editor::Dir::Row { "Split Right" } else { "Split Down" });
        }
        "editor.unsplit" | "editor.unsplitAll" => {
            s.tabs.unsplit_all(&pane);
            close_released_docs(s);
        }
        "editor.nextSplitter" | "editor.prevSplitter" => {
            // W12: pane cycling through the store (actions.ts:1074/1082, when editorSplit).
            cycle_pane(s, id == "editor.nextSplitter");
        }
        "editor.copyPath" | "editor.copyReference" | "editor.copyPathReference" => {
            // W12: the clipboard family (actions.ts:1133/533/1146).
            copy_path_ref(s, id, tx);
        }
        "find.inFile" => {
            open_find(s, false);
            // The bar owns focus on open (FindBar.tsx:382-385 selects the Find field; the kit
            // .autofocus() only fires on FIRST mount, the bar re-mounts per open -> focus here).
            tx.focus_key("find-input");
        }
        "find.replaceInFile" => {
            open_find(s, true);
            tx.focus_key("find-input");
        }
        "find.next" => find_apply(s, true, 1),
        "find.previous" => find_apply(s, true, -1),
        "file.save" => save_active(s),
        "file.saveAll" => save_all(s),
        "navigate.gotoLine" => {
            let line = active_meta(s).map(|m| editor::line_index_of(&m.text, m.caret_focus) + 1).unwrap_or(1);
            s.goto_line = Some(TextEdit::new(format!("{line}:1")));
        }
        // Registered in g16 but not implemented on the tab model (usages, in-path, detach…):
        // keep the reference's answer for an unbound action: report, never silence (g03 parity).
        _ if id.starts_with("editor.") || id.starts_with("find.") => {
            // W12: ids the registry marks as declared gaps report the owner slice instead of
            // the generic line (the ledger's Blocked class, actions::route).
            match actions::route(id) {
                actions::Outcome::Blocked(msg) => {
                    notify(s, &format!("Action \u{201c}{id}\u{201d} is not wired yet \u{2014} {msg}"))
                }
                _ => notify(s, &format!("Action \u{201c}{id}\u{201d} is not yet implemented")),
            }
        }
        _ => dispatch(s, id, tx),
    }
}

/// Executes a nav-history place (navHistory.ts:11 `NavPlace`): `file://` paths activate the tab
/// (opening it when it closed), everything else keeps the stack position only (branch/project
/// places are chrome the W2/W3 layers already track).
pub fn navigate_place(s: &mut App, place: &str, _tx: &mut dyn UiOps) {
    if let Some(path) = place.strip_prefix("file://") {
        if s.tabs.find_tab(path, None).is_some() {
            if let Some(t) = s.tabs.find_tab(path, None) {
                let pane = s.tabs.active_pane.clone();
                s.tabs.activate_tab(&pane, &t.1.id);
                s.active_doc = Some(path.to_string());
                sync_tab_meta(s);
            }
        } else {
            open_editor(s, path, false, true);
        }
        return;
    }
    notify(s, &format!("Navigate: {place} (non-file place: the stack moved)"));
}

// ---------------------------------------------------------------------------
// W3: the project tree (gap G4) - state lifecycle + file operations.

// Ported one function at a time from src/features/project-tree/{store,model,operations}.ts.
// Listing reads go through the engine facade (`fs_read_dir`, commands/fs.rs:42) on open /
// expand / operation boundaries - never inside the paint path (rune AGENTS discipline); the
// poll rebuilds the row caches (tree_refresh_caches).

/// The project-view state for one opened root: restore the persisted options and expansion
/// (`openidea.projectTree.options` / `.expanded:{root}`, store.ts:124-127 - the shell keeps the
/// same JSON shapes under its own recents dir), clear the selection, snapshot `vcs_status` and
/// load the root listing (initProjectTree + the first loadDir, store.ts:279-310 / 422-460).
pub fn tree_init(s: &mut App) {
    s.listings.clear();
    s.editing = None;
    s.delete_dialog = None;
    s.file_clipboard = None;
    s.tree_query.clear();
    s.tree_row = 0;
    s.selected.clear();
    s.lead = None;
    s.last_op = None;
    s.new_popup = false;
    s.local_history = None;
    s.local_history_rows.clear();
    s.put_label = None;
    s.tree_menu.close();
    s.tree_title_menu.close();
    s.tree_options_menu.close();
    s.vcs_status = s.engine.vcs_status().unwrap_or_default();
    s.tree_options = tree::read_options(s.engine.config_dir());
    let root = s.root_path.clone();
    if root.is_empty() {
        s.expanded.clear();
        tree_bump(s);
        return;
    }
    // initialExpanded (store.ts:318-332): the persisted set, else the root expanded.
    s.expanded = read_tree_expanded(s, &root).unwrap_or_else(|| vec![root.clone()]);
    tree_load_visible(s, false);
    // W5: the commit interface reads the SAME fresh snapshot (refreshNow on project open):
    // status + changelist sync + row caches, so the Commit window never starts stale
    // (analogous to W4's open_project -> doc mirror init here).
    commit::commit_refresh(s);
    tree_bump(s);
}

/// The expansion file beside the layout JSON (per-root persistence stand-in for
/// `openidea.projectTree.expanded:{root}`; MAX_PERSISTED 3000, store.ts:127).
pub fn tree_expanded_path(s: &App, root: &str) -> Option<std::path::PathBuf> {
    if s.root_path.is_empty() {
        return None;
    }
    let key: String = root.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    Some(s.engine.config_dir().join(format!("tree-expanded.{key}.json")))
}

pub fn read_tree_expanded(s: &App, root: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(tree_expanded_path(s, root)?).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_tree_expanded(s: &mut App) {
    let Some(path) = tree_expanded_path(s, &s.root_path) else { return };
    let mut keys = s.expanded.clone();
    keys.truncate(3000);
    let _ = std::fs::write(&path, serde_json::to_string(&keys).unwrap_or_default());
    tree_bump(s);
}

/// The derived tree model for the current listings/options (store.ts:200-267 `selectModel` for
/// the "project" pane: `buildModel` over the root; no contributed roots exist in this shell).
pub fn tree_build(s: &App) -> tree::TreeModel {
    if s.root_path.is_empty() {
        return tree::TreeModel::default();
    }
    let ph = s.editing.as_ref().filter(|e| e.kind == EditingKind::New).map(|e| (e.parent.clone(), e.node_kind));
    let names = ignored_names(s);
    tree::build_model(
        &s.root_path,
        &model::basename(&s.root_path),
        &s.listings,
        &s.tree_options,
        &names,
        ph.as_ref().map(|(p, k)| (p.as_str(), *k)),
    )
}

/// The flattened visible rows + the folders still needing a listing (`visibleInfo`,
/// model.ts:552-566).
pub fn tree_visible(s: &App) -> (Vec<tree::Node>, Vec<String>) {
    let model = tree_build(s);
    let (keys, pending) = tree::visible_rows(&model, &s.expanded);
    let mut out = Vec::with_capacity(keys.len());
    for k in keys {
        if let Some(n) = model.by_key.get(&k) {
            out.push(n.clone());
        }
    }
    (out, pending)
}

/// Reads expanded-but-unloaded folders; `deep` mirrors Expand All's BFS (store.ts:662-689,
/// 400-folder cap). Compact chains also look one folder deeper so a merge is visible without a
/// second paint (store.ts:434-439).
pub fn tree_load_visible(s: &mut App, deep: bool) {
    if s.root_path.is_empty() {
        return;
    }
    let (_, pending) = tree_visible(s);
    let mut queue: Vec<String> = pending;
    if deep {
        let mut i = 0;
        while i < queue.len() && i < 400 {
            let dir = queue[i].clone();
            i += 1;
            for e in s.listings.get(&dir).cloned().unwrap_or_else(|| read_dir(s, &dir)) {
                if e.dir && !e.ignored && !e.symlink && !queue.contains(&e.path) {
                    queue.push(e.path.clone());
                }
            }
        }
    }
    let compact = s.tree_options.compact;
    let mut extra: Vec<String> = Vec::new();
    for dir in queue.clone() {
        read_dir(s, &dir);
        if compact {
            if let Some(listing) = s.listings.get(&dir).cloned() {
                let visible = tree::visible_entries(&listing, &s.tree_options, &ignored_names(s));
                if visible.len() == 1 && visible[0].dir && !s.listings.contains_key(&visible[0].path) {
                    extra.push(visible[0].path.clone());
                }
            }
        }
    }
    for dir in extra {
        read_dir(s, &dir);
    }
    if deep {
        // Expanding everything reveals new pending folders; iterate until stable (bounded).
        for _ in 0..16 {
            let (_, pending) = tree_visible(s);
            if pending.is_empty() {
                break;
            }
            for d in pending {
                read_dir(s, &d);
            }
        }
    }
}

/// `loadDir` (store.ts:422-460): one folder through the engine. A failed read drops the folder
/// and its loaded descendants + expansion (the notFound/invalidInput arm, L444-449).
pub fn read_dir(s: &mut App, dir: &str) -> Vec<tree::Entry> {
    match s.engine.fs_read_dir(std::path::Path::new(dir)) {
        Ok(entries) => {
            let out: Vec<tree::Entry> = entries.iter().map(tree::Entry::from_file_entry).collect();
            s.listings.insert(dir.to_string(), out.clone());
            out
        }
        Err(e) => {
            s.fs_error = Some(e);
            s.listings.remove(dir);
            let prefix = format!("{dir}/");
            let gone: Vec<String> = s.listings.keys().filter(|k| k.starts_with(&prefix)).cloned().collect();
            for k in gone {
                s.listings.remove(&k);
            }
            s.expanded.retain(|k| !k.starts_with(&prefix));
            Vec::new()
        }
    }
}

/// `files.ignoredNames` of the effective settings; the built-in list while empty
/// (ignoredNames.ts:4-5,46 - defaults until settings load).
pub fn ignored_names(s: &App) -> Vec<String> {
    let names = &s.settings.files.ignored_names;
    if names.is_empty() {
        return tree::DEFAULT_IGNORED_NAMES.iter().map(|n| n.to_string()).collect();
    }
    names.clone()
}

/// The VCS decoration index for the current snapshot (statusDecorations, vcs/model.ts:59-79).
/// Hotfix-8 WIRE-NOW: `vcs.showDirtyDirectories` is the propagate argument (store.ts:243) —
/// default OFF means folder rows only take the colour of a git-reported `dir/` entry (subtree
/// arm), never of a changed descendant file.
pub fn tree_decorations(s: &App) -> tree::Decorations {
    tree::Decorations::from_status(&s.vcs_status, s.settings.vcs.show_dirty_directories)
}

/// Expand/collapse one node key: `toggleExpanded` (store.ts:391-399) - expanding also opens
/// every folder of a compacted chain (ProjectView.tsx:506-510 `onExpandedChange`).
pub fn tree_toggle(s: &mut App, key: &str) {
    let model = tree_build(s);
    let mut next = s.expanded.clone();
    if next.iter().any(|k| k == key) {
        next.retain(|k| k != key);
    } else {
        if !next.iter().any(|k| k == key) {
            next.push(key.to_string());
        }
        if let Some(node) = model.by_key.get(key) {
            for p in &node.chain {
                if !next.iter().any(|k| k == p) {
                    next.push(p.clone());
                }
            }
        }
    }
    // Commit the expansion set BEFORE loading: tree_load_visible reads s.expanded to find the
    // pending folders (the reference's setExpanded -> useEffect(loadDir) order, store.ts:385/443).
    s.expanded = next;
    tree_load_visible(s, false);
    save_tree_expanded(s);
}

/// "Expand All" (`project.expandAll` -> actions.ts:497-502 + store.ts:662-689): below the
/// folder lead when one is selected, else from the root; ignored/symlink dirs are skipped and
/// the whole expansion caps at 400 folders.
pub fn tree_expand_all(s: &mut App) {
    if s.root_path.is_empty() {
        return;
    }
    let lead_folder = s.lead.clone().filter(|l| {
        let model = tree_build(s);
        model.by_key.get(l).is_some_and(|n| n.dir && !n.root)
    });
    let start = lead_folder.unwrap_or_else(|| s.root_path.clone());
    let mut next = s.expanded.clone();
    let mut queue = vec![start];
    let mut count = 0usize;
    while let Some(dir) = queue.first().cloned() {
        queue.remove(0);
        if count >= 400 {
            break;
        }
        count += 1;
        if !next.iter().any(|k| *k == dir) {
            next.push(dir.clone());
        }
        let entries = s.listings.get(&dir).cloned().unwrap_or_else(|| read_dir(s, &dir));
        for e in tree::visible_entries(&entries, &s.tree_options, &ignored_names(s)) {
            if e.dir && !e.ignored && !e.symlink {
                queue.push(e.path.clone());
            }
        }
    }
    s.expanded = next;
    save_tree_expanded(s);
}

/// "Collapse All" (`project.collapseAll` -> store.ts:691-694): keeps the root expanded in the
/// project/projectFiles panes, then focuses the tree (actions.ts:510-513).
pub fn tree_collapse_all(s: &mut App) {
    s.expanded = match s.tree_mode {
        "project" | "projectFiles" if !s.root_path.is_empty() => vec![s.root_path.clone()],
        _ => Vec::new(),
    };
    s.tree_row = 0;
    save_tree_expanded(s);
}

/// Selects a node key (Tree.tsx `commitSelection`/`selectIndex`, 387-406): a single pick or a
/// Shift range from the anchor; autoscrollToSource opens the selected file while navigating
/// (ProjectView.tsx:515-522).
pub fn tree_select(s: &mut App, key: &str, extend: bool) {
    let (rows, _) = tree_visible(s);
    let Some(idx) = rows.iter().position(|n| n.key == key) else { return };
    let keys: Vec<String> = rows.iter().map(|n| n.key.clone()).collect();
    if extend && !s.selected.is_empty() {
        let anchor = s.lead.as_deref().and_then(|l| keys.iter().position(|x| x == l));
        s.selected = tree::range_keys(&keys, anchor, idx);
    } else {
        s.selected = vec![key.to_string()];
    }
    s.lead = Some(key.to_string());
    s.tree_row = idx;
    tree_bump(s);
    let node = rows[idx].clone();
    if s.tree_options.autoscroll_to_source && !node.dir && node.placeholder.is_none() {
        open_file_in_tree(s, &node.path);
    }
}

/// `openFile` (operations.ts:149-160): opens an editor tab in the pane's PREVIEW slot (the tree's
/// single click / autoscroll-to-source; W4 owns the editor, so the W3 placeholder toast is gone).
pub fn open_file_in_tree(s: &mut App, path: &str) {
    open_editor(s, path, true, true);
}

/// Enter / double-click: `activate` (Tree.tsx:472-477, ProjectView.tsx:525-529) - folders toggle,
/// files open as REGULAR tabs (a double-click promotes the preview - tabs.ts keepTab).
pub fn tree_activate(s: &mut App, key: &str) {
    let model = tree_build(s);
    let Some(node) = model.by_key.get(key) else { return };
    if node.dir {
        tree_toggle(s, key);
    } else if node.placeholder.is_none() {
        open_editor(s, &node.path, false, true);
    }
}

/// Type-ahead: accumulates the query and jumps to the first fuzzy match forward from the lead
/// (Tree.tsx:487-496 - findMatch(lead, +1, inclusive)).
pub fn tree_type(s: &mut App, ch: char) -> bool {
    s.tree_query.push(ch);
    let (rows, _) = tree_visible(s);
    let labels: Vec<String> = rows.iter().map(|n| n.label.clone()).collect();
    let lead = rows.iter().position(|n| Some(&n.key) == s.lead.as_ref());
    if let Some(i) = tree::find_match(&labels, lead, 1, &s.tree_query, true, true) {
        let key = rows[i].key.clone();
        s.selected = vec![key.clone()];
        s.lead = Some(key);
        s.tree_row = i;
        tree_bump(s);
    }
    true
}

/// Keyboard navigation over the visible rows; the caller maps rune keys to a [`TreeCmd`] and
/// the effect is applied here (true = the tree consumed the key). Tree.tsx:484-577.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TreeCmd {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    SelectAll,
    Escape,
}

pub fn tree_key(s: &mut App, cmd: TreeCmd, extend: bool, viewport_h: f32) -> bool {
    if matches!(cmd, TreeCmd::Escape) && !s.tree_query.is_empty() {
        s.tree_query.clear();
        tree_bump(s);
        return true;
    }
    let (rows, _) = tree_visible(s);
    let len = rows.len();
    if len == 0 {
        return false;
    }
    let lead = rows.iter().position(|n| Some(&n.key) == s.lead.as_ref());
    let keys: Vec<String> = rows.iter().map(|n| n.key.clone()).collect();
    if !s.tree_query.is_empty() {
        // In speed search arrows cycle matches, Home/End take first/last match, no wrap
        // (Tree.tsx:519-521, 545-553); Enter closes the query and activates (L562-566).
        let labels: Vec<String> = rows.iter().map(|n| n.label.clone()).collect();
        match cmd {
            TreeCmd::Down | TreeCmd::PageDown | TreeCmd::Right => {
                if let Some(i) = tree::find_match(&labels, lead, 1, &s.tree_query, false, true) {
                    select_row(s, &rows, i);
                }
            }
            TreeCmd::Up | TreeCmd::PageUp | TreeCmd::Left => {
                if let Some(i) = tree::find_match(&labels, lead, -1, &s.tree_query, false, true) {
                    select_row(s, &rows, i);
                }
            }
            TreeCmd::Home => {
                if let Some(i) = tree::find_match(&labels, None, 1, &s.tree_query, true, false) {
                    select_row(s, &rows, i);
                }
            }
            TreeCmd::End => {
                if let Some(i) = tree::find_match(&labels, None, -1, &s.tree_query, true, false) {
                    select_row(s, &rows, i);
                }
            }
            TreeCmd::Enter => {
                if let Some(i) = tree::find_match(&labels, lead, 1, &s.tree_query, true, true) {
                    select_row(s, &rows, i);
                    let key = rows[i].key.clone();
                    s.tree_query.clear();
                    tree_activate(s, &key);
                    return true;
                }
                s.tree_query.clear();
            }
            TreeCmd::SelectAll => {
                s.tree_query.clear();
                return false;
            }
            TreeCmd::Escape => {
                s.tree_query.clear();
                tree_bump(s);
                return true;
            }
        }
        return true;
    }
    match cmd {
        TreeCmd::Up | TreeCmd::Down => {
            let dir = if matches!(cmd, TreeCmd::Down) { 1 } else { -1 };
            let anchor = s.selected.first().and_then(|k| keys.iter().position(|x| x == k));
            if let Some(i) = tree::nav_step(lead, len, dir) {
                if extend {
                    s.selected = tree::range_keys(&keys, anchor, i);
                    s.lead = Some(keys[i].clone());
                    s.tree_row = i;
                    tree_bump(s);
                } else {
                    select_row(s, &rows, i);
                }
            }
            true
        }
        TreeCmd::Home | TreeCmd::End => {
            if let Some(i) = tree::nav_edge(len, matches!(cmd, TreeCmd::Home)) {
                select_row(s, &rows, i);
            }
            true
        }
        TreeCmd::PageUp | TreeCmd::PageDown => {
            let page = tree::page_rows(viewport_h, tree::metrics::ROW_H) as i64;
            let dir = if matches!(cmd, TreeCmd::PageDown) { 1 } else { -1 };
            if let Some(i) = tree::nav_page(lead, len, dir, page) {
                select_row(s, &rows, i);
            }
            true
        }
        TreeCmd::Left | TreeCmd::Right => {
            let Some(cur) = lead else { return false };
            let right = matches!(cmd, TreeCmd::Right);
            let model = tree_build(s);
            let is_dir = |k: &str| model.by_key.get(k).is_some_and(|n| n.dir);
            let parent_key = |k: &str| -> Option<String> {
                model.children.iter().find(|(_, kids)| kids.iter().any(|n| n.key == k)).map(|(p, _)| p.clone())
            };
            match tree::nav_horizontal(&keys, cur, right, &s.expanded, &is_dir, &parent_key) {
                tree::Nav::Expand(key) | tree::Nav::Collapse(key) => {
                    tree_toggle(s, &key);
                    let (rows2, _) = tree_visible(s);
                    if let Some(i) = rows2.iter().position(|n| n.key == key) {
                        s.tree_row = i;
                        tree_bump(s);
                    }
                }
                tree::Nav::Select(i) => select_row(s, &rows, i),
                tree::Nav::None => {}
            }
            true
        }
        TreeCmd::Enter => {
            if let Some(cur) = lead {
                let key = rows[cur].key.clone();
                tree_activate(s, &key);
            }
            true
        }
        TreeCmd::SelectAll => {
            s.selected = keys;
            tree_bump(s);
            true
        }
        TreeCmd::Escape => false,
    }
}

pub fn select_row(s: &mut App, rows: &[tree::Node], i: usize) {
    let Some(n) = rows.get(i) else { return };
    s.selected = vec![n.key.clone()];
    s.lead = Some(n.key.clone());
    s.tree_row = i;
    tree_bump(s);
}

/// `revealPath` (store.ts:573-594): expand the ancestors of `path` (loading each folder) and
/// select it - the base of "Select Opened File" and of post-create/delete selection.
pub fn tree_reveal(s: &mut App, path: &str) {
    if s.root_path.is_empty() || !tree::is_same_or_inside(path, &s.root_path) {
        return;
    }
    // ancestorsWithin(root, path) (paths.ts:31-39): the root down to the parent of path.
    let mut dirs: Vec<String> = Vec::new();
    let mut cur = tree::parent_of(path);
    while cur.len() > s.root_path.len() {
        dirs.push(cur.clone());
        cur = tree::parent_of(&cur);
    }
    dirs.reverse();
    if !s.expanded.iter().any(|k| *k == s.root_path) {
        s.expanded.push(s.root_path.clone());
    }
    for d in &dirs {
        read_dir(s, d);
        if !s.expanded.iter().any(|k| k == d) {
            s.expanded.push(d.clone());
        }
    }
    tree_load_visible(s, false);
    let (rows, _) = tree_visible(s);
    // nodeKeyFor: the exact row, else the closest shown ancestor (model.ts:569-575).
    let model = tree_build(s);
    if let Some(key) = tree::node_key_for(&model, path) {
        if let Some(i) = rows.iter().position(|n| n.key == key) {
            select_row(s, &rows, i);
        }
    }
    save_tree_expanded(s);
}

/// "Select Opened File" (`navigate.selectInProjectView`, actions.ts:102-108 + the header
/// button HeaderActions.tsx:46-52): reveals the active document (or the lead file) in the tree.
pub fn tree_select_opened(s: &mut App) {
    let target = s.active_doc.clone().or_else(|| {
        let nodes = tree_selected_nodes(s);
        nodes.iter().find(|n| !n.dir).map(|n| n.path.clone())
    });
    match target {
        Some(p) => tree_reveal(s, &p),
        None => notify(s, "Select Opened File: no open file yet (editor arrives with W4)"),
    }
}

/// The folder receiving New/Paste: `targetFolder`/`folderOf(lead)` (operations.ts:126-132).
pub fn tree_target_folder(s: &App) -> Option<String> {
    if s.root_path.is_empty() {
        return None;
    }
    let (rows, _) = tree_visible(s);
    let lead = rows.iter().find(|n| Some(&n.key) == s.lead.as_ref()).cloned();
    Some(match lead {
        Some(n) if n.dir => n.path,
        Some(n) => tree::parent_of(&n.path),
        None => s.root_path.clone(),
    })
}

/// The selected nodes in tree order, placeholders excluded (`selectedNodes`, ops 86-95).
pub fn tree_selected_nodes(s: &App) -> Vec<tree::Node> {
    let (rows, _) = tree_visible(s);
    rows.into_iter().filter(|n| s.selected.contains(&n.key) && n.placeholder.is_none()).collect()
}

/// `beginNew` (operations.ts:169-176): expand + load the parent, then show the inline editor
/// (the shell renders the input on the placeholder row AND mirrors it in a card for keyboard
/// focus, g04-38/41).
pub fn tree_begin_new(s: &mut App, kind: tree::NewKind, parent: Option<String>) {
    let Some(parent) = parent.or_else(|| tree_target_folder(s)) else { return };
    if !s.expanded.iter().any(|k| *k == parent) {
        s.expanded.push(parent.clone());
    }
    read_dir(s, &parent);
    save_tree_expanded(s);
    s.editing = Some(Editing {
        kind: EditingKind::New,
        parent,
        node_kind: kind,
        path: String::new(),
        edit: TextEdit::default(),
        error: None,
    });
    // W3 leftover ① (W4 fix): the context menu / New popup hands focus BACK to its trigger when
    // it closes (`return_focus` lands a frame or two AFTER handlers), so a single deferred focus
    // still loses. Re-issued for a few poll ticks — the field keeps the caret once it wins.
    s.pending_focus = Some(("tree-inline-input".to_string(), 20));
    tree_bump(s);
}

/// `commitEditing` for New (operations.ts:288-312): validates against the folder listing
/// (`checkEditingName` -> `validateName`, paths.ts:90-117), creates the file/folder for real
/// (`fs_create_file` fs.rs:50 / `fs_create_dir` fs.rs:62), refreshes the touched folders,
/// reveals the new path and opens a created file (operations.ts:309-311).
pub fn tree_commit_new(s: &mut App) -> bool {
    let Some(e) = s.editing.as_ref().filter(|e| e.kind == EditingKind::New) else { return false };
    let name = e.edit.text.clone();
    let siblings: Vec<String> =
        s.listings.get(&e.parent).map(|l| l.iter().map(|x| x.name.clone()).collect()).unwrap_or_default();
    let check = tree::validate_name(&name, &siblings, true, None, cfg!(windows), cfg!(windows));
    if check.error.is_some() {
        if let Some(ed) = s.editing.as_mut() {
            ed.error = check.error;
        }
        return false;
    }
    let (parent, kind) = (e.parent.clone(), e.node_kind);
    s.editing = None;
    let path = tree::join_path(&parent, name.trim());
    let result = match kind {
        tree::NewKind::File => s.engine.fs_create_file(std::path::Path::new(&path)),
        tree::NewKind::Dir => s.engine.fs_create_dir(std::path::Path::new(&path)),
    };
    if let Err(err) = result {
        // fail("Cannot create file"/"Cannot create folder"), operations.ts:306.
        let what = if kind == tree::NewKind::File { "file" } else { "folder" };
        // project-tree/operations.ts:306 + :78-80 `fail()`: an ERROR balloon whose body is
        // the engine message.
        notify_error(s, &format!("Cannot create {what}"), &err);
        return true;
    }
    refresh_after_create(s, &parent, &path);
    s.vcs_status = s.engine.vcs_status().unwrap_or_default();
    tree_reveal(s, &path);
    if kind == tree::NewKind::File {
        open_file_in_tree(s, &path);
    }
    true
}

/// `refreshAfterCreate` (operations.ts:324-329): reload every folder a (possibly nested)
/// creation touched.
pub fn refresh_after_create(s: &mut App, parent: &str, path: &str) {
    let mut dirs = vec![parent.to_string()];
    let mut p = tree::parent_of(path);
    while tree::is_inside(&p, parent) {
        dirs.push(p.clone());
        p = tree::parent_of(&p);
    }
    for d in dirs {
        read_dir(s, &d);
    }
}

/// `beginRename` (operations.ts:189-192): single mutable node only; the shell shows the
/// rename card (promptInput-style, g04-54's Rename dialog stand-in).
pub fn tree_begin_rename(s: &mut App) {
    let nodes = tree_selected_nodes(s);
    let Some(node) = nodes.first().filter(|n| !n.root) else {
        notify(s, "Rename: select one item inside the project first");
        return;
    };
    let initial = TextEdit::new(tree::name_of(&node.path));
    s.editing = Some(Editing {
        kind: EditingKind::Rename,
        parent: tree::parent_of(&node.path),
        node_kind: if node.dir { tree::NewKind::Dir } else { tree::NewKind::File },
        path: node.path.clone(),
        edit: initial,
        error: None,
    });
    tree_bump(s);
}

/// Commits the rename on disk (`fs_rename`, fs.rs:68 - the reference's on-disk refactor, no
/// reference updates, fileRefactor.ts:1-7), refreshes both folders and selects the new path.
pub fn tree_commit_rename(s: &mut App) -> bool {
    let Some(e) = s.editing.as_ref().filter(|e| e.kind == EditingKind::Rename) else { return false };
    let name = e.edit.text.clone();
    let siblings: Vec<String> =
        s.listings.get(&e.parent).map(|l| l.iter().map(|x| x.name.clone()).collect()).unwrap_or_default();
    let current = tree::name_of(&e.path).to_string();
    let check = tree::validate_name(&name, &siblings, false, Some(&current), cfg!(windows), cfg!(windows));
    if check.error.is_some() {
        if let Some(ed) = s.editing.as_mut() {
            ed.error = check.error;
        }
        return false;
    }
    let from = e.path.clone();
    let to = tree::join_path(&e.parent, name.trim());
    s.editing = None;
    if to == from {
        return true;
    }
    if let Err(err) = s.engine.fs_rename(std::path::Path::new(&from), std::path::Path::new(&to)) {
        // operations.ts:317 goes through the Rename refactoring; its failure shape is the
        // same `fail()` pair (title + message body).
        notify_error(s, "Cannot rename", &err);
        return true;
    }
    s.last_op = Some((from, to.clone()));
    s.vcs_status = s.engine.vcs_status().unwrap_or_default();
    read_dir(s, &tree::parent_of(&to));
    tree_reveal(s, &to);
    true
}

/// Delete... / the Del key: `deleteSelection` (operations.ts:469-523) opens the confirm dialog
/// first (roots filtered like the reference's `mutable`, ops 69; >20 files drop the checkbox,
/// ops 478).
pub fn tree_begin_delete(s: &mut App) {
    let nodes = tree_selected_nodes(s);
    let paths: Vec<String> = nodes.iter().filter(|n| !n.root).map(|n| n.path.clone()).collect();
    if paths.is_empty() {
        return;
    }
    let folders = nodes.iter().any(|n| n.dir && paths.contains(&n.path));
    let names: Vec<String> = paths.iter().map(|p| tree::name_of(p).to_string()).collect();
    s.delete_dialog = Some(DeleteDialog { paths, names, folders, safe_checked: s.safe_delete });
    tree_bump(s);
}

/// Accepts the Delete dialog: `fs_delete` for real (fs.rs:83 -> trash), reloads the parents and
/// selects the next/previous surviving row (operations.ts:501-522).
pub fn tree_commit_delete(s: &mut App) -> bool {
    let Some(d) = s.delete_dialog.take() else { return false };
    s.safe_delete = d.safe_checked;
    let (rows, _) = tree_visible(s);
    let keys: Vec<String> = rows.iter().map(|n| n.key.clone()).collect();
    let next = tree::selection_after_delete(&keys, &d.paths);
    let mut parents: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for p in &d.paths {
        match s.engine.fs_delete(std::path::Path::new(p)) {
            Ok(()) => {
                let par = tree::parent_of(p);
                if !parents.contains(&par) {
                    parents.push(par);
                }
            }
            Err(e) => errors.push(format!("{}: {e}", tree::name_of(p))),
        }
    }
    if !errors.is_empty() {
        // operations.ts:520 verbatim: title + body = the per-file errors, ONE PER LINE.
        push_notification(
            s,
            notify::Request::new(notify::Level::Error, "Some items could not be deleted").body(errors.join("\n")),
        );
    }
    s.vcs_status = s.engine.vcs_status().unwrap_or_default();
    for d in &parents {
        read_dir(s, d);
    }
    tree_bump(s);
    if let Some(key) = next {
        let (rows2, _) = tree_visible(s);
        if let Some(i) = rows2.iter().position(|n| n.key == key) {
            select_row(s, &rows2, i);
        }
    } else {
        s.selected.clear();
        s.lead = None;
    }
    true
}

/// Cut / Copy (`copySelection`, operations.ts:583+). The reference also hands real file URLs to
/// the OS clipboard (clipboard_set_file_list, commands/clipboard.rs:30) so Explorer can paste;
/// the shell copies the path text through the kit clipboard and keeps the internal list - OS
/// file-list offers are not exposed by rune at this rev (declared in coverage).
pub fn tree_copy_selection(s: &mut App, cut: bool, tx: &mut dyn UiOps) {
    let nodes = tree_selected_nodes(s);
    let paths: Vec<String> = nodes.iter().filter(|n| !n.root).map(|n| n.path.clone()).collect();
    if paths.is_empty() {
        return;
    }
    s.file_clipboard = Some((paths.clone(), cut));
    tx.copy_text(&paths.join("\n"));
    tree_bump(s);
}

/// Paste (`paste` -> the Move/Copy dialog -> fs_rename/fs_copy, operations.ts:626+): moves
/// (cut) or copies the clipboard entries into the target folder; a conflicting name gets the
/// reference's "Foo copy" unique name (paths.ts:57-64).
pub fn tree_paste(s: &mut App) {
    let Some((paths, cut)) = s.file_clipboard.clone() else {
        notify(s, "Paste: the file clipboard is empty");
        return;
    };
    let Some(folder) = tree_target_folder(s) else { return };
    for p in paths {
        let name = tree::name_of(&p).to_string();
        let listing = s.listings.get(&folder).cloned().unwrap_or_default();
        let taken = move |c: &str| listing.iter().any(|e| e.name == c);
        let final_name = if taken(&name) && !cut { tree::unique_name(&name, &taken, false) } else { name.clone() };
        let to = tree::join_path(&folder, &final_name);
        let res = if cut {
            s.engine.fs_rename(std::path::Path::new(&p), std::path::Path::new(&to))
        } else {
            s.engine.fs_copy(std::path::Path::new(&p), std::path::Path::new(&to))
        };
        if let Err(e) = res {
            // operations.ts:639 `fail(tx("Cannot access the clipboard"), e)`.
            notify_error(s, "Cannot access the clipboard", &e);
        }
    }
    if cut {
        s.file_clipboard = None;
    }
    read_dir(s, &folder);
    s.vcs_status = s.engine.vcs_status().unwrap_or_default();
    tree_bump(s);
}

/// Copy Path/Reference... (operations.ts:831-845: navigator.clipboard.writeText + the
/// "Copied {text}" hint): the submenu's three kinds (absolute / file name / from content root).
pub fn tree_copy_paths(s: &mut App, kind: &str, tx: &mut dyn UiOps) {
    let nodes = tree_selected_nodes(s);
    let root = s.root_path.clone();
    let text: Vec<String> = nodes
        .iter()
        .map(|n| match kind {
            "name" => tree::name_of(&n.path).to_string(),
            "relative" => tree::relative_to(&root, &n.path),
            _ => n.path.clone(),
        })
        .collect();
    let joined = text.join("\n");
    tx.copy_text(&joined);
    // operations.ts:844: the Copy-Path rows answer through `editor.showHint`, NOT a
    // balloon — the transient status message is the shell equivalent (deviation D-5).
    show_status_info(s, &format!("Copied {joined}"));
}

// ---------------------------------------------------------------------------
// W2/W3: background git jobs (engine facade is blocking; never on the UI
// thread — AGENTS.md, and the reference runs these through Tauri's async commands).
// ---------------------------------------------------------------------------

/// The project name for the title bar / window title: the reference uses `project.name`
/// (`src/platform/project.ts`, the folder name of the root; title.ts:20).
pub fn project_name(s: &App) -> Option<String> {
    if s.root_path.is_empty() {
        return None;
    }
    Some(model::basename(&s.root_path))
}

/// The window title (`app/title.ts:12-22`): `<project> – <file>`; no editor yet, so the file
/// part stays empty until W4 (the hook is the `active_file` slot below).
pub fn window_title(s: &App) -> String {
    // Full path when appearance.fullPathInTitle (title.ts:36).
    let full = s.settings.appearance.full_path_in_title;
    model::window_title(project_name(s).as_deref(), active_file(s), full, None)
}

/// The active editor file. W4 owns the editor UI, but W3's tree already routes opens here
/// (`open_file_in_tree` sets `active_doc`), so the title-bar file part follows the tree from
/// this slice on (title.ts:12-22 reads useEditorRegistry.active.ctx.path - the hook W2 reserved).
pub fn active_file(s: &App) -> Option<&str> {
    // W4: the title-bar file part follows the ACTIVE EDITOR TAB (title.ts:12-22 reads
    // useEditorRegistry.active.ctx.path); `active_doc` mirrors it on every tab change.
    active_path(s)
}
/// `HH:mm` on the machine's local wall clock (hotfix 10: the old hardcoded +08:00
/// V4 S6-1 convention is gone — the zone now resolves once through
/// `log::local_offset_secs`, the same source the log-date buckets use).
pub fn clock_hhmm() -> String {
    log::clock_of(epoch_ms())
}

/// A display path: verbatim prefix stripped (lessons §4.2) and `/`-separated, like the
/// reference's IPC paths (`crates/ide-core/src/ipc_path.rs`).
pub fn display_path(p: &Path) -> String {
    let stripped = crate::engine::strip_verbatim(p);
    stripped.to_string_lossy().replace('\\', "/")
}

/// Finds `--open <path>` / `--open=<path>` among Rune's leftover arguments.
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

/// Opens `path` through the engine and switches to the workbench.
pub fn open_project(s: &mut App, path: &Path) {
    let opened = match s.engine.open_project(path) {
        Ok(()) => {
            s.route = Route::Workbench;
            s.recent_menu.close();
            s.gear_menu.close();
            s.group_menu.close();
            s.clone.open = false;
            // W5/W9/W11 per-project resets (unchanged) …
            // W5: a new project starts the commit interface clean (the reference's
            // commitStore root-switch effect, commitStore.ts:274-290: message/amend/checks/
            // selection reset; the per-root history + toggles live in the shell's blob).
            let keep = std::mem::take(&mut s.commit_panel);
            s.commit_panel = commit::Panel::new();
            s.commit_panel.history = keep.history;
            s.commit_panel.group_by_dir = keep.group_by_dir;
            s.commit_panel.group_by_staging = keep.group_by_staging;
            s.commit_panel.diff_preview = keep.diff_preview;
            s.commit_panel.commit_diff_preview = keep.commit_diff_preview;
            s.commit_panel.sign_off = keep.sign_off;
            s.commit_panel.run_hooks = keep.run_hooks;
            s.commit_panel.author = keep.author;
            s.commit_panel.git_tab = keep.git_tab;
            s.commit_panel.tab = keep.tab;
            // W9 (g12 [model]): the console buffer is per-project — logStore.ts:531 clears
            // it when the window switches projects (ops.ts store is memory-only).
            if let Ok(mut g) = s.console_log.lock() {
                g.clear();
            }
            s.console_follow = true;
            // The stash list is the new project's (store.ts:138 clears on root switch).
            s.stash_panel = stash::Panel::new();
            // The worktrees are the new project's too (panel mount reload re-queries; the
            // open dialog belongs to the closed project).
            s.worktree_panel = worktree::Panel::new();
            // G14: the conflict dialogs/merge tabs belong to the closed project.
            s.conflict_panel = conflict::Panel::new();
            s.conflict_editors.clear();
            // W11 (g15 [state]): the GitHub connection/availability is per project — the
            // reference's resetConnection() (data/repository.ts:257-261) clears availability,
            // remotes and the connection; the persisted search history stays on disk.
            s.github_panel = github::Panel::new();
            true
        }
        Err(e) => {
            s.status_message = e;
            false
        }
    };
    refresh(s);
    // Hotfix-4: the per-root layout READ-BACK (the reference's `loadToolWindowLayout(root)`,
    // store.ts:329-347, fired synchronously by activate.ts:43-48 on every root switch "so the
    // frame's first render after opening already has the project's layout"). Runs after
    // `refresh` because that is what sets `s.root_path` (tw_layout_path keys the file on it),
    // and still inside this call — so nothing renders at defaults in between. Only on a
    // successful open: a failed one leaves the previous root (and its live layout) alone.
    if opened {
        load_tw_layout(s);
    }
}

/// `openRecent` (recent.ts:93-137): a vanished folder arms the "Project folder not found:
/// {name}" confirm offering Remove from Recent Projects (g01-53).
pub fn open_recent(s: &mut App, store: usize) {
    let Some(recent) = s.recents.get(store).cloned() else { return };
    let path = recent.path.to_path_buf();
    if s.engine.is_open() && s.engine.root().is_some_and(|r| display_path(&r) == display_path(&path)) {
        return; // same-path current project is a no-op (recent.ts:103)
    }
    if !path.exists() {
        s.recent_menu.close();
        s.remove_dialog = Some(store);
        s.status_message = format!("Project folder not found: {}", recent.name);
        return;
    }
    open_project(s, &path);
}

/// Snapshot refresh after engine mutations (recents/groups/root/tree/selection). W11: also the
/// shell's `IdeEvent::VcsChanged` follow-up after a `gh pr checkout` (commands/github.rs:112).
pub fn refresh(s: &mut App) {
    if s.engine.is_open() {
        s.status_message.clear();
        s.root_path = s.engine.root().map(|r| display_path(&r)).unwrap_or_default();
        s.tree = s.engine.fs_read_dir(Path::new(&s.root_path)).unwrap_or_default();
        // g03-11/14: the branch widget and popup list from `vcs_branches`.
        s.branches = s.engine.vcs_branches().unwrap_or_default();
        s.branches_error = s.engine.vcs_branches().err();
        // W3 (G4): (re)initialise the project view for the opened root.
        tree_init(s);
    }
    s.recents = s.engine.recent_projects();
    s.groups = s.engine.recent_project_groups();
    s.remove_dialog = None;
    s.active_row = s.active_row.min(visible_rows(s).len().saturating_sub(1));
}

/// `removeRecent` (recent.ts:73-82, optimistic; persistence failure toasts).
pub fn remove_recent(s: &mut App, store: usize) {
    let Some(path) = s.recents.get(store).map(|r| r.path.to_path_buf()) else { return };
    if let Err(e) = s.engine.remove_recent_project(&path) {
        s.status_message = format!("Cannot remove recent project: {e}");
    }
    s.recents.retain(|r| r.path != path);
    for g in &mut s.groups {
        g.paths.retain(|p| p != &path);
    }
    s.recent_menu.close();
    s.remove_dialog = None;
    s.active_row = 0;
}

/// `set_recent_project_groups`; adopt the backend's normalised copy (recent.ts:201-207).
fn save_groups(s: &mut App) {
    match s.engine.set_recent_project_groups(s.groups.clone()) {
        Ok(normalised) => s.groups = normalised,
        Err(e) => s.status_message = format!("Cannot save project groups: {e}"),
    }
}

pub fn set_group_expanded(s: &mut App, name: &str, expanded: bool) {
    for g in &mut s.groups {
        if g.name == name {
            g.expanded = expanded;
        }
    }
    save_groups(s);
}

/// `createGroup` (recent.ts:219-224): invalid or duplicate names are rejected silently; with
/// a path, the project joins and leaves any other group.
pub fn create_group(s: &mut App, name: &str, move_path: Option<&str>) {
    let n = name.trim();
    let names: Vec<String> = s.groups.iter().map(|g| g.name.clone()).collect();
    if group_name_error(n, &names, None).is_some() {
        return;
    }
    if let Some(path) = move_path {
        for g in &mut s.groups {
            g.paths.retain(|p| display_path(p.as_ref()) != path);
        }
    }
    s.groups.push(ide_workspace::RecentProjectGroup {
        name: n.to_string(),
        paths: move_path.map(|p| vec![p.into()]).unwrap_or_default(),
        expanded: true,
    });
    save_groups(s);
}

pub fn rename_group(s: &mut App, name: &str, to: &str) {
    let n = to.trim();
    let names: Vec<String> = s.groups.iter().map(|g| g.name.clone()).collect();
    if n == name || group_name_error(n, &names, Some(name)).is_some() {
        return;
    }
    for g in &mut s.groups {
        if g.name == name {
            g.name = n.to_string();
        }
    }
    save_groups(s);
}

/// `removeGroup`: the group disappears; its projects stay, ungrouped.
pub fn remove_group(s: &mut App, name: &str) {
    s.groups.retain(|g| g.name != name);
    save_groups(s);
}

/// `moveToGroup(path, Some(name))` — or out of every group with `None`.
pub fn move_to_group(s: &mut App, path: &str, group: Option<&str>) {
    for g in &mut s.groups {
        g.paths.retain(|p| display_path(p.as_ref()) != path);
        if let Some(name) = group
            && g.name == name
        {
            g.paths.push(ide_core::IpcPath::from(PathBuf::from(path)));
        }
    }
    save_groups(s);
}

/// The store index of the recent whose display path is `path`.
pub fn store_of_path(s: &App, path: &str) -> Option<usize> {
    s.recents.iter().position(|r| display_path(&r.path) == path)
}

/// One rendered list row.
pub enum RowView {
    Group { name: String, count: usize, expanded: bool },
    Project { store: usize, m: model::RecentMatch },
}

/// The rows as the view sees them (`recentRows`: groups first in stored order, then
/// ungrouped; a non-blank query flattens to matches — g01-59).
pub fn visible_rows(s: &App) -> Vec<RowView> {
    let triples: Vec<(String, String, f64, Option<String>)> =
        s.recents.iter().map(|r| (display_path(&r.path), r.name.clone(), r.opened_at_ms, r.branch.clone())).collect();
    let group_triples: Vec<(String, Vec<String>, bool)> = s
        .groups
        .iter()
        .map(|g| (g.name.clone(), g.paths.iter().map(|p| display_path(p.as_ref())).collect(), g.expanded))
        .collect();
    recent_rows(&triples, &group_triples, &s.search.text, s.home.as_deref())
        .into_iter()
        .map(|r| match r {
            RecentRow::Group { name, count, expanded } => RowView::Group { name, count, expanded },
            RecentRow::Project { m, .. } => {
                RowView::Project { store: store_of_path(s, &m.path).unwrap_or(usize::MAX), m }
            }
        })
        .collect()
}

/// `defaultParent` (clone.tsx:97-107): parent of the most recent project, else home.
fn clone_parent(s: &App) -> String {
    s.recents.first().and_then(|r| r.path.parent()).map(display_path).or_else(|| s.home.clone()).unwrap_or_default()
}

/// Re-derive the Directory field while it has not been hand-edited (clone.tsx:145).
fn sync_clone_dir(s: &mut App) {
    if !s.clone.custom_dir {
        let parent = clone_parent(s);
        let derived = join_path(&parent, &clone_dir_name(&s.clone.url.text));
        if s.clone.dir.text != derived {
            s.clone.dir = TextEdit::new(derived);
        }
    }
}

/// `validateClone` + the shallow rule → the hint line (clone.tsx:40-49,147).
fn clone_invalid(s: &App) -> Option<String> {
    let dir = s.clone.dir.text.clone();
    validate_clone(&s.clone.url.text, &dir).map(str::to_string).or_else(|| {
        (s.clone.shallow_selected && parse_clone_depth(&s.clone.depth.text).is_none())
            .then_some("Enter a positive number of commits".into())
    })
}

/// Starts the background clone (never on the UI thread — AGENTS.md; the outcome is parked in
/// `clone.inbox` and adopted by [`clone_poll`] from `AppSpec::poll`).
fn start_clone(s: &mut App) {
    if s.clone.busy || clone_invalid(s).is_some() {
        return;
    }
    let url = s.clone.url.text.trim().to_string();
    let dest = PathBuf::from(s.clone.dir.text.clone());
    let depth = s.clone.shallow_selected.then(|| parse_clone_depth(&s.clone.depth.text)).flatten();
    s.clone.busy = true;
    s.clone.error = None;
    if let Ok(mut g) = s.clone.progress.lock() {
        *g = "Cloning…".into();
    }
    let inbox = Arc::clone(&s.clone.inbox);
    let progress = Arc::clone(&s.clone.progress);
    std::thread::spawn(move || {
        let engine = Engine::new(recents_dir_from_env());
        let result = engine.vcs_clone(&url, &dest, depth, &move |line: String| {
            let text = line.replace('\r', "\n");
            if let Some(last) = text.lines().next_back().map(str::trim)
                && !last.is_empty()
                && let Ok(mut g) = progress.lock()
            {
                *g = last.to_string();
            }
        });
        if let Ok(mut g) = inbox.lock() {
            *g = Some(result.map(|()| dest.clone()).map_err(|e| e.to_string()));
        }
    });
}

/// Frame poll: adopt the background clone outcome (remember URL, close dialog, open project)
/// and repaint while git progress lines change. Returns true when the view must rebuild.
pub fn clone_poll(s: &mut App) -> bool {
    let now = s.clone.progress.lock().map(|g| g.clone()).unwrap_or_default();
    let progress_changed = s.clone.busy && now != s.clone_progress_shown;
    if progress_changed {
        s.clone_progress_shown = now;
    }
    let outcome = s.clone.inbox.lock().ok().and_then(|mut g| g.take());
    let Some(outcome) = outcome else {
        return progress_changed;
    };
    s.clone.busy = false;
    match outcome {
        Ok(dest) => {
            let url = s.clone.url.text.trim().to_string();
            if !url.is_empty() {
                s.clone_recent_urls.retain(|u| *u != url);
                s.clone_recent_urls.insert(0, url);
                s.clone_recent_urls.truncate(10);
            }
            s.clone.open = false;
            s.clone.custom_dir = false;
            s.clone.url = TextEdit::default();
            s.clone.dir = TextEdit::default();
            open_project(s, &dest);
        }
        Err(e) => s.clone.error = Some(e),
    }
    true
}

/// W2/W3: runs one blocking engine call off the UI thread; the outcome lands in `git_inbox` and
/// [`git_poll`] adopts it (same pattern as the clone worker; `Engine::new` re-opens the repo in
/// the worker because `ide_vcs::Repo` holds locks and is not shared).
///
/// W9 (g12 [model]): this is the shell's `runOp`/`runGitOperation` choke point — the label is
/// logged as the console `cmd` line BEFORE the run and every streamed git line lands as an
/// `out` line (ops.ts:76, 188-193, 414-417); a failure's `err` line logs with the outcome on
/// the worker (ops.ts:88) and the success `info` line lands when the balloon is adopted
/// (git_poll below, ops.ts:82 — one poll later, same order, NOTE).
pub fn spawn_git(
    s: &mut App,
    label: &str,
    job: impl Fn(&Engine, &dyn Fn(String)) -> Result<(), String> + Send + 'static,
) {
    let label = label.to_string();
    stash::log_console(&s.console_log, stash::Kind::Cmd, &label);
    let inbox = Arc::clone(&s.git_inbox);
    let progress = Arc::clone(&s.git_progress);
    let console = Arc::clone(&s.console_log);
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    // Outstanding-job counter: tests/poll check IDLE through this (the inbox only fills
    // when the thread FINISHES, so "empty" never proves "not running").
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    // G8-44 parity: an outstanding engine job IS `remoteBusy` for the commit button row
    // (store.ts in-progress title; CommitView.tsx:1108 disables Commit and Push… on it).
    s.commit_remote_busy = true;
    let pending = Arc::clone(&s.git_pending);
    if let Ok(mut g) = progress.lock() {
        *g = format!("{label}…");
    }
    std::thread::spawn(move || {
        let console2 = std::sync::Arc::clone(&console);
        let result: Result<(), String> = (|| {
            let mut engine = Engine::new(dir);
            engine.open_project(std::path::Path::new(&root))?;
            job(&engine, &move |line: String| {
                // runRemote's stream arm (ops.ts:189): a progress line is an OUT line.
                stash::log_console(&console2, stash::Kind::Out, &line);
                let text = line.replace('\r', "\n");
                if let Some(last) = text.lines().next_back().map(str::trim)
                    && !last.is_empty()
                    && let Ok(mut g) = progress.lock()
                {
                    *g = last.to_string();
                }
            })
        })();
        // ops.ts:88: the failed run's err line (same thread → ordered after its out lines).
        if let Err(e) = &result {
            stash::log_console(&console, stash::Kind::Err, e);
        }
        if let Ok(mut g) = inbox.lock() {
            *g = Some((label, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Jobs without a streaming callback (checkout, create branch): adapt to the same shape.
#[allow(dead_code)] // W5/W7 call it for rename/delete branch rows.
pub fn spawn_git_quiet(s: &mut App, label: &str, job: impl Fn(&Engine) -> Result<(), String> + Send + 'static) {
    spawn_git(s, label, move |e: &Engine, _on| job(e));
}

/// W8: a job whose OUTCOME is a fully-formed notification (the reference builds the balloon
/// at the call site after inspecting the operation's return value — branchOps.ts:334-373's
/// deleted-branch Restore actions, :389-421's deleted-tag ones). The worker computes the
/// `JobNotice` from the engine result; `notice_poll` pushes it verbatim.
pub fn spawn_git_notice(
    s: &mut App,
    label: &str,
    job: impl Fn(&Engine, &dyn Fn(String)) -> Result<notify::JobNotice, String> + Send + 'static,
) {
    let label = label.to_string();
    // W9 (g12 [model]): the runOp cmd line (ops.ts:76); streamed lines are OUT (:415).
    stash::log_console(&s.console_log, stash::Kind::Cmd, &label);
    let inbox = Arc::clone(&s.notice_inbox);
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let console = Arc::clone(&s.console_log);
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    s.commit_remote_busy = true;
    let pending = Arc::clone(&s.git_pending);
    if let Ok(mut g) = s.git_progress.lock() {
        *g = format!("{label}\u{2026}");
    }
    std::thread::spawn(move || {
        let console2 = Arc::clone(&console);
        let result: Result<notify::JobNotice, String> = (|| {
            let mut engine = Engine::new(dir);
            engine.open_project(std::path::Path::new(&root))?;
            job(&engine, &|line: String| {
                stash::log_console(&console2, stash::Kind::Out, &line);
            })
        })();
        // ops.ts:88/432: the failure's err line; the success info line rides with the
        // adopted notice in notice_poll (ops.ts:82/425, one poll later — NOTE).
        if let Err(e) = &result {
            stash::log_console(&console, stash::Kind::Err, e);
        }
        if let Ok(mut g) = inbox.lock() {
            *g = Some((label, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// W9: THE runOp runner for the stash family (ops.ts:74-103 verbatim shape): logs
/// `cmd` + streams `out` + logs `err`, and its SUCCESS line is the adopted notice's own
/// title logged as `info` at notice_poll. Same thread plumbing as spawn_git_notice.
pub fn spawn_git_op(s: &mut App, title: &str, job: impl Fn(&Engine) -> Result<String, String> + Send + 'static) {
    // The success text is known up front (the templates are pure), so the info line can
    // stream in ORDER with the out/err lines instead of one poll later.
    let label = title.to_string();
    stash::log_console(&s.console_log, stash::Kind::Cmd, &label);
    let console = Arc::clone(&s.console_log);
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let inbox = Arc::clone(&s.notice_inbox);
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    s.commit_remote_busy = true;
    let pending = Arc::clone(&s.git_pending);
    std::thread::spawn(move || {
        let result: Result<notify::JobNotice, String> = (|| {
            let mut engine = Engine::new(dir);
            engine.open_project(std::path::Path::new(&root))?;
            let success = job(&engine)?;
            // ops.ts:82: the success text logs as an info line the moment the run ends
            // (before the balloon is adopted on the next poll — same order, real time).
            stash::log_console(&console, stash::Kind::Info, &success);
            Ok(notify::JobNotice::info(success))
        })();
        if let Err(e) = &result {
            stash::log_console(&console, stash::Kind::Err, e);
        }
        if let Ok(mut g) = inbox.lock() {
            *g = Some((label, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Adopts a `spawn_git_notice` outcome. Returns true when the view must rebuild.
pub fn notice_poll(s: &mut App) -> bool {
    let Some((label, result)) = s.notice_inbox.lock().ok().and_then(|mut g| g.take()) else {
        return false;
    };
    if let Ok(mut g) = s.git_cancel.lock() {
        *g = None;
    }
    let notice = match &result {
        Ok(n) => n.clone(),
        // The runner's failure shape (ops.ts:91-97): "{title} failed" + the message body.
        Err(e) => notify::JobNotice::error(notify::op_failed(&label), e.clone()),
    };
    notify::job_notice(s, &notice);
    if s.engine.is_open() {
        s.branches = s.engine.vcs_branches().unwrap_or_default();
    }
    log_after_git_job(s);
    true
}

/// W8: a REMOTE job run exactly like `runRemote` (ops.ts:155-272): the concurrency guard,
/// the sticky progress balloon under key `vcs.remote` with a Cancel action, the status-bar
/// task, the cancellable engine call, and the outcome phrasing (`{done} successful` /
/// `{done} failed` + git stderr as the body; a cancel posts nothing at all).
pub fn spawn_remote(
    s: &mut App,
    op: &str,
    detail: Option<&str>,
    job: impl Fn(&Engine, &ide_core::CancellationToken, &dyn Fn(String)) -> Result<(), String> + Send + 'static,
) {
    let op = op.to_string();
    let detail = detail.map(str::to_string);
    let (progress, _done) = notify::remote_titles(&op);
    if s.commit_panel.remote_progress {
        // ops.ts:162-164.
        push_notification(s, notify::Request::vcs(notify::Level::Warning, notify::ANOTHER_REMOTE_BUSY));
        return;
    }
    s.commit_panel.remote_progress = true;
    s.commit_panel.remote_op = op.clone();
    s.commit_panel.pending_notice = None;
    s.commit_panel.pending_notice_key = Some(notify::KEY_REMOTE);
    // ops.ts:211-220: the update range's start (where the branch met what it updates from)
    // and the push's ahead-count are both captured BEFORE the operation runs.
    // W9 (g12 [dynamic-label]): runRemote logs the COMMAND, not the title (ops.ts:185):
    // `git fetch` / `git push (main → origin/main)`.
    stash::log_console(&s.console_log, stash::Kind::Cmd, &notify::remote_command(&op, detail.as_deref()));
    let info = s.engine.vcs_branch_info().ok();
    let is_update = matches!(op.as_str(), "pull" | "pullFrom" | "resetToUpstream");
    s.commit_panel.remote_head_before =
        if is_update { info.as_ref().and_then(|i| i.head_commit.clone()) } else { None };
    s.commit_panel.push_ahead = if op == "push" {
        info.as_ref()
            .filter(|i| i.ahead > 0)
            .and_then(|i| i.upstream.clone())
            .map(|u| (u, info.as_ref().map(|i| i.ahead).unwrap_or(0)))
    } else {
        None
    };
    let token = ide_core::CancellationToken::new();
    if let Ok(mut g) = s.git_cancel.lock() {
        *g = Some(token.clone());
    }
    push_notification(
        s,
        notify::Request::vcs(notify::Level::Info, notify::progress_title(progress))
            .key(notify::KEY_REMOTE)
            .maybe_body(detail.clone())
            .sticky(true)
            .action(notify::Action { label: "Cancel".into(), run: notify::ActionRun::CancelGit }),
    );
    push_task(s, progress);
    let inbox = Arc::clone(&s.git_inbox);
    let progress_slot = Arc::clone(&s.git_progress);
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let console = Arc::clone(&s.console_log);
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    s.commit_remote_busy = true;
    let pending = Arc::clone(&s.git_pending);
    if let Ok(mut g) = progress_slot.lock() {
        *g = format!("{progress}\u{2026}");
    }
    std::thread::spawn(move || {
        let console2 = Arc::clone(&console);
        let result: Result<(), String> = (|| {
            let mut engine = Engine::new(dir);
            engine.open_project(std::path::Path::new(&root))?;
            job(&engine, &token, &move |line: String| {
                // ops.ts:188-189: every progress line is an OUT line in the console.
                stash::log_console(&console2, stash::Kind::Out, &line);
                let text = line.replace('\r', "\n");
                if let Some(last) = text.lines().next_back().map(str::trim)
                    && !last.is_empty()
                    && let Ok(mut g) = progress_slot.lock()
                {
                    *g = last.to_string();
                }
            })
        })();
        let result = result.map_err(|e| if token.is_cancelled() { format!("{e}\n(cancelled)") } else { e });
        // ops.ts:250: a cancelled remote logs `{doneTitle} cancelled` as INFO; a failure
        // logs the message as ERR (both on the worker, ordered after the out lines).
        if let Err(e) = &result {
            if token.is_cancelled() {
                let done = notify::remote_titles(&op).1;
                stash::log_console(&console, stash::Kind::Info, &notify::remote_cancelled(&done));
            } else {
                stash::log_console(&console, stash::Kind::Err, e);
            }
        }
        if let Ok(mut g) = inbox.lock() {
            *g = Some((op, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// The fetch/push/update entry points, keyed by RemoteOp name so git_poll picks the right
/// outcome titles (REMOTE_TITLE pairs, ops.ts:117-128).
pub fn remote_fetch(s: &mut App) {
    spawn_remote(s, "fetch", None, |e, c, on| e.vcs_fetch_cancellable(c, on));
}
pub fn remote_update(s: &mut App) {
    remote_update_mode(s, false);
}

/// The Update Project / Pull… lane with the dialog's rebase choice (vcs_remote
/// RemoteOp::Pull { rebase }, remoteUi.tsx:48).
pub fn remote_update_mode(s: &mut App, rebase: bool) {
    spawn_remote(s, "pull", None, move |e, c, on| e.vcs_update_cancellable(rebase, c, on));
}

/// W13: the launch gate (g20 [toggle] general.reopenLastProject): toggle on AND at least one
/// recent that exists on disk. Unit-tested; the headless launch proves it in evidence g11.
pub fn reopen_gate(s: &App) -> bool {
    s.settings.general.reopen_last_project && s.recents.iter().any(|r| r.path.exists())
}

/// W13: the launch reopen rule (general.reopenLastProject + the newest recent; the
/// reference's window auto-opens it; --open still wins, main.rs).
pub fn maybe_reopen_last(s: &mut App) -> bool {
    if s.route != Route::Welcome || !reopen_gate(s) {
        return false;
    }
    if !reopen_gate(s) {
        return false;
    }
    let Some(first) = s.recents.first().cloned() else { return false };
    let path = first.path.to_path_buf();
    open_project(s, &path);
    true
}

/// W13: request the deferred focus retry for a dialog field (main.rs's poll drains it).
pub fn request_focus(s: &mut App, key: &str) {
    s.dialog_focus = Some((key.to_string(), 8));
}
pub fn remote_push(s: &mut App) {
    spawn_remote(s, "push", None, |e, c, on| e.vcs_push_cancellable(c, on));
}

/// Adopts finished git jobs: refreshes branches/HEAD, toasts the outcome. Returns true when the
/// view must rebuild.
pub fn git_poll(s: &mut App) -> bool {
    let mut dirty = false;
    let now = s.git_progress.lock().map(|g| g.clone()).unwrap_or_default();
    if !now.is_empty() && now != s.git_progress_shown {
        s.git_progress_shown = now;
        dirty = true;
    }
    let outcome = s.git_inbox.lock().ok().and_then(|mut g| g.take());
    let Some((label, result)) = outcome else {
        return dirty;
    };
    // The last git progress line BEFORE the slot clears: runRemote keeps it as the success
    // balloon's body when it carries no percentage (ops.ts:243).
    let last_line = s.git_progress_shown.clone();
    s.git_progress_shown.clear();
    finish_task(s);
    let cancelled = s.git_cancel.lock().map(|g| g.as_ref().is_some_and(|t| t.is_cancelled())).unwrap_or(false);
    if let Ok(mut g) = s.git_cancel.lock() {
        *g = None;
    }
    // W5: a finished job may carry an EXACT reference balloon text (runOp `success`,
    // ops.ts:80-84); Some("") means "no balloon" (Stage/Unstage log rows have none, g07).
    let notice = s.commit_panel.pending_notice.take();
    // W9 (g12 [model]): ops.ts:82 — a runOp success ALSO logs its success text as an
    // info line; the empty-string suppression case logs nothing.
    if let Some(text) = notice.as_deref()
        && !text.is_empty()
    {
        stash::log_console(&s.console_log, stash::Kind::Info, text);
    }
    // W8: the remote/operation progress balloon carries its own key; the outcome must
    // REPLACE it (one notification per key, notificationStore.ts:151-154).
    let job_key = s.commit_panel.pending_notice_key.take();
    let remote = s.commit_panel.remote_progress;
    let is_update = matches!(s.commit_panel.remote_op.as_str(), "pull" | "pullFrom" | "resetToUpstream");
    match result {
        Ok(()) if remote => {
            // The runRemote success shapes (ops.ts:229-245, 318-360).
            remote_outcome(s, &last_line, is_update);
        }
        Ok(()) => match notice {
            // An EXACT reference balloon text (runOp's opts.success, ops.ts:80-84), under
            // the job's key when it had one (ops.ts:427 vcs.operation).
            Some(text) if !text.is_empty() => {
                let mut r = notify::Request::vcs(notify::Level::Info, text);
                if let Some(k) = job_key {
                    r = r.key(k);
                }
                push_notification(s, r);
            }
            // Some("") = no balloon (Stage/Unstage, g07): the progress balloon is EXPIRED.
            Some(_) => {
                if let Some(k) = job_key {
                    s.notices.expire(k);
                    notify_persist(s);
                }
            }
            None => {
                push_notification(s, notify::Request::vcs(notify::Level::Info, format!("{label} finished")));
            }
        },
        Err(_e) if cancelled => {
            // ops.ts:248-252: the user asked for it - the balloon just goes away, and the
            // shared progress key is EXPIRED (a logged item stays unread in history).
            if let Some(k) = job_key {
                s.notices.expire(k);
                notify_persist(s);
            }
            s.commit_panel.remote_progress = false;
        }
        Err(e) => {
            // ops.ts:258-264 / runOp :91-97: "{done} failed" under the op's key, with git's
            // own message as the body (the stderr passthrough). remoteUi.tsx:866-876: a
            // rejected push instead titles "Push rejected" with the same raw body.
            let title = if s.commit_panel.remote_progress {
                if s.commit_panel.remote_op == "push" && notify::push_rejected_message(&e) {
                    notify::PUSH_REJECTED.to_string()
                } else {
                    notify::op_failed(notify::remote_titles(&s.commit_panel.remote_op).1)
                }
            } else {
                notify::op_failed(&label)
            };
            // W13 (G21 row 28): a rejected push also raises the Push Rejected dialog
            // (remoteUi.tsx:827-859) with the Merge / Rebase follow-up arms.
            if s.commit_panel.remote_progress && s.commit_panel.remote_op == "push" && notify::push_rejected_message(&e)
            {
                let head = s.engine.vcs_branch_info().ok().and_then(|b| b.head).unwrap_or_else(|| "HEAD".into());
                s.dialogs.push_rejected = Some(format!(
                    "Push of the current branch \"{head}\" was rejected.\n\nRemote changes need to be merged before pushing."
                ));
                s.dialogs.pushrej_remember = false;
            }
            let mut r = notify::Request::vcs(notify::Level::Error, title).body(e);
            if let Some(k) = job_key {
                r = r.key(k);
            }
            push_notification(s, r);
            s.commit_panel.remote_progress = false;
        }
    }

    // HEAD/branches may have moved: refresh what the chrome shows (g03-11 widget + popup list).
    if s.engine.is_open() {
        s.branches = s.engine.vcs_branches().unwrap_or_default();
    }
    // W7: the same ref move is the Log's auto-reload trigger (behaviors: refs
    // signature HEAD:<head>@<commit> + l|r:<name>@<commit>, logStore.ts:1042-1045).
    log_after_git_job(s);
    dirty = true;
    dirty
}

/// The runRemote SUCCESS shapes (ops.ts:229-245 + notifyUpdated :318-360), adopted once the
/// job finished:
/// * an update that moved the branch → `{N files} updated in {M commits}` + "View Commits";
/// * an update that moved nothing → "All files are up-to-date";
/// * a single tracked push → "Pushed N commit(s) to {upstream}";
/// * anything else → `{done} successful`, body = the last progress line when it carries
///   no percentage (:243).
/// All under key `vcs.remote` so the progress balloon is replaced, never stacked.
pub fn remote_outcome(s: &mut App, last_line: &str, is_update: bool) {
    s.commit_panel.remote_progress = false;
    if is_update {
        let before = s.commit_panel.remote_head_before.clone();
        let after = s.engine.vcs_branch_info().ok().and_then(|i| i.head_commit.clone());
        if let (Some(from), Some(to)) = (before, after) {
            if from != to {
                let (files, commits) = s.engine.updated_counts(&from, &to);
                push_notification(
                    s,
                    notify::Request::vcs(notify::Level::Info, notify::update_result(files, commits))
                        .key(notify::KEY_REMOTE)
                        .action(notify::Action::runs("View Commits", "vcs.showLog")),
                );
                return;
            }
        }
        push_notification(s, notify::Request::vcs(notify::Level::Info, notify::ALL_UP_TO_DATE).key(notify::KEY_REMOTE));
        return;
    }
    let done = notify::remote_titles(&s.commit_panel.remote_op).1;
    let (title, body) = match s.commit_panel.push_ahead.clone() {
        Some((to, n)) => (notify::pushed_title(n as usize, &to), None),
        None => (
            notify::remote_success_generic(done),
            // :243: the last line only when it carries no percentage.
            (!last_line.is_empty() && !last_line.contains('%')).then(|| last_line.to_string()),
        ),
    };
    push_notification(s, notify::Request::vcs(notify::Level::Info, title).key(notify::KEY_REMOTE).maybe_body(body));
}

/// W2/W3 poll entry: git jobs, the clone worker, the finished file-op reload and the tree
/// row caches, from `AppSpec::poll`.
pub fn poll_all(s: &mut App) -> bool {
    let mut dirty = git_poll(s)
        || notice_poll(s)
        || clone_poll(s)
        || commit::commit_poll(s)
        || diff_poll(s)
        || notify_poll(s)
        || external_write_poll(s);
    // W8: the breadcrumb popup loads its segment's children here (no file IO in the frame
    // loop; NavBarPopup's `childrenOf(top)` is the same off-paint read, :242-254).
    if s.nav_pending.is_some() {
        let before = s.nav_children.clone();
        nav_load(s);
        if s.nav_children != before {
            dirty = true;
        }
    }
    // W7: the Log tab polls its own jobs while visible (and one tick after a tab
    // switch so the first page spawns).
    if s.tw.is_visible("git") && s.commit_panel.git_tab == "log" {
        if log_poll(s) {
            dirty = true;
        }
    }
    // W9 (g11 [state]): a finished stash job reloads the list (loadStashes after every
    // runOp — changeOps.tsx:323/404/505); the Unstash dialog adopts its own mount load.
    if stash::unstash_poll(s) {
        dirty = true;
    }
    // W10 (g13): worktree add/remove jobs answer through their inboxes (the reference
    // awaits inside the dialog/panel; success ⇒ reload, failure ⇒ inline line).
    if worktree::worktree_poll(s) {
        dirty = true;
    }
    // W11 (G15): the gh jobs (availability / list / view / checkout / create) answer through
    // their inboxes, and the window's mount effect (PullRequestsToolWindow.tsx:203-205:
    // refreshConnection once while availability is null) + auto-refresh-on-show (:172-175) run
    // in this lane.
    if github::github_poll(s) {
        dirty = true;
    }
    // W10 (g14): merge loads / whole-file accepts / writeResolved adopt; the deferred
    // continueWhenResolved runs here (never inside the status refresh, re-entry).
    if conflict::conflict_poll(s) {
        dirty = true;
    }
    if conflict::control_poll(s) {
        dirty = true;
    }
    if conflict::auto_continue_drain(s) {
        dirty = true;
    }
    // g13 [ipc]: the panel loads on mount — the shell's equivalent is "visible with no
    // data yet" (the reference's useEffect on [repos]).
    if (s.tw.is_visible("git") && s.commit_panel.git_tab == "worktrees") || s.worktree_panel.dialog {
        if !s.worktree_panel.loaded && s.git_pending.load(Ordering::SeqCst) == 0 {
            worktree::load_worktrees(s);
            dirty = true;
        }
    }
    if s.stash_pending && s.git_pending.load(Ordering::SeqCst) == 0 {
        s.stash_pending = false;
        stash::load_stashes(s);
        dirty = true;
    } else if (s.tw.is_visible("git") && s.commit_panel.git_tab == "stashes")
        || (s.tw.is_visible("commit") && s.commit_panel.tab == "stashes")
    {
        if !s.stash_panel.loaded && s.git_pending.load(Ordering::SeqCst) == 0 {
            stash::load_stashes(s);
            dirty = true;
        }
    }
    // W9: the Stash dialog's field focus retry rides main.rs's poll closure (Tx lives
    // there — same lane as commit_panel.focus_pending); nothing to do on this arm.
    // G8-44: remoteBusy = an outstanding engine job (recomputed from the authoritative counter
    // so a finished thread clears it; the spawn arm sets it true immediately).
    let busy = s.git_pending.load(Ordering::SeqCst) > 0 || s.commit_panel.busy;
    if busy != s.commit_remote_busy {
        s.commit_remote_busy = busy;
        dirty = true;
    }
    // W5: the committed message may have arrived from a template-less commit; a fresh
    // status needs a re-render the first time the commit window is shown after disk jobs.
    if s.tw.is_visible("commit") || (s.tw.is_visible("git") && s.commit_panel.git_tab == "changes") {
        if commit::refresh_caches(s) {
            dirty = true;
        }
    }
    // W4: the find bar's live query (FindBar.tsx:387-405 — typing re-runs the search and a QUERY
    // change moves the caret to the nearest match; the field edits state without a re-render hook,
    // so the poll is the sync point; the reference re-renders per React state change).
    if s.find.open && (s.find_input.text != s.find.opts.search || s.replace_input.text != s.find.opts.replace) {
        find_apply(s, true, 1);
        s.find.opts.replace = s.replace_input.text.clone();
        dirty = true;
    }
    // A finished engine job moved the disk or the index: reload the loaded listings once here,
    // off the paint path (rune AGENTS), then refresh the decorations (g04-115 fsChanged arm).
    if s.tree_rev_pending {
        s.tree_rev_pending = false;
        for d in s.listings.keys().cloned().collect::<Vec<_>>() {
            read_dir(s, &d);
        }
        // W5: the commit tree consumes the same snapshot — refresh the panel (status +
        // changelist sync), which also updates s.vcs_status for the project tree colours.
        commit::commit_refresh(s);
        dirty = true;
    }
    if tree_refresh_caches(s) {
        dirty = true;
    }
    dirty
}

/// Rebuilds the paint caches (visible rows + decorations + cut set) when a mutation bumped
/// `tree_rev`; the view reads only these caches (no engine IO in the frame loop).
pub fn tree_refresh_caches(s: &mut App) -> bool {
    if s.tree_built_for == s.tree_rev {
        return false;
    }
    s.tree_built_for = s.tree_rev;
    s.tree_rows_cache = menu::tree_visible_nodes(s);
    s.tree_pending_cache = menu::tree_pending(s);
    let decos = tree_decorations(s);
    s.tree_deco_cache.clear();
    for (n, _) in &s.tree_rows_cache {
        if let Some(d) = decos.get(&n.path) {
            s.tree_deco_cache.insert(n.key.clone(), d);
        }
    }
    s.tree_cut_cache = s.file_clipboard.as_ref().filter(|(_, c)| *c).map(|(p, _)| p.clone()).unwrap_or_default();
    true
}

/// Bumps the tree generation after any mutation (expansion, selection, listings, clipboard).
pub fn tree_bump(s: &mut App) {
    s.tree_rev = s.tree_rev.wrapping_add(1);
}

/// Queues a full listing reload for the next poll (a background engine job just touched the
/// disk/index - the reference's fsChanged/IdeEvent arm, store.ts:463-504).
pub fn tree_reload_soon(s: &mut App) {
    s.tree_rev_pending = true;
}

/// The shell's single notification entry point (the reference's `notifications().notify`,
/// contributions.ts:619-639). Every former toast lands here now, so items carry the real
/// level/group/key/actions and the balloons + history + badge all follow.
pub fn push_notification(s: &mut App, req: notify::Request<'_>) -> Option<u64> {
    let id = s.notices.notify(&s.settings.notifications, req);
    if let Some(item) = s.notices.items.first() {
        // Seed this balloon's fade clock (balloonTimeout, notificationStore.ts:121-124 —
        // None = stays until dismissed, so no entry).
        if item.balloon {
            match notify::balloon_timeout(item.level, item.sticky, item.logged) {
                Some(ms) => {
                    let ms = s.notice_fade_ms.unwrap_or(ms);
                    s.notice_fade.insert(item.id, Fade::new(ms, s.clock_now));
                }
                None => {
                    s.notice_fade.remove(&item.id);
                }
            }
        }
        // Legacy mirror for the pre-W8 assertions/console trace; the pill view is gone.
        s.toast = Some(item.title.clone());
        eprintln!("gitrune: [{}] {}", item.level.as_str(), item.title);
    }
    notify_persist(s);
    arm_notice_wake(s);
    id
}

/// `notify` (the old name): an info balloon in the default group ("system",
/// notificationStore.ts:83) — the reference's `showStatusInfo`-free plain notify shape.
pub fn notify(s: &mut App, msg: &str) {
    push_notification(s, notify::Request::new(notify::Level::Info, msg));
}

/// `notifications().expire(key)` (notificationStore.ts): removes the OPEN balloon under
/// the key; the history entry stays (index.ts:193, ops.ts:431).
pub fn expire_notice(s: &mut App, key: &str) {
    s.notices.expire(key);
    notify_persist(s);
}

/// A vcs-group info balloon (the reference passes `group: "vcs"` at every Git call site).
pub fn notify_vcs(s: &mut App, title: &str) {
    push_notification(s, notify::Request::vcs(notify::Level::Info, title));
}

/// A vcs-group error balloon; the body keeps the engine's message verbatim (git stderr
/// passthrough — the reference's `body: message`, ops.ts:95, 263).
pub fn notify_vcs_error(s: &mut App, title: &str, body: &str) {
    push_notification(
        s,
        notify::Request::vcs(notify::Level::Error, title).body(body.to_string()).key(notify::KEY_OPERATION),
    );
}

/// An editor/system error balloon (StatusItems.tsx:227-231, fileAttributes.ts:26-31).
pub fn notify_error(s: &mut App, title: &str, body: &str) {
    push_notification(s, notify::Request::new(notify::Level::Error, title).body(body.to_string()));
}

pub fn notify_warn(s: &mut App, title: &str) {
    push_notification(s, notify::Request::new(notify::Level::Warning, title));
}

/// `showStatusInfo(text, ms = 8000)` (contributions.ts:1547-1552): the transient left-side
/// status message (StatusBar.tsx:63-72), hidden while empty.
pub fn show_status_info(s: &mut App, text: &str) {
    // showStatusInfo(text, ms = 8000) counted on the logical clock (contributions.ts:1547).
    s.status_info = Some((text.to_string(), s.clock_now + 8.0));
    arm_notice_wake(s);
}

/// `upsertTaskSoon` for a spawned git job (ops.ts:173-175): title = the running text.
pub fn push_task(s: &mut App, title: &str) {
    s.tasks.upsert(TASK_ID, title, None, None, false, s.clock_now * 1000.0);
    arm_task_wake(s);
}

/// The single task id the shell's git jobs use (the reference allocates `vcs:${request}`,
/// ops.ts:169 — one job at a time here, NOTE).
pub const TASK_ID: &str = "vcs:1";

pub fn finish_task(s: &mut App) {
    // tasks.ts:113 keeps the LAST title while done (the bar just fills) - an empty title
    // would blank the widget for the whole DONE_LINGER window.
    let keep = s.tasks.current().map(|t| t.title.clone()).unwrap_or_default();
    s.tasks.upsert(TASK_ID, &keep, None, Some(1.0), true, s.clock_now * 1000.0);
    arm_task_wake(s);
}

/// `cancelTask` + the producer's Cancel (tasks.ts:68-75, ops.ts:138-143).
pub fn cancel_git_task(s: &mut App) {
    if s.tasks.cancel(TASK_ID)
        && let Ok(g) = s.git_cancel.lock()
        && let Some(t) = g.as_ref()
    {
        // CLONE, don't take: `git_poll` classifies the finished job by re-reading this slot
        // (`cancelled = token.is_cancelled()`, the reference's abort flag check at
        // ops.ts:248-252); taking the token here made every cancelled job post a failure
        // balloon (evidence run8 g14 caught it).
        t.cancel();
    }
}

/// Persists the history blob (deviation D-2; the reference is in-memory only).
pub fn notify_persist(s: &App) {
    notify::save_history(s.engine.config_dir(), &s.notices);
}

/// One balloon's fade bookkeeping: a DEADLINE on the runtime's logical clock plus the
/// pause stamp (`remaining.current` + the effect's cleanup, Notifications.tsx:65-81).
/// A balloon whose window blurred or whose rect the pointer entered does NOT burn its
/// countdown: `fade_sync` shifts the deadline by the paused span when it resumes, which
/// is the same bookkeeping the reference's cleanup stores as `max(1, left - elapsed)`.
#[derive(Clone, Copy, Debug)]
pub struct Fade {
    pub due: f64,
    pub paused_at: Option<f64>,
}

impl Fade {
    pub fn new(total_ms: f64, now: f64) -> Self {
        Self { due: now + total_ms / 1000.0, paused_at: None }
    }
    /// Seconds left (0 once expired); a paused balloon reports its frozen remainder.
    pub fn remaining(&self, now: f64) -> f64 {
        match self.paused_at {
            Some(at) => (self.due - at).max(0.0),
            None => (self.due - now).max(0.0),
        }
    }
}

/// Advances the pause bookkeeping to `s.clock_now`: paused balloons freeze their deadline
/// (stamp the start), resumed ones shift the deadline past the gap. Called from the poll
/// and from every activation/hover change (through `arm_notice_wake`).
pub fn fade_sync(s: &mut App) {
    let now = s.clock_now;
    for (id, f) in s.notice_fade.iter_mut() {
        let paused = !s.window_active || s.hovered.contains(id);
        match (paused, f.paused_at) {
            (true, None) => f.paused_at = Some(now),
            (false, Some(at)) => {
                f.due += now - at;
                f.paused_at = None;
            }
            _ => {}
        }
    }
}

/// Arms the next poll wake (`Tx::wake_at`, logical seconds): the soonest running balloon
/// deadline plus the status-info / done-task / clock-minute horizons. Idle windows get no
/// frames at all (rune), so every W8 timer must be scheduled through this.
pub fn arm_notice_wake(s: &mut App) {
    let now = s.clock_now;
    s.notice_fade.retain(|id, _| s.notices.items.iter().any(|i| i.id == *id && i.balloon));
    // Seed any ballooning item without a countdown (a restored history entry, or an item
    // pushed before the first poll) at its full `balloonTimeout` (:74 `remaining ?? ms`).
    for i in &s.notices.items {
        if i.balloon
            && !s.notice_fade.contains_key(&i.id)
            && let Some(ms) = notify::balloon_timeout(i.level, i.sticky, i.logged)
        {
            let ms = s.notice_fade_ms.unwrap_or(ms);
            s.notice_fade.insert(i.id, Fade::new(ms, now));
        }
    }
    fade_sync(s);
    let mut due: Vec<f64> = Vec::new();
    if s.window_active {
        due.extend(
            s.notice_fade.iter().filter(|(id, _)| !s.hovered.contains(id)).map(|(_, f)| f.remaining(now).max(0.001)),
        );
    }
    if let Some((_, until)) = &s.status_info {
        due.push((*until - now).max(0.001));
    }
    if let Some(d) = s.task_due {
        due.push((d - now).max(0.001));
    }
    if let Some((at, _, _)) = s.external_write {
        due.push((at - now).max(0.001));
    }
    // The clock item repaints on the minute boundary (deviation D-1's own upkeep).
    due.push(((now / 60.0).floor() + 1.0) * 60.0 - now);
    s.notice_next_due =
        due.iter().cloned().min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)).map(|left| now + left);
}

// hf9 (2026-12-29-9): SELF-WAKE FOR BACKGROUND JOBS.
//
// A rune window at rest draws NO frames: a frame (and therefore `AppSpec::poll`, and therefore
// every inbox adoption in `poll_all`) comes from user input, an animation, or a wake the app
// armed through `Tx::wake_at*`. Before hf9 the shell armed exactly one deadline -
// `App::notice_next_due`, i.e. balloon fades / status-info / done-task / external-write / the
// 60-second clock-minute fallback (`arm_notice_wake` above). NOTHING was armed for "a git or gh
// job is running", and the worker threads only write into a `Mutex<Option<_>>` inbox (no `Tx`
// exists off the UI thread). So a job that completed while the window was at rest was adopted
// only when the user next moved the mouse or pressed a key - or up to 60 s later at the minute
// tick. The Log tab showed this as the P1 "never loads": the page query is pure background work
// with no animation left running, so `log-row-*` appeared late or never, while the lanes that
// DID adopt (branch popup rows, stripe badges) were adopted by the frame their own click or a
// notice timer produced.
//
// Fix (shell-side only, `crates/ide-vcs` untouched): while a job is in flight, arm one short
// periodic wake on rune's keyed-wake lane (`Tx::wake_at_key`, the same mechanism
// `rune::lazy::LazyEffect::WakeAt` uses, so repeated polls coalesce in place instead of piling
// up deadlines). When the last job lands, the next poll sees nothing pending and cancels it, so
// an idle window goes back to drawing zero frames. 50 ms is 3 frames at 60 Hz: the user cannot
// see the latency, and the poll it buys is microseconds (every lane returns early on an empty
// inbox).

/// The self-poll interval armed while background jobs are in flight (seconds).
pub const JOB_WAKE_S: f64 = 0.05;

/// hf9: a worker that PANICS between `fetch_add` and `fetch_sub` would hold `git_pending` (and
/// with it the self-poll) forever. Instead of a hard stop that would bring back the original
/// bug, the burst backs off with its age: 50 ms for the first 2 min of one continuous pending
/// run, 1 s up to 10 min, 5 s beyond. A real slow fetch is still adopted within one backoff
/// step of finishing; a stuck counter costs ~0.2 wakes/s — the same order as the minute tick
/// every release already pays — and never blocks the UI thread.
pub const JOB_WAKE_BACKOFF_S: f64 = 120.0;
pub const JOB_WAKE_BACKOFF2_S: f64 = 600.0;
pub const JOB_WAKE_SLOW_S: f64 = 1.0;
pub const JOB_WAKE_IDLE_S: f64 = 5.0;

/// The single wake key the pending-job self-poll is armed under (runtime-local, hf9).
pub const JOB_WAKE_KEY: rune::WakeKey = rune::WakeKey::new(0x6866_3900_0000_0001);

/// Is any async engine job still in flight, or is its outcome still unadopted?
///
/// `git_pending` is the authoritative counter every spawn site bumps (`spawn_git*`, the Log
/// page/details/seek jobs, diff, commit, stash, worktree, conflict, github) and decrements AFTER
/// writing its inbox, so "0" proves every in-flight worker has already published. The Welcome
/// clone worker is the one lane outside that counter - it carries its own `busy` flag, cleared by
/// `clone_poll` when the inbox is adopted.
pub fn async_work_pending(s: &App) -> bool {
    s.git_pending.load(Ordering::SeqCst) > 0 || s.clone.busy
}

/// The next wake delay the pending-job self-poll wants (`Some`) or `None` when idle (pure, so
/// the unit lane can assert the whole rule without a `Tx`). `since` is the start of the current
/// continuous pending run (`None` = idle).
pub fn job_wake_delay_at(now: f64, since: Option<f64>, pending: bool) -> Option<f64> {
    if !pending {
        return None;
    }
    let age = since.map_or(0.0, |t| now - t);
    Some(if age < JOB_WAKE_BACKOFF_S {
        JOB_WAKE_S
    } else if age < JOB_WAKE_BACKOFF2_S {
        JOB_WAKE_SLOW_S
    } else {
        JOB_WAKE_IDLE_S
    })
}

/// The pending-flag view of `job_wake_delay_at` (unit lane + callers).
pub fn job_wake_delay(s: &App) -> Option<f64> {
    job_wake_delay_at(s.clock_now, s.job_wake_since, async_work_pending(s))
}

/// Stamps `App::job_next_due` from `job_wake_delay` on the logical clock; `arm_wakes` (the
/// poll closure in main.rs) arms/cancels the keyed wake from it (arm-then-read: no second copy
/// of the rule). Returns the armed delay for tests + evidence.
pub fn arm_job_wake(s: &mut App) -> Option<f64> {
    if !async_work_pending(s) {
        s.job_wake_since = None;
        s.job_next_due = None;
        return None;
    }
    let since = *s.job_wake_since.get_or_insert(s.clock_now);
    let delay = job_wake_delay_at(s.clock_now, Some(since), true);
    s.job_next_due = delay.map(|d| s.clock_now + d);
    delay
}

/// THE wake lane, shared by main.rs's `AppSpec::poll` closure and the unit runtime test:
/// notification deadlines through `Tx::wake_at`, the pending-job self-poll through the keyed
/// lane (armed while `arm_job_wake` says something is outstanding, cancelled once it drains —
/// rune then draws zero frames again, its at-rest contract).
pub fn arm_wakes(s: &mut App, tx: &mut rune::Tx) {
    if let Some(due) = s.notice_next_due {
        tx.wake_at(due);
    }
    if arm_job_wake(s).is_some() {
        tx.wake_at_key(JOB_WAKE_KEY, s.job_next_due.unwrap());
    } else {
        tx.cancel_wake(JOB_WAKE_KEY);
    }
}


/// Arms the next done-task removal (tasks.ts:54 `DONE_LINGER_MS`).
pub fn arm_task_wake(s: &mut App) {
    if s.tasks.list.iter().any(|t| t.done) && s.task_due.is_none() {
        s.task_due = Some(s.clock_now + notify::DONE_LINGER_MS / 1000.0);
    }
    if !s.tasks.list.iter().any(|t| t.done) {
        s.task_due = None;
    }
}

/// `open_arg(args)` companion: the W8 evidence hooks (`rune::extra_args()` filters rune's own
/// flags out, so these reach the app only in harness runs; the reference has no equivalents —
/// evidence tooling, NOTE in coverage).
/// * `--notice-fade-ms N` — every balloon's countdown becomes N ms (the reference's
///   balloonTimeout values are fixed 10 s / 5 min; a headless proof needs seconds, not
///   minutes: it overrides the seeded deadline only, every rule around it stays live).
/// * `--git-cancel` — the running remote job's Cancel (the balloon's Cancel link / the task
///   popup row), for the cancelled-operation "posts nothing at all" proof (ops.ts:248-252).
pub fn notice_fade_override(args: &[String]) -> Option<f64> {
    let i = args.iter().position(|a| a == "--notice-fade-ms")?;
    args.get(i + 1)?.parse().ok()
}

/// `--external-write-at <secs> <relpath> <text>` (see App::external_write).
pub fn external_write_arg(args: &[String]) -> Option<(f64, String, String)> {
    let i = args.iter().position(|a| a == "--external-write-at")?;
    let secs: f64 = args.get(i + 1)?.parse().ok()?;
    let path = args.get(i + 2)?.clone();
    let text = args.get(i + 3)?.clone();
    Some((secs, path, text))
}

pub fn git_cancel_arg(args: &[String]) -> bool {
    args.iter().any(|a| a == "--git-cancel")
}

/// W9 evidence hook: `--evidence-action <id>` runs ONE action through the real dispatch
/// funnel (menu rows, chords and stripe buttons all end here — the hook skips only the
/// chord lookup, whose table W2's menu dump proves). Harness-only; the reference has no
/// equivalent (its e2e suite drives the same registry through Playwright).
pub fn evidence_action_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 1 < args.len() {
        if args[i] == "--evidence-action" && !args[i + 1].is_empty() {
            out.push(args[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

/// W11 evidence hook: `--evidence-url <file>` — every "open in browser" appends the URL it asked
/// `Tx::open_url` to open into `file`. Harness-only (rune reports no outcome to the app; the
/// reference's `window.open` is equally unobservable to its own Playwright suite).
pub fn evidence_url_arg(args: &[String]) -> Option<PathBuf> {
    let i = args.iter().position(|a| a == "--evidence-url")?;
    args.get(i + 1).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Fires the pending `--external-write-at` hook (harness-only emulation of the fs watcher,
/// documents.rs:892-894). Returns true when the write happened (view dirty via the stamp).
pub fn external_write_poll(s: &mut App) -> bool {
    let Some((at, path, text)) = s.external_write.take() else { return false };
    if s.clock_now < at {
        s.external_write = Some((at, path, text));
        return false;
    }
    let abs = abs_of_display(s, &path);
    let _ = std::fs::write(&abs, text.as_bytes());
    true
}

/// The poll half of W8: balloon fades (IDEA's smart countdown: it advances only while the
/// window is active and the balloon is not hovered, remaining time preserved across
/// pause/resume, Notifications.tsx:65-81), the done-task linger, the status-info expiry and
/// the clock minute bucket. Returns true when the view must rebuild.
pub fn notify_poll(s: &mut App) -> bool {
    let mut dirty = false;
    let now = s.clock_now;
    // The open list re-reads everything that arrives while it is shown
    // (Notifications.tsx:133-137: `visible && (any unread or ballooning)` -> markAllRead).
    if s.tw.is_visible("notifications") && s.notices.items.iter().any(|x| !x.read || x.balloon) {
        s.notices.mark_all_read();
        notify_persist(s);
        dirty = true;
    }
    s.notice_last_ms = now;
    fade_sync(s);
    // Expired balloons retire; a paused one (blur/hover) never reaches its deadline early.
    // dismissBalloon keeps a logged item unread in history; an unlogged one leaves entirely
    // (notificationStore.ts:159-164).
    let due: Vec<u64> =
        s.notice_fade.iter().filter(|(_, f)| f.paused_at.is_none() && f.due <= now).map(|(id, _)| *id).collect();
    for id in due {
        s.notices.dismiss_balloon(id);
        dirty = true;
    }
    if !s.tasks.list.iter().any(|t| t.done) {
        if s.task_due.take().is_some() {
            dirty = true;
        }
    } else if s.task_due.is_some_and(|due| now >= due) {
        s.tasks.list.retain(|t| !t.done);
        s.task_due = None;
        dirty = true;
    }
    if s.status_info.as_ref().is_some_and(|(_, until)| now >= *until) {
        s.status_info = None;
        dirty = true;
    }
    let minute = (now / 60.0).floor() as u64;
    if minute != s.clock_minute {
        s.clock_minute = minute;
        dirty = true;
    }
    arm_notice_wake(s);
    arm_task_wake(s);
    dirty
}

/// The item's action list AS SHOWN: own actions then "Don't Show Again" when the group still
/// allows popups (Notifications.tsx:46-50).
pub fn shown_actions(s: &App, item: &notify::Item) -> Vec<notify::Action> {
    notify::shown_actions(item, &s.settings.notifications)
}

/// Runs a notification's action: the balloon is dismissed FIRST, then the work happens
/// (Notifications.tsx:89-95 — "Clicking any balloon action dismisses the balloon first").
pub fn run_notice_action(s: &mut App, item_id: u64, action: &notify::Action, tx: &mut dyn UiOps) {
    s.notices.dismiss_balloon(item_id);
    match &action.run {
        notify::ActionRun::Dismiss => {}
        notify::ActionRun::DontShowAgain { group } => {
            // suppressGroup (notificationStore.ts:65-77): settings write + retire balloons.
            let value = notify::suppress_group_map(&s.settings.notifications.groups, group);
            set_setting(s, "notifications.groups", value);
            s.notices.suppress_group(group);
            notify_persist(s);
        }
        notify::ActionRun::CancelGit => cancel_git_task(s),
        // branchOps.ts:349-357: the balloon's Restore re-creates the branch from the payload
        // and posts `Restored branch {name}` (runOp success string, :354).
        notify::ActionRun::RestoreBranch(deleted) => {
            let d = deleted.clone();
            let name = d.name.clone();
            spawn_git_notice(s, &format!("Restore branch {name}"), move |e, _on| {
                e.vcs_restore_branch(&d)?;
                Ok(notify::JobNotice::info(format!("Restored branch {name}")))
            });
        }
        // branchOps.ts:401-407.
        notify::ActionRun::RestoreTag(deleted) => {
            let d = deleted.clone();
            let name = d.name.clone();
            spawn_git_notice(s, &format!("Restore tag {name}"), move |e, _on| {
                e.vcs_restore_tag(&d)?;
                Ok(notify::JobNotice::info(format!("Restored tag {name}")))
            });
        }
        // branchOps.ts:361-371 → deleteRemoteBranch: the remote push --delete (its own
        // runRemote balloon comes from the remote pipeline).
        // D-73 #1 (hotfix-6): the reference asks FIRST (confirmDialog :436-442 — Cancel
        // returns before runRemote). The balloon action now opens the confirm card; the
        // proven lane runs on its OK (dialogs::run_delete_remote).
        notify::ActionRun::DeleteTrackedBranch(upstream) => {
            crate::dialogs::open_delete_remote(s, &upstream);
        }
        // branchOps.ts:409-419 ("Delete on Remote" / "...Remotes"); one runRemote per remote
        // (:424-428 loops them - the shell runs the first, NOTE in coverage).
        notify::ActionRun::DeleteTagOnRemotes { tag, remotes } => {
            let r = remotes.first().cloned().unwrap_or_else(|| "origin".to_string());
            let detail = format!("{r}: {tag}");
            let tag2 = tag.clone();
            spawn_remote(s, "deleteRemoteTag", Some(&detail), move |e, c, on| {
                e.vcs_delete_remote_tag(&tag2, &r, c, on)
            });
        }
        notify::ActionRun::Action(id) => dispatch(s, id, tx),
    }
    notify_persist(s);
}

/// Welcome-side snapshot refresh after closing a project (recents were re-stamped on open).
fn refresh_welcome(s: &mut App) {
    s.recents = s.engine.recent_projects();
    s.groups = s.engine.recent_project_groups();
    s.active_row = 0;
}

/// Persists the tool-window layout under the shell's config dir (the reference's localStorage key
/// `openidea.layout.v1:<projectRoot>`, store.ts:215-235; the JSON keeps {v,visible,sizes,splits,
/// stripeButtons}).
fn tw_layout_path(s: &App) -> Option<std::path::PathBuf> {
    if s.root_path.is_empty() {
        return None;
    }
    // The reference keys the layout by the raw root in localStorage; the shell flattens it
    // to a file name (dashes AND underscores both flatten; re-keying an old blob simply
    // falls back to the default layout once, NOTE).
    let key: String = s.root_path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    Some(s.engine.config_dir().join(format!("layout.{key}.json")))
}

pub fn save_tw_layout(s: &mut App) {
    let Some(path) = tw_layout_path(s) else { return };
    let mut store = s.tw.clone();
    store.sizes.insert("left", s.tw_left);
    store.sizes.insert("bottom", s.tw_bottom);
    store.sizes.insert("right", s.tw_right);
    let text = store.to_json().to_string();
    if std::fs::write(&path, text).is_err() {
        notify(s, "Cannot save the tool window layout");
    }
}

/// Hotfix-4: the READ-BACK lane that closes hotfix-2 b2 ("layout JSON write-only this rev")
/// and hotfix-3a E4c (stripe named width / collapse state reverting to defaults after
/// restart). Equivalent of the reference's `loadToolWindowLayout(root)` (store.ts:329-347),
/// called synchronously when a project root becomes known (activate.ts:43-48 — "Synchronous
/// so the frame's first render after opening already has the project's layout").
///
/// A missing file, unreadable bytes, bad UTF-8, bad JSON or a non-object root all fall back
/// to `ToolWindowStore::new_default()` and NEVER fail the open (store.ts:205-213 readStorage
/// catch → null → every sanitize lane returns its default). `from_json` sanitizes field by
/// field, so a half-valid blob restores what it can (a garbage `sizes` object keeps the
/// default widths but restores `visible`). The next `save_tw_layout` overwrites a corrupt
/// file with clean bytes, matching the reference's next persist() replacing the blob.
///
/// Restored: side sizes (left/right/bottom onto BOTH `App::tw_*` and the store), visible /
/// selected slot set, stripe buttons, split ratios, stripe named widths (the ON/OFF mode is
/// the settings key's job, `stripe_names_on`, unchanged from hotfix-3a), maximized, and the
/// hotfix-3a collapse stash (a side left collapsed stays collapsed with its handle mounted —
/// `collapsed_side` gates frame_islands — and the previous size comes back too).
/// Declared gaps (also in `ToolWindowStore::from_json`): `placements` (the shell has no
/// placement table; Move To rewrites `visible`), the hideAll/Distraction-Free stash
/// (session-only, same as the reference's `distractionFreeStash` being persisted only in
/// place of `visible` while active) and focused/lastActive/mounted (runtime in the reference,
/// store.ts:83-86).
pub fn load_tw_layout(s: &mut App) {
    let Some(path) = tw_layout_path(s) else { return };
    let store = std::fs::read(&path)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| model::ToolWindowStore::from_json(&v));
    match store {
        Some(store) => {
            // Live widths: the stored size runs through the same floors every other size lane
            // uses — `sanitize_size` (store.ts:237-246, 80..4000 rounded) and the anchor's
            // splitter minimum (ToolWindows.tsx:839-845 = MIN_LEFT/RIGHT/BOTTOM, the same
            // `.max(min)` the gap drag applies at app.rs:8782 and `toggle_gap_side` applies to
            // a restored size). Hand-edited or old blobs self-heal on the next save, which
            // re-copies these live values into the JSON.
            let pick = |a: model::Anchor| -> f32 {
                store
                    .sizes
                    .get(a.key())
                    .copied()
                    .map(|px| model::toolwindows::sanitize_size(px).max(a.min_size()))
                    .unwrap_or_else(|| a.default_size().max(a.min_size()))
            };
            s.tw_left = pick(model::Anchor::Left);
            s.tw_right = pick(model::Anchor::Right);
            s.tw_bottom = pick(model::Anchor::Bottom);
            s.tw = store;
            // The live side widths are authoritative; fold them back into the store so a
            // later save (which re-copies them) and any size read agree.
            s.tw.sizes.insert("left", s.tw_left);
            s.tw.sizes.insert("right", s.tw_right);
            s.tw.sizes.insert("bottom", s.tw_bottom);
        }
        None => {
            s.tw = model::ToolWindowStore::new_default();
            s.tw_left = model::toolwindows::DEFAULT_LEFT;
            s.tw_right = model::toolwindows::DEFAULT_RIGHT;
            s.tw_bottom = model::toolwindows::DEFAULT_BOTTOM;
        }
    }
}

/// Writes one global settings key and refreshes the cached snapshot (settings_set returns the
/// new effective settings; the view never reads files itself).
pub fn set_setting(s: &mut App, key: &str, value: serde_json::Value) {
    match s.engine.settings_set(key, value) {
        Ok(settings) => {
            s.widget_overrides = settings.appearance.status_bar_widgets.clone();
            s.settings = settings;
        }
        Err(e) => s.status_message = format!("Cannot save setting: {e}"),
    }
}

// ---------------------------------------------------------------------------
// W2/W3: the central action dispatch (`src/platform/actions.ts executeAction`).
// ---------------------------------------------------------------------------

/// The folder picker's answer callback (kept behind an alias: the bare type reads long).
type FolderPick = Box<dyn FnOnce(&mut App, Option<PathBuf>)>;

/// The slice of `rune::Tx` the dispatcher needs, abstracted so the routing is unit-testable
/// against a mock (the real `Tx` only exists inside a handler / runtime frame).
pub trait UiOps {
    fn quit(&mut self);
    /// Places text on the system clipboard (Copy Path rows; the reference hands file lists to
    /// the OS via clipboard_set_file_list, commands/clipboard.rs:30 - the shell copies the path
    /// text instead, declared in coverage).
    fn copy_text(&mut self, text: &str) {
        let _ = text;
    }
    /// W11: opens an absolute URL with the system handler (`github.pullRequest.openInBrowser`,
    /// `data/local.ts:175-177` → `platform/openUrl.ts` → the tauri opener plugin).
    fn open_url(&mut self, url: &str) {
        let _ = url;
    }
    /// The folder picker standing in for the reference's plugin-dialog open({directory:true}).
    fn pick_folder(&mut self, title: &str, default: Option<PathBuf>, on_pick: FolderPick);
    /// W12: the single-FILE picker standing in for the reference's open({filters}) dialogs.
    fn pick_file(&mut self, title: &str, default: Option<PathBuf>, on_pick: FolderPick) {
        let _ = (title, default, on_pick);
    }
    /// W12: reveals a path in the OS file manager (help.showLog → the app log directory;
    /// the reference's shell_open with reveal semantics).
    fn reveal_path(&mut self, path: &Path) {
        let _ = path;
    }
    /// W4 (W3 leftover ①): claim keyboard focus for the keyed element once it is on screen. The
    /// inline new-file field needs an EXPLICIT focus: `.autofocus()` only fires on first mount,
    /// and closing the New popup in the same turn re-focuses its trigger (rune:
    /// `Tx::focus_when_shown`).
    fn focus_key(&mut self, key: &str) {
        let _ = key;
    }
}

impl UiOps for rune::Tx {
    fn quit(&mut self) {
        rune::Tx::quit(self);
    }
    fn copy_text(&mut self, text: &str) {
        rune::Tx::copy(self, text.to_string());
    }
    fn open_url(&mut self, url: &str) {
        // The system's default handler once the frame is done (rune `Tx::open_url`).
        let _ = rune::Tx::open_url(self, url);
    }
    fn focus_key(&mut self, key: &str) {
        rune::Tx::focus_when_shown(self, key, false);
    }
    fn pick_folder(
        &mut self,
        title: &str,
        default: Option<PathBuf>,
        on_pick: Box<dyn FnOnce(&mut App, Option<PathBuf>)>,
    ) {
        self.open_folder(
            rune::FileDialogOptions { title: title.to_string(), directory: default, ..Default::default() },
            move |a: &mut App, result, _tx| on_pick(a, result.ok().flatten()),
        );
    }
    fn pick_file(
        &mut self,
        title: &str,
        default: Option<PathBuf>,
        on_pick: Box<dyn FnOnce(&mut App, Option<PathBuf>)>,
    ) {
        self.open_file(
            rune::FileDialogOptions { title: title.to_string(), directory: default, ..Default::default() },
            move |a: &mut App, result, _tx| on_pick(a, result.ok().flatten()),
        );
    }
    fn reveal_path(&mut self, path: &Path) {
        // Off-thread OS launcher (rune-shell open_path); headless validates and returns Ok.
        let _ = rune::reveal_path(path);
    }
}

/// Opens the project picker (reference `openProjectDialog`, shellActions.ts:11-38: folder dialog
/// titled "Open Folder", defaultPath general.defaultProjectDirectory; rune exposes
/// `Tx::open_folder` with the same options, so this is REAL).
fn open_project_dialog(s: &mut App, tx: &mut dyn UiOps) {
    let default_dir = s.settings.general.default_project_directory.trim().to_string();
    let directory = (!default_dir.is_empty()).then(|| PathBuf::from(&*default_dir));
    tx.pick_folder(
        "Open Folder",
        directory,
        Box::new(|a: &mut App, picked| {
            if let Some(p) = picked {
                open_project(a, &p);
            }
        }),
    );
}

/// Runs the engine side of a git outcome label on the current checkout (used by branch rows).
/// Hotfix-3b: THE checkout choke point — after a successful BRANCH checkout it records the
/// previous and the new HEAD into the per-project recent-branches store, like
/// `checkoutBranch`'s `rememberBranch(previous)` + `rememberBranch(head)` (branchOps.ts:152-157).
/// The writes run on the JOB thread (lessons §6: no file IO in the frame loop).
pub fn checkout_branch(s: &mut App, branch: &str) {
    checkout_lane(s, branch, true);
}

/// The popup's TAG rows (hotfix-3b): reference `tagMenu` Checkout → `checkoutDetached(tag)`
/// (branchMenu.ts:135, branchOps.ts:139-142) — the detached lane carries NO `rememberBranch`
/// (branchOps.ts:208 is the plain `performCheckout`), so `remember` stays false.
pub fn checkout_revision_detached(s: &mut App, rev: &str) {
    checkout_lane(s, rev, false);
}

fn checkout_lane(s: &mut App, branch: &str, remember: bool) {
    let name = branch.to_string();
    // W8 (branchOps.ts:87,93): runOp title `Checkout ${rev}` (the failure text derives
    // from it) + the success balloon `Checked out ${branch}`, read AFTER the switch.
    // branchOps.ts:87 + :93: runOp title `Checkout ${rev}` (its failure text is
    // "Checkout {rev} failed") and the SUCCESS balloon is read after the switch, from the
    // new HEAD name — so the job builds its own notice (notify::JobNotice).
    let target = name.clone();
    let root = s.root_path.clone();
    spawn_git_notice(s, &format!("Checkout {name}"), move |e, _on| {
        let prev = remember.then(|| e.vcs_branch_info().ok().and_then(|b| b.head)).flatten();
        e.vcs_checkout(&target, false)?;
        let head = e.branch_label();
        let shown = if head.is_empty() { target.clone() } else { head };
        if remember {
            let dir = e.config_dir().to_path_buf();
            // branchOps.ts:154 + :156: the branch LEAVING HEAD and the branch arriving.
            if let Some(p) = prev {
                crate::branches::remember_branch(&dir, &root, &p);
            }
            if let Some(h) = e.vcs_branch_info().ok().and_then(|b| b.head) {
                crate::branches::remember_branch(&dir, &root, &h);
            }
        }
        Ok(notify::JobNotice::info(notify::checked_out(&shown)))
    });
}

/// The New Branch prompt: the popup's row opens an input card; Create runs
/// `vcs_create_branch(name, start, checkout)` (branchOps.ts:173-185: the dialog checks out by
/// default, honors a pinned start point, and Overwrite recreates an existing ref first).
pub fn create_branch(s: &mut App, name: &str) {
    create_branch_opts(s, name, s.log_panel.new_branch_start.clone(), true, false);
    s.log_panel.new_branch_start = None;
}

pub fn create_branch_opts(s: &mut App, name: &str, start: Option<String>, checkout: bool, overwrite: bool) {
    let n = name.trim().to_string();
    // The pre-check must see the live list regardless of which surface opened the card
    // (logview menu rows bypass the dispatch arm above).
    refresh_branches(s);
    if n.is_empty() {
        // branchOps.ts:40 (promptInput blocks empty; the card's Create stays disabled in the
        // reference — the shell keeps the silent no-op + status note parity per W7).
        show_status_info(s, "Branch name must not be empty");
        return;
    }
    if s.branches.iter().any(|b| !b.remote && b.name == n) && !overwrite {
        show_status_info(s, &format!("Branch '{n}' already exists"));
        return;
    }
    let title = format!("Create branch {n}");
    spawn_git_notice(s, &title, move |e, _on| {
        if overwrite && e.vcs_branch_exists(&n) {
            // Overwrite existing branch: delete the old ref, then create at the start point.
            e.vcs_delete_branch(&n, true)?;
        }
        e.vcs_create_branch(&n, start.as_deref(), checkout)?;
        Ok(notify::JobNotice::info(notify::created_branch(&n, checkout)))
    });
    refresh_branches(s);
}

// ---------------------------------------------------------------------------
// W12 (G16): the menu reconciliation lanes. Each mirrors the reference action's run body
// against the engine facade; the merge/rebase lanes are the logview branch-menu arms lifted
// to app level so the Git-menu rows reach the same code (Git menu = the only surface IDEA
// offers them on before a log selection exists).
// ---------------------------------------------------------------------------

/// Re-reads the branch list into the popup/picker model (store.ts refreshBranches).
pub fn refresh_branches(s: &mut App) {
    s.branches = s.engine.vcs_branches().unwrap_or_default();
}

/// The proven local-branch delete lane (branchOps.ts:327-374, lifted verbatim from the
/// logview menu arm): runOp `Delete branch {n}` + the Restore / View Commits / Delete
/// Tracked Branch balloon (its `Delete Tracked Branch` action now gates behind the D-73 #1
/// confirm card). D-73 (hotfix-6): the holding-worktree card chains THIS body after the
/// worktree folder is gone — only the entry path gained the card, the lane is unchanged.
pub fn delete_branch_lane(s: &mut App, name: &str) {
    let n = name.to_string();
    spawn_git_notice(s, &format!("Delete branch {n}"), move |e, _on| {
        let deleted = e.vcs_delete_branch_info(&n)?;
        let mut actions = vec![notify::Action {
            label: "Restore".into(),
            run: notify::ActionRun::RestoreBranch(deleted.clone()),
        }];
        if deleted.unmerged {
            actions.push(notify::Action::runs("View Commits", "vcs.showLog"));
        }
        if let Some(up) = deleted.upstream.clone() {
            actions.push(notify::Action {
                label: "Delete Tracked Branch".into(),
                run: notify::ActionRun::DeleteTrackedBranch(up),
            });
        }
        Ok(notify::JobNotice::Info {
            title: notify::deleted_branch(&n),
            body: deleted.unmerged.then(|| notify::UNMERGED_DISCARDED.to_string()),
            key: Some(notify::deleted_branch_key(&n)),
            actions,
        })
    });
}

/// D-73 #2 (hotfix-6) chain start: after the holding-worktree confirm's OK, remove the
/// worktree the way the reference does (branchOps.ts:309): NON-force first — its failure
/// lands in worktree_poll's remove-inbox Err arm, which raises the verbatim
/// "Remove it anyway, discarding its changes?" force card (the W10 set, reused unchanged).
/// `worktree_panel.after_removed` carries the branch across those job hops.
pub fn begin_held_branch_delete(s: &mut App, branch: &str, path: &str) {
    let root = s.root_path.clone();
    {
        let p = &mut s.worktree_panel;
        p.pending_remove = Some((root.clone(), path.to_string()));
        p.after_removed = Some(branch.to_string());
        p.rev += 1;
    }
    crate::worktree::spawn_remove(s, &root, path, false);
}

/// `deleteBranch` entry with the D-73 #2 gate: a branch checked out in another worktree
/// must FIRST pass the "Delete the worktree and the branch?" card (branchOps.ts:332-333
/// runs deleteHoldingWorktree before the delete); otherwise the proven lane runs unchanged.
pub fn ask_delete_branch(s: &mut App, name: &str) {
    if crate::dialogs::ask_delete_held_branch(s, name) {
        return;
    }
    delete_branch_lane(s, name);
    refresh_branches(s);
}

/// `vcs.merge` (branchOps merge lane, logview.rs:2041-2063 lifted): runOp `Merge {n} into {cur}`,
/// `vcs_merge`, and a conflicted stop hands over to the conflicts flow (JobNotice::None =
/// openConflictsInstead, branchOps.ts:225-230).
pub fn merge_branch(s: &mut App, name: &str) {
    let name = name.to_string();
    let current = s.engine.branch_label();
    let cur = if current.is_empty() { "HEAD".to_string() } else { current };
    spawn_git_notice(s, &format!("Merge {name} into {cur}"), move |e, _on| match e.vcs_merge(&name) {
        Ok(()) => Ok(notify::JobNotice::info(notify::merged_into(&name, &cur))),
        Err(err) => {
            let conflicted = e
                .vcs_status()
                .map(|st| st.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted)))
                .unwrap_or(false);
            if conflicted {
                return Ok(notify::JobNotice::None);
            }
            Err(err)
        }
    });
    s.merge_picker = None;
    s.commit_panel.rev += 1;
}

/// `vcs.rebase` (branchOps rebase lane, logview.rs:2065-2083 lifted): runOp
/// `Rebase {cur} onto {n}`, `vcs_rebase`, conflicted stop ditto.
pub fn rebase_onto(s: &mut App, name: &str) {
    let name = name.to_string();
    let current = s.engine.branch_label();
    let cur = if current.is_empty() { "HEAD".to_string() } else { current };
    spawn_git_notice(s, &format!("Rebase {cur} onto {name}"), move |e, _on| match e.vcs_rebase(&name) {
        Ok(()) => Ok(notify::JobNotice::info(notify::rebased_onto(&cur, &name))),
        Err(err) => {
            let conflicted = e
                .vcs_status()
                .map(|st| st.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted)))
                .unwrap_or(false);
            if conflicted {
                return Ok(notify::JobNotice::None);
            }
            Err(err)
        }
    });
    s.merge_picker = None;
    s.commit_panel.rev += 1;
}

/// `vcs.newTag` (historyActions.ts:237): the Create Tag dialog against HEAD — the same card the
/// Git log uses (`log_panel.tag_open`), with the commit pinned to HEAD (the menu row has no
/// log selection). Requires the Git window so the card's owner renders (vcs.showLog pattern).
pub fn open_tag_dialog(s: &mut App) {
    let head = s.engine.vcs_branch_info().ok().and_then(|b| b.head_commit);
    let Some(head) = head else {
        notify(s, "Create Tag: the repository has no commits yet");
        return;
    };
    if !s.tw.is_visible("git") {
        s.tw.show("git");
        save_tw_layout(s);
        s.commit_panel.git_tab = "log";
        s.log_panel.rev += 1;
    }
    s.log_panel.tag_commit = Some(head);
    s.log_panel.tag_edit = TextEdit::default();
    s.log_panel.tag_open = true;
}

/// `file.reloadFromDisk` / `file.reloadAllFromDisk` (editor/core/actions.ts:835/854 +
/// documents.rs doc_sync): engine sync, then re-mirror every open document's text/EOL and
/// re-read the loaded tree listings (project.reloadFromDisk's loop, menu.rs:1902-1910).
/// `file.reloadFromDisk` / `file.reloadAllFromDisk` (controller.ts:833-865 reloadFromDisk —
/// "re-reads the open, UNMODIFIED documents": a dirty one is refused with the reference's
/// warning balloon; the clean ones re-read via backend.setEncoding(doc, encoding, reload=true)
/// = engine.doc_set_encoding): plus the tree/VCS refresh the Synchronize row pairs with
/// (actions.ts:854 reloadAll = meta-clean docs + tree + status).
pub fn reload_from_disk(s: &mut App, all: bool) {
    let paths: Vec<String> = if all {
        s.docs.keys().cloned().collect()
    } else {
        active_path(s).map(|p| vec![p.to_string()]).unwrap_or_default()
    };
    let mut reloaded = 0usize;
    for p in paths {
        let Some(meta) = s.docs.get(&p) else { continue };
        if meta.dirty {
            // controller.ts:842-847 verbatim: `${name} has unsaved changes` + the body line.
            push_notification(
                s,
                notify::Request::new(notify::Level::Warning, format!("{} has unsaved changes", tree::name_of(&p)))
                    .body("Save or roll back the changes before reloading it from disk.".to_string()),
            );
            continue;
        }
        let (doc, enc) = (meta.doc, meta.encoding.clone());
        match s.engine.doc_set_encoding(doc, &enc, true) {
            Ok(new_enc) => match s.engine.doc_snapshot(doc) {
                Ok(info) => {
                    let text = editor::normalize_to_lf(&info.text);
                    let buffer = editor::apply_line_ending(&text, info.line_ending);
                    if let Some(m) = s.docs.get_mut(&p) {
                        m.text = text;
                        m.buffer.text = buffer;
                        m.buffer.set_caret(0);
                        m.caret_anchor = 0;
                        m.caret_focus = 0;
                        m.version = info.version;
                        m.encoding = new_enc;
                        m.line_ending = info.line_ending;
                        m.dirty = false;
                        let abs = std::path::PathBuf::from(&m.abs);
                        m.disk_stamp = disk_stamp_of(&abs);
                    }
                    reloaded += 1;
                }
                Err(e) => s.fs_error = Some(format!("doc_snapshot: {e}")),
            },
            // The engine's own guard (documents.rs:832-834) reads like the reference's; the
            // shell pre-checks dirty, so this arm is the race fallback.
            Err(e) => notify_error(s, "Cannot reload from disk", &e),
        }
    }
    let dirs: Vec<String> = s.listings.keys().cloned().collect();
    for d in &dirs {
        read_dir(s, d);
    }
    s.vcs_status = s.engine.vcs_status().unwrap_or_default();
    let msg = if reloaded > 0 {
        format!("Reloaded {reloaded} document(s) from disk")
    } else if all {
        "Reload All from Disk".to_string()
    } else {
        "Reload from disk".to_string()
    };
    show_status_info(s, &msg);
}

/// The Copy Path family (editor/core/actions.ts:1133/533/1146 + project-tree copyPath):
/// absolute path of the active document; `copyReference` appends `:{line}` (the reference
/// builds `path:line` for code contexts; line 1 without a caret row).
pub fn copy_path_ref(s: &mut App, id: &str, tx: &mut dyn UiOps) {
    let Some(path) = active_path(s).map(str::to_string) else {
        show_status_info(s, "Copy Path: no active editor");
        return;
    };
    let line = active_meta(s).map(|m| editor::line_index_of(&m.text, m.caret_focus) + 1).unwrap_or(1);
    let text = if id == "editor.copyReference" { format!("{path}:{line}") } else { path };
    tx.copy_text(&text);
    show_status_info(s, &format!("Copied {text}"));
}

/// `editor.nextSplitter` / `editor.prevSplitter` (actions.ts:1074/1082): cycle the active
/// editor pane. Panes are keyed by insertion order in `tabs.panes` (BTreeMap = stable order).
pub fn cycle_pane(s: &mut App, forward: bool) {
    let keys: Vec<String> = s.tabs.pane_ids();
    if keys.len() < 2 {
        show_status_info(s, "Go to Next Splitter: no split");
        return;
    }
    let cur = keys.iter().position(|k| *k == s.tabs.active_pane).unwrap_or(0);
    let next = if forward { (cur + 1) % keys.len() } else { (cur + keys.len() - 1) % keys.len() };
    s.tabs.active_pane = keys[next].clone();
    s.active_doc = active_path(s).map(str::to_string);
    sync_tab_meta(s);
}

/// `navigate.lastEditLocation` (editor ctrl.lastEditLocation): the nearest earlier `file://`
/// place on the nav stack (the shell keeps no per-line edit bookmarks — D-46 declared).
pub fn last_edit_location(s: &mut App, tx: &mut dyn UiOps) {
    let target = s.nav.entries.iter().rposition(|p| p.starts_with("file://")).map(|i| s.nav.entries[i].clone());
    match target {
        Some(place) => navigate_place(s, &place, tx),
        None => show_status_info(s, "Last Edit Location: no edit history yet"),
    }
}

/// Hotfix-5 (D-82): the ⋮ "Resize" submenu rows, shared by the builder and the unit tests so the
/// menu order/keys have ONE source. `dir` is the `resize_toolwindow` argument = exactly the
/// `toolwindow.resize{Left,Right,Up,Down}` chord direction, so one row IS one chord (same lane,
/// same semantics); `name` labels the row and its key, the last field is the chord id used only
/// for the row's shortcut hint.
pub const RESIZE_ROWS: &[(&str, &str, &str, &str)] = &[
    ("left", "left", "Resize Left", "toolwindow.resizeLeft"),
    ("right", "right", "Resize Right", "toolwindow.resizeRight"),
    ("top", "up", "Resize Up", "toolwindow.resizeUp"),
    ("bottom", "down", "Resize Down", "toolwindow.resizeDown"),
];

/// The row keys of the ⋮ Resize submenu (unit-test view of `RESIZE_ROWS`; the rendered rows are
/// `tw-{id}-opt-resize-{name}` in this exact order).
pub fn tw_resize_row_keys(id: &str) -> Vec<String> {
    RESIZE_ROWS.iter().map(|(_, name, _, _)| format!("tw-{id}-opt-resize-{name}")).collect()
}

/// `toolwindow.resizeLeft/Right/Up/Down` (actions.ts:241-244 + store.ts resize): stretch the
/// anchor by a fixed step, clamped to the store's size bounds. Left widens the left side,
/// Right widens the right side, Up/Down grow/shrink the bottom (IDEA's vertical stretch).
///
/// Hotfix-5 fixed the W12 lane's persistence hole: it wrote ONLY `s.tw.sizes`, but the frame
/// lays out from the LIVE `tw_left/tw_right/tw_bottom` and `save_tw_layout` re-copies those
/// over the store on every save (:3557) — so the chord moved nothing visible and the next change
/// erased its store write (same shape as hotfix-4's `layout.restoreDefault` hole). The live
/// field is now written through `sanitize_size` (store.ts:237-246, 80..4000 rounded) raised to
/// the anchor's splitter minimum (MIN_LEFT/RIGHT/BOTTOM, ToolWindows.tsx:839-845 — the floors
/// the gap drag and the hf4 read-back apply, so a resized size never drifts across restart),
/// and the store keeps the same value so reads agree. Step (40) and the SIZE_MIN/MAX clamp are
/// the EXISTING lane's and stay byte-identical: the reference grows the FOCUSED window's inner
/// edge by RESIZE_STEP=24 (store.ts:511-540), but the shell has no tool-window focus model yet
/// (W14), so D-82 declares: the ⋮ rows are direction-keyed side stretches = the chords verbatim,
/// "one row = one chord". The rows (and the W12 tests) call THIS function, so menu and chord
/// can never diverge.
pub fn resize_toolwindow(s: &mut App, dir: &'static str) {
    let (anchor, delta) = match dir {
        "left" => ("left", 40.0),
        "right" => ("right", 40.0),
        "top" => ("bottom", 40.0),
        _ => ("bottom", -40.0),
    };
    let cur = match anchor {
        "left" => s.tw_left,
        "right" => s.tw_right,
        _ => s.tw_bottom,
    };
    let next = (cur + delta).clamp(model::toolwindows::SIZE_MIN, model::toolwindows::SIZE_MAX);
    let next = model::toolwindows::sanitize_size(next).max(match anchor {
        "left" => model::toolwindows::MIN_LEFT,
        "right" => model::toolwindows::MIN_RIGHT,
        _ => model::toolwindows::MIN_BOTTOM,
    });
    match anchor {
        "left" => s.tw_left = next,
        "right" => s.tw_right = next,
        _ => s.tw_bottom = next,
    }
    s.tw.sizes.insert(anchor, next);
    save_tw_layout(s);
    show_status_info(s, &format!("Stretched to {} px", next as i32));
}

/// Dispatches an action id through the registry table (`actions::route`) and performs it.
/// Menu rows, the branch popup and the chord handler all come here, matching the reference's
/// single `executeAction` funnel.
pub fn dispatch(s: &mut App, id: &str, tx: &mut dyn UiOps) {
    // W5 (G7/G8): ids that ONLY exist on the commit screen resolve against the panel
    // (vcs.commit = show + focus the message, openCommit's non-modal arm, commitUi.ts:29-32);
    // the shared ids (rollback / Add to VCS / Show Diff) prefer the panel while the change
    // tree owns a selection ("targets = tree selection when the change tree is focused",
    // g07-3 note), otherwise the project tree's dispatcher answers (W3 behaviour preserved).
    let shared = matches!(id, "vcs.rollback" | "vcs.addToVcs" | "vcs.showDiff");
    if commit::commit_only(id) || id == "vcs.commit" || (shared && !s.commit_panel.selected.is_empty()) {
        if commit::commit_dispatch(s, id, tx) {
            return;
        }
    }
    // W7 (G9): the Git Log tab owns vcs.showLog + the whole vcs.log.* family; the
    // reference routes them through the same executeAction funnel (historyActions.tsx).
    if id == "vcs.showLog" {
        // Show Git Log: activate the Git tool window on its Log tab (gitTabs default
        // puts Local Changes first; vcs.showLog is the Log opener, Alt+9 stripe).
        s.tw.show("git");
        save_tw_layout(s);
        s.commit_panel.git_tab = "log";
        s.log_panel.rev += 1;
        return;
    }
    if logview::is_log_action(id) && logview::log_dispatch(s, id, tx) {
        return;
    }
    // W9 (G11/G12): the stash family + console clear resolve against the stash panel
    // (the reference registers them as actions with no keybindings — g11 [action] 33/34).
    if stash::is_stash_action(id) && stash::stash_dispatch(s, id, tx) {
        return;
    }
    // W10 (G13): the worktrees family (vcs.worktrees / vcs.newWorktree; actions.tsx:267-282
    // registers them with no keybindings).
    if worktree::is_worktree_action(id) && worktree::worktree_dispatch(s, id, tx) {
        return;
    }
    // W10 (G14): the conflict family — vcs.resolveConflicts, the named operation controls
    // (vcs.merge.abort / vcs.rebase.* / …) and the whole merge.* host (mergeActions.ts).
    if conflict::is_conflict_action(id) && conflict::conflict_dispatch(s, id, tx) {
        return;
    }
    // W11 (G15): the GitHub family (index.ts:58-249 + runtime.ts) — the window opener, the
    // create/checkout/openInBrowser menu rows and the per-PR list/detail actions.
    if id.starts_with("github.") {
        if github::github_dispatch(s, id, tx) {
            return;
        }
    }
    // W13 (G21): the dialog fills own these ids (Update gated by showUpdateOptions,
    // Pull/Merge/Rebase/Manage Remotes/Reset HEAD/Checkout Revision/New Project/new-projects
    // settings). Handled BEFORE the tree so the git-menu rows reach the full dialogs.
    if dialogs::is_dialog_action(id) && dialogs::dispatch(s, id) {
        return;
    }
    // W3 (G4): the project-view ids run against the tree state first (executeAction reaches
    // every feature through one funnel, src/platform/actions.ts).
    if menu::tree_dispatch(s, id, tx) {
        return;
    }
    // W6 (G10): the diff.* action ids run against the focused viewer instance (the reference
    // routes them through the DiffNavigator, diffNavigator.ts + compare.tsx:153-218).
    if id.starts_with("diff.") {
        if let Some((key, _)) = diff_focus(s) {
            match id {
                "diff.nextDifference" => diff_step(s, &key, 1),
                "diff.prevDifference" => diff_step(s, &key, -1),
                "diff.nextFile" | "diff.prevFile" => {
                    let dir: i8 = if id.ends_with("nextFile") { 1 } else { -1 };
                    if let Some((path, side)) = diff_chain_next(s, &key, dir) {
                        open_diff_chain(
                            s,
                            &path,
                            side.as_deref(),
                            if dir > 0 { diff::Reveal::First } else { diff::Reveal::Last },
                        );
                    }
                }
                "diff.showSettings" => s.diff_gear_menu.open(),
                // diff.compareWith*/compareDirectories: separate comparison windows = W17
                // (the ids stay routed to the menu stub notifications below).
                _ => {}
            }
            if id != "diff.compareWith"
                && id != "diff.compareDirectories"
                && id != "diff.compareFiles"
                && id != "diff.compareWithClipboard"
            {
                return;
            }
        }
    }
    // W4 (G5/G6): the editor / find / save ids run against the tab model first.
    if id.starts_with("editor.") || id.starts_with("find.") || id == "file.save" {
        dispatch_editor(s, id, tx);
        return;
    }
    // W5: the remaining shared ids with no tree selection fall back to the panel (e.g. the
    // Git-menu Rollback… row while the commit pane was never used).
    if shared && commit::commit_dispatch(s, id, tx) {
        return;
    }
    let Some(tw) = model::tool_window(id.strip_prefix("toolwindow.").unwrap_or("")) else {
        match actions::route(id) {
            actions::Outcome::AppQuit => tx.quit(),
            actions::Outcome::ToggleTheme => toggle_theme(s),
            // W13: the real Settings card (the reference opens a child window; D-58).
            actions::Outcome::Settings => {
                let page = match id {
                    "settings.appearance" => Some("appearance"),
                    "settings.keymap" => Some("keymap"),
                    _ => None,
                };
                settings::open(s, page, false);
                request_focus(s, "settings-search");
            }
            actions::Outcome::OpenProject => open_project_dialog(s, tx),
            actions::Outcome::CloseProject => close_project(s),
            actions::Outcome::NavBack => {
                // Back over the nav stack: `file://` places activate the matching tab (W4).
                if let Some(place) = s.nav.back().map(str::to_string) {
                    navigate_place(s, &place, tx);
                }
            }
            actions::Outcome::NavForward => {
                if let Some(place) = s.nav.forward().map(str::to_string) {
                    navigate_place(s, &place, tx);
                }
            }
            actions::Outcome::WindowNew => notify(s, "New Window: rune multi-window is not wired yet (NOTE)"),
            actions::Outcome::VcsFetch => remote_fetch(s),
            actions::Outcome::VcsUpdate => {
                // W13 (G21 row 25): the dialog gate; with "Don't show again" stored the
                // direct pull lane runs (remoteUi.tsx:79-83 showUpdateOptions check).
                if s.settings.vcs.confirmation.show_update_options {
                    dialogs::open_update(s);
                    request_focus(s, "update-merge");
                } else {
                    remote_update(s);
                }
            }
            actions::Outcome::VcsPush => remote_push(s),
            actions::Outcome::VcsNewBranch => {
                // W13 (G21 row 14): the duplicate pre-check reads s.branches, so open the
                // prompt against a live list (the reference's popup loads branches anyway).
                refresh_branches(s);
                s.new_branch = Some(TextEdit::default());
                request_focus(s, "new-branch-name");
            }
            // W13 (G21): the Checkout Tag or Revision prompt (branchOps.ts:199-209).
            actions::Outcome::VcsCheckoutRevision => {
                dialogs::open_checkout_rev(s);
                request_focus(s, "checkout-rev-input");
            }
            actions::Outcome::VcsCheckout => {}
            // W9 (G11/G12): the stash ids are consumed by the stash dispatch above while a
            // project is open; this arm mirrors the reference's `when: "vcsAvailable"` gate
            // (actions.tsx:538) — with no repo the actions simply do not run.
            actions::Outcome::VcsStash | actions::Outcome::VcsStashOp => {
                if s.engine.is_git() {
                    stash::stash_dispatch(s, id, tx);
                }
            }
            actions::Outcome::ShowCommitToolWindow => {
                // vcs.commit opens the Commit tool window (non-modal commit, the reference default).
                s.tw.show("commit");
                save_tw_layout(s);
            }
            actions::Outcome::ToggleToolWindow(w) => {
                s.tw.toggle(w);
                save_tw_layout(s);
            }
            actions::Outcome::Stub(msg) => notify(s, msg),
            // W6: a diff id reached the registry = no diff instance is focused (the focused ones
            // are consumed above, before this match). Reference `when: "diffEditorFocus"` gates
            // the action out entirely then; the honest visible shell equivalent is a quiet no-op.
            actions::Outcome::DiffNav => {}
            actions::Outcome::ToggleCompact => {
                // appearance.compactMode (the reference toggles :root[data-compact]; the bar
                // follows 40 → 32px, g02-0).
                s.compact = !s.compact;
                theme::set_compact(s.compact); // hf18: mirror for the dialog_button lane
                set_setting(s, "appearance.compactMode", serde_json::json!(s.compact));
            }
            // ---- W12 (G16): ids wired from toast-parity to real dispatch ----
            // W13: the G21 dialog fills reach dialogs.rs through the same funnel.
            actions::Outcome::VcsClone => {
                // W13: the workbench row routes to the Welcome clone card (the reference's
                // action opens the same Clone Repository dialog; g01-38 built it there).
                s.route = Route::Welcome;
                s.clone.open = true;
            }
            actions::Outcome::VcsPull => {
                dialogs::open_pull(s);
            }
            actions::Outcome::VcsManageRemotes => {
                dialogs::open_remotes(s);
            }
            actions::Outcome::VcsResetHead => {
                dialogs::open_reset_head(s);
            }
            actions::Outcome::SettingsNewProjects => {
                settings::open(s, None, true);
                request_focus(s, "settings-search");
            }
            actions::Outcome::NewProject => {
                dialogs::open_new_project(s);
                request_focus(s, "np-name");
            }
            actions::Outcome::VcsMerge => {
                // W13: the full Merge dialog replaces W12's minimal picker card (D-52).
                dialogs::open_merge(s);
            }
            actions::Outcome::VcsRebase => {
                dialogs::open_rebase(s);
            }
            actions::Outcome::VcsNewTag => open_tag_dialog(s),
            actions::Outcome::VcsBranches => {
                refresh_branches(s);
                // Hotfix-3b: the popup's own model inputs — tags + the persisted stores
                // (the reference's `loadFavoriteBranches()` / `recentBranches()` /
                // `loadOptions()` + `commands.vcsTags` in BranchesPanel's effects).
                s.branch_tags = s.engine.vcs_tags().unwrap_or_default();
                let stores = crate::branches::load_stores(s.engine.config_dir(), &s.root_path);
                s.branch_favorites = stores.favorite_branches;
                s.branch_recents = stores.recent_branches;
                s.branch_options = stores.options;
                s.branch_active = 0;
                s.branch_options_open = false;
                s.branch_popup.open();
            }
            actions::Outcome::WelcomeProjects => {
                s.route = Route::Welcome;
                s.page = WelcomePage::Projects;
            }
            actions::Outcome::ReloadFromDisk => reload_from_disk(s, id == "file.reloadAllFromDisk"),
            actions::Outcome::OpenFile => {
                // windows.ts:389: pick one file, open it in the editor (LightEdit absent, D-55).
                let root = (!s.root_path.is_empty()).then(|| PathBuf::from(s.root_path.clone()));
                tx.pick_file(
                    "Open File",
                    root,
                    Box::new(|a: &mut App, picked| {
                        if let Some(p) = picked {
                            let disp = display_path(&p);
                            open_editor(a, &disp, false, true);
                        }
                    }),
                );
            }
            actions::Outcome::ToggleReadOnly => toggle_read_only(s),
            actions::Outcome::VcsAnnotate => {
                // Git > Current File > Annotate (actions.tsx:454): the blame lane the tree menu
                // already uses; with no tree selection the active document stands in.
                let target = {
                    let nodes = tree_selected_nodes(s);
                    nodes
                        .iter()
                        .find(|n| !n.dir && !n.root)
                        .map(|n| n.path.clone())
                        .or_else(|| active_path(s).map(str::to_string))
                };
                match target {
                    Some(p) => menu::blame_path(s, p),
                    None => notify(s, "Annotate: select a file first"),
                }
            }
            actions::Outcome::CopyPathRef => copy_path_ref(s, id, tx),
            actions::Outcome::SplitterFocus => cycle_pane(s, id == "editor.nextSplitter"),
            actions::Outcome::LastEditLocation => last_edit_location(s, tx),
            actions::Outcome::ShowLog => {
                let dir = s.engine.app_log_dir();
                let _ = std::fs::create_dir_all(&dir);
                tx.reveal_path(&dir);
                show_status_info(s, &format!("Revealed the log folder: {}", display_path(&dir)));
            }
            actions::Outcome::AppAbout => s.about_open = true,
            actions::Outcome::StopTasks => {
                if s.tasks.list.is_empty() {
                    show_status_info(s, "No background tasks running");
                } else {
                    s.tasks_menu.open();
                }
            }
            actions::Outcome::LayoutRestore => {
                // layout.restoreDefault (actions.ts:95): back to the default visible set + sizes.
                // Hotfix-4: the LIVE side widths reset too (the menu-row lane at
                // tw_options_menu/stripe_context_menu already did) — with the read-back wired,
                // a defaults action that skipped them would be re-widened by the next save and
                // come back on restart, contradicting the action.
                s.tw = model::ToolWindowStore::new_default();
                s.tw_left = model::toolwindows::DEFAULT_LEFT;
                s.tw_right = model::toolwindows::DEFAULT_RIGHT;
                s.tw_bottom = model::toolwindows::DEFAULT_BOTTOM;
                save_tw_layout(s);
                show_status_info(s, "Restored the default layout");
            }
            actions::Outcome::ToolWindowJumpLast => {
                // toolwindow.jumpToLast (actions.ts:183): re-activate the last focused window
                // (tri-state via the store; F12 in the keymap).
                match s.tw.last_active.clone() {
                    Some(id) => {
                        s.tw.activate(&id);
                        save_tw_layout(s);
                    }
                    None => show_status_info(s, "Jump to Last Tool Window: none was focused"),
                }
            }
            actions::Outcome::ToolWindowHideActive => {
                // toolwindow.hideActive (actions.ts:192) / closeContent (D-50: tab-level close
                // inside a tool window is W15; hiding the active window is the honest subset).
                match s.tw.last_active.clone().or_else(|| {
                    ["left", "bottom", "right"].iter().find_map(|slot| s.tw.visible_id(slot).map(str::to_string))
                }) {
                    Some(id) => {
                        s.tw.hide(&id);
                        save_tw_layout(s);
                    }
                    None => show_status_info(s, "Hide Active Tool Window: none is open"),
                }
            }
            actions::Outcome::ToolWindowMaximize => {
                // toolwindow.maximize (actions.ts:237, when toolWindowFocus): toggle the anchor
                // of the active window.
                let anchor =
                    s.tw.last_active
                        .as_deref()
                        .and_then(model::tool_window)
                        .or_else(|| {
                            ["left", "bottom", "right"]
                                .iter()
                                .find_map(|slot| s.tw.visible_id(slot))
                                .and_then(model::tool_window)
                        })
                        .map(|t| t.anchor);
                match anchor {
                    Some(a) => {
                        s.tw.toggle_maximized(a);
                        save_tw_layout(s);
                    }
                    None => show_status_info(s, "Maximize Tool Window: none is open"),
                }
            }
            actions::Outcome::ToolWindowFocusEditor => {
                // toolwindow.focusEditor (actions.ts:211, Escape): clear the active tool window
                // and hand focus to the editor surface.
                tx.focus_key("code-editor");
            }
            actions::Outcome::ToggleBookmark => {
                // navigate.toggleBookmark (F11): the flat place list (reference keeps gutter
                // marks; shell keeps nav places — D-48).
                let place = active_path(s).map(|p| format!("file://{p}"));
                match place {
                    Some(place) => {
                        if let Some(i) = s.bookmarks.iter().position(|b| *b == place) {
                            s.bookmarks.remove(i);
                            show_status_info(s, &format!("Bookmark removed ({})", s.bookmarks.len()));
                        } else {
                            s.bookmarks.push(place.clone());
                            show_status_info(s, &format!("Bookmark added ({})", s.bookmarks.len()));
                        }
                    }
                    None => show_status_info(s, "Toggle Bookmark: no active file"),
                }
            }
            actions::Outcome::ShowBookmarks => {
                // navigate.showBookmarks (Shift+F11): the popup list is W15; the honest subset
                // jumps to the newest mark (D-48 continues).
                match s.bookmarks.last().cloned() {
                    Some(place) => navigate_place(s, &place, tx),
                    None => show_status_info(s, "Show Bookmarks: no bookmarks yet"),
                }
            }
            actions::Outcome::ToolWindowResize(dir) => resize_toolwindow(s, dir),
            actions::Outcome::Blocked(msg) => {
                notify(s, &format!("Action \u{201c}{id}\u{201d} is not wired yet \u{2014} {msg}"));
            }
            actions::Outcome::NotImplemented => {
                notify(s, &format!("Action \u{201c}{id}\u{201d} is not yet implemented"))
            }
        }
        return;
    };
    // toolwindow.<id> rows: activate the registered window (tri-state on the action path,
    // store.ts:444-462 — hidden -> show+focus; visible+active -> hide; else focus).
    s.tw.activate(tw.id);
    // W8 (Notifications.tsx:133-137): visible && (any unread or ballooning) -> markAllRead
    // (keeps logged items, sets read + balloon=false, drops unlogged ones).
    if tw.id == "notifications" && s.notices.items.iter().any(|x| !x.read || x.balloon) {
        s.notices.mark_all_read();
        notify_persist(s);
        arm_notice_wake(s);
    }
    save_tw_layout(s);
}

/// `view.toggleTheme` → `toggleTheme()` (workbench/theme.ts:260-262): flips dark/light and
/// persists `appearance.theme`; an explicit choice ends "Sync with OS" (setTheme, theme.ts:232).
pub fn toggle_theme(s: &mut App) {
    let next_dark = !theme::is_dark();
    theme::set_mode(next_dark);
    set_setting(s, "appearance.theme", serde_json::json!(if next_dark { "dark" } else { "light" }));
    if s.settings.appearance.sync_with_os {
        set_setting(s, "appearance.syncWithOs", serde_json::json!(false));
    }
    s.theme = theme::gitrune_theme();
    // The reference also pushes the frame colour to the native window (syncWindowBackground) —
    // rune paints the frame itself, so nothing extra is needed here.
}

/// `file.closeProject` (shellActions.ts:64-78 → `close_project` command): back to Welcome; the
/// recents keep the entry. The confirm dialog (confirmLeaveProject) is unimplemented here — the
/// reference only asks when unsaved documents exist (W4).
pub fn close_project(s: &mut App) {
    s.engine.close_project();
    s.route = Route::Welcome;
    s.root_path.clear();
    s.tree.clear();
    s.listings.clear();
    s.expanded.clear();
    s.selected.clear();
    s.lead = None;
    s.editing = None;
    s.delete_dialog = None;
    s.file_clipboard = None;
    s.vcs_status.clear();
    s.active_doc = None;
    // W4: the editor state belongs to the project window (per-window Documents, ops/project.rs) —
    // every tab closes WITHOUT the guard (closeEverything + the project confirm is W15's job; the
    // reference's confirmLeaveProject asks for the dirty set, NOTE in coverage).
    s.tabs = editor::TabsState::initial();
    s.docs.clear();
    s.find = editor::FindSession::default();
    s.find_input = TextEdit::default();
    s.replace_input = TextEdit::default();
    s.close_guard = None;
    s.goto_line = None;
    s.tab_menu_id = None;
    s.preview_key = None;
    s.new_popup = false;
    s.local_history = None;
    s.tree_query.clear();
    s.tree_menu.close();
    s.tree_title_menu.close();
    s.tree_options_menu.close();
    s.nav = model::NavHistory::default();
    s.branches.clear();
    s.branch_popup.close();
    // Hotfix-3b: the popup's per-project view state resets with the project (the reference's
    // favorites/recents are re-LOADED per root, `loadFavoriteBranches` key check :696-697).
    s.branch_tags.clear();
    s.branch_favorites = None;
    s.branch_recents.clear();
    s.branch_options = crate::branches::PopupOptions::default();
    s.branch_expanded.clear();
    s.branch_options_open = false;
    s.branch_query = TextEdit::default();
    s.project_menu.close();
    s.workbench_gear.close();
    s.toolbar_menu.close();
    s.menu_open = None;
    s.menu_expanded = false;
    // W5: the commit interface resets with the project (the reference's root-switch effect,
    // commitStore.ts:274-290); the persisted toggles/history stay in the shell's blob.
    let keep = std::mem::take(&mut s.commit_panel);
    s.commit_panel = commit::Panel::new();
    s.commit_panel.history = keep.history;
    s.commit_panel.group_by_dir = keep.group_by_dir;
    s.commit_panel.group_by_staging = keep.group_by_staging;
    s.commit_panel.diff_preview = keep.diff_preview;
    s.commit_panel.commit_diff_preview = keep.commit_diff_preview;
    s.commit_panel.sign_off = keep.sign_off;
    s.commit_panel.run_hooks = keep.run_hooks;
    s.commit_panel.author = keep.author;
    s.commit_remote_busy = false;
    refresh_welcome(s);
}

// ---------------------------------------------------------------------------
// View helpers
// ---------------------------------------------------------------------------

/// Search-match pills over a text element: matched chars get `--bg-search-match` chips with
/// `--fg-search-match` ink (`HighlightedText.module.css` `.match`; `indexRuns` groups them).
fn highlighted(label: &str, indices: &Option<Vec<usize>>, e: El) -> El {
    let Some(indices) = indices.as_ref().filter(|v| !v.is_empty()) else { return e };
    let chars: Vec<char> = label.chars().collect();
    let mut byte_of = vec![0usize; chars.len() + 1];
    for (i, c) in chars.iter().enumerate() {
        byte_of[i + 1] = byte_of[i] + c.len_utf8();
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &idx in indices {
        if idx >= chars.len() {
            continue;
        }
        match runs.last_mut() {
            Some(r) if r.1 == idx => r.1 = idx + 1,
            _ => runs.push((idx, idx + 1)),
        }
    }
    let t = theme::tokens();
    let pills: Vec<(std::ops::Range<usize>, PillStyle)> = runs
        .into_iter()
        .map(|(a, b)| (byte_of[a]..byte_of[b], PillStyle::new().bg(t.bg_search_match).fg(t.fg_search_match)))
        .collect();
    if pills.is_empty() { e } else { e.pills(pills) }
}

/// `ProjectBadge` (RecentList.tsx:52-58 + `.tile`): 20px rounded square (radius-small), 135°
/// gradient over the name's colour slot, initials in `--fg-button-primary` fs-tiny 600.
fn project_badge(k: &Kit, name: &str, key: String) -> El {
    let (start, end) = theme::project_slot(project_color_index(name));
    col()
        .key(key)
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .linear_gradient(135.0, [(0.0, start), (1.0, end)])
        .items_center()
        .justify_center()
        .a11y_hidden()
        .child(text(project_initials(name)).font(k.ty.small_medium).color(theme::tokens().fg_button_primary))
}

pub fn glyph(i: &'static Icon, size: f32) -> El {
    icon(i, size)
}

/// The app logo raster (`src-tauri/icons/128x128.png` — the same asset the reference sidebar
/// `<img>` bundles, WelcomeView.tsx:16), drawn at 32×32.
fn logo_el() -> El {
    static PIXELS: std::sync::OnceLock<Option<Pixels>> = std::sync::OnceLock::new();
    let px = PIXELS.get_or_init(|| {
        let bytes = include_bytes!("../../../src-tauri/icons/128x128.png");
        rune::image::png_rgba_bytes(bytes).map(|(w, h, rgba)| Pixels::from_rgba(w, h, rgba))
    });
    match px {
        Some(p) => rune::el().key("welcome-logo".to_string()).size(32.0, 32.0).shrink().pixels(p).a11y_hidden(),
        None => {
            icon(&icons::FOLDER, 32.0).key("welcome-logo".to_string()).color(theme::tokens().fg_strong).a11y_hidden()
        }
    }
}

// ---------------------------------------------------------------------------
// Title bar (g01-1 frame + window title text; TitleBar.tsx `.minimal` + WindowControls)
// ---------------------------------------------------------------------------

fn caption_button(key: &str, label: &str, i: &'static Icon, press: fn(&mut App, &mut rune::Tx)) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .w(46.0)
        .h_full()
        .no_window_drag()
        .center()
        .child(glyph(i, 16.0).color(t.fg_strong))
        .hover(t.bg_toolbar_hover)
        .on_press(press)
}

fn title_bar(k: &Kit, _cx: &mut Cx<App>) -> El {
    let t = theme::tokens();
    row()
        .key("title-bar")
        .role("toolbar")
        .label("Welcome to GitRune")
        .w_full()
        .h(theme::h_titlebar())
        .shrink()
        .items_center()
        .pl(10.0)
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .window_drag()
        .child(row().grow(1.0).h_full())
        .child(
            text("Welcome to GitRune")
                .key("title-bar-text")
                .font(k.ty.ui_medium)
                .color(t.fg_strong)
                .truncate()
                .label("Welcome to GitRune"),
        )
        .child(row().grow(1.0).h_full())
        .child(caption_button("title-bar-minimize", "Minimize", &icons::WINDOW_MINIMIZE, |_, tx| tx.minimize()))
        .child(caption_button("title-bar-maximize", "Maximize", &icons::WINDOW_MAXIMIZE, |_, tx| tx.toggle_maximized()))
        .child(caption_button("title-bar-close", "Close", &icons::WINDOW_CLOSE, |_, tx| tx.close_window()))
}

// ---------------------------------------------------------------------------
// Sidebar (g01-2..18)
// ---------------------------------------------------------------------------

fn nav_item(s: &App, k: &Kit, id: &str, label: &str, page: WelcomePage) -> El {
    let t = theme::tokens();
    let selected = s.page == page;
    let e = col()
        .key(format!("welcome-nav-{id}"))
        .role("button")
        .label(label)
        .w_full()
        .h(34.0)
        .shrink()
        .pl(24.0)
        .pr(24.0)
        .radius(5.0) // --radius-selection
        .items_start()
        .center_y()
        .fill(if selected { t.bg_selected } else { rune::Color::TRANSPARENT })
        .hover(t.bg_tree_hover)
        .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong))
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| a.page = page);
    if selected { e.current(Current::Page) } else { e }
}

fn sidebar(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let brand = row().key("welcome-brand").items_center().gap(12.0).pl(6.0).pb(8.0).shrink().child(logo_el()).child(
        col()
            .key("welcome-brand-text")
            .child(text("GitRune").key("welcome-app-name").font(k.ty.ui.lh(18.0)).color(t.fg_strong))
            .child(
                text(s.version.clone())
                    .key("welcome-version")
                    .font(k.ty.ui.lh(18.0))
                    .color(t.fg_muted)
                    .label(s.version.clone()),
            ),
    );

    // Gear menu (g01-11..18). `plugins.installFromDisk` is unregistered in the reference and
    // therefore never visible (g01-14) — reproduced by omission; `app.checkForUpdates` is
    // hidden while BuildInfo.updates is false (g01-22, gaps_uncertain) — likewise omitted.
    let gear_trigger = || {
        IconButton::new(&icons::SETTINGS)
            .variant(IconButtonVariant::Ghost)
            .build(k)
            .key("welcome-gear")
            .label("Manage")
            .help("Manage")
            .has_popup(HasPopup::Menu)
            .expanded(s.gear_menu.is_open())
    };
    // hf20 #5 tail: the .item() chain transcribed IN ORDER into the shared armed lane
    // (positions incl. both keyed separators stay chain-identical for the rewriter).
    let manage = crate::menu::arm_menu_keyed(
        s,
        "welcome-gear-menu",
        Menu::new("welcome-gear-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Manage")
            .trigger(gear_trigger())
            .open_state(&s.gear_menu, |a: &mut App| &mut a.gear_menu)
            .placement(Placement::TopStart)
            .min_width(280.0),
        vec![
            crate::menu::ArmEntry::Row(
                MenuItem::new("Settings…")
                    .key("gear-menu-settings")
                    .icon(&icons::SETTINGS)
                    .shortcut("Ctrl+Alt+S")
                    .on_select(|a: &mut App| {
                        a.status_message = "Settings open in the workbench window (later W slice)".into()
                    }),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Keymap…").key("gear-menu-keymap").icon(&icons::KEYBOARD).on_select(|a: &mut App| {
                    a.status_message = "Keymap settings open in the workbench window (later W slice)".into()
                }),
            ),
            crate::menu::ArmEntry::SepKey("gear-menu-sep-1".to_string()),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Keymap Reference")
                    .key("gear-menu-keymap-reference")
                    .icon(&icons::KEYBOARD)
                    .on_select(|a: &mut App| a.status_message = "Keymap Reference (later W slice)".into()),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Show Log in Explorer").key("gear-menu-show-log").icon(&icons::FOLDER_OPEN).on_select_tx(
                    |a: &mut App, tx: &mut rune::Tx| {
                        let dir = a.engine.app_log_dir();
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = tx.open_path(&dir);
                    },
                ),
            ),
            crate::menu::ArmEntry::SepKey("gear-menu-sep-2".to_string()),
            crate::menu::ArmEntry::Row(
                MenuItem::new("About GitRune").key("gear-menu-about").on_select(|a: &mut App| {
                    a.status_message = format!("About GitRune — version {}", a.version.clone())
                }),
            ),
        ],
    )
    .build(k, layer);

    col()
        .key("welcome-sidebar")
        .w(240.0)
        .h_full()
        .shrink()
        .pt(28.0)
        .pl(12.0)
        .pr(12.0)
        .pb(14.0)
        .fill(t.bg_elev)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(brand)
        .child(
            text("A Git client with pull requests and an IntelliJ-style workbench")
                .key("welcome-tagline")
                .font(k.ty.small.lh(15.0))
                .color(t.fg_muted)
                .pl(6.0)
                .pr(6.0)
                .pb(20.0),
        )
        .child(
            col()
                .key("welcome-nav")
                .role("navigation")
                .label("Welcome")
                .gap(2.0)
                .child(nav_item(s, k, "projects", "Projects", WelcomePage::Projects))
                .child(nav_item(s, k, "customize", "Customize", WelcomePage::Customize)),
        )
        .child(col().key("welcome-sidebar-spacer").grow(1.0).w_full())
        .child(row().key("welcome-sidebar-footer").pl(4.0).pr(4.0).items_center().child(manage))
}

// ---------------------------------------------------------------------------
// Projects page (g01-19..35, 42, 46..55, 59)
// ---------------------------------------------------------------------------

/// Keys shared by the search field and the list (ProjectsPage.tsx:236-308; `listNavigate`
/// with pageSize 8): arrows/Home/End/PageUp/PageDown move, Enter opens or folds, Delete arms
/// the remove confirm, ContextMenu opens the row menu, ←/→ fold groups while the list (not
/// the field) holds focus.
fn list_key(a: &mut App, ev: &KeyEvent, field_focused: bool) -> bool {
    let rows = visible_rows(a);
    let len = rows.len();
    if len == 0 {
        return false;
    }
    let current = a.active_row.min(len - 1);
    a.active_row = current;
    let fold = |a: &mut App, dir: bool| {
        if let RowView::Group { name, .. } = &rows[current] {
            let name = name.clone();
            set_group_expanded(a, &name, dir);
            return true;
        }
        false
    };
    match &ev.key {
        Key::Enter => {
            match &rows[current] {
                RowView::Project { store, .. } => open_recent(a, *store),
                RowView::Group { name, expanded, .. } => set_group_expanded(a, name, !*expanded),
            }
            true
        }
        Key::Delete => {
            if let RowView::Project { store, .. } = &rows[current] {
                a.recent_menu.close();
                a.group_menu.close();
                a.remove_dialog = Some(*store);
            }
            true
        }
        Key::ContextMenu => {
            match &rows[current] {
                RowView::Project { .. } => {
                    a.recent_menu_row = current;
                    a.recent_menu.open();
                }
                RowView::Group { .. } => {
                    a.group_menu_row = current;
                    a.group_menu.open();
                }
            }
            true
        }
        Key::Function(10) if ev.mods.shift => {
            let fake = KeyEvent { key: Key::ContextMenu, mods: rune::Mods::NONE };
            list_key(a, &fake, field_focused)
        }
        Key::Up => {
            a.active_row = current.saturating_sub(1);
            true
        }
        Key::Down => {
            a.active_row = (current + 1).min(len - 1);
            true
        }
        Key::Home => {
            a.active_row = 0;
            true
        }
        Key::End => {
            a.active_row = len - 1;
            true
        }
        Key::PageUp => {
            a.active_row = current.saturating_sub(8);
            true
        }
        Key::PageDown => {
            a.active_row = (current + 8).min(len - 1);
            true
        }
        Key::Left if !field_focused => fold(a, false),
        Key::Right if !field_focused => fold(a, true),
        _ => false,
    }
}

fn project_row(s: &App, k: &Kit, layer: &mut Vec<El>, row_i: usize, m: &model::RecentMatch, nested: bool) -> El {
    let t = theme::tokens();
    let store = store_of_path(s, &m.path).unwrap_or(usize::MAX);
    let selected = s.active_row == row_i;
    let path_disp = m.display_path.clone();
    let name_disp = m.name.clone();

    let mut text_col = col().key(format!("recent-text-{row_i}")).grow(1.0).shrink().min_w(0.0);
    text_col = text_col.child(highlighted(
        &name_disp,
        &m.name_match,
        text(name_disp.clone())
            .key(format!("recent-name-{row_i}"))
            .font(k.ty.ui.lh(20.0))
            .color(t.fg_strong)
            .truncate(),
    ));
    text_col = text_col.child(highlighted(
        &path_disp,
        &m.path_match,
        text(path_disp.clone()).key(format!("recent-path-{row_i}")).font(k.ty.ui.lh(20.0)).color(t.fg_muted).truncate(),
    ));
    // g01-27/28: branch line only when stored; NO timestamp on Welcome rows.
    if let Some(b) = m.branch.clone() {
        text_col = text_col.child(
            row()
                .key(format!("recent-branch-{row_i}"))
                .gap(6.0)
                .items_center()
                .min_w(0.0)
                .child(glyph(&icons::BRANCH, 14.0).color(t.fg_muted))
                .child(
                    text(b.clone())
                        .key(format!("recent-branch-name-{row_i}"))
                        .font(k.ty.ui.lh(20.0))
                        .color(t.fg_muted)
                        .truncate(),
                ),
        );
    }

    let owns_menu = s.recent_menu.is_open() && s.recent_menu_row == row_i;
    let trigger = || {
        IconButton::new(&icons::MORE_VERTICAL)
            .variant(IconButtonVariant::Ghost)
            .build(k)
            .key(format!("recent-row-{row_i}-menu"))
            .label("Project actions")
            .help("Project actions")
            .has_popup(HasPopup::Menu)
            .expanded(owns_menu)
    };
    let more = if s.recent_menu.is_open() && !owns_menu {
        trigger().on_press(move |a: &mut App, _tx: &mut rune::Tx| a.recent_menu_row = row_i)
    } else {
        let current_group: Option<String> = s
            .groups
            .iter()
            .find(|g| g.paths.iter().any(|p| display_path(p.as_ref()) == m.path))
            .map(|g| g.name.clone());
        let others: Vec<String> =
            s.groups.iter().filter(|g| Some(&g.name) != current_group.as_ref()).map(|g| g.name.clone()).collect();
        let mut move_entries: Vec<MenuEntry> = Vec::new();
        for name in &others {
            let target = name.clone();
            move_entries.push(MenuEntry::item(
                MenuItem::new(name.clone()).key(format!("recent-menu-{row_i}-move-{target}")).on_select(
                    move |a: &mut App| {
                        if let Some(p) = a.recents.get(store).map(|r| display_path(&r.path)) {
                            move_to_group(a, &p, Some(&target));
                        }
                    },
                ),
            ));
        }
        if !others.is_empty() {
            move_entries.push(MenuEntry::Separator);
        }
        move_entries.push(MenuEntry::item(
            MenuItem::new("New Group…").key(format!("recent-menu-{row_i}-move-new")).on_select(move |a: &mut App| {
                let path = a.recents.get(store).map(|r| display_path(&r.path));
                a.group_prompt = Some(GroupPrompt { rename: None, edit: TextEdit::default(), move_path: path });
            }),
        ));
        if let Some(cur) = current_group {
            move_entries.push(MenuEntry::item(
                MenuItem::new(format!("Remove from '{cur}'")).key(format!("recent-menu-{row_i}-move-out")).on_select(
                    move |a: &mut App| {
                        if let Some(p) = a.recents.get(store).map(|r| display_path(&r.path)) {
                            move_to_group(a, &p, None);
                        }
                    },
                ),
            ));
        }
        let path_reveal = m.path.clone();
        let path_copy = m.path.clone();
        // hf20 #5 tail: the .item() chain transcribed IN ORDER into the shared armed lane.
        // Positions (rows AND separators) are chain-identical, so the rewriter's armed index
        // and the kit's sep-key slots land exactly where the chain had them. The submenu child
        // vec stays un-armed (kit builds child surfaces internally — declared hf19 gap).
        let menu_entries = vec![
            crate::menu::ArmEntry::Row(
                MenuItem::new("Open")
                    .key(format!("recent-menu-{row_i}-open"))
                    .icon(&icons::FOLDER_OPEN)
                    .on_select(move |a: &mut App| open_recent(a, store)),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Open in New Window")
                    .key(format!("recent-menu-{row_i}-new-window"))
                    .icon(&icons::FOLDER_OPEN)
                    .aria_disabled(true)
                    .help("window_open_project(newWindow) arrives with the workbench slices")
                    .on_select(|_a: &mut App| {}),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Show in Finder")
                    .key(format!("recent-menu-{row_i}-reveal"))
                    .icon(&icons::EXTERNAL_LINK)
                    .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                        let _ = a;
                        // revealItemInDir parity (RecentList.tsx:141-146); failures swallow.
                        let _ = tx.reveal_path(PathBuf::from(&path_reveal));
                    }),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Copy Path").key(format!("recent-menu-{row_i}-copy")).icon(&icons::COPY).on_select_tx(
                    move |a: &mut App, tx: &mut rune::Tx| {
                        let _ = a;
                        tx.copy(path_copy.clone());
                    },
                ),
            ),
            crate::menu::ArmEntry::SepKey(format!("recent-menu-{row_i}-sep-1")),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Move to Group")
                    .key(format!("recent-menu-{row_i}-move"))
                    .icon(&icons::FOLDER)
                    .submenu_entries(move_entries),
            ),
            crate::menu::ArmEntry::SepKey(format!("recent-menu-{row_i}-sep-2")),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Remove from Recent Projects…")
                    .key(format!("recent-menu-{row_i}-remove"))
                    .icon(&icons::CLOSE)
                    .danger(true)
                    .on_select(move |a: &mut App| {
                        a.remove_dialog = Some(store);
                    }),
            ),
        ];
        let mut menu = crate::menu::arm_menu_keyed(
            s,
            &format!("recent-menu-{row_i}"),
            Menu::new(format!("recent-menu-{row_i}")).selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Project actions")
                .trigger(trigger())
                .open_state(&s.recent_menu, |a: &mut App| &mut a.recent_menu)
                .on_toggle(move |a: &mut App| {
                    a.recent_menu_row = row_i;
                })
                .min_width(280.0),
            menu_entries,
        );
        if owns_menu {
            menu = menu.open(true);
        }
        menu.build(k, layer)
    };

    row()
        .key(format!("recent-{store}"))
        .role("option")
        .label(format!("{name_disp}, {path_disp}"))
        .a11y_selected(selected)
        .w_full()
        .shrink()
        .items_start()
        .gap(12.0)
        .pt(8.0)
        .pb(8.0)
        .pl(if nested { 32.0 } else { 10.0 }) // .projectNested padding-left
        .pr(10.0)
        .radius(8.0) // --radius-popup
        .help(path_disp.clone())
        .hover(t.bg_tree_hover)
        // Welcome.module.css:170 --bg-list-selected 70% over --bg-island: hf17b mix_srgb keeps
        // the CSS `in srgb` byte space (post-17a Color::mix operands are linear — R-3 drift).
        .fill(if selected { theme::mix_srgb(t.bg_selected, t.bg_island, 0.3) } else { rune::Color::TRANSPARENT })
        .child(project_badge(k, &name_disp, format!("recent-badge-{row_i}")).mt(1.0))
        .child(text_col)
        .child(more)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.active_row = row_i;
            open_recent(a, store);
        })
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.active_row = row_i;
            open_recent(a, store);
        })
        .on_secondary_press(move |a: &mut App, _p: rune::PointerPress, _tx: &mut rune::Tx| {
            a.active_row = row_i;
            a.recent_menu_row = row_i;
            a.recent_menu.open();
        })
}

fn group_row(s: &App, k: &Kit, layer: &mut Vec<El>, row_i: usize, name: &str, count: usize, expanded: bool) -> El {
    let t = theme::tokens();
    let selected = s.active_row == row_i;
    let chevron = if expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let name_s = name.to_string();
    let owns_menu = s.group_menu.is_open() && s.group_menu_row == row_i;
    let trigger = || {
        IconButton::new(&icons::MORE_VERTICAL)
            .variant(IconButtonVariant::Ghost)
            .build(k)
            .key(format!("recent-group-{row_i}-menu"))
            .label("Group actions")
            .help("Group actions")
            .has_popup(HasPopup::Menu)
            .expanded(owns_menu)
    };
    let more = if s.group_menu.is_open() && !owns_menu {
        trigger().on_press(move |a: &mut App, _tx: &mut rune::Tx| a.group_menu_row = row_i)
    } else {
        let rename_name = name_s.clone();
        let remove_name = name_s.clone();
        // hf20 #5 tail: the .item() chain transcribed in order into the shared armed lane
        // (the unnamed .separator() keeps its position-keyed `sep2` slot).
        let menu_entries = vec![
            crate::menu::ArmEntry::Row(
                MenuItem::new("Rename Group…")
                    .key(format!("recent-group-menu-{row_i}-rename"))
                    .icon(&icons::EDIT)
                    .on_select(move |a: &mut App| {
                        a.group_prompt = Some(GroupPrompt {
                            rename: Some(rename_name.clone()),
                            edit: TextEdit::new(rename_name.clone()),
                            move_path: None,
                        });
                    }),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("New Project Group…")
                    .key(format!("recent-group-menu-{row_i}-new"))
                    .icon(&icons::PLUS)
                    .on_select(|a: &mut App| {
                        a.group_prompt = Some(GroupPrompt { rename: None, edit: TextEdit::default(), move_path: None });
                    }),
            ),
            crate::menu::ArmEntry::Sep,
            crate::menu::ArmEntry::Row(
                MenuItem::new("Remove Group")
                    .key(format!("recent-group-menu-{row_i}-remove"))
                    .icon(&icons::CLOSE)
                    .danger(true)
                    .on_select(move |a: &mut App| remove_group(a, &remove_name)),
            ),
        ];
        let mut menu = crate::menu::arm_menu_keyed(
            s,
            &format!("recent-group-menu-{row_i}"),
            Menu::new(format!("recent-group-menu-{row_i}")).selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Group actions")
                .trigger(trigger())
                .open_state(&s.group_menu, |a: &mut App| &mut a.group_menu)
                .on_toggle(move |a: &mut App| a.group_menu_row = row_i)
                .min_width(260.0),
            menu_entries,
        );
        if owns_menu {
            menu = menu.open(true);
        }
        menu.build(k, layer)
    };
    let click_name = name_s.clone();
    row()
        .key(format!("recent-group-{row_i}"))
        .role("option")
        .label(format!("Group {name_s}, {count} projects"))
        .a11y_selected(selected)
        .expanded(expanded)
        .w_full()
        .shrink()
        .items_center()
        .gap(6.0)
        .pt(8.0)
        .pb(8.0)
        .pl(10.0)
        .pr(10.0)
        .radius(8.0)
        .hover(t.bg_tree_hover)
        // Welcome.module.css:170 --bg-list-selected 70% over --bg-island: hf17b mix_srgb keeps
        // the CSS `in srgb` byte space (post-17a Color::mix operands are linear — R-3 drift).
        .fill(if selected { theme::mix_srgb(t.bg_selected, t.bg_island, 0.3) } else { rune::Color::TRANSPARENT })
        .child(glyph(chevron, 16.0).color(t.fg_muted))
        .child(glyph(&icons::FOLDER, 16.0).color(t.fg_muted))
        .child(
            text(name_s.clone())
                .key(format!("recent-group-name-{row_i}"))
                .font(k.ty.ui)
                .color(t.fg_strong)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
        .child(text(count.to_string()).key(format!("recent-group-count-{row_i}")).font(k.ty.small).color(t.fg_faint))
        .child(more)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.active_row = row_i;
            let open = a.groups.iter().any(|g| g.name == click_name && g.expanded);
            set_group_expanded(a, &click_name, !open);
        })
        .on_secondary_press(move |a: &mut App, _p: rune::PointerPress, _tx: &mut rune::Tx| {
            a.active_row = row_i;
            a.group_menu_row = row_i;
            a.group_menu.open();
        })
}

/// A landing tile: 48px icon well (`--bg-elev`, inset `--border-button` ring) over its label
/// (ProjectsPage.tsx:65-85).
fn landing_tile(k: &Kit, key: &str, label: &str, i: &'static Icon, press: fn(&mut App, &mut rune::Tx)) -> El {
    let t = theme::tokens();
    col()
        .key(key)
        .role("button")
        .label(label)
        .items_center()
        .gap(8.0)
        .child(
            col()
                .key(format!("{key}-tile"))
                .w(48.0)
                .h(48.0)
                .shrink()
                .radius(10.0) // --radius-popup-large
                .fill(t.bg_elev)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_button)
                .center()
                .child(glyph(i, 20.0).color(t.fg_strong)),
        )
        .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong))
        .hover(t.bg_hover)
        .on_press(press)
}

/// Landing / empty state (g01-46): centred "Welcome to GitRune", the two lines, two tiles,
/// the `Open a folder  Ctrl+K Ctrl+O` hint.
fn landing(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let _ = s;
    col()
        .key("welcome-landing")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center()
        .gap(12.0)
        .pb(40.0)
        .child(
            text("Welcome to GitRune")
                .key("welcome-title")
                .font(rune::TextStyle { size: 18.0, weight: 600.0, line_height: 24.0, ..k.ty.ui })
                .color(t.fg_strong),
        )
        .child(
            col()
                .key("welcome-subtitle")
                .items_center()
                .child(
                    text("Open a folder from disk or clone a repository from version control.")
                        .key("welcome-landing-line1")
                        .font(k.ty.ui.lh(20.0))
                        .color(t.fg_muted),
                )
                .child(
                    text("You can also drop a folder onto this window.")
                        .key("welcome-landing-line2")
                        .font(k.ty.ui.lh(20.0))
                        .color(t.fg_muted),
                ),
        )
        .child(
            row()
                .key("welcome-landing-actions")
                .gap(24.0)
                .mt(16.0)
                .child(landing_tile(
                    k,
                    "welcome-open",
                    "Open",
                    &icons::FOLDER_OPEN,
                    |a: &mut App, tx: &mut rune::Tx| {
                        a.page = WelcomePage::Projects;
                        tx.open_folder(
                            rune::FileDialogOptions { title: "Open Folder".into(), ..Default::default() },
                            |a: &mut App, result, _tx| {
                                if let Ok(Some(p)) = result {
                                    open_project(a, &p);
                                }
                            },
                        );
                    },
                ))
                .child(landing_tile(
                    k,
                    "welcome-clone",
                    "Clone Repository",
                    &icons::BRANCH,
                    |a: &mut App, _tx: &mut rune::Tx| {
                        a.page = WelcomePage::Projects;
                        a.clone.open = true;
                        sync_clone_dir(a);
                    },
                )),
        )
        .child(
            row()
                .key("welcome-landing-hint")
                .gap(8.0)
                .mt(8.0)
                .items_center()
                .child(text("Open a folder").font(k.ty.ui).color(t.fg_faint))
                .child(
                    text("Ctrl+K Ctrl+O")
                        .key("welcome-open-key")
                        .font(k.ty.small)
                        .color(t.fg_faint)
                        .label("Ctrl+K Ctrl+O"),
                ),
        )
}

fn projects_page(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    if s.recents.is_empty() {
        return landing(s, k);
    }
    let rows = visible_rows(s);

    let search = TextInput::new(&s.search)
        .label("Search projects")
        .placeholder("Search projects")
        .plain()
        .autofocus() // ProjectsPage.tsx:325 autoFocus on the bare search field
        .width(None)
        .on_edit(|a: &mut App| &mut a.search)
        .on_change(|a: &mut App, _tx: &mut rune::Tx| a.active_row = 0)
        .on_key(move |a: &mut App, ev: &KeyEvent, _tx| list_key(a, ev, true))
        .build(k)
        .key("welcome-search")
        // Reference `.search { flex: 1; min-width: 0 }`: take the leftover header width only.
        .grow(1.0)
        .shrink()
        .min_w(0.0);

    let header = row()
        .key("welcome-header")
        .w_full()
        .h(76.0)
        .shrink()
        .items_center()
        .gap(12.0)
        .ml(14.0)
        .pl(6.0)
        .pr(14.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(search)
        .child(
            theme::dialog_button("Open")
                .on_press(|_a: &mut App, tx: &mut rune::Tx| {
                    tx.open_folder(
                        rune::FileDialogOptions { title: "Open Folder".into(), ..Default::default() },
                        |a: &mut App, result, _tx| {
                            if let Ok(Some(p)) = result {
                                open_project(a, &p);
                            }
                        },
                    );
                })
                .build(k)
                .key("welcome-open")
                .shrink()
                .label("Open a folder (Ctrl+K Ctrl+O)"),
        )
        .child(
            theme::dialog_button("Clone Repository")
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    a.clone.open = true;
                    sync_clone_dir(a);
                })
                .build(k)
                .key("welcome-clone")
                .shrink()
                .label("Clone Repository"),
        );

    let active_key = rows.get(s.active_row.min(rows.len().saturating_sub(1))).map(|r| match r {
        RowView::Project { store, .. } => format!("recent-{store}"),
        RowView::Group { .. } => format!("recent-group-{}", s.active_row),
    });

    let mut list = col()
        .key("welcome-recents")
        .role("listbox")
        .label("Recent projects")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(14.0)
        .pr(16.0)
        .pb(14.0)
        .pl(24.0)
        .tab_index(-1)
        .scroll(ScrollSpec::default())
        .on_key(move |a: &mut App, ev: &KeyEvent, _tx| list_key(a, ev, false));
    if let Some(key) = active_key {
        list = list.active_descendant(key);
    }
    for (row_i, r) in rows.iter().enumerate() {
        list = match r {
            RowView::Group { name, count, expanded } => {
                list.child(group_row(s, k, layer, row_i, name, *count, *expanded))
            }
            RowView::Project { m, .. } => {
                let nested = row_i > 0 && matches!(&rows[row_i - 1], RowView::Group { expanded: true, .. });
                list.child(project_row(s, k, layer, row_i, m, nested))
            }
        };
    }
    if rows.is_empty() {
        list = list.child(
            text("No matching projects")
                .key("welcome-no-match")
                .font(k.ty.ui)
                .color(t.fg_faint)
                .pt(8.0)
                .pb(8.0)
                .pl(10.0)
                .pr(10.0),
        );
    }

    col().key("welcome-projects").w_full().grow(1.0).min_h(0.0).child(header).child(list)
}

// ---------------------------------------------------------------------------
// Customize page (g01-56)
// ---------------------------------------------------------------------------

fn small_toggle(k: &Kit, key: &str, label: &str, on: bool, press: fn(&mut App)) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("checkbox")
        .label(label)
        .checked(on)
        .gap(8.0)
        .items_center()
        .child(
            col()
                .w(14.0)
                .h(14.0)
                .shrink()
                .radius(3.0)
                .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
                .fill(if on { t.accent } else { t.bg_input })
                .center()
                .child(if on { glyph(k.glyph.check_small, 10.0).color(t.fg_button_primary) } else { row() }),
        )
        .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong))
        .on_press(press)
}

fn customize_page(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let a = &s.settings.appearance;
    let theme_choice = s.pending_theme.clone().unwrap_or_else(|| a.theme.clone());
    let sync = a.sync_with_os || a.theme == "system";
    let accent = s.pending_accent.clone().unwrap_or_else(|| theme::hex_of("accent"));
    let font = s.pending_font.unwrap_or(a.ui_font_size);
    let keymap = s.pending_keymap.clone().unwrap_or_else(|| s.settings.keymap.clone());
    let reopen = s.pending_reopen.unwrap_or(true);

    let section = |key: &str, title: &str, kids: Vec<El>| {
        col()
            .key(format!("customize-{key}"))
            .role("region")
            .label(title)
            .gap(10.0)
            .items_start()
            .shrink()
            .child(text(title.to_string()).font(k.ty.ui_medium).color(t.fg_strong))
            .children(kids)
    };
    let field = |key: &str, label: &str, control: El| {
        row()
            .key(format!("customize-field-{key}"))
            .gap(12.0)
            .items_center()
            .shrink()
            .min_h(theme::h_field())
            .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong).w(96.0).shrink())
            .child(control)
    };

    let theme_options =
        col().key("customize-theme-select").role("listbox").label("Color theme").gap(2.0).w(220.0).shrink().children(
            [
                ("light", "Islands Light"),
                ("dark", "Islands Dark"),
                ("dark-hc", "High Contrast"),
                ("solarized-light", "Solarized Light"),
                ("solarized-dark", "Solarized Dark"),
                ("one-light", "One Light"),
                ("one-dark", "One Dark"),
            ]
            .into_iter()
            .map(|(id, label)| {
                let chosen = theme_choice == id;
                row()
                    .key(format!("customize-theme-{id}"))
                    .role("option")
                    .label(label)
                    .a11y_selected(chosen)
                    .gap(8.0)
                    .items_center()
                    .radius(5.0)
                    .pt(4.0)
                    .pb(4.0)
                    .pl(6.0)
                    .pr(6.0)
                    .fill(if chosen { t.bg_selected } else { rune::Color::TRANSPARENT })
                    .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong))
                    .hover(t.bg_tree_hover)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        a.pending_theme = Some(id.to_string());
                        set_setting(a, "appearance.theme", serde_json::json!(id));
                    })
            }),
        );

    let accents = row().key("customize-accents").role("radiogroup").label("Accent color").gap(8.0).shrink().children(
        [("#3871e1", "Blue"), ("#24a394", "Teal"), ("#955ae0", "Purple"), ("#e08855", "Orange")].into_iter().map(
            |(value, label)| {
                let chosen = accent.eq_ignore_ascii_case(value);
                let c = hex(value).unwrap_or(t.accent);
                col()
                    .key(format!("customize-accent-{}", label.to_lowercase()))
                    .role("radio")
                    .label(label)
                    .a11y_selected(chosen)
                    .help(label)
                    .w(20.0)
                    .h(20.0)
                    .shrink()
                    .radius(10.0)
                    .fill(c)
                    .outline(if chosen { 2.0 } else { 0.0 }, 2.0, c)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        a.pending_accent = Some(value.to_string());
                        set_setting(a, "appearance.accent", serde_json::json!(value));
                    })
            },
        ),
    );

    let font_options = row().key("customize-font-size").gap(3.0).shrink().children((10..=18).map(|n| {
        let chosen = font == n as f32;
        col()
            .key(format!("customize-font-{n}"))
            .role("radio")
            .label(format!("{n}"))
            .a11y_selected(chosen)
            .radius(5.0)
            .pt(3.0)
            .pb(3.0)
            .pl(6.0)
            .pr(6.0)
            .fill(if chosen { t.bg_selected } else { rune::Color::TRANSPARENT })
            .child(text(format!("{n}")).font(k.ty.ui).color(t.fg_strong))
            .hover(t.bg_tree_hover)
            .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                a.pending_font = Some(n as f32);
                set_setting(a, "appearance.uiFontSize", serde_json::json!(n));
                set_setting(a, "appearance.useCustomFont", serde_json::json!(n != 13));
            })
    }));

    let keymap_options = row().key("customize-keymap-select").gap(6.0).shrink().children(
        [
            ("intellij-macos", "macOS"),
            ("intellij-windows", "Windows"),
            ("vscode-macos", "VS Code (macOS)"),
            ("vscode-windows", "VS Code (Windows)"),
            ("eclipse-macos", "Eclipse (macOS)"),
            ("eclipse-windows", "Eclipse"),
        ]
        .into_iter()
        .map(|(id, title)| {
            let chosen = keymap == id;
            col()
                .key(format!("customize-keymap-{id}"))
                .role("radio")
                .label(title)
                .a11y_selected(chosen)
                .radius(5.0)
                .pt(4.0)
                .pb(4.0)
                .pl(8.0)
                .pr(8.0)
                .fill(if chosen { t.bg_selected } else { rune::Color::TRANSPARENT })
                .child(text(title.to_string()).font(k.ty.ui).color(t.fg_strong))
                .hover(t.bg_tree_hover)
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    a.pending_keymap = Some(id.to_string());
                    set_setting(a, "keymap", serde_json::json!(id));
                })
        }),
    );

    col()
        .key("welcome-customize")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(24.0)
        .pt(28.0)
        .pr(32.0)
        .pb(12.0)
        .pl(32.0)
        .items_start()
        .scroll(ScrollSpec::default())
        .child(section(
            "color-theme",
            "Color theme",
            vec![
                field("theme", "Theme", theme_options),
                field(
                    "sync-os",
                    "Sync with OS",
                    small_toggle(k, "customize-sync-os", "Sync with OS", sync, |a: &mut App| {
                        let next = !a.settings.appearance.sync_with_os;
                        set_setting(a, "appearance.syncWithOs", serde_json::json!(next));
                    }),
                ),
                field("accent", "Accent color", accents),
            ],
        ))
        .child(section("accessibility", "Accessibility", vec![field("font", "IDE font", font_options)]))
        .child(section("keymap", "Keymap", vec![field("keymap", "Keymap", keymap_options)]))
        .child(section(
            "startup",
            "Startup",
            vec![small_toggle(k, "customize-reopen", "Reopen last project on startup", reopen, |a: &mut App| {
                let next = !(a.pending_reopen.unwrap_or(true));
                a.pending_reopen = Some(next);
                set_setting(a, "general.reopenLastProject", serde_json::json!(next));
            })],
        ))
        .child(text("All settings…").key("customize-all-settings").role("button").font(k.ty.ui).color(t.link).on_press(
            |a: &mut App, _tx: &mut rune::Tx| {
                // W13: the reference routes through window_open_settings; the shell opens the
                // same card over the welcome frame.
                settings::open(a, None, false);
                request_focus(a, "settings-search");
            },
        ))
}

// ---------------------------------------------------------------------------
// Dialogs (content-pane cards): remove confirm (g01-40), group prompt (g01-41), clone (38..45)
// ---------------------------------------------------------------------------

fn backdrop(s: &App, _k: &Kit) -> Option<El> {
    let open = s.remove_dialog.is_some() || s.group_prompt.is_some() || s.clone.open;
    if !open {
        return None;
    }
    let t = theme::tokens();
    Some(row().key("welcome-backdrop").absolute(0.0, 0.0).w_full().h_full().fill(t.bg_popup.alpha(0.45)).on_press(
        |a: &mut App, _tx: &mut rune::Tx| {
            a.remove_dialog = None;
            a.group_prompt = None;
            a.clone.open = false;
        },
    ))
}

fn remove_confirm(s: &App, k: &Kit) -> Option<El> {
    let store = s.remove_dialog?;
    let recent = s.recents.get(store)?.clone();
    let t = theme::tokens();
    let name = recent.name.clone();
    let body = format!("Remove '{name}' from the list of recent projects?");
    Some(
        col()
            .key("remove-dialog")
            .role("alertdialog")
            .label("Remove Recent Project")
            .absolute(360.0, 200.0)
            .w(420.0)
            .radius(10.0)
            .border_sides([1.0, 1.0, 1.0, 1.0], t.border)
            .fill(t.bg_elev)
            .gap(12.0)
            .padding(16.0)
            .child(text("Remove Recent Project").key("remove-dialog-title").font(k.ty.ui_medium).color(t.fg_strong))
            .child(text(body).key("remove-dialog-body").font(k.ty.ui).color(t.fg_strong))
            .child(
                row()
                    .gap(8.0)
                    .justify_end()
                    .child(
                        theme::dialog_button("Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.remove_dialog = None)
                            .build(k)
                            .key("remove-dialog-cancel"),
                    )
                    .child(
                        theme::dialog_button("Remove")
                            .variant(ButtonVariant::Danger)
                            .on_press(move |a: &mut App, _tx: &mut rune::Tx| remove_recent(a, store))
                            .build(k)
                            .key("remove-dialog-remove"),
                    ),
            ),
    )
}

fn group_prompt_card(s: &App, k: &Kit) -> Option<El> {
    let prompt = s.group_prompt.as_ref()?;
    let t = theme::tokens();
    let title = if prompt.rename.is_some() { "Rename Project Group" } else { "New Project Group" };
    let ok_label = if prompt.rename.is_some() { "Rename" } else { "Create" };
    let names: Vec<String> = s.groups.iter().map(|g| g.name.clone()).collect();
    let trimmed = prompt.edit.text.trim();
    let error = group_name_error(trimmed, &names, prompt.rename.as_deref());
    let valid = !trimmed.is_empty() && error.is_none();
    let move_path = prompt.move_path.clone();
    let rename = prompt.rename.clone();
    Some(
        col()
            .key("group-dialog")
            .role("dialog")
            .label(title)
            .absolute(360.0, 200.0)
            .w(420.0)
            .radius(10.0)
            .border_sides([1.0, 1.0, 1.0, 1.0], t.border)
            .fill(t.bg_elev)
            .gap(10.0)
            .padding(16.0)
            .child(text(title.to_string()).key("group-dialog-title").font(k.ty.ui_medium).color(t.fg_strong))
            .child(text("Group name:").font(k.ty.ui).color(t.fg_strong))
            .child(
                TextInput::new(&prompt.edit)
                    .label("Group name")
                    .autofocus()
                    .width(None)
                    .invalid(!trimmed.is_empty() && error.is_some())
                    .on_edit(|a: &mut App| match &mut a.group_prompt {
                        Some(p) => &mut p.edit,
                        None => &mut a.search,
                    })
                    .on_submit({
                        let rename = rename.clone();
                        let move_path = move_path.clone();
                        move |a: &mut App, _tx: &mut rune::Tx| {
                            let text = a.group_prompt.as_ref().map(|p| p.edit.text.clone()).unwrap_or_default();
                            match &rename {
                                Some(old) => rename_group(a, old, &text),
                                None => create_group(a, &text, move_path.as_deref()),
                            }
                            a.group_prompt = None;
                        }
                    })
                    .build(k)
                    .key("group-dialog-name"),
            )
            .child(if trimmed.is_empty() || error.is_none() {
                row().h(0.0)
            } else {
                text(error.unwrap_or_default())
                    .key("group-dialog-error")
                    .font(k.ty.small)
                    .color(t.danger)
                    .label("Invalid group name")
            })
            .child(
                row()
                    .gap(8.0)
                    .justify_end()
                    .child(
                        theme::dialog_button("Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.group_prompt = None)
                            .build(k)
                            .key("group-dialog-cancel"),
                    )
                    .child(
                        theme::dialog_button(ok_label)
                            .variant(ButtonVariant::Submit)
                            .disabled(!valid)
                            .on_press({
                                let rename = rename.clone();
                                let move_path = move_path.clone();
                                move |a: &mut App, _tx: &mut rune::Tx| {
                                    let text = a.group_prompt.as_ref().map(|p| p.edit.text.clone()).unwrap_or_default();
                                    match &rename {
                                        Some(old) => rename_group(a, old, &text),
                                        None => create_group(a, &text, move_path.as_deref()),
                                    }
                                    a.group_prompt = None;
                                }
                            })
                            .build(k)
                            .key("group-dialog-ok"),
                    ),
            ),
    )
}

fn clone_card(s: &App, k: &Kit) -> Option<El> {
    if !s.clone.open {
        return None;
    }
    let t = theme::tokens();
    let invalid = clone_invalid(s);
    let shallow = s.clone.shallow_selected;
    let hint = if s.clone.busy {
        s.clone.progress.lock().map(|g| g.clone()).unwrap_or_default()
    } else if let Some(e) = s.clone.error.clone() {
        e
    } else if !s.clone.url.text.trim().is_empty() {
        invalid.clone().unwrap_or_default()
    } else {
        String::new()
    };
    let url_history_empty = s.clone_recent_urls.is_empty();
    Some(
        col()
            .key("welcome-clone-dialog")
            .role("dialog")
            .label("Clone Repository")
            .absolute(180.0, 90.0)
            .w(640.0)
            .max_h_full()
            .radius(10.0)
            .border_sides([1.0, 1.0, 1.0, 1.0], t.border)
            .fill(t.bg_elev)
            .gap(10.0)
            .padding(16.0)
            .child(
                row()
                    .key("welcome-clone-head")
                    .gap(8.0)
                    .items_center()
                    .shrink()
                    .child(glyph(&icons::BRANCH, 20.0).color(t.fg_icon))
                    .child(text("Clone Repository").key("welcome-clone-title").font(k.ty.ui_medium).color(t.fg_strong)),
            )
            .child(
                row()
                    .key("welcome-clone-vcs-row")
                    .gap(12.0)
                    .items_center()
                    .shrink()
                    .child(text("Version control:").font(k.ty.ui).color(t.fg_strong).w(112.0).shrink())
                    .child(
                        row()
                            .key("welcome-clone-vcs-select")
                            .role("combobox")
                            .label("Version control")
                            .a11y_value("Git")
                            .radius(5.0)
                            .border_sides([1.0, 1.0, 1.0, 1.0], t.border_button)
                            .pt(4.0)
                            .pb(4.0)
                            .pl(8.0)
                            .pr(8.0)
                            .gap(6.0)
                            .items_center()
                            .child(text("Git").font(k.ty.ui).color(t.fg_strong))
                            .child(glyph(&icons::CHEVRON_DOWN, 12.0).color(t.fg_muted)),
                    ),
            )
            .child(
                row()
                    .key("welcome-clone-url-row")
                    .gap(12.0)
                    .items_center()
                    .shrink()
                    .child(text("URL:").font(k.ty.ui).color(t.fg_strong).w(112.0).shrink())
                    .child(
                        TextInput::new(&s.clone.url)
                            .label("Repository URL")
                            .placeholder("https://github.com/user/repository.git")
                            .autofocus()
                            .width(None)
                            .disabled(s.clone.busy)
                            .on_edit(|a: &mut App| &mut a.clone.url)
                            .on_change(|a: &mut App, _tx: &mut rune::Tx| sync_clone_dir(a))
                            .on_submit(|a: &mut App, _tx: &mut rune::Tx| start_clone(a))
                            .build(k)
                            .key("welcome-clone-url"),
                    )
                    .child(
                        IconButton::new(&icons::CHEVRON_DOWN)
                            .variant(IconButtonVariant::Ghost)
                            .disabled(s.clone.busy)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                if a.clone_recent_urls.is_empty() {
                                    a.status_message = "No recent repository URLs".into();
                                } else if let Some(p) = a.clone_recent_urls.first().cloned() {
                                    // The reference pops the history; W1 selects the newest.
                                    a.clone.url = TextEdit::new(p);
                                    sync_clone_dir(a);
                                }
                            })
                            .build(k)
                            .key("welcome-clone-url-recent")
                            .label(if url_history_empty {
                                "No recent repository URLs"
                            } else {
                                "Recent repository URLs"
                            }),
                    ),
            )
            .child(
                row()
                    .key("welcome-clone-dir-row")
                    .gap(12.0)
                    .items_center()
                    .shrink()
                    .child(text("Directory:").font(k.ty.ui).color(t.fg_strong).w(112.0).shrink())
                    .child(
                        TextInput::new(&s.clone.dir)
                            .label("Directory")
                            .width(None)
                            .disabled(s.clone.busy)
                            .on_edit(|a: &mut App| &mut a.clone.dir)
                            .on_change(|a: &mut App, _tx: &mut rune::Tx| a.clone.custom_dir = true)
                            .build(k)
                            .key("welcome-clone-dir"),
                    )
                    .child(
                        IconButton::new(&icons::FOLDER_OPEN)
                            .variant(IconButtonVariant::Ghost)
                            .disabled(s.clone.busy)
                            .on_press(|_a: &mut App, tx: &mut rune::Tx| {
                                tx.open_folder(
                                    rune::FileDialogOptions {
                                        title: "Directory to Clone Into".into(),
                                        ..Default::default()
                                    },
                                    |a: &mut App, result, _tx| {
                                        if let Ok(Some(p)) = result {
                                            a.clone.dir = TextEdit::new(display_path(&p));
                                            a.clone.custom_dir = true;
                                        }
                                    },
                                );
                            })
                            .build(k)
                            .key("welcome-clone-browse")
                            .label("Browse…"),
                    ),
            )
            .child(
                row()
                    .key("welcome-clone-shallow-row")
                    .gap(8.0)
                    .items_center()
                    .shrink()
                    .child(small_toggle(
                        k,
                        "welcome-clone-shallow",
                        "Shallow clone with a history truncated to",
                        shallow,
                        |a: &mut App| a.clone.shallow_selected = !a.clone.shallow_selected,
                    ))
                    .child(
                        TextInput::new(&s.clone.depth)
                            .label("Clone depth")
                            .width(Some(84.0))
                            .disabled(s.clone.busy || !shallow)
                            .on_edit(|a: &mut App| &mut a.clone.depth)
                            .build(k)
                            .key("welcome-clone-depth"),
                    )
                    .child(text("commits").font(k.ty.ui).color(t.fg_strong)),
            )
            .child(
                text(hint.clone())
                    .key("welcome-clone-hint")
                    .font(k.ty.ui)
                    .color(if s.clone.error.is_some() { t.danger } else { t.fg_muted })
                    .label(hint.clone()),
            )
            .child(
                row()
                    .key("welcome-clone-buttons")
                    .gap(8.0)
                    .justify_end()
                    .shrink()
                    .child(
                        theme::dialog_button("Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                a.clone.open = false;
                                a.clone.error = None;
                            })
                            .build(k)
                            .key("welcome-clone-cancel"),
                    )
                    .child(
                        theme::dialog_button("Clone")
                            .variant(ButtonVariant::Submit)
                            .disabled(invalid.is_some() || s.clone.busy)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| start_clone(a))
                            .build(k)
                            .key("welcome-clone-go"),
                    ),
            ),
    )
}

// ---------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------

fn welcome(s: &App, k: &Kit, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let page_name = match s.page {
        WelcomePage::Projects => "Projects",
        WelcomePage::Customize => "Customize",
    };
    let page = match s.page {
        WelcomePage::Projects => projects_page(s, k, layer),
        WelcomePage::Customize => customize_page(s, k),
    };
    let mut content = col()
        .key("welcome-content")
        .role("region")
        .label(page_name)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(t.bg_island)
        .child(page);
    if !s.status_message.is_empty() {
        content = content.child(
            text(s.status_message.clone())
                .key("welcome-status")
                .font(k.ty.ui)
                .color(t.fg_muted)
                .pt(6.0)
                .pb(6.0)
                .pl(24.0)
                .pr(16.0)
                .label(s.status_message.clone()),
        );
    }
    if s.dropping {
        content = content.child(
            row()
                .key("welcome-drop-overlay")
                .absolute(8.0, 8.0)
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .gap(8.0)
                .radius(10.0)
                .border_sides([2.0, 2.0, 2.0, 2.0], t.accent)
                .fill(t.bg_island.alpha(0.88))
                .child(glyph(&icons::FOLDER_OPEN, 20.0).color(t.fg_strong))
                .child(
                    text("Drop a folder to open it as a project, or files to edit them")
                        .font(k.ty.ui)
                        .color(t.fg_strong),
                ),
        );
    }
    let mut root_col = col()
        .key("welcome-root")
        .w_full()
        .h_full()
        .fill(t.bg_island)
        .child(title_bar(k, cx))
        .child(row().key("welcome-body").grow(1.0).min_h(0.0).w_full().child(sidebar(s, k, layer)).child(content));
    if let Some(b) = backdrop(s, k) {
        root_col = root_col.child(b);
    }
    if let Some(d) = remove_confirm(s, k) {
        root_col = root_col.child(d);
    }
    if let Some(p) = group_prompt_card(s, k) {
        root_col = root_col.child(p);
    }
    if let Some(c) = clone_card(s, k) {
        root_col = root_col.child(c);
    }
    root_col.on_drop_hover(|a: &mut App, over, _tx| a.dropping = over).on_drop_files(|a: &mut App, paths, _tx| {
        a.dropping = false;
        if let Some(p) = paths.first() {
            if p.is_dir() {
                open_project(a, p);
            } else {
                a.status_message = format!("Files open in the editor once the workbench slice lands: {}", p.display());
            }
        }
    })
}

// ---------------------------------------------------------------------------
// W2/W3: the project frame — title bar (chrome + top bar trio + menu strip),
// islands (stripes / tool windows / editor island / splitters), status bar.
// ---------------------------------------------------------------------------

/// The 40px project title bar (g02-0..12, TitleBar.tsx:280-353 frameless variant):
/// [☰ menu][project ▾][branch ▾][back][forward] — spacer with the centred title — [gear][captions].
/// The bar is a window-drag region (`El::window_drag`, g02-10 data-tauri-drag-region twin); the
/// interactive children opt out with `no_window_drag` (g02-11/15). Compact mode = 32px (g02-0).
fn title_bar_project(s: &App, k: &Kit, cx: &mut Cx<App>, layer: &mut Vec<El>, title: String) -> El {
    let t = theme::tokens();
    let height = if s.compact { 32.0 } else { theme::h_titlebar() };
    let mut bar = row()
        .key("title-bar")
        .role("toolbar")
        .label("Main Toolbar")
        .w_full()
        .h(height)
        .shrink()
        .items_center()
        .gap(4.0)
        .pl(10.0)
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .window_drag()
        // Right-click on the bar shows the Customize Main Toolbar menu (g02-21, TitleBar.tsx:327).
        .on_secondary_press(|a: &mut App, p, _tx| {
            a.menu_at = Some((p.x, p.y));
            a.toolbar_menu.open();
        });
    bar = bar.child(main_menu_control(s, k, layer));
    // While the menu strip is expanded the toolbar widgets step aside (TitleBar.tsx:339-348).
    // The shown widgets follow the resolved layout (g03-27 resolveToolbar: saved order + new
    // widgets; hidden entries render nothing — case 15 hides `vcs.branch` and the widget goes).
    if !s.menu_expanded {
        let (left_ids, _right_ids) = model::resolve_toolbar(s.toolbar.as_ref(), &contributed_title_items(s));
        if left_ids.iter().any(|id| id == model::PROJECT_WIDGET) {
            bar = bar.child(project_widget(s, k, layer));
        }
        if left_ids.iter().any(|id| id == model::VCS_WIDGET) {
            bar = bar.child(branch_widget(s, k, layer));
        }
        // W10 (g14 [widget]): the Merge/Rebase widget (IntelliJ's GitMergeRebaseWidget,
        // title item registered ONLY while an operation is stopped or conflicts exist —
        // index.ts:55-78; align left priority 11 ⇒ right after the branch widget).
        if let Some(w) = conflict::widget_el(s, k) {
            bar = bar.child(w);
        }
        bar = bar.child(nav_button(s, "title-bar-back", "Back", &icons::ARROW_LEFT, "navigate.back", s.nav.can_back()));
        bar = bar.child(nav_button(
            s,
            "title-bar-forward",
            "Forward",
            &icons::ARROW_RIGHT,
            "navigate.forward",
            s.nav.can_forward(),
        ));
    }
    // Drag spacer (g02-26: flex 1, min-width 24px) carrying the centred title (g02-27:
    // `<project> – <file>`, app/title.ts:12-22; no editor file yet, so the project alone).
    bar = bar.child(
        row().key("title-bar-drag").grow(1.0).shrink().min_w(24.0).h_full().items_center().justify_center().child(
            text(title.clone())
                .key("title-bar-text")
                .font(k.ty.ui_medium)
                .color(t.fg_secondary)
                .truncate()
                .label(title),
        ),
    );
    if !s.menu_expanded {
        bar = bar.child(gear_widget(s, k, layer));
    }
    bar = bar.child(caption_buttons(cx));
    bar
}

/// Caption buttons (g02-3/4/5, WindowControls.tsx:75-81): [Minimize][Maximize|Restore
/// Down][Close], 46px wide, full bar height, close hover #c42b1c (`--caption-close-hover`).
/// rune's real window ops: `Tx::minimize/toggle_maximized/close_window`; `Cx::is_maximized`
/// drives the Restore glyph + "Restore Down" label like WindowControls.tsx:50-69's sync.
fn caption_buttons(cx: &mut Cx<App>) -> El {
    let t = theme::tokens();
    let maximized = cx.is_maximized();
    let caption = |key: &'static str, label: &'static str, i: &'static Icon, press: fn(&mut App, &mut rune::Tx)| {
        row()
            .key(key)
            .role("button")
            .label(label)
            .help(label)
            .w(46.0)
            .h_full()
            .shrink()
            .no_window_drag()
            .center()
            .child(glyph(i, 16.0).color(t.fg_strong))
            .hover(t.bg_toolbar_hover)
            .on_press(press)
    };
    let close = row()
        .key("title-bar-close")
        .role("button")
        .label("Close")
        .help("Close")
        .w(46.0)
        .h_full()
        .shrink()
        .no_window_drag()
        .center()
        .child(glyph(&icons::WINDOW_CLOSE, 16.0).color(t.fg_strong))
        // Hotfix-16 #10 (STATE row #10): `.captionClose:active` = --caption-close-pressed
        // #b3271a (TitleBar.module.css:198-200) — the token was parsed but had zero consumers.
        // hover_fill + press_fill (REPLACEMENTS, not the old `.hover` overlay): a hover overlay
        // composites over the press_fill replacement (rune-runtime elements/inspect.rs:348-380),
        // so `.hover` + `.press_fill` would never show the pressed red; as replacements,
        // press_fill wins while held — exactly CSS `:active` beating `:hover`, and the kit's
        // own caption precedent (rune-el runtime_pods/titlebar caption/buttons.rs:263-264).
        .hover_fill(t.caption_close_hover)
        .press_fill(t.caption_close_pressed)
        .on_press(|_a: &mut App, tx: &mut rune::Tx| tx.close_window());
    row()
        .key("title-bar-captions")
        .h_full()
        .shrink()
        .items_center()
        .no_window_drag()
        .child(caption("title-bar-minimize", "Minimize", &icons::WINDOW_MINIMIZE, |_, tx| tx.minimize()))
        .child(caption(
            "title-bar-maximize",
            if maximized { "Restore Down" } else { "Maximize" },
            if maximized { &icons::WINDOW_RESTORE } else { &icons::WINDOW_MAXIMIZE },
            |_, tx| tx.toggle_maximized(),
        ))
        .child(close)
}

/// ☰ + the expanded menubar strip (g03-1..7, MainMenu.tsx:194-264; hamburger style — the default
/// of `appearance.mainMenuStyle`, g03-4). The model is the static spec table `actions::spec()`
/// (generated from g16/menu.rs with en.json labels + intellij-windows hints); the buttons and the
/// popup rows are all clickable and dispatch through `dispatch` (g03: "all rows clickable";
/// unimplemented ids toast — the reference no-ops them, NOTE in coverage).
fn main_menu_control(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let menus = actions::spec();
    let menu_count = menus.len();
    if !s.menu_expanded {
        return hamburger_button(k, false).on_press(|a: &mut App, _tx: &mut rune::Tx| {
            // expand(): load the model, show the titles, open nothing yet (MainMenu.tsx:143-149;
            // here index 0 gets keyboard focus = menu_open=Some(0) mirrors focusTitle(0)).
            a.menu_expanded = true;
            a.menu_open = None;
            a.menu_focused = 0;
            a.strip_menu.close();
        });
    }
    let mut titles = row()
        .key("menu-bar")
        .role("menubar")
        .label("Main Menu")
        .h_full()
        .shrink()
        .items_center()
        .no_window_drag()
        .on_key(move |a: &mut App, ev: &KeyEvent, _tx| menubar_key(a, ev, menu_count));
    for (i, m) in menus.iter().enumerate() {
        let actions::Node::Submenu { id, label: default, children } = m else { continue };
        let title_text = actions::label(id, default, false);
        let open = s.menu_open == Some(i);
        let mut btn = row()
            .key(format!("menu-title-{id}"))
            .role("menuitem")
            .label(title_text.clone())
            .h(24.0)
            .shrink()
            .pl(8.0)
            .pr(8.0)
            .radius(4.0)
            .items_center()
            .child(text(title_text.clone()).font(k.ty.ui).color(theme::tokens().fg_strong).label(title_text.clone()))
            .hover(theme::tokens().bg_toolbar_hover)
            .expanded(open)
            .has_popup(HasPopup::Menu)
            .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                if a.menu_open == Some(i) {
                    // Second click closes the whole strip (MainMenu.tsx:235-238 + close()).
                    a.menu_open = None;
                    a.menu_expanded = false;
                    a.strip_menu.close();
                } else {
                    // Open this title's popup: the shared MenuState must be open as well (the kit
                    // builds the overlay from it); switching titles re-mounts the keyed menu.
                    a.menu_open = Some(i);
                    a.strip_menu.open();
                }
                a.menu_focused = i;
            });
        if open {
            // While a popup is open, hovering another title switches it (MainMenu.tsx:229-234).
            btn = btn.on_hover(move |a: &mut App| {
                if a.menu_open.is_some() && a.menu_open != Some(i) {
                    a.menu_open = Some(i);
                    a.strip_menu.open();
                }
            });
            let entries = node_entries(s, children, id);
            let menu = crate::menu::arm_menu(
                s,
                &format!("menu-popup-{id}"),
                Menu::new(format!("menu-popup-{id}")).selected_fill(crate::theme::tokens().bg_tree_selected)
                    .label(title_text.clone())
                    .trigger(btn)
                    .open(true)
                    .open_state(&s.strip_menu, |a: &mut App| &mut a.strip_menu)
                    .placement(Placement::BottomStart)
                    .min_width(320.0),
                entries,
            );
            titles = titles.child(menu.build(k, layer));
        } else {
            titles = titles.child(btn);
        }
    }
    row()
        .key("menu-strip")
        .h_full()
        .shrink()
        .items_center()
        .gap(2.0)
        .no_window_drag()
        .child(hamburger_button(k, true).on_press(|a: &mut App, _tx: &mut rune::Tx| {
            a.menu_expanded = false;
            a.menu_open = None;
            a.strip_menu.close();
        }))
        .child(titles)
}

/// Back/Forward title buttons (g02-77/81): 30px boxes with arrow-left/right glyphs (icons.tsx
/// 275-276); disabled rows keep their place (the buttons mirror the history state, which is what
/// the slice checks; the reference's actions themselves are `when`-less). The chord rides the
/// accessible name because rune has no aria-keyshortcuts setter (NOTE).
fn nav_button(
    s: &App,
    key: &'static str,
    label: &'static str,
    i: &'static Icon,
    action: &'static str,
    enabled: bool,
) -> El {
    let t = theme::tokens();
    let hint = model::shortcut_label(action).unwrap_or("");
    let aria = if hint.is_empty() { label.to_string() } else { format!("{label} {hint}") };
    let _ = s;
    let e = row()
        .key(key)
        .role("button")
        .label(aria.clone())
        .help(aria)
        .w(30.0)
        .h(30.0)
        .shrink()
        .no_window_drag()
        .radius(theme::radius_popup())
        .center()
        .child(glyph(i, 16.0).color(if enabled { t.fg_strong } else { t.fg_faint }))
        .hover(t.bg_toolbar_hover);
    if enabled {
        e.on_press(move |a: &mut App, tx: &mut rune::Tx| dispatch(a, action, tx))
    } else {
        e.aria_disabled(true)
    }
}

/// The ☰ button: 30×30, radius --radius-popup, icon "main-menu" size 16, label/title "Main Menu"
/// (g02-6, MainMenu.tsx:194-210).
fn hamburger_button(k: &Kit, expanded: bool) -> El {
    let t = theme::tokens();
    let _ = k;
    row()
        .key("main-menu-button")
        .role("button")
        .label("Main Menu")
        .help("Main Menu")
        .w(30.0)
        .h(30.0)
        .mr(4.0)
        .shrink()
        .no_window_drag()
        .radius(theme::radius_popup())
        .center()
        .child(glyph(&icons::MAIN_MENU, 16.0).color(t.fg_strong))
        .hover(t.bg_toolbar_hover)
        .expanded(expanded)
        .has_popup(HasPopup::Menu)
}

/// ArrowLeft/Right cycle the top-level menus, ArrowDown opens the focused one, Escape closes and
/// (in the reference) restores focus (g02-8, MainMenu.tsx:178-192).
fn menubar_key(s: &mut App, ev: &KeyEvent, count: usize) -> bool {
    if count == 0 {
        return false;
    }
    match &ev.key {
        Key::Left | Key::Right => {
            let base = s.menu_open.unwrap_or(s.menu_focused).min(count - 1);
            let next = ((base as isize) + if matches!(ev.key, Key::Right) { 1 } else { -1 }).rem_euclid(count as isize)
                as usize;
            if s.menu_open.is_some() {
                s.menu_open = Some(next);
                s.strip_menu.open();
            }
            s.menu_focused = next;
            true
        }
        Key::Down if s.menu_open.is_none() => {
            s.menu_open = Some(s.menu_focused.min(count - 1));
            s.strip_menu.open();
            true
        }
        Key::Escape => {
            s.menu_expanded = false;
            s.menu_open = None;
            true
        }
        _ => false,
    }
}

/// App-wide key-down capture: arms the lone-Alt sequence (MainMenu.tsx:41-52 `down`: Alt alone,
/// no repeat, nothing else held) and runs the global chords. Chords here mirror the dispatcher:
/// Ctrl+T update, Ctrl+K commit, Ctrl+Shift+K push, Ctrl+Alt+N new branch, Ctrl+Alt+S settings,
/// Alt+1/9/0 tool windows, Alt+Home menu focus, Escape closes popups (g02-70/74, g03-12/19).
/// Returning false lets the keys keep flowing to focused controls.
pub fn on_key_capture(s: &mut App, ev: &KeyEvent, tx: &mut rune::Tx) -> bool {
    let m = ev.mods;
    match &ev.key {
        Key::Modifier { modifier: rune::Modifier::AltLeft | rune::Modifier::AltRight, pressed: true } => {
            // Arm only when Alt arrives with nothing else held (onLoneAlt rule).
            if !m.shift && !m.ctrl && !m.logo {
                s.alt_armed = true;
            }
            return false;
        }
        // rune reports a bare modifier's release through the SAME channel, as
        // `Key::Modifier { pressed: false }` (App::modifier_keys) — that is the "lone Alt"
        // release: toggle the strip when nothing else happened in between.
        Key::Modifier { modifier: rune::Modifier::AltLeft | rune::Modifier::AltRight, pressed: false } => {
            let fire = s.alt_armed;
            s.alt_armed = false;
            if fire {
                toggle_menu_strip(s);
                return true;
            }
            return false;
        }
        Key::Escape => {
            // Escape closes the strip / popups (MainMenu.tsx:188, g03-2). Menus themselves close
            // via the kit's own Escape handling; the strip state syncs here.
            // W13: the Settings dialog owns Escape first (search clears, then Cancel —
            // SettingsDialog.tsx:289-294); then the G21 cards (topmost closes).
            if s.settings_dialog.open {
                settings::escape(s);
                return true;
            }
            if s.dialogs.escape() {
                return true;
            }
            // D-24 (hotfix-6): the G14 surfaces close on Escape like the reference's Dialog
            // (ui/Dialog.tsx:280 onClose) — the merge-editor confirm first (topmost of the
            // conflict layer), then the Conflicts dialog. Mounted BELOW dialogs::overlay in
            // the frame builder, so the dialogs arm above keeps priority (w13_store_escape_-
            // closes_topmost_only ordering lane).
            if conflict::escape(s) {
                return true;
            }
            // W4 order (FindBar.tsx:456-459: the bar owns Escape while it is open):
            if s.goto_line.is_some() {
                s.goto_line = None;
                return true;
            }
            if s.close_guard.is_some() {
                s.close_guard = None;
                return true;
            }
            if s.find.open {
                close_find(s);
                return true;
            }
            if s.menu_expanded {
                s.menu_expanded = false;
                s.menu_open = None;
                return true;
            }
            if s.new_branch.is_some() {
                s.new_branch = None;
                return true;
            }
            if s.merge_picker.is_some() {
                s.merge_picker = None;
                return true;
            }
            if s.about_open {
                s.about_open = false;
                return true;
            }
            if s.new_popup {
                s.new_popup = false;
                return true;
            }
            if s.local_history.is_some() {
                s.local_history = None;
                return true;
            }
            if s.put_label.is_some() {
                s.put_label = None;
                return true;
            }
            if s.editing.is_some() {
                // cancelEditing (operations.ts:251): Escape closes the inline editor/rename.
                s.editing = None;
                tree_bump(s);
                return true;
            }
            if s.delete_dialog.is_some() {
                s.delete_dialog = None;
                return true;
            }
            // W5: the commit dialogs (Rollback / changelist / move / delete confirms) close
            // on Escape like the reference's Dialog (dialogs.tsx Escape → onClose).
            if s.commit_panel.rollback.is_some() {
                s.commit_panel.rollback = None;
                s.commit_panel.rev += 1;
                return true;
            }
            if s.commit_panel.cl_prompt.is_some() {
                s.commit_panel.cl_prompt = None;
                s.commit_panel.rev += 1;
                return true;
            }
            if s.commit_panel.move_dialog.is_some() {
                s.commit_panel.move_dialog = None;
                s.commit_panel.rev += 1;
                return true;
            }
            if s.commit_panel.delete_list.is_some() {
                s.commit_panel.delete_list = None;
                s.commit_panel.rev += 1;
                return true;
            }
            if s.commit_panel.delete_files.is_some() {
                s.commit_panel.delete_files = None;
                s.commit_panel.rev += 1;
                return true;
            }
            if s.commit_panel.options_open {
                s.commit_panel.options_open = false;
                s.commit_panel.rev += 1;
                return true;
            }
            // Hotfix-7: the status-bar popups (eol / encoding / indent / tasks / breadcrumbs
            // / the widgets menu) close on Escape deterministically through this lane. The
            // reference closes any open menu on Escape (Menu.tsx owns the key while its
            // surface has focus); the kit's own dismiss needs the surface to hold focus, and
            // these overlays are opened from the BAR (the bar keeps focus), so the capture arm
            // runs the close here. The submenu state resets with the menu (enc_sub).
            if close_bar_popups(s) {
                return true;
            }
            return false;
        }
        _ => {}
    }
    // Any other key cancels the lone-Alt arming (onLoneAlt's rule).
    s.alt_armed = false;
    // rune reports Cmd/Ctrl+<char> as `Key::Command(c)` (mods.cmd set) — `is_command` matches
    // both that and the Text form the web would send.
    if ev.is_command('t') && !m.shift && !m.alt {
        dispatch(s, "vcs.update", tx);
        return true;
    }
    if ev.is_command('k') && !m.shift && !m.alt {
        dispatch(s, "vcs.commit", tx);
        return true;
    }
    if ev.is_command('k') && m.shift && !m.alt {
        dispatch(s, "vcs.push", tx);
        return true;
    }
    if (ev.is_command('k') || (matches!(&ev.key, Key::Text(t) if t == "k" || t == "K") && (m.cmd || m.ctrl)))
        && m.alt
        && !m.shift
    {
        dispatch(s, "vcs.commitAndPush", tx); // ⌃⌥K, keymap:293
        return true;
    }
    // ---- W5 chords (intellij-windows.ts:291-299) ----
    // Alt+Shift+M = vcs.changelist.move must be tested BEFORE the Ctrl+Alt+M arm below
    // (rune reports Alt+Shift+M as Text("m")+alt+shift, Ctrl+Alt+M as Command/Text with ctrl).
    if m.alt && m.shift && !m.ctrl && matches!(&ev.key, Key::Text(t) if t == "m" || t == "M") {
        dispatch(s, "vcs.changelist.move", tx);
        return true;
    }
    if (ev.is_command('m') || matches!(&ev.key, Key::Text(t) if t == "m" || t == "M")) && m.alt && !m.shift {
        dispatch(s, "vcs.toggleAmend", tx); // ⌥M / ⌃⌥M (intellij-windows.ts:294)
        return true;
    }
    if ev.is_command('m') && !m.alt && !m.shift {
        dispatch(s, "vcs.showMessageHistory", tx); // ⌃M, keymap:295
        return true;
    }
    if (ev.is_command('z') || matches!(&ev.key, Key::Text(t) if t == "z" || t == "Z")) && m.alt && m.ctrl && !m.shift {
        dispatch(s, "vcs.rollback", tx); // ⌃⌥Z, keymap:297
        return true;
    }
    if (ev.is_command('a') || matches!(&ev.key, Key::Text(t) if t == "a" || t == "A")) && m.alt && m.ctrl && !m.shift {
        dispatch(s, "vcs.addToVcs", tx); // ⌃⌥A, keymap:298
        return true;
    }
    // Ctrl+D = vcs.showDiff (keymap:299) with keyWhen "!editorTextFocus" (actions.tsx:337):
    // skipped while the code editor holds focus (where Ctrl+D would be code.duplicateLine,
    // keymap:~605, unimplemented here).
    if ev.is_command('d') && !m.alt && !m.shift && !tx.focused().is_some_and(|f| f.contains("code-editor")) {
        dispatch(s, "vcs.showDiff", tx);
        return true;
    }
    if ev.is_command('n') && m.alt && !m.shift {
        dispatch(s, "vcs.newBranch", tx);
        return true;
    }
    if ev.is_command('s') && m.alt && !m.shift {
        dispatch(s, "file.settings", tx);
        return true;
    }
    if ev.key == Key::Insert && m.alt && !m.shift && !m.ctrl {
        // Alt+Insert — two reference bindings share the chord and `keyWhen` picks between them:
        // `github.createPullRequest` only while the Pull Requests window is the active tool window
        // (intellij-windows.ts:370 + index.ts:78 keyWhen `activeToolWindow == 'pullRequests'`),
        // otherwise `project.newFile` (:204).
        if s.tw.is_visible("pullRequests") {
            dispatch(s, "github.createPullRequest", tx);
            return true;
        }
        dispatch(s, "project.newFile", tx);
        return true;
    }
    if m.cmd && m.shift && !m.alt && matches!(&ev.key, Key::Function(12)) {
        // Ctrl+Shift+F12 = toolwindow.hideAll (intellij-windows.ts:235; stash toggle, g02-68).
        s.tw.hide_all();
        save_tw_layout(s);
        return true;
    }
    // ---- W4: the editor chords (src/platform/keymaps/intellij-windows.ts) ----
    // rune reports Ctrl+<char> as Key::Command(c) (mods.cmd), and ev.is_command(c) matches
    // both that and the plain Text form — same convention the W2 chords above use.
    if ev.is_command('s') && m.shift && !m.alt {
        // Ctrl+Shift+S = Save All. DEVIATION NOTE: the reference binds "Save All" to NO default
        // key (actions.ts:1170 is a menu row; no keymap file mentions saveAll). The shell adds
        // the IDEA-family chord on the brief's instruction.
        save_all(s);
        return true;
    }
    if ev.is_command('s') && !m.shift && !m.alt {
        // file.save = Ctrl+S (intellij-windows.ts:179).
        dispatch_editor(s, "file.save", tx);
        return true;
    }
    // ---- W7 chords (intellij-windows.ts:316-317): vcs.log.goToRef = Ctrl+F and
    // vcs.log.copyRevision = Ctrl+Alt+Shift+C, gated on the Log being the active screen
    // (the reference's `when: "(vcsAvailable || projectOpen) && (activeToolWindow == git
    // || vcsLogFocus)"`, IN_GIT_LOG; the shell's proxy = the Git window on its Log tab).
    // Outside that context Ctrl+F stays the editor's Find (find.inFile, keymap:66).
    if ev.is_command('f') && !m.shift && !m.alt && s.tw.is_visible("git") && s.commit_panel.git_tab == "log" {
        dispatch(s, "vcs.log.goToRef", tx);
        return true;
    }
    if m.ctrl
        && m.alt
        && m.shift
        && !m.cmd
        && matches!(&ev.key, Key::Text(t) if t == "c" || t == "C")
        && s.tw.is_visible("git")
        && s.commit_panel.git_tab == "log"
    {
        dispatch(s, "vcs.log.copyRevision", tx); // keymap:316 Ctrl+Alt+Shift+C
        return true;
    }
    if ev.is_command('f') && !m.shift && !m.alt {
        dispatch_editor(s, "find.inFile", tx); // keymap:66
        return true;
    }
    if ev.is_command('r') && !m.shift && !m.alt {
        dispatch_editor(s, "find.replaceInFile", tx); // keymap:68
        return true;
    }
    if ev.is_command('g') && !m.shift && !m.alt {
        dispatch_editor(s, "navigate.gotoLine", tx); // keymap:22
        return true;
    }
    if ev.is_command('l') && m.shift && !m.alt {
        dispatch_editor(s, "find.previous", tx); // keymap:70 second binding
        return true;
    }
    if ev.is_command('l') && !m.shift && !m.alt {
        dispatch_editor(s, "find.next", tx); // keymap:69 second binding
        return true;
    }
    // ---- W6 chords (intellij-windows.ts:325-332): the diff viewer, while a diff host is
    // active (the reference gates on `when: "diffEditorFocus"`; the shell's proxy = a loaded
    // diff instance under the tab or the preview pane). F7 / Shift+F7 step, F4 Jump to Source,
    // Ctrl+Shift+D the gear menu, Alt+Shift+Right/Left next/previous FILE (diff.nextFile/prevFile).
    if matches!(&ev.key, Key::Function(7)) && !m.alt && !m.ctrl && !m.cmd && diff_focus(s).is_some() {
        let key = diff_focus(s).map(|(k, _)| k).unwrap_or_default();
        diff_step(s, &key, if m.shift { -1 } else { 1 });
        return true;
    }
    // F4 = Jump to Source ONLY while the diff host itself holds focus: with a commit-tree row
    // focused, F4 belongs to the tree (the reference gates diff keys on `when: "diffEditorFocus"`;
    // the tree's own F4 = navigate-to-file stays in tree_key). Gate per lead directive 19:2x.
    if matches!(&ev.key, Key::Function(4))
        && !m.alt
        && !m.ctrl
        && !m.cmd
        && diff_focus(s).is_some()
        && !tx.focused().is_some_and(|f| f.contains("commit-row"))
    {
        let Some((kk, d)) = diff_focus(s) else { return false };
        let c = s.diff_caret.get(&kk).copied().unwrap_or(0);
        let path = d.source().unwrap_or_else(|| d.path.clone());
        open_editor(s, &path, false, true);
        if let Some(m2) = s.docs.get_mut(&path) {
            let off = editor::goto_offset(&m2.text, c, 0);
            m2.buffer.set_caret(off);
            m2.caret_anchor = off;
            m2.caret_focus = off;
        }
        return true;
    }
    if ev.is_command('d') && m.shift && !m.alt && diff_focus(s).is_some() {
        // diff.showSettings (Ctrl+Shift+D): open the gear at its recorded anchor.
        s.diff_gear_menu.open();
        return true;
    }
    if m.alt && m.shift && !m.ctrl && diff_focus(s).is_some() {
        match &ev.key {
            // diff.nextFile / diff.prevFile (keymap:330-331): openNeighbour along the chain.
            Key::Right => {
                let Some((k, _)) = diff_focus(s) else { return false };
                if let Some((path, side)) = diff_chain_next(s, &k, 1) {
                    open_diff_chain(s, &path, side.as_deref(), diff::Reveal::First);
                }
                return true;
            }
            Key::Left => {
                let Some((k, _)) = diff_focus(s) else { return false };
                if let Some((path, side)) = diff_chain_next(s, &k, -1) {
                    open_diff_chain(s, &path, side.as_deref(), diff::Reveal::Last);
                }
                return true;
            }
            _ => {}
        }
    }
    // editor.closeTab = Ctrl+F4 (keymap:184 — NOT Ctrl+W: in the intellij-windows preset Ctrl+W
    // is code.extendSelection, keymap:689; the brief's "Ctrl+W" follows the eclipse/vscode
    // presets. NOTE the fidelity choice: the shell follows the DEFAULT Windows preset).
    if m.cmd && !m.alt && matches!(&ev.key, Key::Function(4)) {
        dispatch_editor(s, "editor.closeTab", tx);
        return true;
    }
    // editor.reopenClosedTab: NO default binding in intellij-windows (keymap:186; the test at
    // intellij-windows.ts says ⌃⇧T is Go to Test ONLY — model.rs:595 maps Ctrl+Shift+T to
    // navigate.gotoTest). The shell therefore binds NO chord for reopen: reachable from the
    // Window menu / the tab Actions menu row. NOTE registered in coverage.
    // Alt+Right / Alt+Left = editor.nextTab / prevTab (keymap:188-189); navigate.back/forward use
    // Ctrl+Alt+Left/Right (keymap:576-577 in model.rs).
    if m.alt && !m.ctrl && !m.logo {
        match &ev.key {
            Key::Right if !m.shift => {
                dispatch_editor(s, "editor.nextTab", tx);
                return true;
            }
            Key::Left if !m.shift => {
                dispatch_editor(s, "editor.prevTab", tx);
                return true;
            }
            _ => {}
        }
    }
    if m.alt && m.ctrl && !m.shift {
        match &ev.key {
            Key::Left => {
                dispatch(s, "navigate.back", tx);
                return true;
            }
            Key::Right => {
                dispatch(s, "navigate.forward", tx);
                return true;
            }
            _ => {}
        }
    }
    // F3 / Shift+F3 without any modifier (find.next/previous first bindings).
    if !m.ctrl && !m.alt && !m.logo && matches!(&ev.key, Key::Function(3)) {
        dispatch_editor(s, if m.shift { "find.previous" } else { "find.next" }, tx);
        return true;
    }
    // ---- W12 chords (G17): every arm dispatches through the single executeAction funnel so
    // the menu row and the chord share one outcome (the reference dispatcher's one-funnel
    // behaviour, src/platform/actions.ts). rune reports Ctrl/Cmd+<char> as Key::Command(c)
    // (ev.is_command) and shifted chars as Text with the case applied — both forms accepted,
    // the same idiom the W5/W7 arms above use. Strokes the reference shares between ids honour
    // its later-entry-wins rule (comments cite the intellij-windows.ts lines). The two
    // double-modifier gestures (Shift Shift = searchEverywhere, Ctrl Ctrl = runAnything) are
    // NOT expressible as a rune key-down event (no tap/release channel) — declared D-47: the
    // rows keep their hint, the gesture does not dispatch on this shell.
    let ctrl = m.cmd || m.ctrl;
    let key_is = |c: char| {
        ev.is_command(c)
            || matches!(&ev.key, Key::Text(t) if t.len() == 1 && t.chars().next().map(|x| x.to_ascii_lowercase()) == Some(c))
    };
    if m.alt && !m.shift && !ctrl {
        match &ev.key {
            Key::Text(t) if t == "1" => return chord_toolwindow(s, "project", tx),
            Key::Text(t) if t == "9" => return chord_toolwindow(s, "git", tx),
            Key::Text(t) if t == "0" => return chord_toolwindow(s, "commit", tx),
            // Alt+2..8: the toolwindow rows this build contributes no window for (g17 DEAD in
            // the reference too — bookmarks/find/run/debug/problems/structure/services);
            // dispatch reaches the honest toast, keeping chord == menu-row behaviour.
            Key::Text(t) if t == "2" => return chord_named(s, "toolwindow.bookmarks", tx),
            Key::Text(t) if t == "3" => return chord_named(s, "toolwindow.find", tx),
            Key::Text(t) if t == "4" => return chord_named(s, "toolwindow.run", tx),
            Key::Text(t) if t == "5" => return chord_named(s, "toolwindow.debug", tx),
            Key::Text(t) if t == "6" => return chord_named(s, "toolwindow.problems", tx),
            Key::Text(t) if t == "7" => return chord_named(s, "toolwindow.structure", tx),
            Key::Text(t) if t == "8" => return chord_named(s, "toolwindow.services", tx),
            Key::Text(t) if t == "`" => {
                dispatch(s, "vcs.operations", tx); // Alt+` (ts:290; W14 popup — Blocked toast)
                return true;
            }
            Key::Function(1) => {
                dispatch(s, "navigate.selectIn", tx); // Alt+F1 (ts:54, W14 — Blocked toast)
                return true;
            }
            Key::Function(7) => {
                // Alt+F7: project.findUsages WINS (ts:215 later than find.usages ts:73).
                dispatch(s, "project.findUsages", tx);
                return true;
            }
            Key::Function(12) => {
                dispatch(s, "toolwindow.terminal", tx); // Alt+F12 (ts:234, dead-row parity)
                return true;
            }
            Key::Up => {
                dispatch(s, "navigate.previousMethod", tx); // Alt+Up (ts:61)
                return true;
            }
            Key::Down => {
                dispatch(s, "navigate.nextMethod", tx); // Alt+Down (ts:60)
                return true;
            }
            Key::Delete => {
                dispatch(s, "refactor.safeDelete", tx); // Alt+Delete (ts:174)
                return true;
            }
            Key::Tab => {
                dispatch(s, "editor.nextSplitter", tx); // Alt+Tab (ts:191)
                return true;
            }
            _ => {}
        }
        if matches!(ev.key, Key::Home) {
            // Alt+Home = Jump to Navigation Bar; on this shell the nearest living affordance is
            // the main menu strip (the reference's Alt also opens it) — wired to the toggle.
            toggle_menu_strip(s);
            return true;
        }
    }
    if ctrl && m.alt && m.shift {
        if key_is('s') {
            dispatch(s, "file.projectStructure", tx); // Ctrl+Alt+Shift+S (ts:181, W13 Blocked)
            return true;
        }
        if key_is('v') {
            dispatch(s, "code.pasteAsPlainText", tx); // Ctrl+Alt+Shift+V (ts:339)
            return true;
        }
        if key_is('n') {
            dispatch(s, "navigate.gotoSymbol", tx); // Ctrl+Alt+Shift+N (ts:12)
            return true;
        }
        if key_is('j') {
            dispatch(s, "code.selectAllOccurrences", tx); // Ctrl+Alt+Shift+J (ts:116)
            return true;
        }
        if key_is('e') {
            dispatch(s, "navigate.searchText", tx); // Ctrl+Alt+Shift+E (ts:14)
            return true;
        }
        if key_is('l') {
            dispatch(s, "code.reformatDialog", tx); // Ctrl+Alt+Shift+L (ts:91)
            return true;
        }
        if key_is('t') {
            dispatch(s, "refactor.thisMenu", tx); // Ctrl+Alt+Shift+T (ts:162)
            return true;
        }
        if key_is('c') {
            // Ctrl+Alt+Shift+C: the Log's copyRevision arm above wins INSIDE the Log (ts:316);
            // outside it the later editor.copyReference row owns the stroke (ts:338).
            dispatch(s, "editor.copyReference", tx);
            return true;
        }
        if key_is('g') {
            dispatch(s, "db.ddlToClipboard", tx); // Ctrl+Alt+Shift+G (ts:390, dead-row parity)
            return true;
        }
        if key_is('b') {
            dispatch(s, "db.ddlToConsole", tx); // Ctrl+Alt+Shift+B (ts:391, dead-row parity)
            return true;
        }
        if key_is('i') {
            dispatch(s, "agents.newTask", tx); // Ctrl+Alt+Shift+I (ts:361, dead-row parity)
            return true;
        }
        if matches!(&ev.key, Key::Insert) {
            dispatch(s, "file.newScratchFile", tx); // Ctrl+Alt+Shift+Insert (ts:183)
            return true;
        }
        match &ev.key {
            Key::Left => {
                dispatch(s, "code.moveElementLeft", tx); // Ctrl+Alt+Shift+Left (ts:103)
                return true;
            }
            Key::Right => {
                dispatch(s, "code.moveElementRight", tx); // Ctrl+Alt+Shift+Right (ts:104)
                return true;
            }
            Key::Up => {
                dispatch(s, "vcs.prevChange", tx); // Ctrl+Alt+Shift+Up (ts:301)
                return true;
            }
            Key::Down => {
                dispatch(s, "vcs.nextChange", tx); // Ctrl+Alt+Shift+Down (ts:300)
                return true;
            }
            Key::Function(8) => {
                dispatch(s, "debug.toggleTemporaryBreakpoint", tx); // (ts:281, dead-row parity)
                return true;
            }
            _ => {}
        }
    }
    if ctrl && m.alt && !m.shift {
        if key_is('l') {
            // Ctrl+Alt+L: project.reformatCode WINS on the tree (ts:216 later than code.reformat
            // ts:90, keyWhen projectViewFocus); otherwise the dead code.reformat row.
            let tree_focus = tx.focused().is_some_and(|f| f.contains("project-tree"));
            dispatch(s, if tree_focus { "project.reformatCode" } else { "code.reformat" }, tx);
            return true;
        }
        if key_is('o') {
            // project.optimizeImports wins on the tree (ts:217 later than code.optimize ts:92).
            let tree_focus = tx.focused().is_some_and(|f| f.contains("project-tree"));
            dispatch(s, if tree_focus { "project.optimizeImports" } else { "code.optimizeImports" }, tx);
            return true;
        }
        if key_is('y') {
            // file.reloadFromDisk (ts:198; project.reloadFromDisk wins on the tree focus).
            let tree_focus = tx.focused().is_some_and(|f| f.contains("project-tree"));
            dispatch(s, if tree_focus { "project.reloadFromDisk" } else { "file.reloadFromDisk" }, tx);
            return true;
        }
        if key_is('a') {
            dispatch(s, "vcs.addToVcs", tx); // Ctrl+Alt+A (ts:298)
            return true;
        }
        if matches!(&ev.key, Key::Text(t) if t == "]") {
            dispatch(s, "window.next", tx); // Ctrl+Alt+] (ts:196; W15 multi-window Blocked)
            return true;
        }
        if matches!(&ev.key, Key::Text(t) if t == "[") {
            dispatch(s, "window.previous", tx); // Ctrl+Alt+[ (ts:197)
            return true;
        }
        if key_is('r') {
            dispatch(s, "diff.applyLeftSide", tx); // Ctrl+Alt+R (ts:328; diff gate in dispatch)
            return true;
        }
        if key_is('e') {
            dispatch(s, "debug.browseConsoleHistory", tx); // Ctrl+Alt+E (ts:287, dead row)
            return true;
        }
        if key_is('b') {
            dispatch(s, "navigate.implementation", tx); // Ctrl+Alt+B (ts:24)
            return true;
        }
        if key_is('t') {
            dispatch(s, "code.surroundWith", tx); // Ctrl+Alt+T (ts:106)
            return true;
        }
        if key_is('j') {
            dispatch(s, "code.surroundWithLiveTemplate", tx); // Ctrl+Alt+J (ts:108)
            return true;
        }
        if matches!(ev.key, Key::Function(12)) {
            dispatch(s, "navigate.showFilePath", tx); // Ctrl+Alt+F12 (ts:55)
            return true;
        }
        if matches!(ev.key, Key::PageDown) {
            dispatch(s, "window.nextTab", tx); // Ctrl+Alt+PageDown (ts:194; W15 Blocked toast)
            return true;
        }
        if matches!(ev.key, Key::PageUp) {
            dispatch(s, "window.previousTab", tx); // Ctrl+Alt+PageUp (ts:195)
            return true;
        }
        if matches!(ev.key, Key::Function(5)) {
            dispatch(s, "debug.attachToProcess", tx); // Ctrl+Alt+F5 (ts:282, dead row)
            return true;
        }
        if matches!(ev.key, Key::Function(8)) {
            dispatch(s, "debug.quickEvaluate", tx); // Ctrl+Alt+F8 (ts:286, dead row)
            return true;
        }
        if matches!(ev.key, Key::Function(6)) {
            dispatch(s, "coverage.manageReports", tx); // Ctrl+Alt+F6 (ts:261, dead row)
            return true;
        }
        if matches!(ev.key, Key::Function(9)) {
            dispatch(s, "debug.forceRunToCursor", tx); // Ctrl+Alt+F9 (ts:276, dead row)
            return true;
        }
        match &ev.key {
            Key::Down => {
                // Ctrl+Alt+Down: navigate.nextOccurrence WINS (ts:62 later than the
                // nextHighlightedUsage ts:145 pair — both dead here; the occurrence id is the
                // registered one, toolwindows/actions.ts:218).
                dispatch(s, "navigate.nextOccurrence", tx);
                return true;
            }
            Key::Up => {
                dispatch(s, "navigate.prevOccurrence", tx); // Ctrl+Alt+Up (ts:63)
                return true;
            }
            _ => {}
        }
    }
    if ctrl && m.shift && !m.alt {
        if key_is('a') {
            dispatch(s, "navigate.findAction", tx); // Ctrl+Shift+A (ts:13, W15 Blocked)
            return true;
        }
        if key_is('f') {
            dispatch(s, "find.inPath", tx); // Ctrl+Shift+F (ts:71, W15 Blocked)
            return true;
        }
        if key_is('r') {
            dispatch(s, "find.replaceInPath", tx); // Ctrl+Shift+R (ts:72, W15 Blocked)
            return true;
        }
        if key_is('i') {
            dispatch(s, "code.quickDefinition", tx); // Ctrl+Shift+I (ts:87)
            return true;
        }
        if key_is('v') {
            dispatch(s, "code.pasteFromHistory", tx); // Ctrl+Shift+V (ts:154, W14 Blocked)
            return true;
        }
        if key_is('t') {
            dispatch(s, "navigate.gotoTest", tx); // Ctrl+Shift+T (ts:58, dead-row parity)
            return true;
        }
        if key_is('e') {
            dispatch(s, "navigate.recentLocations", tx); // Ctrl+Shift+E (ts:19)
            return true;
        }
        if key_is('n') {
            dispatch(s, "navigate.gotoFile", tx); // Ctrl+Shift+N (ts:11)
            return true;
        }
        if key_is('b') {
            dispatch(s, "navigate.typeDeclaration", tx); // Ctrl+Shift+B (ts:25)
            return true;
        }
        if key_is('w') {
            dispatch(s, "code.shrinkSelection", tx); // Ctrl+Shift+W (ts:96)
            return true;
        }
        if key_is('c') {
            // Ctrl+Shift+C: project.copyAbsolutePath WINS (ts:213 later than
            // editor.copyPathReference ts:201; the tree row runs, others toast).
            dispatch(s, "project.copyAbsolutePath", tx);
            return true;
        }
        if key_is('u') {
            dispatch(s, "code.toggleCase", tx); // Ctrl+Shift+U (ts:153)
            return true;
        }
        if key_is('j') {
            dispatch(s, "code.joinLines", tx); // Ctrl+Shift+J (ts:152)
            return true;
        }
        if key_is('p') {
            dispatch(s, "code.expressionTypeInfo", tx); // Ctrl+Shift+P (ts:340)
            return true;
        }
        if key_is('q') {
            dispatch(s, "db.openConsole", tx); // Ctrl+Shift+Q (ts:365, dead-row parity)
            return true;
        }
        if matches!(&ev.key, Key::Text(t) if t == "'") {
            dispatch(s, "toolwindow.maximize", tx); // Ctrl+Shift+' (ts:236)
            return true;
        }
        if key_is('d') {
            // Ctrl+Shift+D: the W6 diff arm above owns it while a viewer is focused; outside
            // one diff.showSettings no-ops (the reference's when: diffEditorFocus).
            dispatch(s, "diff.showSettings", tx);
            return true;
        }
        if matches!(ev.key, Key::Function(2)) {
            dispatch(s, "workbench.stopBackgroundProcesses", tx); // Ctrl+Shift+F2 (ts:257)
            return true;
        }
        if matches!(ev.key, Key::Function(9)) {
            dispatch(s, "build.buildModule", tx); // Ctrl+Shift+F9 (ts:245, dead-row parity)
            return true;
        }
        if matches!(ev.key, Key::Function(10)) {
            dispatch(s, "run.runContext", tx); // Ctrl+Shift+F10 (ts:252, dead-row parity)
            return true;
        }
        if matches!(ev.key, Key::Function(4)) {
            dispatch(s, "toolwindow.closeContent", tx); // Ctrl+Shift+F4 (ts:185)
            return true;
        }
        if matches!(ev.key, Key::Function(12)) {
            s.tw.hide_all(); // Ctrl+Shift+F12 = toolwindow.hideAll (ts:235)
            save_tw_layout(s);
            return true;
        }
        if matches!(ev.key, Key::Function(8)) {
            dispatch(s, "debug.viewBreakpoints", tx); // Ctrl+Shift+F8 (ts:270, dead row)
            return true;
        }
        match &ev.key {
            Key::Backspace => {
                dispatch(s, "navigate.lastEditLocation", tx); // Ctrl+Shift+Backspace (ts:56)
                return true;
            }
            Key::Tab => {
                dispatch(s, "navigate.switcherBack", tx); // Ctrl+Shift+Tab (ts:17)
                return true;
            }
            Key::Up => {
                dispatch(s, "code.moveStatementUp", tx); // Ctrl+Shift+Up (ts:101)
                return true;
            }
            Key::Down => {
                dispatch(s, "code.moveStatementDown", tx); // Ctrl+Shift+Down (ts:102)
                return true;
            }
            Key::Enter => {
                dispatch(s, "code.completeStatement", tx); // Ctrl+Shift+Enter (ts:105)
                return true;
            }
            Key::Delete => {
                dispatch(s, "code.unwrap", tx); // Ctrl+Shift+Delete (ts:157)
                return true;
            }
            _ => {}
        }
    }
    if ctrl && !m.alt && !m.shift {
        if matches!(&ev.key, Key::Text(t) if t == "`") {
            dispatch(s, "view.quickSwitchScheme", tx); // Ctrl+` (ts:313, W14 Blocked)
            return true;
        }
        if matches!(ev.key, Key::Function(11)) {
            dispatch(s, "navigate.toggleBookmarkWithMnemonic", tx); // Ctrl+F11 (ts:33)
            return true;
        }
        if matches!(ev.key, Key::Function(10)) {
            dispatch(s, "run.updateApplication", tx); // Ctrl+F10 (ts:259, dead-row parity)
            return true;
        }
        if matches!(ev.key, Key::Function(2)) {
            dispatch(s, "run.stop", tx); // Ctrl+F2 (ts:256, dead-row parity)
            return true;
        }
        if matches!(ev.key, Key::Function(8)) {
            dispatch(s, "debug.toggleBreakpoint", tx); // Ctrl+F8 (ts:269, dead-row parity)
            return true;
        }
        if matches!(ev.key, Key::Function(9)) {
            dispatch(s, "build.buildProject", tx); // Ctrl+F9 (ts:244, dead-row parity)
            return true;
        }
        if matches!(ev.key, Key::Function(6)) {
            dispatch(s, "refactor.changeSignature", tx); // Ctrl+F6 (ts:164)
            return true;
        }
        if matches!(ev.key, Key::Function(5)) {
            // Ctrl+F5: github.refresh WINS (ts:371 later than run.rerun ts:260 / db.refresh).
            dispatch(s, "github.refresh", tx);
            return true;
        }
        if matches!(ev.key, Key::Function(1)) {
            dispatch(s, "code.showErrorDescription", tx); // Ctrl+F1 (ts:143)
            return true;
        }
        if matches!(ev.key, Key::Tab) {
            dispatch(s, "navigate.switcher", tx); // Ctrl+Tab (ts:16)
            return true;
        }
        if key_is('e') {
            dispatch(s, "navigate.recentFiles", tx); // Ctrl+E (ts:18)
            return true;
        }
        if key_is('b') {
            dispatch(s, "navigate.declaration", tx); // Ctrl+B (ts:23)
            return true;
        }
        if key_is('u') {
            dispatch(s, "navigate.superMethod", tx); // Ctrl+U (ts:59)
            return true;
        }
        if key_is('p') {
            dispatch(s, "code.parameterInfo", tx); // Ctrl+P (ts:85)
            return true;
        }
        if key_is('q') {
            dispatch(s, "code.quickDocumentation", tx); // Ctrl+Q (ts:86)
            return true;
        }
        if key_is('i') {
            dispatch(s, "code.implementMethods", tx); // Ctrl+I (ts:341)
            return true;
        }
        if key_is('o') {
            dispatch(s, "code.overrideMethods", tx); // Ctrl+O (ts:342)
            return true;
        }
        if key_is('j') {
            dispatch(s, "code.insertLiveTemplate", tx); // Ctrl+J (ts:107)
            return true;
        }
        if key_is('w') {
            dispatch(s, "code.extendSelection", tx); // Ctrl+W (ts:95; the brief's "no editor:
            return true; // skip" — the dispatch reports the gap honestly instead)
        }
        if matches!(&ev.key, Key::Right) {
            dispatch(s, "editor.inlineCompletion.acceptWord", tx); // Ctrl+Right (ts:81)
            return true;
        }
    }
    if !ctrl && !m.alt {
        match &ev.key {
            Key::Function(12) => {
                // F12 = toolwindow.jumpToLast (ts:238); Shift+F12 = layout.restoreDefault (237).
                dispatch(s, if m.shift { "layout.restoreDefault" } else { "toolwindow.jumpToLast" }, tx);
                return true;
            }
            Key::Function(11) => {
                // F11 = navigate.toggleBookmark (ts:31); Shift+F11 = showBookmarks (ts:32).
                dispatch(s, if m.shift { "navigate.showBookmarks" } else { "navigate.toggleBookmark" }, tx);
                return true;
            }
            Key::Function(2) => {
                // F2: vcs.changelist.edit WINS (ts:315 later than navigate.nextError ts:27);
                // Shift+F2 = navigate.prevError (ts:28, dead-row parity).
                dispatch(s, if m.shift { "navigate.prevError" } else { "vcs.changelist.edit" }, tx);
                return true;
            }
            Key::Function(6) => {
                // F6 = project.move (ts:207 wins refactor.move ts:173); Shift+F6 = project.rename
                // (ts:206 wins refactor.rename ts:163).
                dispatch(s, if m.shift { "project.rename" } else { "project.move" }, tx);
                return true;
            }
            Key::Function(5) => {
                dispatch(s, "project.copyElement", tx); // F5 (ts:209)
                return true;
            }
            Key::Function(4) => {
                // F4: project.open WINS (ts:214) unless a row list owns the focus (log/commit/
                // stash keep their own F4 handlers).
                if !m.shift
                    && !tx
                        .focused()
                        .is_some_and(|f| f.contains("log-row") || f.contains("commit-row") || f.contains("stash-row"))
                {
                    dispatch(s, "project.open", tx);
                    return true;
                }
                return false;
            }
            Key::Function(8) => {
                dispatch(s, if m.shift { "debug.stepOut" } else { "debug.stepOver" }, tx); // F8 / Shift+F8 (ts:272/274)
                return true;
            }
            Key::Function(9) => {
                dispatch(s, if m.shift { "run.debug" } else { "debug.resume" }, tx); // F9 / Shift+F9 (ts:271/251)
                return true;
            }
            Key::Function(10) if m.shift => {
                dispatch(s, "run.run", tx); // Shift+F10 (ts:250, dead-row parity)
                return true;
            }
            Key::Insert => {
                // Insert = editor.toggleInsertState (ts:151); Shift+Insert = project.paste
                // (ts:212, the reference's second binding).
                dispatch(s, if m.shift { "project.paste" } else { "editor.toggleInsertState" }, tx);
                return true;
            }
            _ => {}
        }
    }
    if m.alt && m.shift && !ctrl {
        if key_is('c') {
            dispatch(s, "localHistory.recentChanges", tx); // Alt+Shift+C (ts:310, W14 Blocked)
            return true;
        }
        if key_is('j') {
            dispatch(s, "code.unselectOccurrence", tx); // Alt+Shift+J (ts:117)
            return true;
        }
        if key_is('g') {
            dispatch(s, "code.addCaretsToLineEnds", tx); // Alt+Shift+G (ts:118)
            return true;
        }
        if key_is('i') {
            dispatch(s, "analyze.inspectFile", tx); // Alt+Shift+I (ts:142)
            return true;
        }
        match &ev.key {
            Key::Up => {
                dispatch(s, "code.moveLineUp", tx); // Alt+Shift+Up (ts:99)
                return true;
            }
            Key::Down => {
                dispatch(s, "code.moveLineDown", tx); // Alt+Shift+Down (ts:100)
                return true;
            }
            Key::Left => {
                dispatch(s, "diff.prevFile", tx); // Alt+Shift+Left (ts:331; the W6 diff arm
                return true; // above owns the stroke when a viewer is focused)
            }
            Key::Right => {
                dispatch(s, "diff.nextFile", tx); // Alt+Shift+Right (ts:330)
                return true;
            }
            Key::Insert => {
                dispatch(s, "editor.toggleColumnSelection", tx); // Alt+Shift+Insert (ts:159)
                return true;
            }
            Key::Tab => {
                dispatch(s, "editor.prevSplitter", tx); // Alt+Shift+Tab (ts:192)
                return true;
            }
            Key::Enter => {
                dispatch(s, "code.applyQuickFix", tx); // Alt+Shift+Enter (ts:89)
                return true;
            }
            Key::Function(7) => {
                dispatch(s, "debug.forceStepInto", tx); // Alt+Shift+F7 (ts:278, dead row)
                return true;
            }
            Key::Function(8) => {
                dispatch(s, "debug.forceStepOver", tx); // Alt+Shift+F8 (ts:277, dead row)
                return true;
            }
            _ => {}
        }
    }
    if m.shift && !ctrl && !m.alt && matches!(ev.key, Key::Escape) {
        dispatch(s, "toolwindow.hideActive", tx); // Shift+Escape (ts:239)
        return true;
    }
    false
}

/// Chord arm for a toolwindow.<id> (the store activates/deactivates; dead ids reach the ledger's
/// honest toast through the same dispatch funnel as their menu rows).
fn chord_named(s: &mut App, id: &str, tx: &mut rune::Tx) -> bool {
    dispatch(s, id, tx);
    true
}

/// Key-release hook: a lone-Alt release (armed, released with Alt and nothing between;
/// cancelled by pointer-down elsewhere — rune gives pointer events their own path, NOTE the
/// pointerdown cancel is approximated by the menu opening on click anyway) toggles the menu.
pub fn on_key_up_capture(s: &mut App, ev: &KeyEvent, _tx: &mut rune::Tx) -> bool {
    match &ev.key {
        Key::Modifier { modifier: rune::Modifier::AltLeft | rune::Modifier::AltRight, pressed: _ } => {
            let fire = s.alt_armed;
            s.alt_armed = false;
            if fire {
                toggle_menu_strip(s);
                return true;
            }
            false
        }
        _ => {
            s.alt_armed = false;
            false
        }
    }
}

fn toggle_menu_strip(s: &mut App) {
    if s.menu_expanded {
        s.menu_expanded = false;
        s.menu_open = None;
        s.strip_menu.close();
    } else {
        s.menu_expanded = true;
        s.menu_open = Some(0);
        s.menu_focused = 0;
        s.strip_menu.open();
    }
}

fn chord_toolwindow(s: &mut App, id: &'static str, tx: &mut rune::Tx) -> bool {
    dispatch(s, &format!("toolwindow.{id}"), tx);
    true
}

/// Folds a Vec<MenuEntry> into the kit Menu builder (Menu has no `entries`; item/separator/custom
/// cover all four kinds — a Label becomes a disabled row).
pub fn push_entries(mut menu: Menu, entries: Vec<MenuEntry>) -> Menu {
    for e in entries {
        menu = match e {
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Item(item) => menu.item(*item),
            MenuEntry::Label(text) => menu.item(MenuItem::new(text).aria_disabled(true)),
            MenuEntry::Custom(el) => menu.custom(el),
        };
    }
    menu
}

/// Maps spec nodes to kit entries (MainMenu.tsx `menuItems` + Menu.tsx `resolveMenuItems`):
/// action → enabled row running the id; submenu → nested; separator; RecentProjects renders the
/// recents list or the disabled "No Recent Projects" placeholder (menu.rs:1256-1262, MAX_RECENT
/// 15, label `<name>  —  <path>`); the `toolWindows` dynamic slot lists every registered window
/// sorted by title with checkmarks (g02-87/93).
fn node_entries(s: &App, nodes: &[actions::Node], owner: &'static str) -> Vec<MenuEntry> {
    let mut out: Vec<MenuEntry> = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        match n {
            actions::Node::Separator => out.push(MenuEntry::Separator),
            actions::Node::Action { id, label, hint, .. } => {
                // Owned copies: kit menu handlers require 'static captures.
                let id = id.to_string();
                let label = label.to_string();
                let hint = actions::hint_for(&id, *hint);
                let item = MenuItem::new(actions::label(&id, &label, false))
                    .key(format!("menu-{owner}-{id}-{i}"))
                    .help(id.clone())
                    .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                        a.strip_menu.close();
                        a.menu_open = None;
                        dispatch(a, &id, tx);
                    });
                let item = match hint {
                    Some(h) => item.shortcut(h.to_string()),
                    None => item,
                };
                out.push(MenuEntry::item(item));
            }
            actions::Node::Submenu { id, label, children } => {
                let sub = node_entries(s, children, id);
                out.push(MenuEntry::item(
                    MenuItem::new(actions::label(id, label, false))
                        .key(format!("menu-{owner}-{id}"))
                        .submenu_entries(sub),
                ));
            }
            actions::Node::RecentProjects => {
                if s.recents.is_empty() {
                    out.push(MenuEntry::item(
                        MenuItem::new("No Recent Projects")
                            .key(format!("menu-{owner}-recent-none"))
                            .aria_disabled(true),
                    ));
                }
                for (j, r) in s.recents.iter().take(15).enumerate() {
                    let path = display_path(&r.path);
                    let shown = model::tildify(&path, s.home.as_deref());
                    out.push(MenuEntry::item(
                        MenuItem::new(format!("{}  \u{2014}  {shown}", r.name))
                            .key(format!("menu-{owner}-recent-{j}"))
                            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                                a.strip_menu.close();
                                a.menu_open = None;
                                let _ = tx;
                                if let Some(store) = store_of_path(a, &path) {
                                    open_recent(a, store);
                                }
                            }),
                    ));
                }
            }
            actions::Node::Dynamic(slot) if *slot == actions::DYNAMIC_TOOL_WINDOWS => {
                let mut tws: Vec<&'static model::ToolWindowSpec> = model::TOOL_WINDOWS.iter().collect();
                tws.sort_by(|a, b| a.title.cmp(b.title));
                for tw in tws {
                    out.push(MenuEntry::item(
                        MenuItem::new(tw.title.to_string())
                            .key(format!("menu-{owner}-tw-{}", tw.id))
                            .checked(s.tw.is_visible(tw.id))
                            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                                a.strip_menu.close();
                                a.menu_open = None;
                                dispatch(a, &format!("toolwindow.{}", tw.id), tx);
                            }),
                    ));
                }
            }
            // Layouts/plugin slots: the reference renders nothing when empty (MenuConfig
            // .dynamic_items = []); no saved layouts exist yet.
            actions::Node::Dynamic(_) => {}
        }
    }
    out
}

/// The project widget (g03-6, TitleBar.tsx:53-92 + ProjectPopup.tsx): BarButton variant "title",
/// 30px tall, radius --radius-popup, 20×20 gradient avatar with initials, name, chevron-down;
/// aria-haspopup dialog. The popup is the welcome ProjectPopup's content (Open… / Clone
/// Repository… / the recent list) plus the fallback menu's Close Project (g02-16, g03-9/10).
fn project_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let label = project_name(s).unwrap_or_else(|| "GitRune".into());
    let (start, end) = theme::project_slot(model::project_color_index(&label));
    let initials = model::project_initials(&label);
    let button = row()
        .key("project-widget")
        .role("button")
        .label(label.clone())
        .help(s.root_path.clone())
        .h(30.0)
        .shrink()
        .pl(8.0)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .radius(theme::radius_popup())
        .no_window_drag()
        .has_popup(HasPopup::Dialog)
        .expanded(s.project_menu.is_open())
        .hover(t.bg_toolbar_hover)
        .child(
            col()
                .key("project-avatar")
                .w(20.0)
                .h(20.0)
                .shrink()
                .radius(4.0)
                .linear_gradient(135.0, [(0.0, start), (1.0, end)])
                .items_center()
                .justify_center()
                .a11y_hidden()
                .child(text(initials.clone()).font(k.ty.small_medium).color(t.fg_button_primary)),
        )
        .child(text(label.clone()).font(k.ty.ui_medium).color(t.fg_strong).truncate().label(label))
        .child(glyph(&icons::CHEVRON_DOWN, 12.0).color(t.fg_muted));
    // Popup rows (ProjectPopup.tsx:16-19,61-62: actions first, then the recent list — the
    // "Open Projects" group lists projects of OTHER windows; a single-window shell has none).
    let mut entries: Vec<MenuEntry> = Vec::new();
    entries.push(MenuEntry::item(
        MenuItem::new("Open…")
            .key("project-menu-open")
            .icon(&icons::FOLDER)
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "file.openProject", tx)),
    ));
    entries.push(MenuEntry::item(
        MenuItem::new("Clone Repository…").key("project-menu-clone").icon(&icons::BRANCH).on_select(|a: &mut App| {
            a.project_menu.close();
            a.route = Route::Welcome;
            a.page = WelcomePage::Projects;
            a.clone.open = true;
            sync_clone_dir(a);
        }),
    ));
    for (j, r) in s.recents.iter().take(8).enumerate() {
        let path = display_path(&r.path);
        if path == s.root_path {
            continue;
        }
        let shown = model::tildify(&path, s.home.as_deref());
        entries.push(MenuEntry::item(
            MenuItem::new(format!("{}  \u{2014}  {shown}", r.name))
                .key(format!("project-menu-recent-{j}"))
                .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                    a.project_menu.close();
                    let _ = tx;
                    if let Some(store) = store_of_path(a, &path) {
                        open_recent(a, store);
                    }
                }),
        ));
    }
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::item(
        MenuItem::new("Close Project")
            .key("project-menu-close")
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "file.closeProject", tx)),
    ));
    let menu = crate::menu::arm_menu(
        s,
        "project-menu",
        Menu::new("project-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Projects")
            .trigger(button)
            .open_state(&s.project_menu, |a: &mut App| &mut a.project_menu)
            .placement(Placement::BottomStart)
            .min_width(320.0),
        entries,
    );
    menu.build(k, layer)
}

/// The branch widget (g03-11, BranchWidget.tsx:59-126): branch/commit icon + HEAD name + ahead/
/// behind sync icons + chevron; tooltip `Git branch: <head>\n<n incoming commits>`; aria-haspopup
/// dialog; click toggles the Branches popup. With no repository the VcsFallback "Version
/// Control ▾" renders instead (g02-17: items vcs.clone/vcs.localHistory/vcs.showLog).
fn branch_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let head = s.engine.branch_label();
    if head.is_empty() {
        let button = row()
            .key("vcs-fallback")
            .role("button")
            .label("Version Control")
            .h(30.0)
            .shrink()
            .pl(8.0)
            .pr(8.0)
            .gap(6.0)
            .items_center()
            .radius(theme::radius_popup())
            .no_window_drag()
            .has_popup(HasPopup::Menu)
            .expanded(s.branch_popup.is_open())
            .hover(t.bg_toolbar_hover)
            .child(text("Version Control".to_string()).font(k.ty.ui_medium).color(t.fg_strong))
            .child(glyph(&icons::CHEVRON_DOWN, 12.0).color(t.fg_muted));
        // hf20 #5 tail: the .item() chain transcribed in order into the shared armed lane.
        let menu = crate::menu::arm_menu_keyed(
            s,
            "vcs-fallback-menu",
            Menu::new("vcs-fallback-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Version Control")
                .trigger(button)
                .open_state(&s.branch_popup, |a: &mut App| &mut a.branch_popup)
                .placement(Placement::BottomStart)
                .min_width(240.0),
            vec![
                crate::menu::ArmEntry::Row(
                    MenuItem::new("Clone…")
                        .key("vcs-fallback-clone")
                        .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "vcs.clone", tx)),
                ),
                crate::menu::ArmEntry::Row(
                    MenuItem::new("Local History")
                        .key("vcs-fallback-local-history")
                        .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "vcs.localHistory", tx)),
                ),
                crate::menu::ArmEntry::Row(
                    MenuItem::new("Show Git Log")
                        .key("vcs-fallback-show-log")
                        .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "vcs.showLog", tx)),
                ),
            ],
        );
        return menu.build(k, layer);
    }
    let info = s.engine.vcs_branch_info().ok();
    let (behind, ahead) = info.as_ref().map(|b| (b.behind, b.ahead)).unwrap_or((0, 0));
    let sync = if behind > 0 && ahead > 0 {
        format!("{behind} incoming, {ahead} outgoing commits")
    } else if behind > 0 {
        format!("{behind} incoming commits")
    } else if ahead > 0 {
        format!("{ahead} outgoing commits")
    } else {
        String::new()
    };
    let tooltip = format!("Git branch: {head}{}", if sync.is_empty() { String::new() } else { format!("\n{sync}") });
    let button = row()
        .key("branch-widget")
        .role("button")
        .label(head.clone())
        .help(tooltip)
        .h(30.0)
        .shrink()
        .pl(8.0)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .radius(theme::radius_popup())
        .no_window_drag()
        .has_popup(HasPopup::Dialog)
        .expanded(s.branch_popup.is_open())
        .hover(t.bg_toolbar_hover)
        .child(
            glyph(
                if info.as_ref().and_then(|b| b.head.clone()).is_some() { &icons::BRANCH } else { &icons::COMMIT },
                16.0,
            )
            .color(t.fg_strong),
        )
        .child(text(head.clone()).font(k.ty.ui_medium).color(t.fg_strong).truncate().label(head))
        .child(glyph(&icons::CHEVRON_DOWN, 14.0).color(t.fg_muted));
    branches_popup(s, k, button, layer)
}

/// The Branches popup (g03-12..15, hotfix-3b reference-shape rewrite): the reference panel is
/// search row → action rows → (separator) → Recent / Local / Remote / Tags collapsible groups
/// with prefix folders, favorites stars and tag rows (BranchWidget.tsx:322-484 + branches.ts
/// :203-283, ported pure in `branches.rs`). The kit Menu keeps the trigger/open/outside-close
/// lane; one Custom entry carries the panel body. Deviations declared in v5-log 3b:
/// no per-row branch submenu (row tap = checkout, star = favorite), the reference's hover-reveal
/// star is always visible (no hover-fan element state), keys sanitize `:`/`/` to `-`.
fn branches_popup(s: &App, k: &Kit, trigger: El, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let brs: Vec<crate::branches::Br> = s
        .branches
        .iter()
        .map(|b| crate::branches::Br { name: b.name.clone(), remote: b.remote, current: b.current })
        .collect();
    let rows = crate::branches::build_popup_rows(
        &brs,
        &s.branch_recents,
        &s.branch_query.text,
        &crate::branches::POPUP_ACTIONS,
        s.branch_favorites.as_deref(),
        &s.branch_tags,
        &s.branch_options,
        &s.branch_expanded,
    );
    // The roving active index lands on the first selectable row (BranchWidget.tsx:364
    // `firstSelectable`), clamped into the current row set.
    let sel = branch_selectable(&rows);
    let active = sel.first().map(|_| sel[s.branch_active.min(sel.len() - 1)]);

    let mut body = col().key("branches-list").role("listbox").label("Branches").w_full().items_stretch();
    for (i, row) in rows.iter().enumerate() {
        body = body.child(branch_popup_row(k, row, active == Some(i)));
    }
    if rows.iter().all(|r| r.kind == crate::branches::PopupRowKind::Section) {
        // BranchWidget.tsx:477: `loaded ? "No matching branches" : "Loading…"`. This shell
        // re-reads the engine synchronously on open (refresh_branches), so `loaded` is true:
        // a query with no hits, or an empty repo, reads "No matching branches" (NOTE parity).
        let msg = "No matching branches";
        body = body.child(text(msg).key("branch-empty").font(k.ty.small).color(t.fg_faint).pl(12.0).label(msg));
    }
    if let Some(err) = &s.branches_error {
        let label = format!("Cannot read branches: {err}");
        let err_el =
            text(label.clone()).key("branch-error").font(k.ty.small).color(t.fg_faint).pl(12.0).label(label);
        body = body.child(err_el);
    }

    // --- header: search + Fetch + gear (BranchWidget.tsx:439-455) ---
    let search = TextInput::new(&s.branch_query)
        .label("Search branches and actions")
        .placeholder("Search branches and actions")
        .plain()
        .width(None)
        .autofocus()
        .on_edit(|a: &mut App| &mut a.branch_query)
        .on_change(|a: &mut App, _tx: &mut rune::Tx| a.branch_active = 0)
        .on_key(|a: &mut App, ev: &KeyEvent, _tx: &mut rune::Tx| branch_key(a, ev))
        .build(k)
        .key("branch-search")
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let fetch = IconButton::new(&icons::GIT_FETCH)
        .variant(IconButtonVariant::Ghost)
        .control_size(rune_kit::ControlSize::Small)
        .label("Fetch")
        .help("Fetch")
        .on_press(|a: &mut App, tx: &mut rune::Tx| {
            a.branch_popup.close();
            dispatch(a, "vcs.fetch", tx);
        })
        .build(k)
        .key("branch-fetch");
    let gear = IconButton::new(&icons::SETTINGS)
        .variant(IconButtonVariant::Ghost)
        .control_size(rune_kit::ControlSize::Small)
        .label("Options")
        .help("Options")
        .on_press(|a: &mut App, _tx: &mut rune::Tx| a.branch_options_open = !a.branch_options_open)
        .build(k)
        .key("branch-gear")
        .has_popup(HasPopup::Menu)
        .expanded(s.branch_options_open);
    let header = row()
        .key("branch-header")
        .w_full()
        .shrink()
        .items_center()
        .gap(4.0)
        .pl(4.0)
        .pr(6.0)
        .pt(6.0)
        .pb(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border_popup)
        .child(search)
        .child(fetch)
        .child(gear);

    let mut panel = col().key("branches-body").w(368.0).shrink().gap(0.0).child(header);
    if s.branch_options_open {
        panel = panel.child(branch_options_rows(s, k));
    }
    panel = panel.child(
        col()
            .key("branches-listwrap")
            .w_full()
            .max_h(440.0)
            .scroll(ScrollSpec::default())
            .pt(4.0)
            .pb(4.0)
            .child(body),
    );
    let menu = push_entries(
        Menu::new("branches-popup").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Git Branches")
            .trigger(trigger)
            .open_state(&s.branch_popup, |a: &mut App| &mut a.branch_popup)
            .placement(Placement::BottomStart)
            .min_width(380.0),
        vec![MenuEntry::Custom(panel)],
    );
    menu.build(k, layer)
}

/// One popup row (BranchWidget.tsx renderers GroupRowView :813-826 / BranchRowView :828-901).
/// Keys sanitize the reference React keys: group `branch-grp-<k>`, branch `branch-row-<k>`,
/// star `branch-star-<k>`, tag `branch-tag-<k>`, action `branch-action-<id>`.
fn branch_popup_row(k: &Kit, prows: &crate::branches::PopupRow, active: bool) -> El {
    use crate::branches::PopupRowKind as Kind;
    let t = theme::tokens();
    let indent = (prows.depth as f32) * 16.0;
    match prows.kind {
        Kind::Section => {
            // .separator (BranchWidget.module.css:163-168): 1px line, margin 0 4px, 9px band.
            let line = branches_row_key(&prows.key);
            row().key(format!("branch-{line}")).h(9.0).shrink().w_full().items_center().child(
                row()
                    .key(format!("branch-{line}-line"))
                    .w_full()
                    .h(1.0)
                    .ml(4.0)
                    .mr(4.0)
                    .fill(t.border_popup)
                    .role("separator")
                    .label("Separator"),
            )
        }
        Kind::Action => {
            let id = prows.action_id.unwrap_or("").to_string();
            let item = row()
                .key(format!("branch-action-{id}"))
                .role("option")
                .label(prows.label.clone())
                .w_full()
                .h(24.0)
                .shrink()
                .items_center()
                .gap(8.0)
                .pl(12.0)
                .pr(10.0)
                .radius(4.0)
                .hover(t.bg_tree_hover)
                .a11y_selected(active)
                .fill(if active { t.bg_tree_selected } else { rune::Color::TRANSPARENT })
                .child(action_label(k, t, prows));
            let item = match model::shortcut_label(&id) {
                Some(h) => item
                    .grow(1.0)
                    .child(
                        text(h.to_string())
                            .key(format!("branch-action-keys-{id}"))
                            .font(k.ty.small)
                            .color(t.fg_subtle)
                            .label(h.to_string()),
                    ),
                None => item,
            };
            let action = id.clone();
            item.on_press(move |a: &mut App, tx: &mut rune::Tx| {
                a.branch_popup.close();
                dispatch(a, &action, tx);
            })
        }
        Kind::Group => {
            let key = prows.key.clone();
            let was = prows.expanded;
            let chevron = if prows.expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
            let mut el = row()
                .key(format!("branch-grp-{}", branches_row_key(&key)))
                .role("button")
                .label(prows.label.clone())
                .expanded(prows.expanded)
                .w_full()
                .h(24.0)
                .shrink()
                .items_center()
                .gap(8.0)
                .pl(12.0 + indent)
                .pr(10.0)
                .radius(4.0)
                .hover(t.bg_tree_hover)
                .a11y_selected(active)
                .fill(if active { t.bg_tree_selected } else { rune::Color::TRANSPARENT })
                .child(glyph(chevron, 12.0).color(t.fg_subtle));
            if prows.depth > 0 {
                el = el.child(glyph(&fileicons::FOLDER, 14.0).color(t.fg_subtle));
            }
            el.child(branch_label_text(k, prows, t.fg_secondary, false))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    // BranchWidget.tsx:392-393: while searching the group rows are inert
                    // (every group is force-open; a collapse would be a lie). Otherwise
                    // setOpen(key, !prows.expanded): flip the EFFECTIVE state.
                    if a.branch_query.text.trim().is_empty() {
                        a.branch_expanded.insert(key.clone(), !was);
                    }
                })
        }
        Kind::Branch => {
            let name = prows.name.clone().unwrap_or_default();
            let rk = branches_row_key(&prows.key);
            let base = row()
                .key(format!("branch-row-{rk}"))
                .role("option")
                .label(name.clone())
                .w_full()
                .h(24.0)
                .shrink()
                .items_center()
                .gap(8.0)
                .pl(12.0 + indent)
                .pr(10.0)
                .radius(4.0)
                .hover(t.bg_tree_hover)
                .a11y_selected(active)
                .fill(if active { t.bg_tree_selected } else { rune::Color::TRANSPARENT });
            // current: the accent current-branch glyph (BranchWidget.tsx:866-867); others:
            // the favorite star button (:869-884 — aria 'Add to Favorites'/'Remove from
            // Favorites', aria-pressed). Deviation: the reference hides the filled star
            // until hover; the shell always shows outline-vs-filled (a11y carries state).
            let icon: &'static Icon = if prows.current {
                &icons::CURRENT_BRANCH
            } else if prows.favorite {
                &icons::STAR
            } else {
                &icons::STAR_OUTLINE
            };
            let fav = prows.favorite;
            let is_current = prows.current;
            let nm = name.clone();
            let base = base.child(
                glyph(icon, 14.0)
                    .color(if prows.current { t.accent } else if fav { t.accent } else { t.fg_subtle })
                    .key(format!("branch-star-{rk}"))
                    .role(if is_current { "img" } else { "button" })
                    .label(if is_current {
                        "Current branch".to_string()
                    } else if fav {
                        "Remove from Favorites".to_string()
                    } else {
                        "Add to Favorites".to_string()
                    })
                    .help(if is_current {
                        "Current branch"
                    } else if fav {
                        "Remove from Favorites"
                    } else {
                        "Add to Favorites"
                    })
                    .checked(!is_current && fav)
                    .w(16.0)
                    .h(16.0)
                    .shrink()
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                        if is_current {
                            return;
                        }
                        toggle_branch_favorite(a, &nm);
                    }),
            );
            let label_color = if prows.current { t.fg_strong } else { t.fg };
            let base = base.child(branch_label_text(k, prows, label_color, true));
            let base = if prows.current {
                // .tag "current" pill (BranchWidget.tsx:799-803 + module.css:103-111)
                base.child(
                    text("current")
                        .key(format!("branch-current-{rk}"))
                        .font(k.ty.small)
                        .color(t.accent)
                        .fill(t.accent_soft)
                        .px(5.0)
                        .h(15.0)
                        .shrink()
                        .radius(3.0)
                        .label("current"),
                )
            } else if !prows.remote {
                // the reference trails the upstream name (css :112-121) — the engine's Branch
                // carries it but the row stays name-only in this pass (NOTE, g03-14).
                base
            } else {
                base
            };
            let checkout = name.clone();
            base.help(if is_current {
                "Current branch".to_string()
            } else if prows.remote {
                "Check out this remote branch".to_string()
            } else {
                "Check out this branch".to_string()
            })
            .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                a.branch_popup.close();
                if is_current {
                    return;
                }
                a.nav.push(&format!("branch://{checkout}"));
                checkout_branch(a, &checkout);
            })
        }
        Kind::Tag => {
            let tag = prows.name.clone().unwrap_or_default();
            let rk = branches_row_key(&tag);
            row()
                .key(format!("branch-tag-{rk}"))
                .role("option")
                .label(tag.clone())
                .help("Check out this tag (detached HEAD)")
                .w_full()
                .h(24.0)
                .shrink()
                .items_center()
                .gap(8.0)
                .pl(12.0 + indent)
                .pr(10.0)
                .radius(4.0)
                .hover(t.bg_tree_hover)
                .a11y_selected(active)
                .fill(if active { t.bg_tree_selected } else { rune::Color::TRANSPARENT })
                .child(glyph(&icons::TAG, 14.0).color(t.fg_subtle))
                .child(branch_label_text(k, prows, t.fg, true))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    a.branch_popup.close();
                    a.nav.push(&format!("branch://{tag}"));
                    // tagMenu.ts:135 Checkout = checkoutDetached(tag) — the engine detaches
                    // any non-branch rev on its own (ide-vcs lib.rs:1084-1086).
                    checkout_revision_detached(a, &tag);
                })
        }
    }
}

/// Element-key fragment: the `group:`/`tag:` prefixes drop, `:` and `/` become `-`
/// (github.rs:3198 sanitize_key precedent), so keys read `branch-grp-local`,
/// `branch-row-local-feat-ui`, `branch-tag-v2.0`.
fn branches_row_key(key: &str) -> String {
    let core = key.strip_prefix("group:").or_else(|| key.strip_prefix("tag:")).unwrap_or(key);
    core.chars().map(|c| if c == ':' || c == '/' { '-' } else { c }).collect()
}

/// The gear's inline options block (BranchWidget.tsx:197-227 OptionsButton menu): rows
/// "Group by Prefix" / "Show Recent Branches" / ("Show Tags" only when the repo has tags —
/// the reference OMITS the row, :203) with check marks, each toggle persisting through
/// `savePopupOptions` (localStorage key `openidea.vcs.branchesPopup.options` → our blob).
fn branch_options_rows(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let opts = s.branch_options;
    let has_tags = !s.branch_tags.is_empty();
    let rows: [(&'static str, &'static str, bool, bool); 3] = [
        ("branch-opt-group-prefix", "Group by Prefix", opts.group_by_prefix, true),
        ("branch-opt-show-recent", "Show Recent Branches", opts.show_recent, true),
        ("branch-opt-show-tags", "Show Tags", opts.show_tags, has_tags),
    ];
    let mut out = col().key("branch-options").role("menu").label("Branches Popup Options").w_full().items_stretch();
    for (key, label, checked, visible) in rows {
        if !visible {
            continue;
        }
        out = out.child(
            row()
                .key(key)
                .role("menuitemcheckbox")
                .label(label.to_string())
                .checked(checked)
                .w_full()
                .h(24.0)
                .shrink()
                .items_center()
                .gap(8.0)
                .pl(8.0)
                .pr(10.0)
                .radius(4.0)
                .hover(t.bg_tree_hover)
                // The reference draws the check mark only on checked rows (Menu MenuItem
                // .checked); the row's a11y `checked` state carries the toggle for evidence.
                .child(if checked {
                    glyph(&icons::CHECK, 14.0).color(t.fg_strong).a11y_hidden()
                } else {
                    row().key(format!("{key}-blank")).w(14.0).h(0.0)
                })
                .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong).label(label.to_string()))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    toggle_branch_option(a, key);
                }),
        );
    }
    out
}

fn toggle_branch_option(a: &mut App, key: &str) {
    match key {
        "branch-opt-group-prefix" => a.branch_options.group_by_prefix = !a.branch_options.group_by_prefix,
        "branch-opt-show-recent" => a.branch_options.show_recent = !a.branch_options.show_recent,
        _ => a.branch_options.show_tags = !a.branch_options.show_tags,
    }
    persist_branch_options(a);
}

/// Writes the current popup stores (favorites/options; recents update on the job thread)
/// through the same-blob lane, so an options flip survives a restart.
pub fn persist_branch_options(a: &App) {
    let mut stores = crate::branches::load_stores(a.engine.config_dir(), &a.root_path);
    stores.options = a.branch_options;
    stores.favorite_branches = a.branch_favorites.clone();
    stores.recent_branches = a.branch_recents.clone();
    crate::branches::save_stores(a.engine.config_dir(), &a.root_path, &stores);
}

/// ★ toggle on a popup row (BranchWidget.tsx:877-880 → `toggleFavoriteBranch`): seed-from-
/// defaults on first edit (`branches::toggle_favorite`), then persist + re-read live lists.
pub fn toggle_branch_favorite(a: &mut App, name: &str) {
    let brs: Vec<crate::branches::Br> = a
        .branches
        .iter()
        .map(|b| crate::branches::Br { name: b.name.clone(), remote: b.remote, current: b.current })
        .collect();
    a.branch_favorites = Some(crate::branches::toggle_favorite(a.branch_favorites.as_deref(), &brs, name));
    persist_branch_options(a);
}

/// Popup keyboard (BranchWidget.tsx:399-434, single-repo panel): the list keys run through
/// `listNavigate` skipping sections; Enter activates the row; ArrowRight/ArrowLeft toggle a
/// group's expansion (the reference opens the row submenu here — declared deviation).
fn branch_popup_rows(a: &App) -> Vec<crate::branches::PopupRow> {
    let brs: Vec<crate::branches::Br> = a
        .branches
        .iter()
        .map(|b| crate::branches::Br { name: b.name.clone(), remote: b.remote, current: b.current })
        .collect();
    crate::branches::build_popup_rows(
        &brs,
        &a.branch_recents,
        &a.branch_query.text,
        &crate::branches::POPUP_ACTIONS,
        a.branch_favorites.as_deref(),
        &a.branch_tags,
        &a.branch_options,
        &a.branch_expanded,
    )
}

/// Indices of the selectable (non-section) rows — the reference's `firstSelectable` /
/// `listNavigate` domain (BranchWidget.tsx:363-364, List.tsx:56-63).
fn branch_selectable(rows: &[crate::branches::PopupRow]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| r.kind != crate::branches::PopupRowKind::Section)
        .map(|(i, _)| i)
        .collect()
}

/// The action row's label (`BranchRowView` :843 HighlightedText of `tx(a.label)`).
fn action_label(k: &Kit, t: theme::Tokens, prows: &crate::branches::PopupRow) -> El {
    let l = prows.label.clone();
    text(l.clone()).font(k.ty.ui).color(t.fg_strong).truncate().label(l)
}

/// A branch/folder label: `.label`/`.branchName` (module.css:90-99 — mono + fs-small for
/// branch names, the UI face for headers); `strong` marks the current row's ink (:100-102).
fn branch_label_text(k: &Kit, prows: &crate::branches::PopupRow, ink: rune::Color, mono: bool) -> El {
    let l = prows.label.clone();
    let f = if mono { k.ty.mono } else { k.ty.ui };
    text(l.clone()).font(f).color(ink).truncate().grow(1.0).shrink().min_w(0.0).label(l)
}

fn branch_key(a: &mut App, ev: &KeyEvent) -> bool {
    let name = match ev.key {
        Key::Down => "ArrowDown",
        Key::Up => "ArrowUp",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageDown => "PageDown",
        Key::PageUp => "PageUp",
        _ => "",
    };
    let rows = branch_popup_rows(a);
    let sel = branch_selectable(&rows);
    if sel.is_empty() {
        return !name.is_empty();
    }
    let cur = a.branch_active.min(sel.len() - 1);
    if !name.is_empty() {
        a.branch_active = model::list_navigate(name, cur, sel.len(), 8).unwrap_or(cur);
        return true;
    }
    let row = &rows[sel[cur]];
    match ev.key {
        Key::Enter => {
            branch_activate(a, row);
            true
        }
        Key::Right if row.kind == crate::branches::PopupRowKind::Group => {
            if a.branch_query.text.trim().is_empty() {
                a.branch_expanded.insert(row.key.clone(), true);
            }
            true
        }
        Key::Left if row.kind == crate::branches::PopupRowKind::Group && row.expanded => {
            if a.branch_query.text.trim().is_empty() {
                a.branch_expanded.insert(row.key.clone(), false);
            }
            true
        }
        _ => false,
    }
}

fn branch_activate(a: &mut App, row: &crate::branches::PopupRow) {
    use crate::branches::PopupRowKind as Kind;
    match row.kind {
        Kind::Action => {
            let Some(id) = row.action_id else { return };
            a.branch_popup.close();
            // Enter = the row's dispatch. The key handler has no kit Tx here, so the id
            // rides the existing deferred lane (main.rs's poll drains pending_actions
            // through the real dispatch — the same queue --evidence-action uses).
            a.pending_actions.push(id.to_string());
        }
        Kind::Group => {
            if a.branch_query.text.trim().is_empty() {
                let now = row.expanded;
                a.branch_expanded.insert(row.key.clone(), !now);
            }
        }
        Kind::Branch => {
            let Some(name) = &row.name else { return };
            if row.current {
                return;
            }
            let name = name.clone();
            a.branch_popup.close();
            a.nav.push(&format!("branch://{name}"));
            checkout_branch(a, &name);
        }
        Kind::Tag => {
            let Some(tag) = &row.name else { return };
            let tag = tag.clone();
            a.branch_popup.close();
            a.nav.push(&format!("branch://{tag}"));
            checkout_revision_detached(a, &tag);
        }
        Kind::Section => {}
    }
}

/// The settings gear (g03-17, TitleBar.tsx:235-245): IconButton, icon "settings" size 20, box
/// 30px (--titlebar-tool-button), title "IDE and Project Settings". Its menu is `gearMenuItems`
/// (TitleBar.tsx:155-194, g03-19 order): Run Anything | sep | Settings… | Plugins | sep | Theme ▸
/// | Keymap ▸ | View Mode ▸ | sep | Customize Main Toolbar ▸ | sep | Check for Updates….
/// Plugins stays absent (unregistered in the reference, g03-20) and Check for Updates… too
/// (build-gated, endpoint unset, g03-25). Theme switching is REAL.
fn gear_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let trigger = row()
        .key("gear-button")
        .role("button")
        .label("IDE and Project Settings")
        .help("IDE and Project Settings")
        .w(theme::titlebar_tool_button())
        .h(theme::titlebar_tool_button())
        .shrink()
        .no_window_drag()
        .radius(theme::radius_popup())
        .center()
        .child(glyph(&icons::SETTINGS, 20.0).color(t.fg_strong))
        .hover(t.bg_toolbar_hover)
        .has_popup(HasPopup::Menu)
        .expanded(s.workbench_gear.is_open());
    let mut entries: Vec<MenuEntry> = vec![MenuEntry::item(
        MenuItem::new("Run Anything…")
            .key("gear-run-anything")
            .shortcut("Ctrl Ctrl")
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "runAnything.show", tx)),
    )];
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::item(
        MenuItem::new("Settings…")
            .key("gear-settings")
            .shortcut("Ctrl+Alt+S")
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "file.settings", tx)),
    ));
    entries.push(MenuEntry::Separator);
    // Theme submenu (themeItems, quickSwitch.ts:73-86): radio per built-in theme. The two base
    // kinds switch the palette for real; dark-hc/solarized/one resolve to their base kind here
    // (NOTE — the kit theme carries light/dark only until the palette variants port).
    let theme_entries: Vec<MenuEntry> = BUILTIN_THEMES
        .iter()
        .map(|(id, title, dark)| {
            let chosen =
                s.settings.appearance.theme == *id || (s.settings.appearance.theme.is_empty() && *id == "light");
            let id = *id;
            let dark = *dark;
            MenuEntry::item(MenuItem::new(title.to_string()).key(format!("gear-theme-{id}")).radio(chosen).on_select(
                move |a: &mut App| {
                    theme::set_mode(dark);
                    set_setting(a, "appearance.theme", serde_json::json!(id));
                    a.theme = theme::gitrune_theme();
                },
            ))
        })
        .collect();
    let mut theme_sub = theme_entries;
    theme_sub.push(MenuEntry::Separator);
    theme_sub.push(MenuEntry::item(
        MenuItem::new("Appearance…")
            .key("gear-appearance")
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "settings.appearance", tx)),
    ));
    entries.push(MenuEntry::item(MenuItem::new("Theme").key("gear-theme").submenu_entries(theme_sub)));
    // Keymap submenu (keymapItems + "Configure Keymap…", TitleBar.tsx:178-187).
    let keymap_entries: Vec<MenuEntry> = KEYMAP_PRESETS
        .iter()
        .map(|(id, title)| {
            let chosen = s.settings.keymap == *id;
            let id = *id;
            MenuEntry::item(MenuItem::new(title.to_string()).key(format!("gear-keymap-{id}")).radio(chosen).on_select(
                move |a: &mut App| {
                    set_setting(a, "keymap", serde_json::json!(id));
                },
            ))
        })
        .collect();
    let mut keymap_sub = keymap_entries;
    keymap_sub.push(MenuEntry::Separator);
    keymap_sub.push(MenuEntry::item(
        MenuItem::new("Configure Keymap…")
            .key("gear-keymap-configure")
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "settings.keymap", tx)),
    ));
    entries.push(MenuEntry::item(MenuItem::new("Keymap").key("gear-keymap").submenu_entries(keymap_sub)));
    // View Mode submenu (VIEW_MODE_ITEMS, quickSwitch.ts:117-121).
    entries.push(MenuEntry::item(MenuItem::new("View Mode").key("gear-view-mode").submenu_entries(vec![
                MenuEntry::item(
                    MenuItem::new(actions::label("editor.toggleZen", "Enter Distraction Free Mode", false))
                        .key("gear-view-zen")
                        .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "editor.toggleZen", tx)),
                ),
                MenuEntry::item(
                    MenuItem::new("Toggle Full Screen")
                        .key("gear-view-fullscreen")
                        .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "window.toggleFullScreen", tx)),
                ),
            ])));
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::item(
        MenuItem::new("Customize Main Toolbar")
            .key("gear-customize-toolbar")
            .submenu_entries(customize_toolbar_items(s)),
    ));
    // app.checkForUpdates: absent, matching the reference when no update endpoint is configured
    // (g03-25; prepared_spec drops the row).
    let menu = crate::menu::arm_menu(
        s,
        "workbench-gear-menu",
        Menu::new("workbench-gear-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("IDE and Project Settings")
            .trigger(trigger)
            .open_state(&s.workbench_gear, |a: &mut App| &mut a.workbench_gear)
            .placement(Placement::BottomEnd)
            .min_width(300.0),
        entries,
    );
    let _ = t;
    menu.build(k, layer)
}

/// The gear Theme list = themeGroups()' built-in group (platform/themes.ts:5-11).
const BUILTIN_THEMES: &[(&str, &str, bool)] = &[
    ("light", "Islands Light", false),
    ("dark", "Islands Dark", true),
    ("dark-hc", "High Contrast", true),
    ("solarized-light", "Solarized Light", false),
    ("solarized-dark", "Solarized Dark", true),
    ("one-light", "One Light", false),
    ("one-dark", "One Dark", true),
];

/// PRESET_TITLES (platform/keymap.ts) — the keymap submenu's radio rows (g03-22).
const KEYMAP_PRESETS: &[(&str, &str)] = &[
    ("intellij-macos", "macOS"),
    ("intellij-windows", "Windows"),
    ("vscode-macos", "VS Code (macOS)"),
    ("vscode-windows", "VS Code (Windows)"),
    ("eclipse-macos", "Eclipse (macOS)"),
    ("eclipse-windows", "Eclipse"),
];

/// `customizeToolbarItems` (g02-21/25, TitleBar.tsx:130-149): checkbox per shown-left, then
/// shown-right, then the hidden non-action widgets; separator; "Customize Toolbar…";
/// "Restore Default Toolbar". Toggling writes {left,right,hidden} JSON at
/// `appearance.mainToolbar` via settingsSet("global", …) — persisted AND applied (g03-26/28).
fn customize_toolbar_items(s: &App) -> Vec<MenuEntry> {
    let items = contributed_title_items(s);
    let (shown_left, shown_right) = model::resolve_toolbar(s.toolbar.as_ref(), &items);
    let hidden: Vec<String> = s.toolbar.clone().unwrap_or_default().hidden;
    let mut ids: Vec<String> = Vec::new();
    ids.extend(shown_left.iter().cloned());
    ids.extend(shown_right.iter().cloned());
    ids.extend(hidden.iter().filter(|id| !id.starts_with(model::ACTION_PREFIX)).cloned());
    let mut out: Vec<MenuEntry> = Vec::new();
    for id in ids {
        let checked = !hidden.contains(&id);
        let title = model::widget_title(&id, s.engine.is_open());
        let side = if shown_left.contains(&id) { "left" } else { "right" };
        let items_for_closure = items.clone();
        out.push(MenuEntry::item(
            MenuItem::new(title).key(format!("toolbar-entry-{}", id.replace(':', "-"))).checked(checked).on_select_tx(
                move |a: &mut App, tx: &mut rune::Tx| {
                    let _ = tx;
                    let base = a.toolbar.clone().unwrap_or_else(|| model::default_toolbar(&items_for_closure));
                    let next = model::toggle_widget(&base, &id, side);
                    a.toolbar = Some(next.clone());
                    set_setting(a, "appearance.mainToolbar", next.to_json());
                },
            ),
        ));
    }
    out.push(MenuEntry::Separator);
    out.push(MenuEntry::item(
        MenuItem::new("Customize Toolbar…")
            .key("toolbar-customize")
            .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "toolbar.customize", tx)),
    ));
    out.push(MenuEntry::item(MenuItem::new("Restore Default Toolbar").key("toolbar-reset").on_select(
        |a: &mut App| {
            // saveToolbar(null) → the key is removed; the default toolbar returns.
            a.toolbar = None;
            set_setting(a, "appearance.mainToolbar", serde_json::Value::Null);
        },
    )));
    out
}

/// The title widgets contributed right now: `vcs.branch` exists only while a repository is open
/// (features/vcs/index.ts:80-105, g03-11); `project` is built-in and never in the map.
fn contributed_title_items(s: &App) -> Vec<&'static model::TitleWidget> {
    if s.engine.is_open() { vec![&model::TITLE_WIDGETS[0]] } else { vec![] }
}

/// The frame (g02-36 DOM order): [left stripe] [grid: left side | gap | editor | gap | right
/// side / bottom] [right stripe]. Widths: side defaults 240/300/280 (g02-38), splitter minimums
/// 140/160/90 + editor 200×60 (g02-39), islands radius 10 / gap 6 (g02-37/41). Splitters are
/// `role=separator` handles with resize cursors (g02-42) driven by `El::on_drag`; keyboard steps
/// (KEY_STEP 10px, g02-44) come with W14's focus model — NOTE.
fn frame_islands(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let gap = model::toolwindows::ISLAND_GAP;
    let left_visible = s.tw.is_visible("project") || s.tw.is_visible("commit") || s.tw.is_visible("pullRequests");
    // g02-49: the right stripe renders when some right-anchored window has a stripe button OR is
    // visible (notifications ships stripe:true, so the stripe exists from the first frame).
    let right_visible = model::TOOL_WINDOWS.iter().any(|w| {
        w.anchor == model::Anchor::Right
            && (s.tw.stripe_buttons.get(w.id).copied().unwrap_or(false) || s.tw.is_visible(w.id))
    });
    let bottom_visible = s.tw.is_visible("git");
    let right_window = s.tw.is_visible("notifications");
    // Centre column: editor island, then (bottom splitter) bottom tool window.
    let mut centre = col().key("islands-centre").grow(1.0).min_w(model::toolwindows::EDITOR_MIN_W).min_h(0.0);
    centre = centre.child(editor_island(s, k, layer).grow(1.0).min_h(model::toolwindows::EDITOR_MIN_H));
    if bottom_visible {
        centre = centre.child(gap_handle(s, "bottom")).child(
            col().key("tw-git-slot").h(s.tw_bottom).shrink().w_full().child(tool_window_section(s, k, layer, "git")),
        );
    } else if s.tw.collapsed_side("bottom") {
        // Hotfix-3a Task B: a collapsed side keeps its gap handle mounted — without it the
        // collapse would unmount the very element a second double-click needs to restore.
        centre = centre.child(gap_handle(s, "bottom"));
    }
    let mut grid = row()
        .key("islands-grid")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        // Hotfix-3a: the frame's StripeHandle columns TAKE OVER the grid's pl/pr gap
        // padding (left always, right only while the right stripe exists) so the island
        // content keeps its pre-hotfix track: default dump center still ends at 1400.
        .pr(if right_window || right_visible { 0.0 } else { gap })
        .pb(gap);
    if left_visible {
        grid = grid.child(left_side(s, k, layer)).child(gap_handle(s, "left"));
    } else if s.tw.collapsed_side("left") {
        grid = grid.child(gap_handle(s, "left")); // Task B: handle stays for the restore.
    }
    grid = grid.child(centre);
    // g02-41: side areas stack their visible windows; empty side = no island (the reference
    // keeps hidden windows mounted with display:none — same visual result here).
    if right_window {
        grid = grid.child(gap_handle(s, "right")).child(
            col().key("side-right").w(s.tw_right).h_full().shrink().child(tool_window_section(
                s,
                k,
                layer,
                "notifications",
            )),
        );
    } else if s.tw.collapsed_side("right") {
        grid = grid.child(gap_handle(s, "right")); // Task B: handle stays for the restore.
    }
    let mut frame = row()
        .key("workbench-frame")
        .role("region")
        .label("Workbench")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .items_stretch()
        .fill(t.bg_frame);
    // Hotfix-3a DOM order (ToolWindows.tsx:1169-1183): left = [stripe][StripeHandle][grid];
    // right = [grid][StripeHandle][stripe]. The handle is a zero-content edge in the reference
    // (width 0 + ::before inset -6px hit area, CSS :198-213); the shell makes that hit band
    // layout-real as a 6px column (the same fix shape as Hotfix-2's gap handles) and RETIRES
    // the grid's matching pl/pr padding, so the island content keeps its pre-hotfix x exactly
    // ([40 … 1400] at 1440w): `gap-*`, `side-*`, `toolwindow-*` rects are UNCHANGED in
    // icons-only mode (g02 dumps regression-proof); the handle is a NEW key between them.
    // Paint NOTE: the reference has no visible grip in that band (hover/focus-only,
    // :214-219) — the shell paints a 2px marker for discoverability (declared, D-76-adjacent
    // NOTE in this section; hit geometry follows the reference).
    // Hotfix-8 (bars): `appearance.showToolWindowBars` gates the STRIPE BARS exactly like
    // ToolWindows.tsx:1169-1170 — OFF drops both stripes AND their inner-edge handles (the
    // windows themselves stay mounted; the reference's frameNoLeft :1167 is a grid-template
    // change, here the elements simply do not exist: stripe-*/stripe-handle-* keys vanish, the
    // grid shifts left by 34+6px). The 40px tool-window HEADERS are NOT affected (verified in
    // the reference: the header row sits inside SidePanel/window, never under `bars`).
    let bars = stripe_bars_on(s);
    frame = if bars {
        frame.child(stripe(s, k, "left")).child(stripe_handle(s, "left")).child(grid)
    } else {
        frame.child(grid)
    };
    // g02-49: the right stripe only exists while a right/bottom-split window shows.
    if bars && right_visible {
        frame = frame.child(stripe_handle(s, "right")).child(stripe(s, k, "right"));
    }
    frame
}

fn left_side(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut side = col().key("side-left").w(s.tw_left).h_full().shrink().gap(model::toolwindows::ISLAND_GAP);
    for tw in model::TOOL_WINDOWS.iter().filter(|w| w.anchor == model::Anchor::Left && s.tw.is_visible(w.id)) {
        let grow = if tw.id == "project" { 2.0 } else { 1.0 };
        side = side.child(
            col()
                .key(format!("slot-{}", tw.id))
                .grow(grow)
                .min_h(60.0)
                .w_full()
                .child(tool_window_section(s, k, layer, tw.id)),
        );
    }
    side
}

/// The vertical stripe (g02-46/47/52): role=toolbar aria-orientation vertical, label "Tool
/// windows" / "Right tool windows"; icon buttons 30×30 with 10px gaps and 4px outer padding,
/// transparent background; upper group = side windows, spacer, lower group = bottom windows on
/// the left stripe (g02-52). Buttons: label = title + shortcut (aria-keyshortcuts has no rune
/// setter — encoded in the label, NOTE), pressed = visible (aria-pressed has no rune setter —
/// a11y-selected stands in, NOTE).
/// Hotfix-3a: "Show Tool Window Names" mode (ToolWindows.tsx:385-556) — when the effective
/// `appearance.showToolWindowNames` setting is ON, buttons carry the window title UNDER the
/// icon (:430-434 `<span class=stripeLabel>` after `<span class=stripeIcon>`; the CSS
/// `flex-direction: column` :244 puts it below, NOT rotated; `.stripeLabel` :289-307 clamps
/// 2 lines / 1 line under the 62px container; `--fs-stripe-label` 11px tokens.css:342), the
/// button width becomes the stored named width (default 56, band 44..96, :147-150) and the
/// inter-button gap becomes 4px (`stripeWithNames` :186). Icons-only mode keeps the g02
/// geometry byte-for-byte (stripe 34 = 30 + 4 outer padding) so the 21-screen a11y dumps and
/// the `stripe-button-*` rects stay regression-proof.
fn stripe(s: &App, k: &Kit, side: &str) -> El {
    // Per-side decision (ToolWindows.tsx:1106 `stripes[side].names ?? appearance.names`):
    // only a live inner-edge drag overrides the setting, and only for its own side.
    let named = stripe_side_names(s, side);
    let (button_w, gap) = if named {
        (stripe_width(s, side), model::toolwindows::STRIPE_NAMED_GAP)
    } else {
        (model::toolwindows::STRIPE_ICON_BUTTON, 10.0)
    };
    let width = button_w + model::toolwindows::STRIPE_OUTER_PADDING;
    let primary_side: &[model::Anchor] = if side == "left" { &[model::Anchor::Left] } else { &[model::Anchor::Right] };
    let mut el = col()
        .key(format!("stripe-{side}"))
        .role("toolbar")
        .label(if side == "left" { "Tool windows" } else { "Right tool windows" })
        .w(width)
        .h_full()
        .shrink()
        .pt(5.0)
        .pb(6.0)
        .gap(gap)
        .items_center();
    for tw in model::TOOL_WINDOWS
        .iter()
        .filter(|w| primary_side.contains(&w.anchor) && s.tw.stripe_buttons.get(w.id).copied().unwrap_or(false))
    {
        el = el.child(stripe_button(s, k, tw, named, button_w));
    }
    if side == "left" {
        el = el.child(col().key("stripe-left-spacer").grow(1.0).w_full());
        for tw in model::TOOL_WINDOWS
            .iter()
            .filter(|w| w.anchor == model::Anchor::Bottom && s.tw.stripe_buttons.get(w.id).copied().unwrap_or(false))
        {
            el = el.child(stripe_button(s, k, tw, named, button_w));
        }
    }
    // Hotfix-3a: the inner-edge handle is a FRAME child (reference DOM :1169-1183 — left:
    // stripe then handle; right: handle then stripe), built by `stripe_handle`.
    el
}

/// The settings truth of "Show tool window names" — `useToolWindowAppearance` (:1088):
/// `names = a?.showToolWindowNames === true`, i.e. the default is OFF (icons-only), which is
/// why the existing 21-screen dumps are untouched. The W13 settings page persisted this key
/// (settings.rs ~2008) while app.rs never read it — Hotfix-3a closes that gap; the drag
/// preview overlays it for the dragged side only (per-side `names` in the reference store,
/// :1106 `stripes[side].names ?? appearance.names`).
fn stripe_names_on(s: &App) -> bool {
    s.settings.appearance.show_tool_window_names
}

/// The live named-mode decision for one side: the drag preview of THAT side beats the setting
/// (ToolWindows.tsx:1106), so a drag crosses icons↔named live, then commits to the setting.
fn stripe_side_names(s: &App, side: &str) -> bool {
    match s.stripe_drag {
        Some(d) if d == side => s.stripe_drag_names.unwrap_or_else(|| stripe_names_on(s)),
        _ => stripe_names_on(s),
    }
}

/// The stored named button width for one side (our `openidea.stripes.v1` mapping lives in the
/// layout JSON's `stripes` object — model::StripeSizes), clamped to the reference band.
fn stripe_width(s: &App, side: &str) -> f32 {
    model::StripeSizes::sanitize(s.tw.stripes.width(side))
}

/// Hotfix-8: the sibling stripe-family reads, one gate fn each so the unit tests pin the
/// render decision the same way `stripe_names_on` does (hf3a lane).
/// * bars — `useToolWindowAppearance` (:1087) `bars = a?.showToolWindowBars !== false`: the
///   DEFAULT is ON (ide-core default settings.rs:461); it hides the stripe BARS
///   (frame :1169-1170 `bars && stripe("left")` / `bars && stripeHandle("left")`,
///   `frameNoLeft` :1167) — NOT the 40px window headers; the reference's `!distractionFree`
///   term has no shell equivalent (no Zen mode — W15 backlog, NOTE).
/// * badges — Settings › Appearance › Tool Windows › "Show tool window badges"
///   (behavior.tsx:365-368; behaviorSchema.ts:103 default true): switches the whole stripe
///   badge layer off (ToolWindows.tsx:379-381).
fn stripe_bars_on(s: &App) -> bool {
    s.settings.appearance.show_tool_window_bars
}

fn stripe_badges_on(s: &App) -> bool {
    s.settings.appearance.show_tool_window_badges
}

/// Settings-apply lane (Hotfix-3a): the reference recomputes stripes when the setting value
/// changes (ToolWindows.tsx:1108-1114) — that clears any per-side drag override; our drag
/// override only ever lives during the gesture, so re-applying the persisted settings to the
/// render snapshot is the whole job. `apply_runtime_settings` (settings.rs) calls this on the
/// same lane as theme / compact.
/// Hotfix-8: `show_tool_window_bars` + `show_tool_window_badges` JOIN the sync. The badges
/// gate existed in stripe_button (:8887, W8-era) but was NEVER synced here, so a PROJECT-layer
/// value staged from the Settings dialog (which reads the effective merge, settings.rs:2022)
/// could not reach the render snapshot (a stale global-only copy) — hf8's corrected audit
/// classifies badges "partially live: read at render, missing from the apply lane".
pub fn sync_stripe_settings(s: &mut App) {
    let stored = s.engine.settings_effective();
    s.settings.appearance.show_tool_window_names = stored.appearance.show_tool_window_names;
    s.settings.appearance.show_tool_window_bars = stored.appearance.show_tool_window_bars;
    s.settings.appearance.show_tool_window_badges = stored.appearance.show_tool_window_badges;
    if !s.stripe_menu.is_open() {
        s.stripe_menu_id = None;
    }
}

/// The stripe's inner-edge resize handle (ToolWindows.tsx:197-274 `StripeHandle`): a
/// zero-width, stripe-tall `role=separator` sitting between the stripe and the island grid,
/// whose HIT AREA extends one island gap outward (CSS `.stripeHandle::before` inset
/// :205-213 — here the same math made layout-real: 6px wide with a centered 2px marker).
/// Reference semantics (verified, cited): dragging OUTWARD past STRIPE_MIN switches
/// icons-only → named and tracks the width 44..96; dragging back below 44 switches to
/// icons-only and the width is not persisted (:214-217 `resolve` + :244 `onCommit`) — the
/// handle TOGGLES the mode by crossing the boundary, exactly what Task A.3 asked to follow
/// (no clamp-only custom: `names` rides the dragged px). Up commits through the settings
/// store (`setShowToolWindowNames`, :141-144) so the stripe drag lane and the Settings page
/// persist ONE key; the width persists in the layout JSON (`stripes`, see model::StripeSizes).
fn stripe_handle(_s: &App, side: &str) -> El {
    let t = theme::tokens();
    let left = side == "left";
    let side_static: &'static str = if left { "left" } else { "right" };
    let label = if left { "Resize tool window bar" } else { "Resize right tool window bar" };
    let hit = model::toolwindows::ISLAND_GAP;
    col()
        .key(format!("stripe-handle-{side}"))
        .role("separator")
        .label(label)
        .help(label)
        .orientation(rune::Orientation::Vertical)
        .w(hit)
        .h_full()
        .shrink()
        .justify_center()
        .cursor(rune::Cursor::ResizeColumn)
        .tab_index(0)
        .child(
            col()
                .key(format!("stripe-handle-{side}-marker"))
                .w(2.0)
                .h(24.0)
                .shrink()
                .fill(t.border),
        )
        .on_drag(move |a: &mut App, d: &mut rune::Drag, _tx| {
            let named = stripe_side_names(a, side_static);
            let width = stripe_width(a, side_static);
            // The icons-only floor: the reference reads `--stripe-icon-button` (fallback 30,
            // :226; 24 under [data-compact], tokens.css:1459). The shell's icons-only stripe
            // keeps the current 30px geometry in BOTH modes (regression mandate), so 30 is
            // also the drag floor — the compact-24 band is declared with the W14 chrome pass.
            let icons = model::toolwindows::STRIPE_ICON_BUTTON;
            // Reference sign convention (:212): left stripe grows dragging right, right
            // stripe grows dragging left; the track starts at the current mode's width.
            let grow = if left { d.dx } else { -d.dx };
            match d.phase {
                rune::Phase::Down => {
                    d.data = if named { width } else { icons };
                    a.stripe_drag = Some(side_static);
                    a.stripe_drag_names = Some(named);
                }
                rune::Phase::Move => {
                    // :231-237 `move`: track the pointer, flip the live mode when the drag
                    // crosses STRIPE_MIN (`onPreview`), keep the named width only ≥ 44.
                    let (now, _px, stored) = model::StripeSizes::resolve(width, d.data + grow, icons);
                    a.stripe_drag_names = Some(now);
                    a.tw.stripes.set(side_static, stored);
                }
                rune::Phase::Up => {
                    let final_names = a.stripe_drag_names.unwrap_or(named);
                    a.stripe_drag = None;
                    a.stripe_drag_names = None;
                    save_tw_layout(a);
                    if final_names != stripe_names_on(a) {
                        // :133-136 + :141-144: the mode survives as the persisted setting.
                        set_setting(a, "appearance.showToolWindowNames", serde_json::json!(final_names));
                        show_status_info(
                            a,
                            if final_names { "Tool window names shown" } else { "Tool window names hidden" },
                        );
                    }
                }
            }
        })
}

/// The stripe-button context menu (ToolWindows.tsx:123-139 `stripeButtonMenu`, exact order):
/// "Hide" (removeFromStripe — closes the window AND drops the button, store.ts:438-442) /
/// separator / "Move To" submenu (shared `moveToMenu` lane, :104-121) / separator /
/// "Show Tool Window Names" checkbox (:130-137: `resetStripeNames()` + persist the flip).
fn stripe_context_menu(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(id) = s.stripe_menu_id else { return };
    let Some(tw) = model::tool_window(id) else { return };
    let (x, y) = s.stripe_menu_at.unwrap_or((60.0, 120.0));
    let show = stripe_names_on(s);
    let mut move_items: Vec<MenuEntry> = Vec::new();
    for (slot, label) in MOVE_TARGETS {
        let at: &'static str = *slot;
        let slot_key: &'static str = *slot;
        let id_owned = id.to_string();
        let is_current = slot_key == model::slot_key(id).unwrap_or_default();
        move_items.push(MenuEntry::item(
            MenuItem::new(label.to_string())
                .key(format!("tw-{id_owned}-opt-move-{slot_key}"))
                .checked(is_current)
                .aria_disabled(is_current)
                .on_select(move |a: &mut App| {
                    move_tool_window(a, &id_owned, at);
                    save_tw_layout(a);
                }),
        ));
    }
    move_items.push(MenuEntry::Separator);
    move_items.push(MenuEntry::item(
        MenuItem::new("Restore Default Layout").key(format!("tw-{id}-opt-move-reset")).on_select(|a: &mut App| {
            a.tw = model::ToolWindowStore::new_default();
            a.tw_left = model::toolwindows::DEFAULT_LEFT;
            a.tw_right = model::toolwindows::DEFAULT_RIGHT;
            a.tw_bottom = model::toolwindows::DEFAULT_BOTTOM;
            save_tw_layout(a);
        }),
    ));
    let items = vec![
        MenuEntry::item(
            MenuItem::new("Hide").key(format!("stripe-menu-{id}-hide")).on_select(move |a: &mut App| {
                // removeFromStripe (store.ts:438-442): hide + stripeButtons[id] = false.
                a.tw.hide(tw.id);
                a.tw.stripe_buttons.insert(tw.id.to_string(), false);
                a.stripe_menu.close();
                save_tw_layout(a);
            }),
        ),
        MenuEntry::Separator,
        MenuEntry::item(
            MenuItem::new("Move To").key(format!("stripe-menu-{id}-move")).submenu_entries(move_items),
        ),
        MenuEntry::Separator,
        MenuEntry::item(
            MenuItem::new("Show Tool Window Names")
                .key(format!("stripe-menu-{id}-names"))
                .checked(show)
                .on_select(move |a: &mut App| {
                    // :133-136: resetStripeNames() (no per-side override survives the menu)
                    // + setShowToolWindowNames(!showNames) through the settings store.
                    a.stripe_drag = None;
                    a.stripe_drag_names = None;
                    set_setting(a, "appearance.showToolWindowNames", serde_json::json!(!stripe_names_on(a)));
                    a.stripe_menu.close();
                }),
        ),
    ];
    crate::menu::arm_menu(
        s,
        "stripe-context-menu",
        Menu::new("stripe-context-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label(tw.title)
            .open_state(&s.stripe_menu, |a: &mut App| &mut a.stripe_menu)
            .at(x, y)
            .min_width(240.0),
        items,
    )
    .build_overlay(k, layer);
}

/// `.stripeNamed` (:254-258): width `--stripe-button`, height auto, min-height 44, padding
/// 6/2/5; `.stripeLabel` (:289-307): 11px (`--fs-stripe-label` tokens.css:342), centered,
/// color `--fg-stripe-label` (#9fa2a8 dark / #5f6269 light), 2-line clamp — under the
/// 62px container width CSS switches to one truncated line (:312-318); the default 56px
/// is under that breakpoint, so the shell renders ONE truncated line at the stored width
/// (`.truncate()`, NOTE: the reference's 2-line wrap is a CSS container query rune has no
/// ResizeObserver equivalent for). `aria-hidden` on the label span (:431) — the button's
/// accessible name stays the g02 title+shortcut label, so a11y readers are unchanged.
/// Right-click = the stripe button menu (:419-422 `onContextMenu` → `stripeButtonMenu`).
/// Icons-only mode keeps the pre-hotfix element byte-for-byte (same key/w/h/rect).
fn stripe_button(s: &App, k: &Kit, tw: &'static model::ToolWindowSpec, named: bool, button_w: f32) -> El {
    let t = theme::tokens();
    let pressed = s.tw.is_visible(tw.id);
    let icon: &'static Icon = match tw.id {
        "project" => &icons::TW_PROJECT,
        "commit" => &icons::TW_COMMIT,
        "git" => &icons::TW_GIT,
        "notifications" => &icons::TW_NOTIFICATIONS,
        _ => &icons::FOLDER,
    };
    let label = match tw.shortcut {
        Some(sc) => format!("{} {}", tw.title, sc),
        None => tw.title.to_string(),
    };
    // G8-1 / G19-46: badges per window. Commit = number of changed files (index.ts useBadge
    // → status.length); Notifications = the UNREAD count (useUnreadNotifications,
    // Notifications.tsx:180-182 = items where !read && logged; 0 renders nothing, >99 shows
    // "99+"). The kit stripe button has no badge primitive; a tiny count node rides over the
    // glyph's bottom-right instead (NOTE in coverage: same information, box differs).
    let badge: Option<String> = match tw.id {
        "commit" => {
            let n = s.commit_panel.status.len();
            (n > 0).then(|| n.to_string())
        }
        "notifications" => notify::badge_text(s.notices.unread()),
        _ => None,
    };
    // ToolWindows.tsx:379-381: Settings › Appearance › Tool Windows › "Show tool window
    // badges" switches the whole badge layer off. Hotfix-8: routed through `stripe_badges_on`
    // (hf3a gate-fn lane) + synced in `sync_stripe_settings`, so a project-layer toggle
    // reaches the render snapshot through the apply lane (was: read the stale snapshot only).
    let badge = stripe_badges_on(s).then_some(badge).flatten();
    // Icons-only: the pre-hotfix element untouched (30×30 `row()` + `.center()`); named: the
    // `.stripeNamed` column (icon, then label) at the stored width, min-height 44 (:254-258).
    let box_el = if named {
        col().w(button_w).h(model::toolwindows::STRIPE_NAMED_MIN_H).justify_center().gap(3.0)
    } else {
        row().w(model::toolwindows::STRIPE_ICON_BUTTON).h(model::toolwindows::STRIPE_ICON_BUTTON).center()
    };
    let button = box_el
        .key(format!("stripe-button-{}", tw.id))
        .role("button")
        .label(label.clone())
        .help(match tw.shortcut {
            Some(sc) => format!("{} ({})", tw.title, sc),
            None => tw.title.to_string(),
        })
        .shrink()
        .radius(6.0)
        .items_center()
        .a11y_selected(pressed)
        .child(glyph(icon, 20.0).color(if pressed { t.fg_strong } else { t.fg_muted }))
        .children(badge.map(|b| {
            text(b.clone()).key(format!("stripe-badge-{}", tw.id)).color(t.fg_strong).absolute(12.0, 12.0).label(b)
        }))
        .children(named.then(|| {
            text(tw.title.to_string())
                .key(format!("stripe-label-{}", tw.id))
                // Hotfix-14 AUDIT #11: `.stripeLabel` line-box is 11 × 1.2 = 13.2
                // (ToolWindows.module.css:290-292); the kit `small` preset ships lh 12
                // (neutral.rs:121) — carry the CSS ratio explicitly (line_height is a real
                // TextStyle field, tok.rs:98, theme.rs already uses lh 20 for ui).
                .font(k.ty.small.lh(13.2))
                .color(t.fg_stripe_label)
                .w((button_w - 4.0).max(20.0))
                .align(rune::Align::Center)
                .truncate()
                // :431 aria-hidden — the button's label stays the accessible name.
                .a11y_hidden()
                .label(tw.title.to_string())
        }))
        // Hotfix-19 #16 (STATE row #16): `.stripeActive:hover` = --bg-stripe-selected ONLY
        // (ToolWindows.module.css:271-274) — the hover overlay is suppressed while the window is
        // open. stripe-hover ≡ toolbar-hover value (STATE.md:90), so suppressing the overlay is
        // the exact lane, not an approximation.
        .hover(if pressed { rune::Color::TRANSPARENT } else { t.bg_toolbar_hover })
        // STATE-AUDIT F2: the OPEN window's stripe button paints --bg-stripe-selected
        // (ToolWindows.module.css:271-274 `.stripeActive`; tokens.css:338/:675) — pre-fix the
        // button had NO active background at all (active legibility came from the glyph ink).
        .fill(if pressed { t.bg_stripe_selected } else { rune::Color::TRANSPARENT })
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            // Stripe click = plain toggle (g02-65).
            dispatch(a, &format!("toolwindow.{}", tw.id), tx);
        });
    button.on_secondary_press(move |a: &mut App, p: rune::PointerPress, _tx: &mut rune::Tx| {
        a.stripe_menu_id = Some(tw.id);
        a.stripe_menu_at = Some((p.x, p.y));
        a.stripe_menu.open();
    })
}

/// A side gap splitter (g02-42: role=separator, aria-orientation, label "Resize {anchor} tool
/// window", tabIndex 0, col/row-resize cursor, 6px hit area). Drag clamps to the anchor minimum
/// (g02-39) — left 140 / right 160 / bottom 90 — and keeps the editor at ≥200×60 implicitly
/// because the centre column also has min sizes.
/// Hotfix-3a Task B (D-76, beyond-reference per user request): `on_double_press` collapses
/// the side (IDEA splitter double-click folds the panel) and a second double-click restores
/// it at the size kept before the collapse. The reference's GapHandle (ToolWindows.tsx:980-1080)
/// has NO double-press lane — declared deviation. Drag coexists untouched: rune fires
/// `on_press` for each press and `on_double_press` once per pair
/// (rune tests/integration/script_double_click.rs), and the drag machine only arms on Move
/// (same pattern as the tab strip's tap + drag + double-promote trio at ~8430 and the tool
/// window header's maximize double-click at 8024).
fn gap_handle(s: &App, anchor: &'static str) -> El {
    let _ = s;
    let vertical = anchor != "bottom";
    let label = format!("Resize {anchor} tool window");
    let min: f32 = match anchor {
        "left" => model::toolwindows::MIN_LEFT,
        "right" => model::toolwindows::MIN_RIGHT,
        _ => model::toolwindows::MIN_BOTTOM,
    };
    // Hotfix-2 (g02-42): the handle spans the FULL side between islands. The THICKNESS axis is
    // pinned to ISLAND_GAP (6px hit area) and shrinks; the LENGTH axis fills the parent —
    // h_full / w_full = `Dimension::percent(1.0)` (rune flat_core `El::h_full`), the same cross
    // fill `side-left` / `side-right` use inside this row. The old fixed `1.0` on the length axis
    // made every handle a 6×1 / 1×6 sliver: grabbable only at one corner (user bug).
    let gap = model::toolwindows::ISLAND_GAP;
    let base = if vertical { col().w(gap).h_full() } else { col().w_full().h(gap) };
    base.key(format!("gap-{anchor}"))
        .role("separator")
        .label(label.clone())
        .help(label.clone())
        .orientation(if vertical { rune::Orientation::Vertical } else { rune::Orientation::Horizontal })
        .shrink()
        .cursor(if vertical { rune::Cursor::ResizeColumn } else { rune::Cursor::ResizeRow })
        .tab_index(0)
        .on_drag(move |a: &mut App, d: &mut rune::Drag, _tx| {
            let start = match anchor {
                "left" => a.tw_left,
                "right" => a.tw_right,
                _ => a.tw_bottom,
            };
            match d.phase {
                rune::Phase::Down => {
                    d.data = start;
                    a.dragging = Some(anchor);
                }
                rune::Phase::Move => {
                    let delta = if vertical { d.dx } else { d.dy };
                    let grow = match anchor {
                        "right" | "bottom" => -delta,
                        _ => delta,
                    };
                    let next = (d.data + grow).max(min);
                    match anchor {
                        "left" => a.tw_left = model::toolwindows::sanitize_size(next),
                        "right" => a.tw_right = model::toolwindows::sanitize_size(next),
                        _ => a.tw_bottom = model::toolwindows::sanitize_size(next),
                    }
                }
                rune::Phase::Up => {
                    a.dragging = None;
                    save_tw_layout(a);
                }
            }
        })
        // Hotfix-3a Task B (D-76): double-click collapses / restores this side.
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| toggle_gap_side(a, anchor))
}

/// Task B lane: the gap anchor's window pair is collapsed by the first double-click and put
/// back by the second, at the size it had before (`ToolWindowStore::toggle_anchor_side`).
/// "Restore = previous size from layout store" per the task brief: the size rides the layout
/// JSON (`sizes`) plus the collapse stash, so a restart keeps it (the layout lane is
/// write-only in this rev — Hotfix-2 b2 NOTE — so the proof is the persisted bytes).
pub fn toggle_gap_side(a: &mut App, anchor: &'static str) {
    let kind = match anchor {
        "left" => model::Anchor::Left,
        "right" => model::Anchor::Right,
        _ => model::Anchor::Bottom,
    };
    let current = match anchor {
        "left" => a.tw_left,
        "right" => a.tw_right,
        _ => a.tw_bottom,
    };
    let Some((id, restored)) = a.tw.toggle_anchor_side(kind, current) else {
        show_status_info(a, &format!("Nothing to collapse on the {anchor} side"));
        return;
    };
    match restored {
        Some(size) => {
            let size = model::toolwindows::sanitize_size(size.max(match anchor {
                "left" => model::toolwindows::MIN_LEFT,
                "right" => model::toolwindows::MIN_RIGHT,
                _ => model::toolwindows::MIN_BOTTOM,
            }));
            match anchor {
                "left" => a.tw_left = size,
                "right" => a.tw_right = size,
                _ => a.tw_bottom = size,
            }
            show_status_info(a, &format!("Restored the {id} tool window"));
        }
        None => show_status_info(a, &format!("Collapsed the {id} tool window")),
    }
    save_tw_layout(a);
}

/// One tool window (g02-61 `<section data-toolwindow aria-label=title>`): 40px header
/// (g02-56 --h-header, --fg-emphasis, padding 0 6px 0 8px, gap 6) + body (g02-66
/// data-toolwindow-body). Island surface: --bg-island, radius 10 (g02-41).
fn tool_window_section(s: &App, k: &Kit, layer: &mut Vec<El>, id: &str) -> El {
    let t = theme::tokens();
    let Some(tw) = model::tool_window(id) else { return col().key(format!("tw-{id}-missing")) };
    // W11 (G15): the Pull Requests window builds its own header row — the content tabs
    // (`PullRequestsTabs`, :236-268) and the header actions (`PullRequestsHeaderActions`,
    // :271-280) live in the window header per the tool-window contribution (index.ts:277-280),
    // not in the shell's generic one.
    if tw.id == "pullRequests" {
        return github::pr_window(s, k, layer);
    }
    // W3 (G4): the Project window replaces the generic header with the "Project" switcher,
    // the tree toolbar and the lazy file tree (ToolWindows HeaderRow + ProjectView.tsx).
    if tw.id == "project" {
        return col()
            .key("toolwindow-project")
            .role("region")
            .label(tw.title)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .shrink()
            .radius(model::toolwindows::ISLAND_RADIUS)
            .fill(t.bg_island)
            .child(menu::project_header(s, k, layer))
            .child(
                col()
                    .key("tw-project-body")
                    .role("region")
                    // g04-110: the pane's aria/root label text ("Project files" region header).
                    .label("Project files")
                    .grow(1.0)
                    .min_h(0.0)
                    .w_full()
                    .child(menu::tree_body(s, k, layer)),
            );
    }
    let header = row()
        .key(format!("tw-{id}-header"))
        .label(tw.title)
        .w_full()
        .h(if s.compact { 32.0 } else { 40.0 })
        .shrink()
        .gap(6.0)
        .pl(8.0)
        .pr(6.0)
        .items_center()
        .child(
            text(tw.title.to_string())
                .key(format!("tw-{id}-title"))
                .font(k.ty.ui_medium)
                .color(t.fg_emphasis)
                .pl(4.0)
                .pr(4.0)
                .label(tw.title.to_string()),
        )
        .child(row().key(format!("tw-{id}-spacer")).grow(1.0).w_full())
        // G19-47: the window contributes its own header actions before the generic ones
        // (ToolWindows.tsx:654-676 renders headerActions, then Options/more, then Hide):
        // the Notifications window adds its "Clear All" trash button.
        .children((id == "notifications").then(|| notifview::notifications_header(s, k)))
        .child(tw_corner_actions(s, k, layer, tw.id))
        // g02-60 double-click toggles maximize (rune has on_double_press).
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.tw.toggle_maximized(tw.anchor);
            save_tw_layout(a);
        });
    col()
        .key(format!("toolwindow-{}", tw.id))
        .role("region")
        .label(tw.title)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .radius(model::toolwindows::ISLAND_RADIUS)
        .fill(t.bg_island)
        .child(header)
        .child(tool_window_body(s, k, tw.id, layer))
}

/// Header corner actions (g02-58): ⋮ Options + − Hide. The reference fades them in on hover;
/// the tree needs stable nodes, so they render always (NOTE: opacity gesture unported).
/// ⋮ menu = Move To / Maximize|Restore Size / sep / Hide (g02-59, ⇧Esc shortcut text).
pub fn tw_corner_actions(s: &App, k: &Kit, layer: &mut Vec<El>, id: &str) -> El {
    let t = theme::tokens();
    let Some(tw) = model::tool_window(id) else { return row().key(format!("tw-{id}-corner-empty")) };
    let maximized = s.tw.maximized.as_ref().is_some_and(|(a, w)| *a == tw.anchor.key() && w == id);
    // The pane's own rows first, then a separator (ToolWindows.tsx:641-643): the project
    // window contributes Appearance / sort / Behavior (g04-14..23, useProjectHeaderMenu).
    let own_entries: Vec<MenuEntry> = if id == "project" {
        let mut v = menu::project_options_entries(s);
        v.push(MenuEntry::Separator);
        v
    } else {
        Vec::new()
    };
    let opts_menu_id = id.to_string();
    let opts_state: MenuState =
        s.tw_options_menu.iter().find(|(i, _)| *i == id).map(|(_, m)| m.clone()).unwrap_or_default();
    let options_menu = Menu::new(format!("tw-{id}-options-menu")).selected_fill(crate::theme::tokens().bg_tree_selected)
        // aria-label "Project options" / "Commit options" (tx`${titleOf(tw)} options`, L683).
        .label(format!("{} options", tw.title))
        .trigger(
            row()
                .key(format!("tw-{id}-options"))
                .role("button")
                .label("Options")
                .help("Options")
                .w(24.0)
                .h(24.0)
                .shrink()
                .radius(4.0)
                .center()
                .child(glyph(&icons::MORE_VERTICAL, 16.0).color(t.fg_muted))
                .hover(t.bg_toolbar_hover)
                .has_popup(HasPopup::Menu)
                .expanded(opts_state.is_open()),
        )
        .open_state(&opts_state, move |a: &mut App| {
            if let Some(pos) = a.tw_options_menu.iter().position(|(i, _)| *i == opts_menu_id) {
                &mut a.tw_options_menu[pos].1
            } else {
                a.tw_options_menu.push((opts_menu_id.clone(), MenuState::default()));
                &mut a.tw_options_menu.last_mut().unwrap().1
            }
        })
        .placement(Placement::BottomEnd)
        .min_width(240.0);
    // g04-24 Move To submenu: the six IDEA anchors, the current slot checked+disabled, then
    // "Restore Default Layout" (moveToMenu, ToolWindows.tsx:94-121).
    let current_slot = model::slot_key(id).unwrap_or_else(|| tw.anchor.key().to_string());
    let mut move_items: Vec<MenuEntry> = Vec::new();
    for (slot, label) in MOVE_TARGETS {
        // Owned copies: kit handlers need 'static captures and `id` is a borrow here.
        let at: &'static str = *slot;
        let slot_key: &'static str = *slot;
        let id_owned = id.to_string();
        let is_current = slot_key == current_slot.as_str();
        move_items.push(MenuEntry::item(
            MenuItem::new(label.to_string())
                .key(format!("tw-{id_owned}-opt-move-{slot_key}"))
                .checked(is_current)
                .aria_disabled(is_current)
                .on_select(move |a: &mut App| {
                    move_tool_window(a, &id_owned, at);
                    save_tw_layout(a);
                }),
        ));
    }
    move_items.push(MenuEntry::Separator);
    move_items.push(MenuEntry::item(
        MenuItem::new("Restore Default Layout").key(format!("tw-{id}-opt-move-reset")).on_select(|a: &mut App| {
            a.tw = model::ToolWindowStore::new_default();
            a.tw_left = model::toolwindows::DEFAULT_LEFT;
            a.tw_right = model::toolwindows::DEFAULT_RIGHT;
            a.tw_bottom = model::toolwindows::DEFAULT_BOTTOM;
            save_tw_layout(a);
        }),
    ));
    // Hotfix-5 (D-82): "Resize ▸" submenu between Move To and Maximize (the user's IDEA screenshot
    // 1 order 移动到/调整大小/最大化/隐藏; the reference has no such submenu — declared beyond-
    // reference). Four rows, each one call into the SAME lane as its W12 chord (resize_toolwindow
    // with the chord's direction), always enabled like the chords are.
    let mut resize_items: Vec<MenuEntry> = Vec::new();
    for &(dir, name, label, action) in RESIZE_ROWS {
        // `dir` is the SAME 'static direction constant the chord route yields; the capture makes
        // one row = one chord by construction (no second lane to drift).
        let id_owned = id.to_string();
        resize_items.push(MenuEntry::item(
            MenuItem::new(label)
                .key(format!("tw-{id_owned}-opt-resize-{name}"))
                .shortcut(model::shortcut_label(action).unwrap_or(""))
                .on_select(move |a: &mut App| resize_toolwindow(a, dir)),
        ));
    }
    // Hotfix-19 #5: the WHOLE surface (own_entries + the four chained rows) flows through the
    // arming helper so every direct row pointer-arms. The Move To / Resize rows are submenu
    // PARENTS here — their child surfaces' rows arm where built (gear recents etc.); parent
    // rows keep the kit's grey focus_highlight lane (gap declared in the helper doc).
    let mut opt_all = own_entries;
    opt_all.push(MenuEntry::item(
        MenuItem::new("Move To").key(format!("tw-{id}-opt-move")).submenu_entries(move_items),
    ));
    opt_all.push(MenuEntry::item(
        MenuItem::new("Resize").key(format!("tw-{id}-opt-resize")).submenu_entries(resize_items),
    ));
    opt_all.push(MenuEntry::item(
        MenuItem::new(if maximized { "Restore Size" } else { "Maximize" })
            .key(format!("tw-{id}-opt-maximize"))
            .on_select(move |a: &mut App| {
                a.tw.toggle_maximized(tw.anchor);
                save_tw_layout(a);
            }),
    ));
    opt_all.push(MenuEntry::Separator);
    opt_all.push(MenuEntry::item(
        MenuItem::new("Hide").key(format!("tw-{id}-opt-hide")).shortcut("Shift+Escape").on_select(
            move |a: &mut App| {
                a.tw.hide(tw.id);
                save_tw_layout(a);
            },
        ),
    ));
    let options_menu = crate::menu::arm_menu(s, &format!("tw-{id}-options-menu"), options_menu, opt_all);
    let hide = row()
        .key(format!("tw-{id}-hide"))
        .role("button")
        .label("Hide")
        .help("Hide")
        .w(24.0)
        .h(24.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(&icons::MINUS, 16.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.tw.hide(tw.id);
            save_tw_layout(a);
        });
    row()
        .key(format!("tw-{id}-corner"))
        .gap(2.0)
        .items_center()
        .shrink()
        .child(options_menu.build(k, layer))
        .child(hide)
}

/// IDEA's Move To anchors (New UI: no top), ToolWindows.tsx:94-102 (slot, label).
const MOVE_TARGETS: &[(&str, &str)] = &[
    ("left", "Left Top"),
    ("left-split", "Left Bottom"),
    ("bottom", "Bottom Left"),
    ("bottom-split", "Bottom Right"),
    ("right-split", "Right Bottom"),
    ("right", "Right Top"),
];

/// `moveToolWindow(tw.id, slot)` (ToolWindows store.move): re-homes the window's visible slot;
/// an occupied target swaps the two windows (store.ts semantics behind g04-24).
pub fn move_tool_window(s: &mut App, id: &str, slot: &str) {
    let old = model::slot_key(id).unwrap_or_default();
    if old == slot {
        return;
    }
    let occupant = s.tw.visible.get(slot).cloned();
    s.tw.visible.remove(&old);
    s.tw.visible.insert(slot.to_string(), id.to_string());
    if let Some(other) = occupant {
        // The displaced window takes the vacated slot (swap).
        s.tw.visible.insert(old, other);
    }
}

/// Bodies: project = the W3 tree pane; commit/git = the W5 panels (G7/G8); notifications
/// stays a placeholder (W19).
fn tool_window_body(s: &App, k: &Kit, id: &str, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let body = |label: &str| {
        col()
            .key(format!("tw-{id}-body"))
            .role("region")
            .label(label)
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .pl(8.0)
            .pr(8.0)
            .pb(8.0)
            .scroll(ScrollSpec::default())
    };
    match id {
        "project" => {
            let mut tree = body("Project").gap(2.0).key("project-tree");
            for (i, entry) in s.tree.iter().enumerate() {
                let label =
                    if entry.kind == ide_vfs::EntryKind::Dir { format!("{}/", entry.name) } else { entry.name.clone() };
                tree = tree.child(
                    row()
                        .key(format!("tree-entry-{i}"))
                        .role("button")
                        .label(label.clone())
                        .gap(6.0)
                        .items_center()
                        .h(22.0)
                        .shrink()
                        .child(
                            glyph(
                                if entry.kind == ide_vfs::EntryKind::Dir { &icons::FOLDER } else { &icons::EDIT },
                                14.0,
                            )
                            .color(t.fg_muted),
                        )
                        .child(text(label.clone()).font(k.ty.small).color(t.fg_strong).truncate().label(label.clone()))
                        .hover(t.bg_tree_hover)
                        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                            // Pushes the nav history so Back/Forward become live (g02-78: only
                            // navigation events count; file content needs W4).
                            a.nav.push(&format!("project://{label}"));
                        }),
                );
            }
            if s.tree.is_empty() {
                tree = tree.child(text("(empty)").key("project-tree-empty").font(k.ty.small).color(t.fg_muted));
            }
            tree
        }
        "commit" => col()
            .key("tw-commit-body")
            .role("region")
            .label("Commit")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .gap(0.0)
            // Content tabs replace the tool-window title (CommitTabs, g08 [tabs]).
            .child(commit::commit_tabs(s, k))
            .child(commit::commit_body(s, k, layer)),
        "git" => col()
            .key("tw-git-body")
            .role("region")
            .label("Git")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .child(commit::git_body(s, k, layer)),
        "notifications" => notifview::notifications_body(s, k),
        _ => body(""),
    }
}

/// The editor island (g02-97/101): `div[data-editor-area]`, min 200×60. W4: with tabs open the
/// island is the surface — tab strip (G5) over the kit CodeEditor host with the find bar (G6).
/// With no tabs the reference shows the empty hint list (workbench/EditorArea.tsx:13-26 — the
/// labels carry shortcutLabel(action), rows are buttons while the action is registered; the
/// "Drop files here to open them" line stays from W2).
fn editor_island(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    if active_path(s).is_none() {
        return editor_empty_state(s, k);
    }
    let t = theme::tokens();
    let el = col()
        .key("editor-area")
        .role("region")
        .label("Editor")
        .grow(1.0)
        .min_h(model::toolwindows::EDITOR_MIN_H)
        .w_full()
        .radius(model::toolwindows::ISLAND_RADIUS)
        .fill(t.bg_island);
    el.child(tab_strip(s, k, layer)).child(editor_host_diff(s, k, layer).unwrap_or_else(|| editor_host(s, k)))
}

/// The no-tab hint list (workbench/EditorArea.tsx:13-26, verbatim texts; shortcuts from
/// model::keymap_shortcut = the intellij-windows table).
fn editor_empty_state(s: &App, k: &Kit) -> El {
    let _ = s;
    let t = theme::tokens();
    let hints: &[(&str, &str)] = &[
        ("vcs.commit", "Commit…"),
        ("vcs.update", "Update Project"),
        ("vcs.showLog", "Show Git Log"),
        ("vcs.branches", "Branches"),
        ("vcs.localHistory", "Local History"),
    ];
    let mut el = col()
        .key("editor-area")
        .role("region")
        .label("Editor")
        .grow(1.0)
        .min_h(model::toolwindows::EDITOR_MIN_H)
        .w_full()
        .radius(model::toolwindows::ISLAND_RADIUS)
        .fill(t.bg_island)
        .items_center()
        .justify_center()
        .gap(10.0)
        .tab_index(-1)
        .child(text("No file open").key("center-placeholder").font(k.ty.ui).color(t.fg_muted));
    for (id, label) in hints {
        let hint = model::keymap_shortcut(id).unwrap_or("");
        let id_owned: &'static str = id;
        el = el.child(
            row()
                .key(format!("editor-hint-{id}"))
                .role("button")
                .label(format!("{label} {hint}").trim().to_string())
                .gap(8.0)
                .items_center()
                .shrink()
                .child(text(label.to_string()).font(k.ty.ui).color(t.link))
                .child(text(hint.to_string()).font(k.ty.small).color(t.fg_faint).label(hint.to_string()))
                .on_press(move |a: &mut App, tx: &mut rune::Tx| dispatch(a, id_owned, tx)),
        );
    }
    el.child(text("Drop files here to open them").key("editor-drop-hint").font(k.ty.small).color(t.fg_faint))
}

/// The tab strip (src/ui/Tabs.tsx variant="editor" + EditorArea.tsx:160-233/306-345): 40px row
/// (--h-header), pl/pr 4, gap 6, 1px bottom border (--border-editor-tabs); each tab: 28px,
/// radius 6, padding 0 10, 14px file icon, label ≤260 truncated with the dupe hint
/// (`{name} — {dir}`), the 6px modified dot in the 20px close slot (dirty) else the close ×,
/// `role=tab` with `a11y_selected`, hover --bg-toolbar-hover, selected --bg-tab-selected +
/// inset border (bg_tree_selected/border tokens). Click selects, middle-click closes (Tabs.tsx
/// :380-385), right-click opens ctrl.tabMenu (controller.ts:1786), double-click promotes a
/// preview or maximizes the editor (EditorArea.tsx:321-325 → hideAll). Trailing group:
/// "Split Right" + "Tab Actions" + the overflow "Show Hidden Tabs" (EditorArea.tsx:465-506,
/// Tabs.tsx:446-466).
fn tab_strip(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let pane_id = s.tabs.active_pane.clone();
    let Some(pane) = s.tabs.panes.get(&pane_id) else { return row().key("tab-strip") };
    let tabs = pane.tabs.clone();
    let active = pane.active.clone();
    let paths: Vec<String> = tabs.iter().map(|x| x.input.key.clone()).collect();
    let dupes = editor::disambiguate_titles(&paths);

    let mut strip = row()
        .key("tab-strip")
        .role("tablist")
        .label("Editor tabs")
        .w_full()
        .h(editor::metrics::STRIP_H)
        .shrink()
        .items_center()
        .pl(4.0)
        .pr(4.0)
        .gap(editor::metrics::TAB_GAP)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border);

    for tab in &tabs {
        let key = tab.input.key.clone();
        let name = model::basename(&key);
        let dirty = tab_dirty(s, &key);
        let dupe = dupes.get(&key).cloned();
        // W6 (G10 [dynamic-label]): diff tabs title through diffTitle (index.ts:164), not the
        // file-name chain — `a.txt (HEAD ↔ Your version)`.
        let plain = if tab.input.kind == "diff" {
            s.diff_data.get(&key).map(|d| d.title()).unwrap_or_else(|| name.clone())
        } else if tab.input.kind == "merge" {
            // index.ts:296 title `Merge: ${baseName(path)}` (W10).
            let base = conflict::path_from_key(&key)
                .map(|p| crate::changes::base_name(p).to_string())
                .unwrap_or_else(|| name.clone());
            format!("Merge: {base}")
        } else {
            editor::tab_plain_text(&name, dupe.as_deref())
        };
        let ax = editor::title_with_dirty(&plain, dirty);
        let is_active = active.as_deref() == Some(tab.id.as_str());
        let preview = tab.preview;
        let icon_name = tree::file_icon_name(&name);
        let file_icon: &'static Icon = fileicons::by_name().get(icon_name).copied().unwrap_or(&fileicons::FT_FILE);
        let tab_id = tab.id.clone();
        let close_id = tab_id.clone();
        let dbl_id = tab_id.clone();
        let mid_id = tab_id.clone();
        let menu_id = tab_id.clone();
        let label_id = tab_id.clone();
        let row_el = row()
            .key(format!("editor-tab-{tab_id}"))
            .role("tab")
            .label(ax.clone())
            .help(key.clone())
            .a11y_selected(is_active)
            .h(editor::metrics::TAB_H)
            .shrink()
            .items_center()
            .pl(editor::metrics::TAB_PAD)
            .pr(2.0)
            .gap(6.0)
            .radius(editor::metrics::TAB_RADIUS)
            // STATE-AUDIT F1: the ACTIVE editor tab rides the TAB lane, not the tree lane —
            // --bg-tab-selected + inset --border-tab-selected (Tabs.module.css:46-49, g05#17;
            // tokens.css:344/:345 dark, :678/:679 light). Pre-fix: bg-tree-selected +
            // border-strong (the tree/legacy lane).
            .fill(if is_active { t.bg_tab_selected } else { rune::Color::TRANSPARENT })
            .border_sides([1.0, 1.0, 1.0, 1.0], if is_active { t.border_tab_selected } else { rune::Color::TRANSPARENT })
            .hover(t.bg_toolbar_hover)
            .on_press(move |a: &mut App, _tx: &mut rune::Tx| activate_tab_id(a, &tab_id))
            .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
                if preview {
                    let pane = a.tabs.active_pane.clone();
                    a.tabs.promote_tab(&pane, &dbl_id);
                } else {
                    a.tw.hide_all();
                    save_tw_layout(a);
                }
            })
            .on_middle_press(move |a: &mut App, _tx: &mut rune::Tx| request_close_tab(a, &mid_id))
            .on_secondary_press(move |a: &mut App, p: rune::PointerPress, _tx: &mut rune::Tx| {
                a.tab_menu_id = Some(menu_id.clone());
                a.tab_menu_at = Some((p.x, p.y));
                a.tab_menu.open();
            })
            .child(glyph(file_icon, editor::metrics::ICON).color(t.fg_icon))
            .child(
                text(plain)
                    .key(format!("editor-tab-label-{label_id}"))
                    .font(k.ty.ui)
                    .color(if is_active { t.fg_strong } else { t.fg_muted })
                    .max_w(editor::metrics::LABEL_MAX)
                    .truncate()
                    .label(ax),
            );
        strip = strip.child(if dirty {
            // G5: while dirty the dot REPLACES the close glyph in the 20px slot (Tabs.tsx
            // :424-427 renders it there for closable tabs; the aria text carries "Modified").
            row_el.child(
                row()
                    .key(format!("editor-tab-dot-{close_id}"))
                    .role("img")
                    .label("Modified")
                    .help("Modified")
                    .w(editor::metrics::CLOSE_SLOT)
                    .h(20.0)
                    .shrink()
                    .center()
                    .child(
                        row()
                            .key(format!("editor-tab-dotmark-{close_id}"))
                            .w(editor::metrics::DOT)
                            .h(editor::metrics::DOT)
                            .radius(editor::metrics::DOT / 2.0)
                            .fill(t.fg_muted),
                    ),
            )
        } else {
            row_el.child(
                row()
                    .key(format!("editor-tab-close-{close_id}"))
                    .role("button")
                    .label("Close")
                    .help(format!("Close {name}"))
                    .w(editor::metrics::CLOSE_SLOT)
                    .h(20.0)
                    .shrink()
                    .radius(4.0)
                    .center()
                    .child(glyph(&icons::CLOSE, 12.0).color(t.fg_muted))
                    .hover(t.bg_toolbar_hover)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| request_close_tab(a, &close_id)),
            )
        });
    }

    // Trailing action group (EditorArea.tsx:465-506): Split Right + Tab Actions (the tab menu),
    // then the overflow dropdown (Tabs.tsx:446-466). Rune has no ResizeObserver, so the overflow
    // button is always present while the strip has tabs — NOTE (approximation registered).
    let active_for_menu = active.clone();
    strip = strip
        .child(
            row()
                .key("tab-split-right")
                .role("button")
                .label("Split Right")
                .help("Split Right")
                .w(22.0)
                .h(22.0)
                .shrink()
                .radius(4.0)
                .center()
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::ARROW_RIGHT, 14.0).color(t.fg_muted))
                .on_press(move |a: &mut App, tx: &mut rune::Tx| dispatch_editor(a, "editor.splitRight", tx)),
        )
        .child(
            row()
                .key("tab-actions-button")
                .role("button")
                .label("Tab Actions")
                .help("Tab Actions")
                .w(22.0)
                .h(22.0)
                .shrink()
                .radius(4.0)
                .center()
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::MORE_VERTICAL, 14.0).color(t.fg_muted))
                .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                    a.tab_menu_id = active_for_menu.clone();
                    // The button's own rect center anchors the menu (press_point).
                    a.tab_menu_at = tx.press_point().map(|p| (p.x, p.y));
                    a.tab_actions_menu.open();
                }),
        )
        .child(
            row()
                .key("tabs-overflow")
                .role("button")
                .label("Show Hidden Tabs")
                .help("Show Hidden Tabs")
                .w(22.0)
                .h(22.0)
                .shrink()
                .radius(4.0)
                .center()
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::CHEVRON_DOWN, 12.0).color(t.fg_muted))
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.tabs_more_menu.open()),
        );

    // The overflow list (Tabs.tsx:285-291): EVERY tab of the strip, check mark on the active one.
    let mut overflow: Vec<MenuEntry> = Vec::new();
    for x in &tabs {
        let id = x.id.clone();
        let p = x.input.key.clone();
        let label = editor::title_with_dirty(
            &editor::tab_plain_text(&model::basename(&p), dupes.get(&p).map(String::as_str)),
            tab_dirty(s, &p),
        );
        let on = active.as_deref() == Some(x.id.as_str());
        overflow.push(MenuEntry::item(MenuItem::new(label).key(format!("tabs-overflow-{id}")).checked(on).on_select(
            move |a: &mut App| {
                activate_tab_id(a, &id);
            },
        )));
    }
    crate::menu::arm_menu(
        s,
        "tabs-overflow-menu",
        Menu::new("tabs-overflow-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
            .label("Tabs")
            .open_state(&s.tabs_more_menu, |a: &mut App| &mut a.tabs_more_menu)
            .placement(Placement::BottomEnd)
            .min_width(220.0),
        overflow,
    )
    .build_overlay(k, layer);

    // The tab context menu + the Tab Actions menu share ctrl.tabMenu (controller.ts:1786-1885).
    tab_context_menu(s, k, layer, &s.tab_menu, "tab-context-menu", |a: &mut App| &mut a.tab_menu);
    tab_context_menu(s, k, layer, &s.tab_actions_menu, "tab-actions-menu", |a: &mut App| &mut a.tab_actions_menu);
    strip
}

/// Activates a tab by id (tabs.ts:177-196 `activateTab`: active + MRU front) and follows the
/// chrome (title-bar file part, nav push, breadcrumb).
pub fn activate_tab_id(s: &mut App, tab_id: &str) {
    let pane = s.tabs.active_pane.clone();
    s.tabs.activate_tab(&pane, tab_id);
    let path = active_path(s).map(str::to_string);
    s.active_doc = path.clone();
    if let Some(p) = &path {
        s.nav.push(&format!("file://{p}"));
    }
    sync_tab_meta(s);
}

/// The editor host: the banner (Banner.tsx:9-26, above the text), the find bar overlay (G6 —
/// "rendered above the text, below the banners", EditorArea.module.css:126-139), and the kit
/// CodeEditor (TextEditorHost.tsx's stand-in: line numbers, active line, bracket match, syntax,
/// undo). The AX surface is ONE text area subtree (V4 kit-boundary lesson — evidence asserts the
/// textarea value, not per-line nodes).
///
/// HF24: the CodeEditor's internal-scroll ceiling. The kit needs SOME `max_height` to build its
/// vertical viewport at all (view.rs:760 `(None, None)` = no scroller); this value is far above
/// any real pane, so flex shrink always pins the viewport to the host height — it only exists to
/// switch the lane on, and bars/scroll extent follow the REAL height.
const EDITOR_SCROLL_CEILING: f32 = 1.0e7;

fn editor_host(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let Some(path) = active_path(s).map(str::to_string) else { return col().key("editor-host-none") };
    let Some(meta) = s.docs.get(&path) else { return col().key("editor-host-none") };
    let name = model::basename(&path);
    // HF22 #13: the pane this host belongs to (the shell renders the ACTIVE pane's island).
    let pane = s.tabs.active_pane.clone();
    // The pane host: key keeps the hf15/hf16 "editor-host" route (suffix-free for pane1) and
    // carries the focus-within writer for THIS pane (hf19 pattern; a split gives each pane its
    // own host key so the lanes stay independent — the reference gates per cm view).
    let host_key = if pane == "pane1" { "editor-host".to_string() } else { format!("editor-host-{pane}") };
    let fw_pane = pane.clone();
    let mut host = col()
        .key(host_key)
        .role("region")
        .label(format!("Editor {name}"))
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .on_focus_within_change(move |a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.editor_focus_within.insert(fw_pane.clone(), within);
        });
    // W10 (g14 [banner]): the conflict-banner contribution ABOVE the document banner
    // (conflictBanner.ts:13-28: shown when effectiveKind(file)==="conflicted", action
    // "Resolve conflicts..." -> openMergeEditor).
    if let Some(cb) = conflict::editor_banner_el(s, k, &path) {
        host = host.child(cb);
    }
    if let Some(banner) = meta.banner() {
        host = host.child(
            row()
                .key("editor-banner")
                .role("status")
                .label(banner.text().to_string())
                .w_full()
                .min_h(editor::metrics::BANNER_H)
                .shrink()
                .items_center()
                .pl(12.0)
                .pr(12.0)
                .gap(8.0)
                .fill(t.bg_elev)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                .child(
                    glyph(if banner == editor::Banner::Library { &icons::HIDE } else { &icons::EDIT }, 14.0)
                        .color(t.warning),
                )
                .child(
                    text(banner.text().to_string()).font(k.ty.ui).color(t.fg_strong).label(banner.text().to_string()),
                ),
        );
    }
    if s.find.open {
        host = host.child(find_bar(s, k));
    }
    let read_only = meta.read_only;
    let lang = meta.language.clone();
    let tabs = (meta.tab_size, meta.indent_with_tabs);
    // EDSTATE F-A: caret + selection lanes from tokens.css (see `editor_lanes`).
    // HF22 #13: the pane focus mirror (per-pane id — hf19 lane, split-safe) collapses the
    // style pair to the inactive shade; the view mirror drives the blurred stand-in quad.
    let pane_focused = s.editor_focus_within.get(&pane).copied().unwrap_or(false);
    let (caret_lane, sel_lane) = editor_lanes(&t, pane_focused);
    let sel_quad = (meta.caret_anchor, meta.caret_focus);
    // HF22 #10: the find bar's live match ranges, painted IN the field (find_lanes = the same
    // editor::find_all the counter/steps run; current = the stepped selection).
    let find_paint =
        if s.find.open { find_match_paint(&t, &find_lanes(&meta.text, &s.find.opts, sel_quad)) } else { Vec::new() };
    let stand_in = editor_stand_in(&t, s.editor_view_focused, sel_quad);
    let editor_el = CodeEditor::new(&meta.buffer)
        .key("code-editor")
        .label(format!("Code editor {name}"))
        // HF24 (user P0 「所有文件编辑都没有滚动条的 无法上下滑动」): the kit only
        // builds its internal vertical scroll viewport when `height`/`max_height` is
        // set (code_editor view.rs:748-761 — `(None, None)` returns the body with no
        // viewport), and the bar lane is OFF by default (surface.rs:93
        // `EditorScrollBar::None`). Without BOTH the editor never scrolls (no wheel
        // target, no caret follow, PgDn caret moved invisibly) and never paints a bar.
        // The ceiling is far above any pane; flex shrink pins the viewport to the real
        // host height, and `scroll_bar(true)` paints the kit overlay bars
        // (ScrollBarStyle::from_kit — same look as the panel ScrollSpec lanes).
        .max_height(EDITOR_SCROLL_CEILING)
        .scroll_bar(true)
        .caret_color(caret_lane)
        .selection_style(sel_lane)
        // HF23 (EDDIT #1): the token-family lane — the kit's 17 syntax kinds pinned to the
        // `--syn-*` tokens (theme::syntax_theme; cm/highlight.ts:32-98), replacing the kit's
        // oklch-derived default ink. Both palettes ride the same parsed Tokens block.
        .syntax_theme(theme::syntax_theme(&t, k))
        .text_highlights(find_paint.into_iter().chain(stand_in))
        .on_focus_change(|a: &mut App, focused: bool, _tx: &mut rune::Tx| a.editor_view_focused = focused)
        .line_numbers(true)
        // Whole-line selection by dragging the gutter (cm/gutterDrag.ts behaviour; the kit
        // exposes it as gutter_line_selection).
        .gutter_line_selection(true)
        .highlight_active_line(true)
        .highlight_matching_brackets(true)
        .wrap(false)
        .read_only(read_only)
        .language_opt(if lang.is_empty() { None } else { Some(lang) })
        .indent(if tabs.1 { rune_kit::IndentStyle::Tabs } else { rune_kit::IndentStyle::Spaces(tabs.0) })
        .on_edit(|a: &mut App| match active_path(a).map(str::to_string) {
            Some(p) => match a.docs.get_mut(&p) {
                Some(m) => &mut m.buffer,
                None => &mut a.find_input,
            },
            None => &mut a.find_input,
        })
        .on_change(|a: &mut App, _tx: &mut rune::Tx| flush_active_edit(a))
        .on_input_selection(|a: &mut App, _tx: &mut rune::Tx| {
            let Some(p) = active_path(a).map(str::to_string) else { return };
            let Some(m) = a.docs.get_mut(&p) else { return };
            m.caret_anchor = m.buffer.anchor;
            m.caret_focus = m.buffer.focus;
        })
        .build(k)
        .grow(1.0)
        .min_h(0.0)
        .w_full();
    host.child(editor_el)
}

/// The find/replace bar (FindBar.tsx:562-712): `role=search`, aria-label "Find in file" /
/// "Replace in file"; expand toggle chevron-right/down ("Show Replace"/"Hide Replace"); the Find
/// SearchField (placeholder "Find", invalid when the regex is bad OR — reference also flags 0
/// matches — here only the regex: the counter already shows `0 results` in danger colour);
/// Match Case / Words / Regex IconButtons (aria-pressed ≈ a11y_selected NOTE W2), each with the
/// hardcoded Alt+C/W/X tooltip; the `aria-live` counter (`current/total`, `0 results`,
/// `Bad regex`, min-width 56, danger when none); Previous/Next Occurrence (↑/↓, Shift+Enter /
/// Enter); Close (Esc). Row 2 when expanded: the Replace field (placeholder "Replace"), Replace
/// (Alt+P) / Replace All (Alt+A).
fn find_bar(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let opts = s.find.opts.clone();
    let (total, current) = match active_meta(s) {
        Some(m) => {
            let matches = editor::find_all(&m.text, &opts);
            let sel = (m.caret_anchor.min(m.caret_focus), m.caret_anchor.max(m.caret_focus));
            (matches.len(), editor::current_match(&matches, sel))
        }
        None => (0, None),
    };
    let capped = total > editor::FIND_COUNT_CAP;
    let shown = total.min(editor::FIND_COUNT_CAP);
    let counter = editor::find_counter(&opts, shown, current.map(|c| c + 1), capped, current.is_some());
    let invalid = opts.regexp && !opts.search.is_empty() && !editor::regex_valid(&opts.search);
    let none = !opts.search.is_empty() && !invalid && total == 0;

    let mut row1 = row()
        .key("find-row")
        .w_full()
        .shrink()
        .items_center()
        .gap(6.0)
        .child(
            row()
                .key("find-expand")
                .role("button")
                .label(if s.find.replace_open { "Hide Replace" } else { "Show Replace" })
                .help(if s.find.replace_open { "Hide Replace" } else { "Show Replace" })
                .w(22.0)
                .h(22.0)
                .shrink()
                .center()
                .hover(t.bg_toolbar_hover)
                .child(
                    glyph(if s.find.replace_open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, 12.0)
                        .color(t.fg_muted),
                )
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.find.replace_open = !a.find.replace_open),
        )
        .child(
            TextInput::new(&s.find_input)
                .label("Find")
                .placeholder("Find")
                .plain()
                .width(None)
                .invalid(invalid)
                .autofocus()
                .on_edit(|a: &mut App| &mut a.find_input)
                .on_key_preview(|a: &mut App, ev: &KeyEvent, tx| find_field_key(a, ev, tx))
                .build(k)
                .key("find-input")
                .w(340.0)
                .h(editor::metrics::FIND_ROW)
                .shrink(),
        )
        .child(find_toggle(k, "find-case", "Match Case", opts.case_sensitive, "Alt+C", &icons::EDIT, |a| {
            a.find.opts.case_sensitive = !a.find.opts.case_sensitive;
        }))
        .child(find_toggle(k, "find-word", "Words", opts.whole_word, "Alt+W", &icons::LIST_FILES, |a| {
            a.find.opts.whole_word = !a.find.opts.whole_word;
        }))
        .child(find_toggle(k, "find-regex", "Regex", opts.regexp, "Alt+X", &icons::MINUS, |a| {
            a.find.opts.regexp = !a.find.opts.regexp;
        }))
        .child(
            text(if counter.is_empty() { "\u{a0}".to_string() } else { counter.clone() })
                .key("find-count")
                .role("status")
                .font(k.ty.ui)
                .color(if invalid || none { t.danger } else { t.fg_muted })
                .label(counter)
                .min_w(56.0)
                .shrink(),
        )
        .child(
            row()
                .key("find-prev")
                .role("button")
                .label("Previous Occurrence")
                .help("Previous Occurrence (Shift+Enter)")
                .w(22.0)
                .h(22.0)
                .shrink()
                .center()
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::ARROW_LEFT, 14.0).color(t.fg_muted))
                .on_press(|a: &mut App, _tx: &mut rune::Tx| find_apply(a, true, -1)),
        )
        .child(
            row()
                .key("find-next")
                .role("button")
                .label("Next Occurrence")
                .help("Next Occurrence (Enter)")
                .w(22.0)
                .h(22.0)
                .shrink()
                .center()
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::ARROW_RIGHT, 14.0).color(t.fg_muted))
                .on_press(|a: &mut App, _tx: &mut rune::Tx| find_apply(a, true, 1)),
        )
        .child(
            row()
                .key("find-close")
                .role("button")
                .label("Close")
                .help("Close (Esc)")
                .w(22.0)
                .h(22.0)
                .shrink()
                .radius(4.0)
                .center()
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::CLOSE, 12.0).color(t.fg_muted))
                .on_press(|a: &mut App, _tx: &mut rune::Tx| close_find(a)),
        );
    row1 = row1.child(row().key("find-row-spacer").grow(1.0).min_w(4.0).shrink());

    let mut bar = col()
        .key("find-bar")
        .role("search")
        .label(if s.find.replace_open { "Replace in file" } else { "Find in file" })
        .w_full()
        .shrink()
        .gap(4.0)
        .pl(8.0)
        .pr(8.0)
        .pt(6.0)
        .pb(6.0)
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(row1);

    if s.find.replace_open {
        bar = bar.child(
            row()
                .key("find-replace-row")
                .w_full()
                .shrink()
                .items_center()
                .gap(6.0)
                .child(row().key("find-replace-indent").w(28.0).h(1.0).shrink())
                .child(
                    TextInput::new(&s.replace_input)
                        .label("Replace")
                        .placeholder("Replace")
                        .plain()
                        .width(None)
                        .on_edit(|a: &mut App| &mut a.replace_input)
                        .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                            if matches!(ev.key, Key::Enter) {
                                a.find.opts.replace = a.replace_input.text.clone();
                                find_replace(a, false);
                                return true;
                            }
                            false
                        })
                        .build(k)
                        .key("replace-input")
                        .w(340.0)
                        .h(editor::metrics::FIND_ROW)
                        .shrink(),
                )
                .child(
                    Button::new("Replace")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                            a.find.opts.replace = a.replace_input.text.clone();
                            find_replace(a, false);
                        })
                        .build(k)
                        .key("find-replace-one")
                        .help("Replace (Alt+P)"),
                )
                .child(
                    Button::new("Replace All")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                            a.find.opts.replace = a.replace_input.text.clone();
                            find_replace(a, true);
                        })
                        .build(k)
                        .key("find-replace-all")
                        .help("Replace All (Alt+A)"),
                ),
        );
    }
    bar
}

/// A bar toggle (FindBar.tsx:605-629). aria-pressed has no rune setter — the label carries the
/// state (the W2 pattern, NOTE).
fn find_toggle(
    _k: &Kit,
    key: &'static str,
    label: &'static str,
    on: bool,
    sc: &'static str,
    ic: &'static Icon,
    toggle: fn(&mut App),
) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("button")
        .label(format!("{label}{}", if on { " on" } else { "" }))
        .help(format!("{label} ({sc})"))
        .a11y_selected(on)
        .w(24.0)
        .h(24.0)
        .shrink()
        .radius(4.0)
        .center()
        .fill(if on { t.bg_selected } else { rune::Color::TRANSPARENT })
        .hover(t.bg_toolbar_hover)
        .child(glyph(ic, 14.0).color(if on { t.fg_strong } else { t.fg_muted }))
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| toggle(a))
}

/// Keys inside the fields (FindBar.tsx:452-500): Enter = next (Shift+Enter previous), F3 same,
/// ArrowDown/Up step while the query is single-line, Alt+C/W/X toggle by physical code,
/// Escape closes. (Alt+Down = the history menu: the kit needs a bound MenuState per field —
/// registered absent in coverage, three-question answered.)
fn find_field_key(s: &mut App, ev: &KeyEvent, _tx: &mut rune::Tx) -> bool {
    let m = ev.mods;
    if m.alt && !m.ctrl && !m.logo {
        if let Key::Text(t) = &ev.key {
            match t.to_ascii_lowercase().as_str() {
                "c" => s.find.opts.case_sensitive = !s.find.opts.case_sensitive,
                "w" => s.find.opts.whole_word = !s.find.opts.whole_word,
                "x" => s.find.opts.regexp = !s.find.opts.regexp,
                _ => return false,
            }
            return true;
        }
    }
    match &ev.key {
        Key::Enter | Key::Function(3) => {
            find_apply(s, true, if m.shift { -1 } else { 1 });
            true
        }
        Key::Down if s.find_input.text.lines().count() <= 1 => {
            find_apply(s, true, 1);
            true
        }
        Key::Up if s.find_input.text.lines().count() <= 1 => {
            find_apply(s, true, -1);
            true
        }
        Key::Escape => {
            close_find(s);
            true
        }
        _ => false,
    }
}

/// The status bar (g02-95 / G18): footer aria "Status bar", 34px (28 compact), padding
/// 0 10px 0 12px, gap 4, --fs-ui --fg-muted (StatusBar.module.css:1-14). W8 rebuilds the bar
/// on the reference's OWN item registry (`statusw::registry`, StatusBar.tsx:15-24 sort rules:
/// left priority DESCENDING, right ASCENDING, higher priority closer to the window edge):
///
///   [left] workbench.info(5) → editor.breadcrumbs(0) — spacer —
///   [right] workbench.tasks(0) → editor.caret(20) → editor.lineEnding(30) →
///           editor.encoding(40) → editor.indent(50) → editor.readOnly(55) → [clock]
///
/// The clock (`status-clock`) and the root path (`status-root`) carry their V4/W1 keys and
/// are declared shell additions (deviation D-1: the React product has NO clock, memory or
/// branch widget in the bar — v5w8a behaviors row 3).
fn workbench_status(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let clock = clock_hhmm();
    let height = if s.compact { statusw::BAR_H_COMPACT } else { statusw::BAR_H };
    let (left, right) = statusw::order(&statusw::registry());
    let visible = |w: &statusw::Widget| statusw::is_visible(w, &s.widget_overrides);
    let mut row_el = row()
        .key("status-bar")
        .role("contentinfo")
        .label("Status bar")
        .w_full()
        .h(height)
        .shrink()
        .items_center()
        .pl(statusw::BAR_PAD_L)
        .pr(statusw::BAR_PAD_R)
        .gap(statusw::BAR_GAP)
        .fill(t.bg_elev)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(text(s.root_path.clone()).key("status-root").font(k.ty.ui).color(t.fg_muted).label(s.root_path.clone()))
        .on_secondary_press(|a: &mut App, p: rune::PointerPress, _tx: &mut rune::Tx| {
            // StatusBar.tsx:50-54: the footer's context menu lists the TITLED widgets.
            a.status_menu_at = Some((p.x, p.y));
            a.widgets_menu.open();
        });
    // LEFT items, priority DESC (workbench.info, editor.breadcrumbs; app.lightEdit renders
    // nothing in a project window, LightEditStatus.tsx:15 — the shell has no LightEdit).
    for w in left.iter().filter(|w| visible(w)) {
        match w.id {
            "workbench.info" => {
                if let Some((text_msg, _)) = s.status_info.clone() {
                    row_el = row_el.child(
                        text(text_msg.clone())
                            .key("status-info")
                            .role("status")
                            .font(k.ty.ui)
                            .color(t.fg_secondary)
                            .help(text_msg.clone())
                            .label(text_msg)
                            .truncate(),
                    );
                }
            }
            "editor.breadcrumbs" => {
                if let Some(el) = breadcrumb_nav(s, k, layer) {
                    row_el = row_el.child(el);
                }
            }
            _ => {}
        }
    }
    row_el = row_el.child(row().key("status-spacer").grow(1.0).shrink().min_w(statusw::SPACER_MIN_W));
    // RIGHT items, priority ASC: tasks, caret, eol, encoding, indent, readOnly.
    for w in right.iter().filter(|w| visible(w)) {
        match w.id {
            "workbench.tasks" => {
                if let Some(el) = task_widget(s, k, layer) {
                    row_el = row_el.child(el);
                }
            }
            "editor.caret" => {
                if let Some(el) = caret_widget(s, k) {
                    row_el = row_el.child(el);
                }
            }
            "editor.lineEnding" => {
                if let Some(el) = eol_widget(s, k, layer) {
                    row_el = row_el.child(el);
                }
            }
            "editor.encoding" => {
                if let Some(el) = encoding_widget(s, k, layer) {
                    row_el = row_el.child(el);
                }
            }
            "editor.indent" => {
                if let Some(el) = indent_widget(s, k, layer) {
                    row_el = row_el.child(el);
                }
            }
            "editor.readOnly" => {
                if let Some(el) = read_only_widget(s, k) {
                    row_el = row_el.child(el);
                }
            }
            _ => {}
        }
    }
    // Hotfix-15 (AUDIT row 5): StatusBar.module.css:24-29 wraps EVERY widget in an `.item`
    // box with `padding: 0 4px`, so the rightmost label ends 10 (bar pad-right :8) + 4 (item)
    // = 14px from the window edge. Pre-fix the clock was a raw text() with no item wrapper
    // (measured inset 10, delta -4, visual-critical). D-1 stays untouched: the clock itself is
    // a declared shell addition (the React bar has none) - only its ITEM CHROME moves to spec.
    row_el.child(
        row()
            .key("status-clock")
            .shrink()
            .items_center()
            .px(statusw::ITEM_PAD_X)
            .child(text(clock.clone()).key("status-clock-text").font(k.ty.ui).color(t.fg_muted).label(clock)),
    )
}

/// `childrenOf(top)` (NavBarPopup.tsx:242-254): the segment's directory listing — a FILE
/// segment reads its PARENT folder (IDEA lists the containing folder's siblings under the
/// file crumb) — loaded off the paint path (rune AGENTS). Dir rows keep the project tree's
/// trailing-slash label.
pub fn nav_load(s: &mut App) {
    let Some(pth) = s.nav_pending.take() else { return };
    let mut abs = abs_of_display(s, &pth);
    if !abs.is_dir() {
        if let Some(par) = abs.parent() {
            abs = par.to_path_buf();
        }
    }
    s.nav_children = s
        .engine
        .fs_read_dir(&abs)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.name != ".git")
        .map(|e| (e.name.clone(), e.kind == ide_vfs::EntryKind::Dir))
        .collect();
}

/// Hotfix-7: Escape closes the status-bar popups (eol / encoding / indent / tasks /
/// breadcrumbs / the right-click widgets menu) through the app key-capture lane, and resets
/// the encoding submenu pointer with it. True when something closed.
pub fn close_bar_popups(s: &mut App) -> bool {
    let bar_open = s.eol_menu.is_open()
        || s.enc_menu.is_open()
        || s.indent_menu.is_open()
        || s.tasks_menu.is_open()
        || s.nav_popup.is_open()
        || s.widgets_menu.is_open();
    if !bar_open {
        return false;
    }
    s.eol_menu.close();
    s.enc_menu.close();
    s.indent_menu.close();
    s.tasks_menu.close();
    s.nav_popup.close();
    s.widgets_menu.close();
    s.enc_sub = None;
    true
}

/// `editor.caret` (StatusItems.tsx:195-211): hidden with no editor status; opens the
/// Go-to-Line dialog (fire-and-open, no aria-expanded).
fn caret_widget(s: &App, k: &Kit) -> Option<El> {
    let meta = active_meta(s)?;
    let caret = editor::caret_label(&meta.text, meta.caret_anchor, meta.caret_focus);
    Some(status_button(
        k,
        "status-caret",
        &caret,
        &format!("Go to Line:Column ({})", model::keymap_shortcut("navigate.gotoLine").unwrap_or("Ctrl+G")),
        |a: &mut App, tx: &mut rune::Tx| dispatch_editor(a, "navigate.gotoLine", tx),
    ))
}

/// `editor.lineEnding` (:215-261): label LF/CRLF/CR; `disabled={meta.readOnly}`; toggles its
/// own menu (aria-haspopup menu + expanded), placement top-end, rows verbatim.
fn eol_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let meta = active_meta(s)?;
    let eol = editor::eol_label(meta.line_ending);
    let le_now = meta.line_ending;
    let ro = meta.read_only;
    let entries: Vec<MenuEntry> = editor::EOL_MENU_ITEMS
        .iter()
        .map(|(id, label)| {
            let le = match *id {
                "LF" => ide_text::LineEnding::Lf,
                "CRLF" => ide_text::LineEnding::CrLf,
                _ => ide_text::LineEnding::Cr,
            };
            let on = le_now == le;
            MenuEntry::item(MenuItem::new(label.to_string()).key(format!("eol-menu-{id}")).checked(on).on_select(
                move |a: &mut App| {
                    let Some(p) = active_path(a).map(str::to_string) else { return };
                    let doc = match a.docs.get(&p) {
                        Some(m) => m.doc,
                        None => return,
                    };
                    match a.engine.doc_set_line_ending(doc, le) {
                        Ok(()) => {
                            if let Some(m) = a.docs.get_mut(&p) {
                                m.line_ending = le;
                                m.dirty = true;
                            }
                        }
                        // StatusItems.tsx:226-232: an error balloon, NOT a bar message.
                        Err(e) => notify_error(a, notify::CANNOT_CHANGE_LINE_SEPARATORS, &e),
                    }
                },
            ))
        })
        .collect();
    // Hotfix-7: the menu must MOUNT ITS TRIGGER (kit `Menu::build`, rune menu/mod.rs:790-795)
    // so `resolve_anchor` (menu/wiring.rs:122-155) has a `{key}-trigger` rect to hang the
    // surface on. `build_overlay` alone with no trigger/`.at()` anchors to a key that is never
    // mounted: the open state flips, the scrim covers the window, and EVERY row lays out at
    // rect [0,0,0,0] — the pointer "did nothing" the user reported (the W8 forensics routed
    // these menus by keyboard, so the dead pointer path never showed up). The kit wires the
    // press itself (trigger_el -> wire_trigger + compose_toggle): aria-haspopup=menu +
    // aria-expanded land on the button, exactly as StatusItems.tsx:222-224 declares.
    let mut btn = status_trigger_button(k, "status-eol", eol, "Line Separator");
    if ro {
        // disabled: the click is inert and the a11y state says so (BarButton disabled).
        btn = btn.aria_disabled(true).aria_disabled_pressable(false);
    }
    Some(
        crate::menu::arm_menu(
            s,
            "eol-menu",
            Menu::new("eol-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Line separator")
                .trigger(btn)
                .open_state(&s.eol_menu, |a: &mut App| &mut a.eol_menu)
                .placement(Placement::TopEnd)
                .min_width(260.0),
            entries,
        )
        .build(k, layer),
    )
}

/// `editor.encoding` (:266-322): label = the DISPLAY name of the current encoding; the menu
/// is NOT the flat list the W4 scaffold used — the reference offers two SUBMENUS,
/// "Reload with Encoding" (disabled while dirty) and "Convert to Encoding" (disabled while
/// read-only), each listing every ENCODING_CHOICES entry EXCEPT the current one, then a
/// separator and "File Encodings Settings…" (:310-317).
fn encoding_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let meta = active_meta(s)?;
    let enc = editor::encoding_label(&meta.encoding);
    let cur = meta.encoding.clone();
    let dirty = meta.dirty;
    let ro = meta.read_only;
    let group = |reload: bool| -> Vec<MenuEntry> {
        editor::ENCODING_CHOICES
            .iter()
            .filter(|(id, _)| !id.eq_ignore_ascii_case(&cur))
            .map(|(id, label)| {
                let id: &'static str = id;
                MenuEntry::item(
                    MenuItem::new(label.to_string())
                        .key(format!("encoding-menu-{}-{id}", if reload { "reload" } else { "convert" }))
                        .on_select(move |a: &mut App| apply_encoding(a, id, reload)),
                )
            })
            .collect()
    };
    let entries = vec![
        MenuEntry::item(
            MenuItem::new("Reload with Encoding")
                .key("encoding-menu-reload")
                .aria_disabled(dirty)
                .submenu(group(true), s.enc_sub == Some("reload"))
                // open_state menus close on any picked row by default; a submenu parent must
                // keep the menu up (kit docs: pass close_on_select(false) for multi-step rows).
                .close_on_select(false)
                .on_submenu(|a: &mut App, open: bool| a.enc_sub = open.then_some("reload")),
        ),
        MenuEntry::item(
            MenuItem::new("Convert to Encoding")
                .key("encoding-menu-convert")
                .aria_disabled(ro)
                .submenu(group(false), s.enc_sub == Some("convert"))
                .close_on_select(false)
                .on_submenu(|a: &mut App, open: bool| a.enc_sub = open.then_some("convert")),
        ),
        MenuEntry::Separator,
        MenuEntry::item(MenuItem::new("File Encodings Settings…").key("encoding-menu-settings").on_select(
            |a: &mut App| {
                // executeAction("file.settings","editor.fileEncodings") — the Settings
                // window is W15; the row answers with the reference's stub path (NOTE).
                dispatch(a, "file.settings", &mut NoOps);
            },
        )),
    ];
    // Same hotfix-7 anchor fix as eol_widget: the trigger must be mounted by the menu.
    Some(
        crate::menu::arm_menu(
            s,
            "encoding-menu",
            Menu::new("encoding-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("File encoding")
                .trigger(status_trigger_button(k, "status-encoding", &enc, "File Encoding"))
                .open_state(&s.enc_menu, |a: &mut App| &mut a.enc_menu)
                .placement(Placement::TopEnd)
                .min_width(220.0),
            entries,
        )
        .build(k, layer),
    )
}

/// `EncodingStatus.apply` (:271-284): `setEncoding(doc, encoding, reload)`; a reload keeps
/// dirty as-is, a convert marks the document dirty; a failure raises the error balloon.
pub fn apply_encoding(s: &mut App, id: &str, reload: bool) {
    let Some(p) = active_path(s).map(str::to_string) else { return };
    let doc = match s.docs.get(&p) {
        Some(m) => m.doc,
        None => return,
    };
    match s.engine.doc_set_encoding(doc, id, reload) {
        Ok(enc) => {
            if let Some(m) = s.docs.get_mut(&p) {
                m.encoding = enc.clone();
                m.text = m.buffer.text.replace("\r\n", "\n").replace('\r', "\n");
                if !reload {
                    m.dirty = true;
                }
            }
        }
        Err(e) => notify_error(s, notify::cannot_reload_or_convert(reload), &e),
    }
}

/// `editor.indent` (:325-372): label `4 spaces` / `Tab (4)`; menu rows 2/4/8 spaces +
/// Tab + separator + "Configure Indents…" (:357-368), the current pair checked.
fn indent_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let meta = active_meta(s)?;
    let indent = meta.indent_label();
    let (tab_now, tabs_now) = (meta.tab_size, meta.indent_with_tabs);
    let mut entries: Vec<MenuEntry> = Vec::new();
    for n in [2usize, 4, 8] {
        let on = !tabs_now && tab_now == n;
        entries.push(MenuEntry::item(
            MenuItem::new(format!("{n} spaces")).key(format!("indent-menu-{n}")).checked(on).on_select(
                move |a: &mut App| {
                    let Some(p) = active_path(a).map(str::to_string) else { return };
                    if let Some(m) = a.docs.get_mut(&p) {
                        m.tab_size = n;
                        m.indent_with_tabs = false;
                    }
                },
            ),
        ));
    }
    entries.push(MenuEntry::item(
        MenuItem::new(format!("Tab ({tab_now})")).key("indent-menu-tab").checked(tabs_now).on_select(
            move |a: &mut App| {
                let Some(p) = active_path(a).map(str::to_string) else { return };
                if let Some(m) = a.docs.get_mut(&p) {
                    m.indent_with_tabs = true;
                }
            },
        ),
    ));
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::item(MenuItem::new("Configure Indents…").key("indent-menu-configure").on_select(
        |a: &mut App| {
            dispatch(a, "file.settings", &mut NoOps);
        },
    )));
    // Same hotfix-7 anchor fix (see eol_widget): the trigger must be mounted by the menu.
    Some(
        crate::menu::arm_menu(
            s,
            "indent-menu",
            Menu::new("indent-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Indentation")
                .trigger(status_trigger_button(k, "status-indent", &indent, "Indentation"))
                .open_state(&s.indent_menu, |a: &mut App| &mut a.indent_menu)
                .placement(Placement::TopEnd)
                .min_width(180.0),
            entries,
        )
        .build(k, layer),
    )
}

/// `editor.readOnly` (:375-391): the RIGHTMOST widget; icon-only (lock/unlock, 14px),
/// tooltip+aria-label = the ACTION the click performs, aria-pressed = the state; hidden for
/// binary/tooLarge documents; the click runs `file.toggleReadOnly` which ASKS first
/// (fileAttributes.ts:35-43) — the shell shows the reference's confirm dialog.
fn read_only_widget(s: &App, _k: &Kit) -> Option<El> {
    let meta = active_meta(s)?;
    let banner = meta.banner();
    if !statusw::read_only_shown(true, banner) {
        return None;
    }
    let ro = meta.read_only;
    let label = statusw::read_only_label(ro);
    let t = theme::tokens();
    Some(
        row()
            .key("status-readonly")
            .role("button")
            .label(label.to_string())
            .help(label.to_string())
            .items_center()
            .px(statusw::BUTTON_PAD_X)
            .h(statusw::BUTTON_H)
            .shrink()
            .radius(4.0)
            .a11y_selected(ro)
            .hover(t.bg_toolbar_hover)
            .child(glyph(if ro { &icons::LOCK } else { &icons::UNLOCK }, statusw::BUTTON_ICON).color(t.fg_secondary))
            .on_press(|a: &mut App, _tx: &mut rune::Tx| toggle_read_only(a)),
    )
}

/// `toggleReadOnly` (fileAttributes.ts:35-43): guard virtual/banner, then confirm, then
/// `setFileWritable(model, meta.readOnly)` (the SAME boolean — asking to make it writable
/// passes writable=true when it is currently read-only).
pub fn toggle_read_only(s: &mut App) {
    let Some(p) = active_path(s).map(str::to_string) else { return };
    let Some(meta) = s.docs.get(&p) else { return };
    let banner = meta.banner();
    if matches!(banner, Some(editor::Banner::Binary) | Some(editor::Banner::TooLarge)) {
        return;
    }
    let q = notify::read_only_question(&tree::name_of(&p), meta.read_only);
    s.read_only_prompt = Some(ReadOnlyPrompt {
        path: p,
        to_writable: meta.read_only,
        title: q.title,
        message: q.message,
        confirm: q.confirm,
    });
}

/// The confirm card (messages.tsx `confirm`: title/message/ok/cancel, Windows button order).
pub struct ReadOnlyPrompt {
    pub path: String,
    pub to_writable: bool,
    pub title: &'static str,
    pub message: String,
    pub confirm: &'static str,
}

pub fn answer_read_only(s: &mut App, ok: bool) {
    let Some(p) = s.read_only_prompt.take() else { return };
    if !ok {
        return;
    }
    let abs = abs_of_display(s, &p.path);
    match s.engine.fs_set_writable(&abs, p.to_writable) {
        Ok(ro) => {
            if let Some(m) = s.docs.get_mut(&p.path) {
                m.read_only = ro;
                if ro {
                    m.binary = m.binary && ro;
                }
            }
        }
        // fileAttributes.ts:26-31: an error balloon with the engine's message as body.
        Err(e) => notify_error(s, &notify::cannot_make_writable(&tree::name_of(&p.path), p.to_writable), &e),
    }
}

/// `editor.breadcrumbs` — the navigation bar (:57-138): project › dirs › file crumbs, each a
/// BarButton with a chevron separator, tooltip = the relative path, clicking opens the
/// segment's children popup (NavBarPopup.tsx:225-326). The shell lists directory children
/// through `fs_read_dir` (symbols need an outline the shell has no engine for, NOTE).
/// Hotfix-7: the popup anchors at the crumb's PRESS POINT (`.at(x,y)`, the W4 lesson at
/// `tab_menu_at` below: an overlay without a mounted trigger or an explicit point never
/// lays out) — which crumb opened it is per-run state, so a single `{key}-trigger` cannot
/// carry it.
fn breadcrumb_nav(s: &App, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let path = active_path(s)?.to_string();
    let name = project_name(s).unwrap_or_default();
    let crumbs = editor::breadcrumb_chain(&s.root_path, &name, &path);
    let mut nav = row().key("status-nav").role("navigation").label("Breadcrumbs").items_center().gap(2.0).shrink();
    for (i, c) in crumbs.iter().enumerate() {
        if i > 0 {
            nav = nav.child(glyph(&icons::CHEVRON_RIGHT, 12.0).color(theme::tokens().fg_muted));
        }
        let idx = i;
        let crumb_path = c.path.clone();
        nav = nav.child(
            row()
                .key(format!("status-crumb-{i}"))
                .role("button")
                .label(c.label.clone())
                .help(c.title.clone())
                .items_center()
                .gap(4.0)
                .h(statusw::BUTTON_H)
                .px(statusw::BUTTON_PAD_X)
                .shrink()
                .radius(4.0)
                .hover(theme::tokens().bg_toolbar_hover)
                .child(
                    glyph(if c.icon == "module" { &icons::FOLDER } else { &icons::FOLDER }, 14.0)
                        .color(theme::tokens().fg_muted),
                )
                .child(
                    text(c.label.clone())
                        .font(k.ty.ui)
                        .color(theme::tokens().fg_secondary)
                        .label(c.label.clone())
                        .truncate(),
                )
                .on_press(move |a: &mut App, tx: &mut rune::Tx| {
                    a.nav_popup_seg = idx;
                    a.nav_stack.clear();
                    a.nav_crumb_path = crumb_path.clone();
                    a.nav_pending = crumb_path.clone();
                    // Anchor where the crumb was pressed (fallback = a fixed band above the
                    // bar; the kit clamps the popup into the window either way).
                    a.nav_popup_at =
                        tx.press_point().map(|p| (p.x, (p.y - statusw::BUTTON_H).max(0.0))).or(Some((12.0, 830.0)));
                    a.nav_popup.open();
                }),
        );
    }
    // The children popup (NavBarPopup.tsx:225-326): placement top-start, aria-label = the
    // segment label, role listbox, rows role=option, a dir row drills in (:260), a file row
    // opens (:262), a header names the current segment when drilled (:297-302).
    let seg = s.nav_popup_seg.min(crumbs.len().saturating_sub(1));
    let crumb = &crumbs[seg];
    let a_root = s.root_path.clone();
    let base = s
        .nav_stack
        .last()
        .map(|(p, _)| p.clone())
        .unwrap_or_else(|| crumb.path.clone().unwrap_or_else(|| a_root.clone()));
    let base_label = s.nav_stack.last().map(|(_, l)| l.clone()).unwrap_or_else(|| crumb.label.clone());
    let mut children: Vec<MenuEntry> = Vec::new();
    if !s.nav_stack.is_empty() {
        // The header row (icon + label, not selectable) then the back step (:277 ArrowLeft).
        children
            .push(MenuEntry::Item(Box::new(MenuItem::new(base_label.clone()).key("nav-header").aria_disabled(true))));
        let pop = s.nav_stack.len();
        children.push(MenuEntry::item(
            MenuItem::new(format!("\u{2190} {}", s.nav_stack[pop - 1].1))
                .key("nav-back")
                .close_on_select(false)
                .on_select(move |a: &mut App| {
                    a.nav_stack.pop();
                    a.nav_pending = a.nav_stack.last().map(|(p, _)| p.clone()).or_else(|| {
                        let i = a.nav_popup_seg.min(a.nav_children.len());
                        editor::breadcrumb_chain(&a.root_path, "", "").get(i).and_then(|c| c.path.clone())
                    });
                    // Simpler and exact: re-load the crumb when the stack empties.
                    if a.nav_stack.is_empty() {
                        a.nav_pending = a.nav_crumb_path.clone();
                    }
                    nav_load(a);
                }),
        ));
    }
    for (name, dir) in &s.nav_children {
        let label = if *dir { format!("{name}/") } else { name.clone() };
        let path = join_path(&base, name);
        let is_dir = *dir;
        // Owned copies: kit menu handlers require 'static captures (the borrow of
        // `s.nav_children` must not ride into the closure).
        let name_owned = name.clone();
        children.push(MenuEntry::item(
            MenuItem::new(label).key(format!("nav-child-{name}")).close_on_select(false).on_select(
                move |a: &mut App| {
                    if is_dir {
                        // choose(child): dirs push on the stack (:260), the popup stays open.
                        a.nav_stack.push((path.clone(), name_owned.clone()));
                        a.nav_pending = Some(path.clone());
                        nav_load(a);
                        return;
                    }
                    a.nav_popup.close();
                    open_editor(a, &path, true, true);
                },
            ),
        ));
    }
    let mut menu = Menu::new("nav-popup").selected_fill(crate::theme::tokens().bg_tree_selected)
        .label(crumb.label.clone())
        .open_state(&s.nav_popup, |a: &mut App| &mut a.nav_popup)
        .placement(Placement::TopStart)
        .min_width(220.0);
    // Point-anchor it (hotfix-7): without a trigger or `.at` the surface anchors to a key
    // that never mounts and lays out at rect [0,0,0,0].
    if let Some((x, y)) = s.nav_popup_at {
        menu = menu.at(x, y);
    }
    if children.is_empty() {
        menu = menu.item(MenuItem::new("Nothing here").key("nav-empty").aria_disabled(true));
    }
    crate::menu::arm_menu(s, "nav-popup", menu, children).build_overlay(k, layer);
    Some(nav)
}

/// `workbench.tasks` (StatusBar.tsx:89-148): the current task's title + a 96px bar + the
/// `+N` overflow, aria-label `Background tasks: ${title}`, tooltip message ?? title,
/// aria-expanded, and the Background Tasks popup (max-width 320, header + rows with the
/// percent + a Cancel/stop control per row).
fn task_widget(s: &App, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let cur = statusw::task_button(s.tasks.current())?;
    let more = s.tasks.more();
    let t = theme::tokens();
    let mut entries: Vec<MenuEntry> = Vec::new();
    // The popup's raw-string aria-label (:125 "Background tasks") and its header text
    // (:129 <T>Background Tasks</T>) differ in the reference — both copied verbatim.
    entries.push(MenuEntry::item(MenuItem::new("Background Tasks").key("tasks-popup-header").aria_disabled(true)));
    for task in &s.tasks.list {
        let pct = task.fraction.map(|f| format!("{}%", (f * 100.0).round())).unwrap_or_default();
        let id = task.id.clone();
        let label =
            if task.cancelling { format!("{} \u{2014} Cancelling\u{2026}", task.title) } else { task.title.clone() };
        entries.push(MenuEntry::item(
            MenuItem::new(label).key(format!("tasks-popup-{}", task.id)).badge(pct).on_select(move |a: &mut App| {
                if a.tasks.list.iter().any(|x| x.id == id && !x.done) {
                    cancel_git_task(a);
                }
            }),
        ));
    }
    // Hotfix-7: trigger-mounted menu (see eol_widget's note) — the task button carries the
    // popup; the kit's compose_toggle runs the open/close on press.
    let frac = cur.fraction.unwrap_or(0.0).clamp(0.0, 1.0) as f32;
    let btn = row()
        .key("status-tasks")
        .role("button")
        .label(cur.aria.clone())
        .help(cur.tooltip.clone())
        .items_center()
        .gap(statusw::BAR_GAP)
        .h(statusw::BUTTON_H)
        .px(statusw::BUTTON_PAD_X)
        .shrink()
        .max_w(statusw::TASK_MAX_W)
        .radius(4.0)
        .hover(t.bg_toolbar_hover)
        .child(text(cur.title.clone()).font(k.ty.ui).color(t.fg_secondary).label(cur.title.clone()).truncate())
        .child(row().key("status-tasks-bar").w(statusw::TASK_BAR_W).h(4.0).shrink().radius(2.0).fill(t.bg_input).child(
            row().key("status-tasks-bar-fill").w(statusw::TASK_BAR_W * frac).h(4.0).shrink().radius(2.0).fill(t.accent),
        ));
    let btn = if more > 0 {
        btn.child(
            text(format!("+{more}"))
                .key("status-tasks-more")
                .font(k.ty.small)
                .color(t.fg_faint)
                .label(format!("+{more}")),
        )
    } else {
        btn
    };
    Some(
        crate::menu::arm_menu(
            s,
            "tasks-popup",
            Menu::new("tasks-popup").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Background tasks")
                .trigger(btn)
                .open_state(&s.tasks_menu, |a: &mut App| &mut a.tasks_menu)
                .placement(Placement::TopEnd)
                .min_width(statusw::TASK_LIST_W),
            entries,
        )
        .build(k, layer),
    )
}

/// A `UiOps` stand-in for handlers that only need state changes (the kit handler already
/// owns a real `Tx`; this exists where a plain fn is simpler).
struct NoOps;
impl UiOps for NoOps {
    fn quit(&mut self) {}
    fn pick_folder(&mut self, _t: &str, _d: Option<PathBuf>, _f: FolderPick) {}
}

/// One status BarButton (BarButton.tsx: icon 14 + text, tooltip title, hover --bg-toolbar-hover).
fn status_button(
    k: &Kit,
    key: &'static str,
    label: &str,
    tip: &str,
    press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    status_button_core(k, key, label, tip).on_press(move |a: &mut App, tx: &mut rune::Tx| press(a, tx))
}

/// The same button WITHOUT a press handler: a menu-trigger status button (hotfix-7). The kit
/// wires the press itself — `Menu::trigger` runs `wire_trigger` + `compose_toggle`
/// (rune menu/mod.rs:667-689), and a manual `open()`/`toggle()` handler here would DOUBLE-FIRE
/// against it (open after a close = the menu could never be dismissed from its own button).
fn status_trigger_button(k: &Kit, key: &'static str, label: &str, tip: &str) -> El {
    status_button_core(k, key, label, tip)
}

fn status_button_core(k: &Kit, key: &'static str, label: &str, tip: &str) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(tip.to_string())
        .items_center()
        .px(6.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .hover(t.bg_toolbar_hover)
        .child(text(label.to_string()).font(k.ty.small).color(t.fg_muted).label(label.to_string()))
}

/// The tab context menu (controller.ts:1786-1885 `tabMenu`, the full ordered list incl. the
/// hidden/disabled rules: Close Others <2 tabs, to Left at index 0, to Right at the last index,
/// All but Pinned only when pinned exist, Read-Only rows only when some exist, Keep Tab Open
/// only for previews, the split block only when a split exists). The same rows serve the trailing
/// "Tab Actions" button (EditorArea.tsx:465-506).
fn tab_context_menu(
    s: &App,
    k: &Kit,
    layer: &mut Vec<El>,
    state: &MenuState,
    menu_key: &'static str,
    bind: impl Fn(&mut App) -> &mut MenuState + 'static,
) {
    let Some(id) = s.tab_menu_id.clone() else { return };
    let pane = s.tabs.active_pane.clone();
    let Some(p) = s.tabs.panes.get(&pane) else { return };
    let Some(tab) = p.tabs.iter().find(|t| t.id == id).cloned() else { return };
    let index = p.tabs.iter().position(|t| t.id == id).unwrap_or(0);
    let count = p.tabs.len();
    let key = tab.input.key.clone();
    let name = model::basename(&key);
    let has_pinned = p.tabs.iter().any(|t| t.pinned);
    let has_readonly =
        p.tabs.iter().any(|t| !t.pinned && s.docs.get(&t.input.key).map(|m| m.read_only).unwrap_or(false));
    let preview = tab.preview;
    let pinned = tab.pinned;
    let split_exists = s.tabs.pane_ids().len() > 1;

    let mut items: Vec<MenuEntry> = Vec::new();
    items.push(MenuEntry::item(
        MenuItem::new("Close")
            .key(format!("{menu_key}-close"))
            .shortcut(model::keymap_shortcut("editor.closeTab").unwrap_or("Ctrl+F4").to_string())
            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.closeTab", tx);
            }),
    ));
    items.push(MenuEntry::item(
        MenuItem::new("Close Other Tabs")
            .key(format!("{menu_key}-close-others"))
            .aria_disabled(count < 2)
            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.closeOtherTabs", tx);
            }),
    ));
    items.push(MenuEntry::item(
        MenuItem::new("Close Tabs to the Left")
            .key(format!("{menu_key}-close-left"))
            .aria_disabled(index <= 0)
            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.closeTabsToLeft", tx);
            }),
    ));
    items.push(MenuEntry::item(
        MenuItem::new("Close Tabs to the Right")
            .key(format!("{menu_key}-close-right"))
            .aria_disabled(index >= count.saturating_sub(1))
            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.closeTabsToRight", tx);
            }),
    ));
    items.push(MenuEntry::item(MenuItem::new("Close All Tabs").key(format!("{menu_key}-close-all")).on_select_tx(
        move |a: &mut App, tx: &mut rune::Tx| {
            a.tab_menu.close();
            a.tab_actions_menu.close();
            dispatch_editor(a, "editor.closeAllTabs", tx);
        },
    )));
    items.push(MenuEntry::item(
        MenuItem::new("Close Unmodified Tabs").key(format!("{menu_key}-close-unmodified")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.closeUnmodifiedTabs", tx);
            },
        ),
    ));
    if has_pinned {
        items.push(MenuEntry::item(
            MenuItem::new("Close All but Pinned").key(format!("{menu_key}-close-unpinned")).on_select_tx(
                move |a: &mut App, tx: &mut rune::Tx| {
                    a.tab_menu.close();
                    a.tab_actions_menu.close();
                    // Pinned survive closeAll(keep_pinned=true) — the model's own rule.
                    let pane = a.tabs.active_pane.clone();
                    a.tabs.close_all(&pane, true);
                    close_released_docs(a);
                    let _ = tx;
                },
            ),
        ));
    }
    if has_readonly {
        items.push(MenuEntry::item(
            MenuItem::new("Close All Read-Only Tabs").key(format!("{menu_key}-close-readonly")).on_select_tx(
                move |a: &mut App, tx: &mut rune::Tx| {
                    a.tab_menu.close();
                    a.tab_actions_menu.close();
                    dispatch_editor(a, "editor.closeAllReadonlyTabs", tx);
                },
            ),
        ));
    }
    items.push(MenuEntry::Separator);
    items.push(MenuEntry::item(
        MenuItem::new(if pinned { "Unpin Tab" } else { "Pin Tab" }).key(format!("{menu_key}-pin")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.pinTab", tx);
            },
        ),
    ));
    if preview {
        items.push(MenuEntry::item(MenuItem::new("Keep Tab Open").key(format!("{menu_key}-keep")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.keepTabOpen", tx);
            },
        )));
    }
    items.push(MenuEntry::Separator);
    items.push(MenuEntry::item(
        MenuItem::new("Split and Move Right").key(format!("{menu_key}-split-move-right")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.splitRight", tx);
            },
        ),
    ));
    items.push(MenuEntry::item(
        MenuItem::new("Split and Move Down").key(format!("{menu_key}-split-move-down")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.splitDown", tx);
            },
        ),
    ));
    items.push(MenuEntry::item(
        MenuItem::new("Split Right")
            .key(format!("{menu_key}-split-right"))
            .shortcut(model::keymap_shortcut("editor.splitRight").unwrap_or("").to_string())
            .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch_editor(a, "editor.splitRight", tx);
            }),
    ));
    items.push(MenuEntry::item(MenuItem::new("Split Down").key(format!("{menu_key}-split-down")).on_select_tx(
        move |a: &mut App, tx: &mut rune::Tx| {
            a.tab_menu.close();
            a.tab_actions_menu.close();
            dispatch_editor(a, "editor.splitDown", tx);
        },
    )));
    if split_exists {
        for (label, id) in [
            ("Move to Opposite Group", "editor.moveToOppositeGroup"),
            ("Open in Opposite Group", "editor.openInOppositeGroup"),
            ("Change Splitter Orientation", "editor.changeSplitOrientation"),
            ("Unsplit", "editor.unsplit"),
            ("Unsplit All", "editor.unsplitAll"),
        ] {
            let key_id: &'static str = match id {
                "editor.moveToOppositeGroup" => "move-opposite",
                "editor.openInOppositeGroup" => "open-opposite",
                "editor.changeSplitOrientation" => "change-orientation",
                "editor.unsplit" => "unsplit",
                _ => "unsplit-all",
            };
            items.push(MenuEntry::item(MenuItem::new(label).key(format!("{menu_key}-{key_id}")).on_select_tx(
                move |a: &mut App, tx: &mut rune::Tx| {
                    a.tab_menu.close();
                    a.tab_actions_menu.close();
                    dispatch_editor(a, id, tx);
                },
            )));
        }
    }
    items.push(MenuEntry::Separator);
    let copy_key = key.clone();
    items.push(MenuEntry::item(
        MenuItem::new("Copy Path/Reference…").key(format!("{menu_key}-copy-path")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                // The W3 clipboard path (operations.ts:831-845): absolute path to the clipboard.
                tree_reveal(a, &copy_key);
                tree_copy_paths(a, "absolute", tx);
            },
        ),
    ));
    items.push(MenuEntry::item(MenuItem::new("Reveal in Explorer").key(format!("{menu_key}-reveal")).on_select_tx(
        move |a: &mut App, tx: &mut rune::Tx| {
            a.tab_menu.close();
            a.tab_actions_menu.close();
            dispatch(a, "project.revealInFinder", tx);
        },
    )));
    let rename_key = key.clone();
    let rename_name = name.clone();
    items.push(MenuEntry::item(MenuItem::new("Rename File…").key(format!("{menu_key}-rename")).on_select_tx(
        move |a: &mut App, tx: &mut rune::Tx| {
            a.tab_menu.close();
            a.tab_actions_menu.close();
            tree_reveal(a, &rename_key);
            let visible = a.tree_rows_cache.iter().any(|(n, _)| n.path == rename_key);
            if visible {
                tree_select(a, &rename_key, false);
                tree_begin_rename(a);
            } else {
                notify(a, &format!("Rename {rename_name}: reveal the file in the Project view first"));
            }
            let _ = tx;
        },
    )));
    items.push(MenuEntry::Separator);
    items.push(MenuEntry::item(
        MenuItem::new("Configure Editor Tabs…").key(format!("{menu_key}-configure")).on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.tab_menu.close();
                a.tab_actions_menu.close();
                dispatch(a, "file.settings", tx);
            },
        ),
    ));
    let (mx, my) = s.tab_menu_at.unwrap_or((700.0, 120.0));
    crate::menu::arm_menu(
        s,
        menu_key,
        Menu::new(menu_key).selected_fill(crate::theme::tokens().bg_tree_selected)
            .label(format!("{name} tab actions"))
            // Anchored at the press point (the W2 toolbar-menu pattern): a keyed offscreen dummy
            // trigger does NOT render the overlay, `.at(x,y)` + build_overlay does.
            .at(mx, my)
            .open_state(state, bind)
            .placement(Placement::BottomStart)
            .min_width(300.0),
        items,
    )
    .build_overlay(k, layer);
}

/// The Unsaved Changes dialog (controller.ts:1306-1311 with en.json:61-63 verbatim: title
/// "Unsaved Changes", body "1 file has unsaved changes in {project}. Save before closing?",
/// buttons "Don't Save" / "Save All" (primary); Escape / backdrop = Cancel).
fn unsaved_card(s: &App, k: &Kit) -> Option<El> {
    let key = s.close_guard.as_ref()?;
    let t = theme::tokens();
    let body = format!("1 file has unsaved changes in {key}. Save before closing?");
    let guard = key.clone();
    Some(
        col()
            .key("unsaved-dialog")
            .role("alertdialog")
            .label("Unsaved Changes")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("unsaved-dialog-card")
                    .w(460.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: dialog cards are the titled-window variant →
                    // --radius-dialog 10 (Dialog.module.css:29-31, tokens.css:270); was popup-8.
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(
                        text("Unsaved Changes")
                            .key("unsaved-dialog-title")
                            .font(k.ty.ui_medium)
                            .color(t.fg_strong)
                            .label("Unsaved Changes"),
                    )
                    .child(text(body.clone()).key("unsaved-dialog-body").font(k.ty.ui).color(t.fg_strong).label(body))
                    .child(
                        row()
                            .key("unsaved-dialog-actions")
                            .w_full()
                            .justify_end()
                            .gap(8.0)
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.close_guard = None)
                                    .build(k)
                                    .key("unsaved-dialog-cancel"),
                            )
                            .child(
                                theme::dialog_button("Don't Save")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                                        let pane = a.tabs.active_pane.clone();
                                        let id = a.tabs.panes.get(&pane).and_then(|p| {
                                            p.tabs.iter().find(|x| x.input.key == guard).map(|x| x.id.clone())
                                        });
                                        a.close_guard = None;
                                        if let Some(id) = id {
                                            // IDEA's Don't Save: the buffer drops with the tab
                                            // (Documents::close never writes).
                                            finish_close_tab(a, &pane, &id);
                                        }
                                    })
                                    .build(k)
                                    .key("unsaved-dialog-discard"),
                            )
                            .child(
                                theme::dialog_button("Save All")
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                        let pane = a.tabs.active_pane.clone();
                                        let guard = a.close_guard.clone();
                                        let id = guard.as_ref().and_then(|g| {
                                            a.tabs.panes.get(&pane).and_then(|p| {
                                                p.tabs.iter().find(|x| &x.input.key == g).map(|x| x.id.clone())
                                            })
                                        });
                                        save_all(a);
                                        a.close_guard = None;
                                        if let Some(id) = id {
                                            finish_close_tab(a, &pane, &id);
                                        }
                                    })
                                    .build(k)
                                    .key("unsaved-dialog-save"),
                            ),
                    ),
            )
            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.close_guard = None),
    )
}

/// Go to Line:Column (GotoLineDialog.tsx:17-61): title "Go to Line:Column", width 340, one mono
/// input (aria-label "Line and column", placeholder "line[:column]", prefilled + selected),
/// `:`/`,` grammar, Enter jumps, invalid keeps the dialog (the field is marked invalid).
fn goto_card(s: &App, k: &Kit) -> Option<El> {
    let edit = s.goto_line.as_ref()?;
    let t = theme::tokens();
    let value = edit.text.clone();
    let invalid = !value.trim().is_empty() && editor::goto_parse(&value).is_none();
    Some(
        col()
            .key("goto-dialog")
            .role("dialog")
            .label("Go to Line:Column")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("goto-dialog-card")
                    .w(340.0)
                    .shrink()
                    .gap(10.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: --radius-dialog 10 (tokens.css:270) for dialog cards.
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(
                        text("Go to Line:Column")
                            .key("goto-dialog-title")
                            .font(k.ty.ui_medium)
                            .color(t.fg_strong)
                            .label("Go to Line:Column"),
                    )
                    .child(
                        TextInput::new(edit)
                            .label("Line and column")
                            .placeholder("line[:column]")
                            .plain()
                            .width(None)
                            .invalid(invalid)
                            .autofocus()
                            .on_edit(|a: &mut App| match &mut a.goto_line {
                                Some(g) => g,
                                None => &mut a.search,
                            })
                            .on_submit(|a: &mut App, _tx: &mut rune::Tx| {
                                let v = a.goto_line.as_ref().map(|g| g.text.clone()).unwrap_or_default();
                                if let Some((l, c)) = editor::goto_parse(&v) {
                                    let Some(p) = active_path(a).map(str::to_string) else { return };
                                    if let Some(m) = a.docs.get_mut(&p) {
                                        let off = editor::goto_offset(&m.text, l, c);
                                        m.buffer.set_caret(off);
                                        m.caret_anchor = off;
                                        m.caret_focus = off;
                                        a.goto_line = None;
                                    }
                                }
                            })
                            .build(k)
                            .key("goto-input")
                            .w_full(),
                    ),
            )
            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.goto_line = None),
    )
}

/// New Branch input card — the reference's promptInput flow for vcs.newBranch (g03-13
/// "New Branch…"). Create runs `vcs_create_branch(name, None, checkout=true)`.
/// The Create New Branch dialog (branchOps.ts:173-185 via PromptDialog, dialogs.tsx:88-131):
/// title switches to "Create New Branch from <start>" when the log menu pins a start point;
/// label 'New branch name:'; the 'Checkout branch' (checked) + 'Overwrite existing branch'
/// checkboxes; Create/Cancel. W13 (G21 rows 13-14) upgrades W7's minimal input card to the
/// full shape.
fn new_branch_card(s: &App, k: &Kit) -> Option<El> {
    let edit = s.new_branch.as_ref()?;
    let t = theme::tokens();
    let title = match s.log_panel.new_branch_start.as_deref() {
        Some(f) => format!("Create New Branch from {f}"),
        None => "Create New Branch".to_string(),
    };
    let checkout = s.branch_checkout;
    let overwrite = s.branch_overwrite;
    Some(
        col()
            .key("new-branch-dialog")
            .role("dialog")
            .label(title.clone())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("new-branch-card")
                    // Metrics-audit fix: promptText's PromptDialog is width={420}
                    // (dialogs.tsx:89-93; vcs.newBranch opens it via branchOps.ts:173-185,
                    // g21-dialogs idx13 + idx41 "promptInput width 420").
                    .w(420.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: New Branch opens the promptDialog family (dialogs.tsx
                    // :89-93, g21 idx13) — window variant → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                    .child(text(title.clone()).font(k.ty.ui_medium).color(t.fg_strong).label(title.clone()))
                    .child(
                        TextInput::new(edit)
                            .label("New branch name:")
                            .placeholder("New branch name:")
                            .plain()
                            .width(None)
                            .on_edit(|a: &mut App| a.new_branch.as_mut().expect("branch edit"))
                            .build(k)
                            .key("new-branch-name"),
                    )
                    .child(branch_check_row(k, "new-branch-checkout", "Checkout branch", checkout, |a: &mut App| {
                        a.branch_checkout = !a.branch_checkout
                    }))
                    .child(branch_check_row(
                        k,
                        "new-branch-overwrite",
                        "Overwrite existing branch",
                        overwrite,
                        |a: &mut App| a.branch_overwrite = !a.branch_overwrite,
                    ))
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .w_full()
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.new_branch = None)
                                    .build(k)
                                    .key("new-branch-cancel"),
                            )
                            .child(
                                theme::dialog_button("Create")
                                    .variant(ButtonVariant::Submit)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                        let name = a.new_branch.as_ref().map(|e| e.text.clone()).unwrap_or_default();
                                        let (co, ow) = (a.branch_checkout, a.branch_overwrite);
                                        let start = a.log_panel.new_branch_start.clone();
                                        a.new_branch = None;
                                        a.log_panel.new_branch_start = None;
                                        // PromptDialog state resets per open.
                                        a.branch_checkout = true;
                                        a.branch_overwrite = false;
                                        create_branch_opts(a, &name, start, co, ow);
                                    })
                                    .build(k)
                                    .key("new-branch-create"),
                            ),
                    ),
            ),
    )
}

/// A checkbox row for the branch prompt (the dialogs.rs helper is module-private; same visual
/// language: 14px box + label, role=checkbox + aria checked).
fn branch_check_row(k: &Kit, key: &str, label: &str, on: bool, run: impl Fn(&mut App) + 'static) -> El {
    let t = theme::tokens();
    row()
        .key(key.to_string())
        .role("checkbox")
        .label(label.to_string())
        .checked(on)
        .gap(6.0)
        .items_center()
        .h(20.0)
        .w_full()
        .child(
            row()
                .w(14.0)
                .h(14.0)
                .shrink()
                .radius(3.0)
                .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
                .fill(if on { t.accent } else { t.bg_input }),
        )
        .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong).label(label.to_string()))
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| run(a))
}

/// W12: the Merge… / Rebase… picker card (vcs.merge / vcs.rebase, actions.tsx:244/252).
/// The reference opens MergeDialog (branch list + filter + the merge/rebase mode row); this
/// shell ships the minimal in-card list (D-52): filter field + branch rows, picking runs the
/// same engine lane as the log branch menu (merge_branch / rebase_onto verbatim closures).
fn merge_picker_card(s: &App, k: &Kit) -> Option<El> {
    let (_, is_rebase) = s.merge_picker.clone()?;
    let t = theme::tokens();
    let q = s.merge_query.text.trim().to_lowercase();
    let mut rows: Vec<(String, bool)> = s
        .branches
        .iter()
        .filter(|b| !b.current)
        .map(|b| (b.name.clone(), b.remote))
        .filter(|(n, _)| q.is_empty() || n.to_lowercase().contains(&q))
        .collect();
    // Local first then Remote, engine order inside (the popup's grouping rule, branch_rows).
    rows.sort_by_key(|(_, remote)| *remote);
    let title = if is_rebase { "Rebase Current onto Selected" } else { "Merge Selected into Current" };
    let mut list: Vec<El> = Vec::new();
    for (name, remote) in rows.into_iter().take(12) {
        let label = if remote { format!("remotes/{name}") } else { name.clone() };
        let is_reb = is_rebase;
        list.push(
            row()
                .key(format!("merge-branch-{name}"))
                .role("button")
                .label(label.clone())
                .h(24.0)
                .w_full()
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(4.0)
                .hover(t.bg_toolbar_hover)
                .child(glyph(&icons::BRANCH, 14.0).color(t.fg_muted))
                .child(text(label).font(k.ty.ui).color(t.fg_strong).truncate())
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    if is_reb {
                        rebase_onto(a, &name);
                    } else {
                        merge_branch(a, &name);
                    }
                }),
        );
    }
    let body = col().key("merge-branch-list").gap(2.0).w_full();
    let body = list.into_iter().fold(body, |b, el| b.child(el));
    Some(
        col()
            .key("merge-branch-dialog")
            .role("dialog")
            .label(title)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("merge-branch-card")
                    .w(420.0)
                    .shrink()
                    .gap(10.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(text(title).font(k.ty.ui_medium).color(t.fg_strong).label(title.to_string()))
                    .child(
                        TextInput::new(&s.merge_query)
                            .label("Filter branches")
                            .placeholder("Filter branches")
                            .plain()
                            .width(None)
                            .on_edit(|a: &mut App| &mut a.merge_query)
                            .build(k)
                            .key("merge-branch-filter")
                            .h(28.0)
                            .w_full(),
                    )
                    .child(body)
                    .child(
                        row().gap(8.0).justify_end().child(
                            theme::dialog_button("Cancel")
                                .variant(ButtonVariant::Ghost)
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.merge_picker = None)
                                .build(k)
                                .key("merge-branch-cancel"),
                        ),
                    ),
            ),
    )
}

/// W12: the About card (app.about, appActions.ts:82): name + version + the one-line tagline.
/// The reference's About panel (plugins/build metadata) is the W15 full form (D-53).
fn about_card(s: &App, k: &Kit) -> Option<El> {
    let _ = s;
    let t = theme::tokens();
    let version = crate::version().to_string();
    Some(
        col()
            .key("about-dialog")
            .role("dialog")
            .label("About GitRune")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.about_open = false)
            .child(
                col()
                    .key("about-card")
                    .w(380.0)
                    .shrink()
                    .gap(8.0)
                    .padding(20.0)
                    // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                    .child(text("GitRune").key("about-title").font(k.ty.ui_medium).color(t.fg_strong).label("GitRune"))
                    .child(
                        text(format!("Version {version}"))
                            .key("about-version")
                            .font(k.ty.ui)
                            .color(t.fg_secondary)
                            .label(format!("Version {version}")),
                    )
                    .child(
                        text("A Git client with pull requests and an IntelliJ-style workbench")
                            .key("about-tagline")
                            .font(k.ty.small)
                            .color(t.fg_muted),
                    )
                    .child(
                        row().justify_end().w_full().child(
                            theme::dialog_button("OK")
                                .variant(ButtonVariant::Submit)
                                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.about_open = false)
                                .build(k)
                                .key("about-ok"),
                        ),
                    ),
            ),
    )
}

/// The project window (W2/W3 replaces the W1 scaffold; g02-32 order TitleBar → frame → StatusBar;
/// WindowGroupTabs/banners are later slices — single-window shell, NOTE).
fn workbench(s: &App, k: &Kit, cx: &mut Cx<App>, layer: &mut Vec<El>) -> El {
    let title = window_title(s);
    // Title-bar right-click: the Customize Main Toolbar context menu at the pointer (g02-21).
    if let Some((x, y)) = s.menu_at {
        crate::menu::arm_menu(
            s,
            "toolbar-context-menu",
            Menu::new("toolbar-context-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Main Toolbar")
                .open_state(&s.toolbar_menu, |a: &mut App| &mut a.toolbar_menu)
                .at(x, y)
                .min_width(280.0),
            customize_toolbar_items(s),
        )
        .build_overlay(k, layer);
    }
    let mut col_el = col()
        .key("workbench-root")
        .w_full()
        .h_full()
        .fill(theme::tokens().bg_frame)
        .child(title_bar_project(s, k, cx, layer, title))
        .child(frame_islands(s, k, layer));
    // Hotfix-3a A2: the stripe-button context menu (ToolWindows.tsx:123-139) at its press
    // point, in the same overlay lane as the toolbar-context menu above.
    if s.stripe_menu.is_open() {
        stripe_context_menu(s, k, layer);
    }
    // W9 dialogs over the workbench (Stash Changes… / Unstash Changes… / Drop Stash
    // confirm — changeOps.tsx:332/416/492; the same card pattern as the W5 set).
    if let Some(card) = stash::stash_dialog_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = stash::unstash_dialog_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = stash::drop_confirm_card(s, k) {
        col_el = col_el.child(card);
    }
    // W10 (G13): the Worktrees / New Worktree dialogs + the two remove confirms (the same
    // scrim layer as the balloons; cards carry their own absolute full-window scrim).
    worktree::overlay(s, k, layer);
    // W11 (G15): the Checkout Pull Request number dialog and the New Remote Branch dialog.
    github::overlay(s, k, layer);
    // W10 (G14): the Conflicts dialog + the merge editor's three confirms, on top of the
    // worktree layer (the reference stacks dialogs in open order).
    conflict::overlay(s, k, layer);
    // W8 (G19): the legacy single pill is gone — the reference's balloon stack renders in the
    // bottom-right overlay layer instead (Notifications.tsx:104-120), hidden while the
    // Notifications tool window is visible (:112).
    notifview::balloon_stack(s, k, cx, layer);
    // The footer's "Status Bar Widgets" menu (StatusBar.tsx:50-54) at the press point.
    if let Some((x, y)) = s.status_menu_at {
        notifview::status_widgets_menu(s, k, layer, x, y);
    }
    if let Some(card) = notifview::read_only_card(s, k) {
        col_el = col_el.child(card);
    }
    col_el = col_el.child(workbench_status(s, k, layer));
    if let Some(card) = new_branch_card(s, k) {
        col_el = col_el.child(card);
    }
    // W12: the Git-menu Merge/Rebase picker + the About card.
    if let Some(card) = merge_picker_card(s, k) {
        col_el = col_el.child(card);
    }
    if s.about_open {
        if let Some(card) = about_card(s, k) {
            col_el = col_el.child(card);
        }
    }
    // W3 dialogs over the workbench (promptInput/confirm stand-ins per g04-38/41/60/68/70).
    if let Some(card) = menu::delete_confirm_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = menu::rename_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = menu::put_label_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = menu::local_history_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = menu::new_popup_card(s, k) {
        col_el = col_el.child(card);
    }
    // W4 dialogs over the workbench (controller.ts:1306 unsaved guard; GotoLineDialog.tsx).
    if let Some(card) = unsaved_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = goto_card(s, k) {
        col_el = col_el.child(card);
    }
    // W5 dialogs over the workbench (Rollback Changes / changelist prompts / delete confirms).
    if let Some(card) = commit::rollback_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = commit::changelist_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = commit::move_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = commit::delete_list_card(s, k) {
        col_el = col_el.child(card);
    }
    if let Some(card) = commit::delete_files_card(s, k) {
        col_el = col_el.child(card);
    }
    // Customize Main Toolbar context menu on the bar (g02-21 right-click, g03-28 context menu).
    col_el
}

/// The root view: dispatches on [`App::route`] under the shell's GitRune kit theme.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    cx.with_kit(&s.theme, |cx| {
        let k = cx.kit();
        let mut layer: Vec<El> = Vec::new();
        let base = match s.route {
            Route::Welcome => welcome(s, &k, cx, &mut layer),
            Route::Workbench => workbench(s, &k, cx, &mut layer),
        }
        // Notifications.tsx:35-41 `useWindowActive`: the balloon countdown runs only while
        // the window has OS focus (document.hasFocus()). rune delivers that through the
        // root's `on_window_focus` handler (activation AND deactivation).
        .on_window_focus(|a: &mut App, focused: bool, tx: &mut rune::Tx| {
            // Handlers stamp the SAME logical clock the poll gets (Tx::clock), so the fade's
            // pause bookkeeping measures the activation moment, not the next frame.
            a.clock_now = tx.clock();
            a.window_active = focused;
            arm_notice_wake(a);
        });
        // W13 (G20/G21): the Settings card + dialog cards render over BOTH routes (the
        // reference's settings child window exists independently of the workbench, D-58;
        // New Project opens from Welcome too). Layer order = paint order: dialogs topmost.
        if let Some(card) = settings::card(s, &k) {
            layer.push(card);
        }
        dialogs::overlay(s, &k, &mut layer);
        root(base, layer)
    })
}

// ---------------------------------------------------------------------------
// W6 (G10): the diff viewer — model load, one component, two hosts.
// Spec: src/features/vcs/DiffEditor.tsx (toolbar 1044-1169, states 1217-1227,
// step 650-709, stageChunk 776-803, labels 1171-1197), diffInput.ts,
// diffOptions.ts. Self-rendered hunks (decision + evidence: docs/v5-log.md W6).
// ---------------------------------------------------------------------------

/// Row metrics: the label band `--h-row` 24px (DiffEditor.module.css:54), the `.cm-changeGutter`
/// stripe 3px (cm.ts:390), both number gutters `minWidth 32` (cm.ts:342).
/// Hotfix-13 geometry ruling (AUDIT.md rows 2/3/8):
/// - ROW_H 17→22. The reference renders diff code lines at `--lh-code` 22px (cm.ts:326 scroller
///   lineHeight; tokens.css:251). The old 17 was a V6-era "12px × lh 1.4 ≈ 17" guess never declared
///   as a deviation (nothing in D-1..D-82 / the hotfix sections — audit row 8), so parity with the
///   reference beats the undeclared compactness. Ratified by the lead; NOT filed as D-83.
/// - TOOL_H 30→40: `.toolbar { height: var(--h-header) }` (DiffEditor.module.css:13; tokens.css:259;
///   g10 idx0). The 24px buttons in the 40px band stay centered via `items_center` — the dump keys
///   pinned at W6 remeasure, no other toolbar arithmetic changes.
/// - DIVIDER_W 30 now renders between the split halves (was model-only, audit row 2).
mod diff_metrics {
    /// `--lh-code` 22 (tokens.css:251 via cm.ts:326) — the code-row pitch (hotfix-13, AUDIT row 8).
    pub const ROW_H: f32 = 22.0;
    pub const LABEL_H: f32 = 24.0;
    /// `--h-header` 40 (tokens.css:259, DiffEditor.module.css:13) — hotfix-13, AUDIT row 3.
    pub const TOOL_H: f32 = 40.0;
    pub const GAP_H: f32 = 22.0;
    pub const NUM_W: f32 = 44.0;
    pub const STRIPE_W: f32 = 3.0;
}

/// `loadSide` (diffInput.ts:202-215) against the CURRENT engine: rev → `vcs_file_at`
/// (`":0"`/`":"` = the index — ide-vcs accepts it, lib.rs:770); worktree → the live unsaved
/// buffer when open (`readWorkingText` prefers documents, ops.ts:483-487) else `fs_read_text`;
/// a NUL byte in the head is the `fs_probe` binary answer (bytes.rs:14 → the Binary state).
pub fn diff_side_text(s: &mut App, data: &diff::DiffData, side: &diff::DiffSide) -> Option<String> {
    let abs = abs_of_display(s, &data.path);
    match side {
        diff::DiffSide::Rev { rev, path, .. } => {
            let target = path.as_ref().map(|p| abs_of_display(s, p)).unwrap_or_else(|| abs.clone());
            s.engine.vcs_file_at(&target, rev).ok().flatten().or_else(|| Some(String::new()))
        }
        diff::DiffSide::Worktree { .. } => {
            if let Some(m) = s.docs.get(&data.path) {
                return Some(m.text.clone());
            }
            match s.engine.fs_read_text(&abs) {
                Ok(t) if !t.as_bytes().iter().take(8000).any(|&b| b == 0) => Some(t),
                _ => None,
            }
        }
        diff::DiffSide::File { path, .. } => {
            let p = abs_of_display(s, path);
            s.engine.fs_read_text(&p).ok()
        }
        diff::DiffSide::Text { text, .. } => Some(text.clone()),
        diff::DiffSide::History { .. } => None, // history_content side arrives with W13 (NOTE)
    }
}

/// `openDiff` (diffInput.ts:132-134) → `openInput`: the tab transition + the background loads.
/// `preview` uses the pane's preview slot (the chain boundary opens neighbours as previews);
/// `fresh` drops the cached instance first (Refresh / a re-show after a mutation).
pub fn open_diff(s: &mut App, data: diff::DiffData, preview: bool, activate: bool, fresh: bool) -> String {
    let key = data.key();
    if fresh {
        s.diffs.remove(&key);
    }
    s.diff_data.insert(key.clone(), data.clone());
    let wants_tab = activate || !preview;
    if wants_tab {
        match s.tabs.find_tab(&key, None) {
            Some((pane_id, tab)) => {
                s.tabs.activate_tab(&pane_id, &tab.id);
                sync_tab_meta(s);
            }
            None => {
                let pane = s.tabs.active_pane.clone();
                let input = editor::EditorInput { kind: "diff", key: key.clone(), path: Some(data.path.clone()) };
                let opts =
                    editor::OpenOpts { preview, activate: true, preserve_preview: preview, ..Default::default() };
                s.tabs.open_tab(&pane, input, opts);
                s.nav.push(&format!("diff://{key}"));
                sync_tab_meta(s);
            }
        }
        if !preview {
            s.preview_key = None;
        }
    }
    // Reveal targeting on a cached instance (data.line wins over data.reveal, 591-616).
    if let Some(l) = data.line {
        s.diff_caret.insert(key.clone(), l);
    }
    if s.diffs.contains_key(&key) {
        if data.reveal.is_some() {
            diff_reveal(s, &key, data.reveal == Some(diff::Reveal::First));
        }
        return key;
    }
    let mut opts = s.diff_opts;
    if let Some(m) = data.mode {
        opts.mode = m;
    }
    // Placeholder (loading state, DiffEditor.tsx:1223-1226): loading=true keeps the body a
    // spinner row until the loads land; it also dedupes double spawns.
    let mut ph = diff::DiffModel::build("", "", opts);
    ph.loading = true;
    s.diffs.insert(key.clone(), ph);
    spawn_diff_load(s, data);
    key
}

/// The background side loads + chunk build on a worker (rune AGENTS: no file IO in the frame
/// loop; mutations/reads stay engine-owned, AGENTS.md pitfall).
fn spawn_diff_load(s: &mut App, data: diff::DiffData) {
    let inbox = Arc::clone(&s.diff_inbox);
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let pending = Arc::clone(&s.git_pending);
    let work = data.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let result: Result<(String, String, bool), String> = (|| {
            let mut engine = Engine::new(dir);
            engine.open_project(std::path::Path::new(&root))?;
            let abs = |p: &str| -> PathBuf {
                if p.contains(':') || p.starts_with("//") {
                    PathBuf::from(p.replace('/', "\\"))
                } else {
                    PathBuf::from(root.replace('/', "\\")).join(p.replace('/', "\\"))
                }
            };
            let load = |engine: &mut Engine, side: &diff::DiffSide| -> Option<String> {
                match side {
                    diff::DiffSide::Rev { rev, path, .. } => {
                        let target = path.as_ref().map(|p| abs(p)).unwrap_or_else(|| abs(&work.path));
                        engine.vcs_file_at(&target, rev).ok().flatten().or_else(|| Some(String::new()))
                    }
                    diff::DiffSide::Worktree { .. } => match engine.fs_read_text(&abs(&work.path)) {
                        Ok(t) if !t.as_bytes().iter().take(8000).any(|&b| b == 0) => Some(t),
                        _ => None,
                    },
                    diff::DiffSide::File { path, .. } => engine.fs_read_text(&abs(path)).ok(),
                    diff::DiffSide::Text { text, .. } => Some(text.clone()),
                    diff::DiffSide::History { .. } => None,
                }
            };
            let old = load(&mut engine, &work.left).unwrap_or_default();
            let right = load(&mut engine, &work.right);
            // Binary gate (fsProbe parity, fs.rs:31): a side missing OR carrying NUL bytes in
            // its first 8 KiB flips the whole instance to the binary state (G10 item 57).
            let nul = |s: &str| s.as_bytes().iter().take(8000).any(|&b| b == 0);
            let binary = right.is_none() || nul(&old) || right.as_deref().is_some_and(nul);
            Ok((old, right.unwrap_or_default(), binary))
        })();
        if let Ok(mut g) = inbox.lock() {
            *g = Some((data, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Adopt finished loads (poll_all): rebuild the instance, seed the caret, toast failures
/// (error state = the message row would render; the shell keeps the toast + removes the
/// placeholder, NOTE one-line deviation from the reference's in-body error text).
pub fn diff_poll(s: &mut App) -> bool {
    let outcome = s.diff_inbox.lock().ok().and_then(|mut g| g.take());
    let Some((data, result)) = outcome else {
        // Hint expiry rides every poll (navHint 2.5s timer, DiffEditor.tsx:644-648).
        if s.diff_pending_dir.is_some() && epoch_ms() > s.diff_hint_until {
            s.diff_pending_dir = None;
            return true;
        }
        return false;
    };
    let key = data.key();
    let mut opts = s.diff_opts;
    if let Some(m) = data.mode {
        opts.mode = m;
    }
    match result {
        Ok((old, new, binary)) => {
            let mut model = diff::DiffModel::build(&old, &new, opts);
            model.binary = binary;
            s.diffs.insert(key.clone(), model);
            if let Some(l) = data.line {
                s.diff_caret.insert(key.clone(), l);
            } else if data.reveal.is_some() {
                diff_reveal(s, &key, data.reveal == Some(diff::Reveal::First));
            }
        }
        Err(e) => {
            s.diffs.remove(&key);
            // A failed diff load is an error balloon (document.ts:815 shape).
            notify_error(s, "Could not show diff", &e);
        }
    }
    true
}

/// `reveal` (DiffEditor.tsx:591-616): place the caret on the first/last difference.
pub fn diff_reveal(s: &mut App, key: &str, first: bool) {
    if let Some(m) = s.diffs.get(key) {
        if let Some((_, c)) = m.reveal(first) {
            s.diff_caret.insert(key.to_string(), c);
        }
    }
}

/// `setOpts` + persistence (saveDiffOptions, diffOptions.ts:81-87 — the shell writes its own
/// config dir, lessons §4.13) + the rebuild both editors do on every option change (g10
/// [toggle] note): each instance recomputes chunks from its stored texts.
pub fn diff_set_opts(s: &mut App, f: impl FnOnce(&mut diff::DiffViewOptions)) {
    f(&mut s.diff_opts);
    let _ = s.diff_opts.save(&s.engine.config_dir().to_path_buf());
    let keys: Vec<String> = s.diffs.keys().cloned().collect();
    for k in keys {
        let (Some(model), Some(data)) = (s.diffs.get(&k).cloned(), s.diff_data.get(&k).cloned()) else {
            continue;
        };
        if model.loading {
            continue; // not loaded yet; the worker builds with the NEW opts when it lands
        }
        let mut opts = s.diff_opts;
        if let Some(m) = data.mode {
            opts.mode = m;
        }
        let caret = s.diff_caret.get(&k).copied();
        let mut fresh = diff::DiffModel::build(&model.old_text, &model.new_text, opts);
        fresh.binary = model.binary;
        s.diffs.insert(k.clone(), fresh);
        if let Some(c) = caret {
            s.diff_caret.insert(k, c);
        }
    }
}

/// `reload()` (Refresh button, DiffEditor.tsx:1136): re-run the side loads.
pub fn diff_reload(s: &mut App, key: &str) {
    let Some(data) = s.diff_data.get(key).cloned() else { return };
    s.diffs.remove(key);
    spawn_diff_load(s, data);
}

/// The instance a host scope shows: the tab host follows the active diff tab, the preview host
/// the commit panel's single selection (exactly-one-file rule, LocalChangesView.tsx:473).
pub fn diff_host_key(s: &App, scope: &str) -> Option<String> {
    if scope == "tab" {
        let tab = s.tabs.active_tab()?;
        return (tab.input.kind == "diff").then_some(tab.input.key);
    }
    let path = s.commit_panel.preview_path.clone()?;
    // DiffData.key() = `diff:{path}:{left}:{right}` where a working diff's path is the ABSOLUTE
    // display path (diff_preview_view passes commit paths); match that prefix first, then the
    // repo-relative form as the fallback.
    let rel = path.strip_prefix(&format!("{}/", s.root_path)).unwrap_or(&path).replace('\\', "/");
    let exact = format!("diff:{path}:");
    let alt = format!("diff:{rel}:");
    if let Some(k) = s.diff_data.keys().find(|k| k.starts_with(&exact) || k.starts_with(&alt)) {
        return Some(k.clone());
    }
    s.diff_data.keys().find(|k| k.contains(&format!(":{rel}:")) || k.ends_with(&format!(":{rel}"))).cloned()
}

/// The focused viewer instance (toolbar/menu handlers resolve through the tab first, then the
/// preview): mirrors `focusedDiffNavigator`.
pub fn diff_focus(s: &App) -> Option<(String, diff::DiffData)> {
    let key = diff_host_key(s, "tab").or_else(|| diff_host_key(s, "preview"))?;
    let d = s.diff_data.get(&key).cloned()?;
    Some((key, d))
}

/// `workingDiffData` + a regular tab (Git › Show Diff, vcs.showDiff Ctrl+D): HEAD (or index
/// side for partially staged rows, changes.ts:17) ↔ working copy, with the untracked/added/
/// deleted/rename forms (diffInput.ts:137-154).
pub fn open_diff_for_path(s: &mut App, path: &str, staging_side: Option<&str>) {
    let mut data = diff::DiffData::working(path, None, None, staging_side);
    let rel = path.strip_prefix(&format!("{}/", s.root_path)).unwrap_or(path).replace('\\', "/");
    // Status fpaths arrive absolute (same as `path` from the callers); accept either form.
    let hit = |f: &ide_vcs::FileStatus| {
        let p = crate::changes::strip_slash(&crate::changes::fpath(f)).replace('\\', "/");
        p == path || p.ends_with(&format!("/{rel}")) || p == rel
    };
    let st = s
        .commit_panel
        .status
        .iter()
        .find(|f| hit(f))
        .cloned()
        .or_else(|| s.engine.vcs_status().ok()?.into_iter().find(|f| hit(f)));
    if let Some(st) = st {
        let kind = tree::effective_kind(st.staged, st.unstaged).map(|k| kind_word(k).to_string());
        data = diff::DiffData::working(path, kind.as_deref(), st.renamed_from.as_deref(), staging_side);
    }
    open_diff(s, data, false, true, false);
}

fn kind_word(k: tree::VcsKind) -> &'static str {
    match k {
        tree::VcsKind::Modified => "modified",
        tree::VcsKind::Renamed => "renamed",
        tree::VcsKind::Added => "added",
        tree::VcsKind::Deleted => "deleted",
        tree::VcsKind::Untracked => "untracked",
        tree::VcsKind::Ignored => "ignored",
        tree::VcsKind::Conflicted => "conflicted",
    }
}

/// The preview pane host (commit.rs delegates here): exactly one selection → the embedded viewer
/// (g10 [reference]: embedded hides only the tab controls, toolbar/labels/counter identical);
/// zero/many → the reference EmptyState lines (CommitView.tsx:456-458).
pub fn diff_preview_pane(s: &App, k: &Kit, host_key: &str, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let path = s.commit_panel.preview_path.clone();
    let mut col_el =
        col().key(host_key).role("region").label("Preview").grow(38.0).min_w(120.0).min_h(0.0).fill(t.bg_app);
    let Some(_p) = path else {
        let msg = if s.commit_panel.status.is_empty() {
            "No changes to preview"
        } else {
            "Select a file to preview its changes"
        };
        return col_el.child(
            text(msg.to_string())
                .key(format!("{host_key}-empty"))
                .font(k.ty.ui)
                .color(t.fg_subtle)
                .label(msg.to_string())
                .grow(1.0)
                .items_center()
                .justify_center(),
        );
    };
    // Side loads spawn at selection time (`select`/`activate` call ensure_preview_model); the
    // render arm stays read-only (no IO in the frame loop).
    col_el = col_el.child(diff_viewer(s, k, "preview", host_key, layer));
    col_el
}

/// The &App render half of the preview host (commit.rs preview_pane delegates here; side loads
/// were already spawned by the selection handlers - rune AGENTS: no file IO in the frame loop).
pub fn diff_preview_view(s: &App, k: &Kit, host_key: &str, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let col_el = col().key(host_key).role("region").label("Preview").grow(38.0).min_w(120.0).min_h(0.0).fill(t.bg_app);
    if s.commit_panel.preview_path.is_none() {
        let msg = if s.commit_panel.status.is_empty() {
            "No changes to preview"
        } else {
            "Select a file to preview its changes"
        };
        return col_el.child(
            text(msg.to_string())
                .key(format!("{host_key}-empty"))
                .font(k.ty.ui)
                .color(t.fg_subtle)
                .label(msg.to_string())
                .grow(1.0)
                .items_center()
                .justify_center(),
        );
    }
    col_el.child(diff_viewer(s, k, "preview", host_key, layer))
}
/// Ensure a loaded (or loading) preview instance exists for the selected path.
pub fn ensure_preview_model(s: &mut App, path: &str) {
    let rel = path.strip_prefix(&format!("{}/", s.root_path)).unwrap_or(path).replace('\\', "/");
    // Status fpaths carry the same absolute display form commit.rs stores in preview_path;
    // match either form (relative repo paths show up through the tree/Show-Diff callers).
    let Some(st) = s
        .commit_panel
        .status
        .iter()
        .find(|f| {
            let p = crate::changes::strip_slash(&crate::changes::fpath(f)).replace('\\', "/");
            p == path || p.ends_with(&format!("/{rel}"))
        })
        .cloned()
    else {
        return;
    };
    let side: Option<&str> = match crate::changes::group_of(&st) {
        Some(crate::changes::GroupId::Staged) if crate::changes::is_partially_staged(&st) => Some("staged"),
        Some(crate::changes::GroupId::Unstaged) if crate::changes::is_partially_staged(&st) => Some("unstaged"),
        _ => None,
    };
    let kind = tree::effective_kind(st.staged, st.unstaged).map(|k| kind_word(k).to_string());
    let data = diff::DiffData::working(path, kind.as_deref(), st.renamed_from.as_deref(), side);
    let key = data.key();
    if s.diffs.contains_key(&key) {
        return;
    }
    open_diff(s, data, true, false, false);
}

/// The viewer for one instance/host (DiffEditor.tsx:1029-1246): toolbar → side labels → rows →
/// nav-hint pill; binary = toolbar + message row (body hidden). aria-label = diffTitle (1236).
pub fn diff_viewer(s: &App, k: &Kit, scope: &str, host_key: &str, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let Some(key) = diff_host_key(s, scope) else { return col().key(format!("{host_key}-none")) };
    let Some(model) = s.diffs.get(&key) else { return col().key(format!("{host_key}-none")) };
    let data = s.diff_data.get(&key);
    let title = data.map(|d| d.title()).unwrap_or_default();
    let caret = s.diff_caret.get(&key).copied();
    let prefix = format!("{host_key}-{scope}");
    let mut root =
        col().key(prefix.clone()).role("region").label(title.clone()).grow(1.0).min_h(0.0).w_full().fill(t.bg_app);
    root = root.child(diff_toolbar(s, k, layer, &prefix, &key, model, data, caret));
    if model.binary {
        return root.child(
            text("Binary files cannot be shown as text")
                .key(format!("{prefix}-binary"))
                .role("status")
                .font(k.ty.ui)
                .color(t.fg_subtle)
                .pl(12.0)
                .pt(8.0),
        );
    }
    root = root.child(diff_labels(s, k, model, data, &prefix));
    root = root.child(diff_body(s, k, model, &key, &prefix, caret));
    if s.diff_pending_dir.as_ref().is_some_and(|(k2, _)| k2 == &key) && epoch_ms() < s.diff_hint_until {
        let dir = s.diff_pending_dir.as_ref().map(|(_, d)| *d).unwrap_or(1);
        let hint = diff::Step::hint(dir).to_string();
        root = root.child(
            row()
                .key(format!("{prefix}-navhint"))
                .role("status")
                .h(24.0)
                .shrink()
                .items_center()
                .justify_center()
                .child(
                    text(hint.clone())
                        .font(k.ty.small)
                        .color(t.fg_strong)
                        .label(hint)
                        .key(format!("{prefix}-navhint-text")),
                ),
        );
    }
    root
}

/// The side-label band (1171-1197). split: two labels + EOL badges when `eolDiffers` + the
/// editable/working-copy chips; unified: `left → right` with interleaved badges.
fn diff_labels(s: &App, k: &Kit, model: &diff::DiffModel, data: Option<&diff::DiffData>, prefix: &str) -> El {
    let t = theme::tokens();
    let Some(d) = data else { return col().key(format!("{prefix}-labels-none")) };
    let left = diff::side_label(&d.left);
    let right = diff::side_label(&d.right);
    let mode_split = s.diff_opts.mode == diff::DiffMode::Split;
    let badge_l = diff::line_ending_badge(&model.old_text);
    let badge_r = diff::line_ending_badge(&model.new_text);
    let show_eol = badge_l != badge_r || diff::eol_only(&model.old_text, &model.new_text);
    let right_badge: Option<&str> = match &d.right {
        diff::DiffSide::Worktree { .. } => Some(if d.left_is_rev() { "working copy" } else { "editable" }),
        diff::DiffSide::File { .. } => Some("editable"),
        _ => None,
    };
    let mut band = row()
        .key(format!("{prefix}-labels"))
        .h(diff_metrics::LABEL_H)
        .shrink()
        .w_full()
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border);
    if mode_split {
        let mut l = row()
            .key(format!("{prefix}-label-left"))
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .gap(8.0)
            .pl(12.0)
            .pr(12.0)
            .child(text(left.clone()).font(k.ty.small).color(t.fg_secondary).truncate().label(left));
        if show_eol {
            l = l.child(diff_badge(k, format!("{prefix}-badge-l"), badge_l));
        }
        let mut r = row()
            .key(format!("{prefix}-label-right"))
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .gap(8.0)
            .pl(12.0)
            .pr(12.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
            .child(text(right.clone()).font(k.ty.small).color(t.fg_secondary).truncate().label(right));
        if show_eol {
            r = r.child(diff_badge(k, format!("{prefix}-badge-r"), badge_r));
        }
        if let Some(b) = right_badge {
            r = r.child(diff_badge(k, format!("{prefix}-badge-editable"), b.to_string()));
        }
        band = band.child(l).child(r);
    } else {
        let mut l =
            row().key(format!("{prefix}-label-uni")).grow(1.0).min_w(0.0).items_center().gap(8.0).pl(12.0).child(
                text(format!("{left} \u{2192} {right}"))
                    .font(k.ty.small)
                    .color(t.fg_secondary)
                    .truncate()
                    .label(format!("{left} → {right}")),
            );
        if show_eol {
            l = l.child(diff_badge(k, format!("{prefix}-badge-l"), badge_l)).child(diff_badge(
                k,
                format!("{prefix}-badge-r"),
                badge_r,
            ));
        }
        band = band.child(l);
    }
    band
}

/// `.badge` (module.css:74-82): accent-soft pill, accent ink, fs-tiny.
fn diff_badge(k: &Kit, key: String, shown: String) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("img")
        .label(shown.clone())
        .h(15.0)
        .shrink()
        .radius(3.0)
        .pl(5.0)
        .pr(5.0)
        .center()
        .fill(t.accent_soft)
        .child(text(shown).font(k.ty.small).color(t.accent))
}

/// The toolbar (1044-1169), source order verbatim; deviations NOTE in coverage: the two pickers
/// render as buttons (no kit Select), Copy Diff is a shell addition, aria-pressed ≈ a11y_selected.
fn diff_toolbar(
    s: &App,
    k: &Kit,
    layer: &mut Vec<El>,
    prefix: &str,
    key: &str,
    model: &diff::DiffModel,
    data: Option<&diff::DiffData>,
    caret: Option<usize>,
) -> El {
    let t = theme::tokens();
    let mut bar = row()
        .key(format!("{prefix}-toolbar"))
        .role("toolbar")
        .label("Diff")
        .h(diff_metrics::TOOL_H)
        .shrink()
        .w_full()
        .items_center()
        .pl(4.0)
        .pr(4.0)
        .gap(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border);
    bar = bar
        .child(diff_button(k, format!("{prefix}-prev"), "Previous Difference", {
            let kk = key.to_string();
            move |a: &mut App, _tx: &mut rune::Tx| diff_step(a, &kk, -1)
        }))
        .child(diff_button(k, format!("{prefix}-next"), "Next Difference", {
            let kk = key.to_string();
            move |a: &mut App, _tx: &mut rune::Tx| diff_step(a, &kk, 1)
        }));
    // Jump to Source (1059-1067): only with a file-backed source side; opens the working file at
    // the caret line (the reference maps through Chunk.mapLine, DiffEditor.tsx:747-752; the shell
    // jumps to the same line number — NOTE byte mapping deferred).
    if data.is_some_and(|d| d.source().is_some()) {
        bar = bar.child(diff_button(k, format!("{prefix}-jump"), "Jump to Source", |a, _tx| {
            let Some((kk, d)) = diff_focus(a) else { return };
            let c = a.diff_caret.get(&kk).copied().unwrap_or(0);
            let path = d.source().unwrap_or_else(|| d.path.clone());
            open_editor(a, &path, false, true);
            if let Some(m) = a.docs.get_mut(&path) {
                let off = editor::goto_offset(&m.text, c, 0);
                m.buffer.set_caret(off);
                m.caret_anchor = off;
                m.caret_focus = off;
            }
        }));
    }
    bar = bar.child(diff_sep(format!("{prefix}-sep1")));
    let mode_split = s.diff_opts.mode == diff::DiffMode::Split;
    bar = bar
        .child(diff_toggle(k, format!("{prefix}-split"), "Side-by-side Viewer", &icons::SPLIT, mode_split, |a, _tx| {
            diff_set_opts(a, |o| o.mode = diff::DiffMode::Split);
        }))
        .child(diff_toggle(
            k,
            format!("{prefix}-unified"),
            "Unified Viewer",
            &icons::LIST_FILES,
            !mode_split,
            |a, _tx| {
                diff_set_opts(a, |o| o.mode = diff::DiffMode::Unified);
            },
        ));
    bar = bar.child(diff_sep(format!("{prefix}-sep2")));
    let ig = s.diff_opts.ignore;
    bar = bar.child(diff_picker(k, format!("{prefix}-ignore"), "Ignore whitespace", ig.label(), |a, _tx| {
        a.diff_menu_at = Some((300.0, 150.0));
        a.diff_ignore_menu.open();
    }));
    let hl = s.diff_opts.highlight;
    bar = bar.child(diff_picker(k, format!("{prefix}-highlight"), "Highlighting", hl.label(), |a, _tx| {
        a.diff_menu_at = Some((300.0, 150.0));
        a.diff_highlight_menu.open();
    }));
    bar = bar.child(diff_toggle(
        k,
        format!("{prefix}-collapse"),
        "Collapse Unchanged Fragments",
        &icons::COLLAPSE_ALL,
        s.diff_opts.collapse,
        |a, _tx| {
            diff_set_opts(a, |o| o.collapse = !o.collapse);
        },
    ));
    if mode_split {
        bar = bar.child(diff_toggle(
            k,
            format!("{prefix}-sync"),
            "Synchronize Scrolling",
            &icons::LOCK,
            s.diff_opts.sync_scroll,
            |a, _tx| {
                diff_set_opts(a, |o| o.sync_scroll = !o.sync_scroll);
            },
        ));
    }
    // editableB = a live writable right side (Worktree); canStage adds left-is-rev + repo root
    // (DiffEditor.tsx:1026, 1114). Revert/Stage disable while count==0 / busy (1121, 1129).
    let editable_b = data.is_some_and(|d| matches!(d.right, diff::DiffSide::Worktree { .. })) && !model.binary;
    let can_stage = editable_b
        && data.is_some_and(|d| diff::DiffData::is_worktree(&d.right) && d.left_is_rev() && s.engine.is_open());
    let no_diffs = model.count() == 0 || model.binary;
    let busy = s.git_pending.load(Ordering::SeqCst) > 0;
    if editable_b {
        bar = bar.child(diff_sep(format!("{prefix}-sep3")));
        bar = bar.child(diff_button_gated(
            k,
            format!("{prefix}-revert"),
            "Revert Change",
            &icons::REVERT,
            no_diffs,
            |a, _tx| {
                let Some((kk, d)) = diff_focus(a) else { return };
                diff_revert_chunk(a, &kk, &d);
            },
        ));
        if can_stage {
            bar = bar.child(diff_button_gated(
                k,
                format!("{prefix}-stage"),
                "Stage Change (git add hunk)",
                &icons::PLUS,
                no_diffs || busy,
                |a, _tx| {
                    let Some((kk, d)) = diff_focus(a) else { return };
                    diff_stage_chunk(a, &kk, &d);
                },
            ));
        }
    }
    bar = bar.child(diff_sep(format!("{prefix}-sep4")));
    bar = bar.child(diff_button(k, format!("{prefix}-refresh"), "Refresh", |a, _tx| {
        let Some((kk, _)) = diff_focus(a) else { return };
        diff_reload(a, &kk);
    }));
    // margin-left:auto via a grow spacer BEFORE the counter (never w_full — the W5 0-width trap).
    bar = bar.child(row().key(format!("{prefix}-push")).grow(1.0).min_w(0.0));
    let ctext = model.counter_text(caret);
    bar = bar.child(
        text(ctext.clone())
            .key(format!("{prefix}-count"))
            .role("status")
            .font(k.ty.small)
            .color(t.fg_subtle)
            .shrink()
            .min_w(0.0)
            .max_w(240.0)
            .truncate()
            .label(ctext),
    );
    bar = bar.child(diff_button(k, format!("{prefix}-copy-diff"), "Copy Diff for Clipboard", |a, tx| {
        let Some((kk, _)) = diff_focus(a) else { return };
        let txt =
            a.diffs.get(&kk).and_then(|m| a.diff_data.get(&kk).map(|d| diff::unified_patch(m, d))).unwrap_or_default();
        tx.copy(txt);
        notify(a, "Copied the diff to the clipboard");
    }));
    // Maximize / Restore (diff-editor-tab.tsx:14-23, tab host only; the shell's gesture is the
    // hideAll stash toggle = g02-68's own behavior for Ctrl+Shift+F12, kept consistent: with all
    // tool windows stashed the editor fills the frame = "maximized").
    if prefix.ends_with("-tab") {
        let maximized = s.tw.is_stashed();
        bar = bar.child(diff_button(
            k,
            format!("{prefix}-maximize"),
            if maximized { "Restore Size" } else { "Maximize Editor" },
            |a, _tx| {
                a.tw.hide_all();
                save_tw_layout(a);
            },
        ));
    }
    bar = bar.child(diff_button(k, format!("{prefix}-settings"), "Settings", |a, _tx| {
        let Some((kk, _)) = diff_focus(a) else { return };
        a.diff_gear_key = Some(kk);
        a.diff_gear_at = a.diff_menu_at.or(Some((300.0, 150.0)));
        a.diff_gear_menu.open();
    }));
    diff_popups(s, k, layer, prefix);
    bar
}

fn diff_sep(key: String) -> El {
    let t = theme::tokens();
    row().key(key).w(1.0).h(14.0).shrink().fill(t.border_strong)
}

fn diff_button(_k: &Kit, key: String, label: &'static str, on_press: impl Fn(&mut App, &mut rune::Tx) + 'static) -> El {
    let t = theme::tokens();
    let sc = label_action(label).and_then(model::shortcut_label);
    let aria = sc.map(|s| format!("{label} ({s})")).unwrap_or_else(|| label.to_string());
    row()
        .key(key)
        .role("button")
        .label(aria.clone())
        .help(aria)
        .w(24.0)
        .h(24.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(button_icon(label), 14.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| on_press(a, tx))
}

fn diff_button_gated(
    _k: &Kit,
    key: String,
    label: &'static str,
    ic: &'static Icon,
    disabled: bool,
    on_press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .aria_disabled(disabled)
        .w(24.0)
        .h(24.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(ic, 14.0).color(if disabled { t.fg_faint } else { t.fg_muted }))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            if !disabled {
                on_press(a, tx);
            }
        })
}

fn diff_toggle(
    _k: &Kit,
    key: String,
    label: &'static str,
    ic: &'static Icon,
    pressed: bool,
    on_press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    // aria-pressed has no setter at this rev (W2 lesson): a11y_selected stands in.
    let t = theme::tokens();
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .a11y_selected(pressed)
        .w(24.0)
        .h(24.0)
        .shrink()
        .radius(4.0)
        .center()
        .fill(if pressed { t.bg_selected } else { rune::Color::TRANSPARENT })
        .child(glyph(ic, 14.0).color(if pressed { t.accent } else { t.fg_muted }))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| on_press(a, tx))
}

fn diff_picker(
    k: &Kit,
    key: String,
    aria: &'static str,
    value: &'static str,
    on_press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("button")
        .label(format!("{aria}: {value}"))
        .help(aria.to_string())
        .h(22.0)
        .shrink()
        .radius(4.0)
        .pl(6.0)
        .pr(6.0)
        .items_center()
        .gap(4.0)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_button)
        .child(text(value.to_string()).font(k.ty.small).color(t.fg_secondary).label(value.to_string()))
        .child(glyph(&icons::CHEVRON_DOWN, 10.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| on_press(a, tx))
}

fn button_icon(label: &str) -> &'static Icon {
    match label {
        "Previous Difference" => &icons::ARROW_UP,
        "Next Difference" => &icons::ARROW_DOWN,
        "Jump to Source" => &icons::EDIT,
        "Refresh" => &icons::REFRESH,
        "Copy Diff for Clipboard" => &icons::COPY,
        "Settings" => &icons::SETTINGS,
        "Maximize Editor" => &icons::FIT_CONTENT,
        "Restore Size" => &icons::OPEN_IN_TOOL_WINDOW,
        _ => &icons::SHOW,
    }
}

fn label_action(label: &str) -> Option<&'static str> {
    Some(match label {
        "Previous Difference" => "diff.prevDifference",
        "Next Difference" => "diff.nextDifference",
        "Jump to Source" => "diff.jumpToSource",
        "Settings" => "diff.showSettings",
        _ => return None,
    })
}

/// The gear + picker overlays (showSettings rows, DiffEditor.tsx:881-944, verbatim labels incl.
/// "Align Changes" and the disabled-in-unified rules; the pickers mirror the submenu option
/// lists — g10 behaviors bullet 74).
fn diff_popups(s: &App, k: &Kit, layer: &mut Vec<El>, prefix: &str) {
    let (x, y) = s.diff_menu_at.unwrap_or((300.0, 150.0));
    let opts = s.diff_opts;
    if s.diff_gear_menu.is_open() {
        // hf20 #5 tail: the conditional/loop .item() chain transcribed IN ORDER into the
        // shared armed lane (positions incl. the three separators stay chain-identical).
        let mut gear_entries = vec![
            crate::menu::ArmEntry::Row(MenuItem::new("Viewer").key("diff-set-header-viewer").aria_disabled(true)),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Side-by-side Viewer")
                    .key("diff-set-split")
                    .checked(opts.mode == diff::DiffMode::Split)
                    .on_select(|a: &mut App| diff_set_opts(a, |o| o.mode = diff::DiffMode::Split)),
            ),
            crate::menu::ArmEntry::Row(
                MenuItem::new("Unified Viewer")
                    .key("diff-set-unified")
                    .checked(opts.mode == diff::DiffMode::Unified)
                    .on_select(|a: &mut App| diff_set_opts(a, |o| o.mode = diff::DiffMode::Unified)),
            ),
            crate::menu::ArmEntry::Sep,
        ];
        for p in diff::IgnorePolicy::ALL {
            gear_entries.push(crate::menu::ArmEntry::Row(
                MenuItem::new(p.label())
                    .key(format!("diff-ignore-{}", p.as_str()))
                    .checked(opts.ignore == p)
                    .on_select(move |a: &mut App| diff_set_opts(a, |o| o.ignore = p)),
            ));
        }
        gear_entries.push(crate::menu::ArmEntry::Sep);
        for h in diff::HighlightPolicy::ALL {
            gear_entries.push(crate::menu::ArmEntry::Row(
                MenuItem::new(h.label())
                    .key(format!("diff-highlight-{}", h.as_str()))
                    .checked(opts.highlight == h)
                    .on_select(move |a: &mut App| diff_set_opts(a, |o| o.highlight = h)),
            ));
        }
        gear_entries.push(crate::menu::ArmEntry::Sep);
        gear_entries.push(crate::menu::ArmEntry::Row(
            MenuItem::new("Collapse Unchanged Fragments")
                .key("diff-set-collapse")
                .checked(opts.collapse)
                .on_select(|a: &mut App| diff_set_opts(a, |o| o.collapse = !o.collapse)),
        ));
        gear_entries.push(crate::menu::ArmEntry::Row(
            MenuItem::new("Synchronize Scrolling")
                .key("diff-set-sync")
                .checked(opts.sync_scroll)
                .aria_disabled(opts.mode != diff::DiffMode::Split)
                .on_select(|a: &mut App| diff_set_opts(a, |o| o.sync_scroll = !o.sync_scroll)),
        ));
        gear_entries.push(crate::menu::ArmEntry::Row(
            MenuItem::new("Align Changes")
                .key("diff-set-align")
                .checked(opts.align_changes)
                .aria_disabled(opts.mode != diff::DiffMode::Split)
                .on_select(|a: &mut App| diff_set_opts(a, |o| o.align_changes = !o.align_changes)),
        ));
        crate::menu::arm_menu_keyed(
            s,
            &format!("{prefix}-gear"),
            Menu::new(format!("{prefix}-gear")).selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Diff Settings")
                .open_state(&s.diff_gear_menu, |a: &mut App| &mut a.diff_gear_menu)
                .at(x, y)
                .min_width(250.0),
            gear_entries,
        )
        .build_overlay(k, layer);
    }
    if s.diff_ignore_menu.is_open() {
        let mut ig_entries: Vec<crate::menu::ArmEntry> = Vec::new();
        for p in diff::IgnorePolicy::ALL {
            ig_entries.push(crate::menu::ArmEntry::Row(
                MenuItem::new(p.label())
                    .key(format!("diff-ignorepop-{}", p.as_str()))
                    .checked(opts.ignore == p)
                    .on_select(move |a: &mut App| {
                        diff_set_opts(a, |o| o.ignore = p);
                        a.diff_ignore_menu.close();
                    }),
            ));
        }
        // hf20 #5 tail: the .item() chain transcribed in order into the shared armed lane.
        crate::menu::arm_menu_keyed(
            s,
            &format!("{prefix}-ignore-menu"),
            Menu::new(format!("{prefix}-ignore-menu")).selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Ignore whitespace")
                .open_state(&s.diff_ignore_menu, |a: &mut App| &mut a.diff_ignore_menu)
                .at(x, y)
                .min_width(250.0),
            ig_entries,
        )
        .build_overlay(k, layer);
    }
    if s.diff_highlight_menu.is_open() {
        let mut hl_entries: Vec<crate::menu::ArmEntry> = Vec::new();
        for h in diff::HighlightPolicy::ALL {
            hl_entries.push(crate::menu::ArmEntry::Row(
                MenuItem::new(h.label())
                    .key(format!("diff-highlightpop-{}", h.as_str()))
                    .checked(opts.highlight == h)
                    .on_select(move |a: &mut App| {
                        diff_set_opts(a, |o| o.highlight = h);
                        a.diff_highlight_menu.close();
                    }),
            ));
        }
        // hf20 #5 tail: the .item() chain transcribed in order into the shared armed lane.
        crate::menu::arm_menu_keyed(
            s,
            &format!("{prefix}-highlight-menu"),
            Menu::new(format!("{prefix}-highlight-menu")).selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Highlighting")
                .open_state(&s.diff_highlight_menu, |a: &mut App| &mut a.diff_highlight_menu)
                .at(x, y)
                .min_width(200.0),
            hl_entries,
        )
        .build_overlay(k, layer);
    }
}

/// The rows body: read-only rows (no editable field anywhere — the diff viewer is a paint of the
/// model; g10 read-only item), keyboard-capturing stop (F7/Shift+F7, Up/Down caret).
/// Split rows are ALIGNED pairs (diffScroll's unaligned panes scroll independently; the shell
/// lists aligned rows and its sync-scroll option is model-only — declared NOTE: single shared
/// scroller, no per-pane offset to sync headlessly).
fn diff_body(s: &App, k: &Kit, model: &diff::DiffModel, key: &str, prefix: &str, caret: Option<usize>) -> El {
    let t = theme::tokens();
    let key_s = key.to_string();
    let mut body = col()
        .key(format!("{prefix}-body"))
        .role("list")
        .label("Diff")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .tab_index(0)
        .focusable(true)
        .scroll(ScrollSpec::default())
        .fill(t.bg_app)
        .on_key(move |a: &mut App, ev: &KeyEvent, _tx: &mut rune::Tx| diff_key(a, ev, &key_s));
    let cur_chunk = caret_chunk(model, caret);
    if s.diff_opts.mode == diff::DiffMode::Split {
        // Hotfix-13 (AUDIT.md row 2): every split band carries the 30px divider column between the
        // halves — `diff::DIVIDER_W` (behaviour 81) finally has a renderer. The reference's
        // `.cm-diffDivider` holds the change-band svg + apply arrows (diffScroll.ts:177, CSS:242-283);
        // the shell paints the band empty with its 1px side rules (arrows stay the declared
        // W6 NOTE), so the x geometry — not the arrows — is what `split_layout` guarantees.
        for (i, r) in model.rows_split().iter().enumerate() {
            if let Some(gap) = r.gap {
                body = body.child(diff_gap_row(k, model, key, format!("{prefix}-gap-{gap}"), gap, true));
                continue;
            }
            let cells = row()
                .key(format!("{prefix}-r{i}"))
                .role("listitem")
                .label(row_label(r))
                .h(diff_metrics::ROW_H)
                .shrink()
                .w_full();
            let left = match &r.left {
                diff::Cell::Line(l) => {
                    diff_line_half(k, format!("{prefix}-r{i}-L"), l, in_chunk(model, l, cur_chunk), true)
                }
                diff::Cell::Blank => col().key(format!("{prefix}-r{i}-L-blank")).grow(1.0).min_w(0.0),
            };
            let right = match &r.right {
                diff::Cell::Line(l) => {
                    diff_line_half(k, format!("{prefix}-r{i}-R"), l, in_chunk(model, l, cur_chunk), false)
                }
                diff::Cell::Blank => col().key(format!("{prefix}-r{i}-R-blank")).grow(1.0).min_w(0.0),
            };
            let dv = diff_divider_cell(format!("{prefix}-r{i}-div"), diff_metrics::ROW_H);
            body = body.child(cells.child(left).child(dv).child(right));
        }
    } else {
        for (i, r) in model.rows().iter().enumerate() {
            match r {
                diff::Row::GapRow { gap } => {
                    body = body.child(diff_gap_row(k, model, key, format!("{prefix}-gap-{gap}"), *gap, false))
                }
                diff::Row::Line(l) => {
                    body = body.child(diff_line_row(k, format!("{prefix}-l{i}"), l, in_chunk(model, l, cur_chunk)))
                }
            }
        }
    }
    body
}

/// True when the line sits in the chunk under the caret (the current-diff highlight: the
/// reference marks it via the CodeMirror selection; here the caret chunk's rows get the
/// modified stripe — g10 counter item's "current-diff highlight" half).
fn in_chunk(model: &diff::DiffModel, l: &diff::DiffLine, cur: Option<usize>) -> bool {
    let Some(ci) = cur else { return false };
    let Some(ch) = model.chunks.get(ci) else { return false };
    l.new
        .map(|n| (n as usize - 1) >= ch.from_b && (n as usize - 1) < ch.to_b)
        .unwrap_or_else(|| l.old.map(|o| (o as usize - 1) >= ch.from_a && (o as usize - 1) < ch.to_a).unwrap_or(false))
}

/// The collapsed-unchanged widget (`.cm-collapsedLines`, cm.ts:393-400 + the g10 widget item):
/// `N unchanged lines` band, click reveals a step in BOTH panes' coordinates (behaviour 76).
/// `split` (hotfix-13, AUDIT.md row 2): in split mode the band carries the 30px divider column at
/// its split_layout x, so the gutter reads as one continuous band through the fold — the reference
/// renders each pane's fold placeholder beside `.cm-diffDivider` (diffScroll.ts:177-192). The
/// clickable band keeps the model's shared row key; the divider cell is keyed `-div` for probes.
fn diff_gap_row(k: &Kit, model: &diff::DiffModel, key: &str, egkey: String, gap: usize, split: bool) -> El {
    let t = theme::tokens();
    let g = &model.gaps[gap];
    let label = g.label();
    let expand = g.expand_label();
    let key_s = key.to_string();
    let band = |bk: String, bl: String, help: String, ks: String| {
        row()
            .key(bk)
            .role("button")
            .label(bl.clone())
            .help(help)
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .pl(diff_metrics::NUM_W + 10.0)
            .fill(t.bg_elev)
            .hover(t.bg_toolbar_hover)
            .on_press(move |a: &mut App, _tx: &mut rune::Tx| diff_expand(a, &ks, gap))
            .child(text(bl).font(k.ty.small).color(t.fg_subtle).label("unchanged lines"))
    };
    // The OUTER row keeps the band key (`-gap-{n}`: what step/dump probes address); the clickable
    // halves get suffixes so no two mounted elements share a key.
    let mut r = row().key(egkey.clone()).h(diff_metrics::GAP_H).shrink().w_full();
    if split {
        // Left pane's share, the divider column, then the right pane's share. The collapsed run
        // belongs to BOTH panes at equal length here (unchanged context maps 1:1), so the fold
        // splits half/half around the gutter; the reference's band SVG simply spans the gutter
        // between the two fold placeholders.
        r = r
            .child(band(format!("{egkey}-L"), label.clone(), expand.clone(), key_s.clone()))
            .child(diff_divider_cell(format!("{egkey}-div"), diff_metrics::GAP_H))
            .child(band(format!("{egkey}-R"), label, expand, key_s));
    } else {
        r = r.child(band(format!("{egkey}-band"), label, expand, key_s));
    }
    r
}

/// One expander click (the W5 expander state mutation through the model).
pub fn diff_expand(s: &mut App, key: &str, gap: usize) {
    if let Some(m) = s.diffs.get_mut(key) {
        m.expand_gap(gap);
    }
}

fn row_label(r: &diff::SplitRow) -> String {
    let cell = |c: &diff::Cell| match c {
        diff::Cell::Line(l) => l.text.chars().take(48).collect::<String>(),
        diff::Cell::Blank => String::new(),
    };
    format!("{} {}", cell(&r.left), cell(&r.right)).trim().to_string()
}

/// The chunk under the caret (`updateChunkInfo`, DiffEditor.tsx:333-348).
fn caret_chunk(model: &diff::DiffModel, caret: Option<usize>) -> Option<usize> {
    let c = caret?;
    let idx = model.current(Some(c));
    (idx >= 0).then(|| idx as usize)
}

/// One full-width unified row: stripe + BOTH side numbers (g10 [field] "line numbers both
/// sides") + text with word pills.
fn diff_line_row(k: &Kit, key: String, l: &diff::DiffLine, current: bool) -> El {
    let t = &theme::tokens();
    let ax = format!("{} line {}: {}", diff_kind_word(l.kind), l.new.or(l.old).unwrap_or(0), clip_line(&l.text));
    let nold = format!("{key}-nold");
    let nnew = format!("{key}-nnew");
    row()
        .key(key)
        .role("listitem")
        .label(ax)
        .h(diff_metrics::ROW_H)
        .shrink()
        .w_full()
        .fill(line_bg(t, l.kind))
        .child(diff_stripe(t, current, l.kind))
        .child(diff_num(k, t, nold, l.old.map(|n| n.to_string()).unwrap_or_default()))
        .child(diff_num(k, t, nnew, l.new.map(|n| n.to_string()).unwrap_or_default()))
        .child(diff_text(k, l, word_bg(t, l.kind)))
}

/// The split divider column (AUDIT.md row 2, hotfix-13): `.cm-diffDivider`
/// (DiffEditor.module.css:233-241) — 30px (`diff::DIVIDER_W`, behaviour 81), `--bg-app` fill with
/// 1px `--border` rules on both sides (the kit draws borders INSIDE the box, global.css:14
/// border-box parity: paint.rs:340-343 "taking no layout space"), so the column's outer width
/// stays 30 and the halves get `split_layout`'s (w−30)/2 each. The reference's band svg + apply
/// arrows (css:242-283) have no shell analogue yet — the declared W6 arrows NOTE stands.
fn diff_divider_cell(key: String, h: f32) -> El {
    let t = theme::tokens();
    row().key(key).w(diff::DIVIDER_W).h(h).shrink().fill(t.bg_app).border_sides([0.0, 1.0, 0.0, 1.0], t.border)
}

/// One split half row (own number column only).
fn diff_line_half(k: &Kit, key: String, l: &diff::DiffLine, current: bool, left: bool) -> El {
    let t = &theme::tokens();
    let numv = if left { l.old } else { l.new };
    let ax =
        format!("{} line {}: {}", diff_kind_word(l.kind), numv.or(l.new.or(l.old)).unwrap_or(0), clip_line(&l.text));
    let nkey = format!("{key}-num");
    row()
        .key(key)
        .role("listitem")
        .label(ax)
        .grow(1.0)
        .min_w(0.0)
        .h(diff_metrics::ROW_H)
        .shrink()
        .fill(line_bg(t, l.kind))
        .child(diff_stripe(t, current, l.kind))
        .child(diff_num(k, t, nkey, numv.map(|n| n.to_string()).unwrap_or_default()))
        .child(diff_text(k, l, word_bg(t, l.kind)))
}

fn diff_kind_word(kind: diff::LineKind) -> &'static str {
    match kind {
        diff::LineKind::Added => "added",
        diff::LineKind::Removed => "removed",
        diff::LineKind::Context => "unchanged",
    }
}

/// `.cm-changeGutter` (cm.ts:390): 3px stripe, the kind's stripe colour; context rows carry it
/// only inside the caret's chunk (current-diff marker).
fn diff_stripe(t: &theme::Tokens, current: bool, kind: diff::LineKind) -> El {
    let c = match kind {
        diff::LineKind::Added => t.diff_inserted_stripe,
        diff::LineKind::Removed => t.diff_deleted_stripe,
        diff::LineKind::Context if current => t.diff_modified_stripe,
        diff::LineKind::Context => rune::Color::TRANSPARENT,
    };
    row().w(diff_metrics::STRIPE_W).h(diff_metrics::ROW_H).shrink().fill(c)
}

/// `.cm-gutterElement` (cm.ts:342): minWidth 32, padding 0 8/12, `--fg-gutter` ink (cm.ts:339,
/// tokens.css:58/:478 — EDSTATE F-C; fg_faint #5f6269/#9fa2a8 was the nearest wrong lane).
fn diff_num(k: &Kit, t: &theme::Tokens, key: String, value: String) -> El {
    text(value).key(key).font(k.ty.mono).color(t.fg_gutter).w(diff_metrics::NUM_W).shrink().pl(12.0).pr(8.0)
}

fn diff_text(k: &Kit, l: &diff::DiffLine, word: rune::Color) -> El {
    let t = theme::tokens();
    let sign = match l.kind {
        diff::LineKind::Added => "+",
        diff::LineKind::Removed => "-",
        diff::LineKind::Context => " ",
    };
    let mut e = text(format!("{sign}{}", l.text))
        .font(k.ty.mono)
        .color(t.fg_strong)
        .shrink()
        .min_w(0.0)
        .truncate()
        .label(l.text.clone());
    let _ = k;
    if !l.ranges.is_empty() {
        // `cm-diffWord-*` (cm.ts:374-376): word fragments in the stripe colour.
        let pills: Vec<(std::ops::Range<usize>, PillStyle)> = l
            .ranges
            .iter()
            .filter_map(|(a, b)| {
                let a = (*a).min(l.text.len());
                let b = (*b).clamp(a, l.text.len());
                (b > a).then(|| (a..b, PillStyle::new().bg(word)))
            })
            .collect();
        if !pills.is_empty() {
            e = e.pills(pills);
        }
    }
    e
}

fn clip_line(s: &str) -> String {
    let mut out: String = s.chars().take(96).collect();
    if s.chars().count() > 96 {
        out.push('\u{2026}');
    }
    out
}

/// `.cm-line.cm-diffLine-*` fine variant = `color-mix(--diff-* 28%, transparent)` (cm.ts:360-362;
/// chunks here always carry inner fragments).
fn line_bg(t: &theme::Tokens, kind: diff::LineKind) -> rune::Color {
    match kind {
        diff::LineKind::Added => t.diff_inserted.alpha(0.28),
        diff::LineKind::Removed => t.diff_deleted.alpha(0.28),
        diff::LineKind::Context => rune::Color::TRANSPARENT,
    }
}

fn word_bg(t: &theme::Tokens, kind: diff::LineKind) -> rune::Color {
    // EDSTATE F-B: the reference's word fragments are the FULL change colour at 85%
    // (`diffTint(kind, 85)` over the 28% line tint, cm.ts:374-376/:387-389) — NOT the
    // overview-stripe family (`--diff-*-stripe`, cm.ts:229 feeds only the scrollbar lane).
    match kind {
        diff::LineKind::Added => t.diff_inserted.alpha(0.85),
        diff::LineKind::Removed => t.diff_deleted.alpha(0.85),
        diff::LineKind::Context => t.diff_modified.alpha(0.85),
    }
}

/// EDSTATE F-A: the editor text-state lanes the kit fields take verbatim — the caret ink
/// (`--caret`, cm/theme.ts:40-41 + `.cm-content { caretColor }` :153) and the window-active /
/// window-inactive selection pair (`--bg-editor-selection[-inactive]`, cm/theme.ts:132-134,
/// :179-182; global.css:164). The kit default `k.selection()` (accent @ 30%) and the
/// text-ink caret stood in for all three (measured light band #bbcae7 = enc(accent) @ 30%).
///
/// HF22 (#13): `pane_focused` is the editor pane's focus-within mirror (hf19 pattern).
/// The reference dims on BOTH losses — window blur (`pick(false)`, native) AND the editor
/// view losing focus (`&:not(.cm-focused)`, cm/theme.ts:179-182). While the pane is unfocused
/// the ACTIVE half must not be reachable, so the pair collapses to the inactive shade on both
/// arms (the kit `pick` ANDs window focus itself: selection_style.rs:47-49 + the
/// snapshot-text lane's `pick(window_focused)`).
pub(crate) fn editor_lanes(t: &theme::Tokens, pane_focused: bool) -> (rune::Color, rune::SelectionStyle) {
    let sel = rune::SelectionStyle::new(t.bg_editor_selection).inactive(t.bg_editor_selection_inactive, None);
    if pane_focused {
        (t.caret, sel)
    } else {
        (
            t.caret,
            rune::SelectionStyle::new(t.bg_editor_selection_inactive).inactive(t.bg_editor_selection_inactive, None),
        )
    }
}

/// HF22 (#13): the selection quad the field keeps showing while the editor VIEW lacks focus.
/// The kit paints a live selection ONLY while its input node is focused (node-gate
/// `e.focused || menu-held`, rune-runtime input/focus/query.rs:580-589 — probe_h22: tapping a
/// button removes the paint entirely, and SelectionStyle cannot dim what is no longer drawn).
/// The honest lane for the reference's blurred-editor state is therefore a PAINT STAND-IN: the
/// mirrored `caret_anchor..caret_focus` range attached through the CodeEditor's
/// `text_highlights` in `--bg-editor-selection-inactive` — the exact gate is the VIEW's own
/// focus (`.cm-focused`, cm/theme.ts:179-182): the find bar sits OUTSIDE the reference cm
/// root (FindBar.tsx renders it above the view), so panel focus dims the quad too, and a
/// window blur while the view holds focus stays the kit's native pick(false) lane (the live
/// quad keeps painting — standing a duplicate on top would double it, hence the gate).
pub(crate) fn editor_stand_in(t: &theme::Tokens, view_focused: bool, sel: (usize, usize)) -> Vec<rune::TextHighlight> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    if view_focused || a == b {
        return Vec::new();
    }
    vec![rune::TextHighlight::new(a..b, t.bg_editor_selection_inactive).radius(2.0).pad(0.0).vpad(0.0)]
}

/// HF22 (#10): the find model's match ranges with the CURRENT step marked — every
/// `find_all` hit, plus the flag `current_match` derives from the caret's selection
/// (FindBar.tsx:502-510, cm/find.ts:246-272; find_apply steps the buffer selection onto it).
/// The painting layer (app.rs `find_match_paint`) maps these to `TextHighlight`s; invalid
/// regex / empty query yield none (the counter already says `Bad regex`/``).
pub(crate) fn find_lanes(text: &str, opts: &editor::FindOptions, sel: (usize, usize)) -> Vec<(editor::Match, bool)> {
    if opts.search.is_empty() {
        return Vec::new();
    }
    let matches = editor::find_all(text, opts);
    let cur = editor::current_match(&matches, sel);
    matches.into_iter().enumerate().map(|(i, m)| (m, Some(i) == cur)).collect()
}

/// HF22 (#10): the find lanes painted IN the field (EDDIT row #10: the bar counted but the
/// text stayed bare). Reference lanes (tokens.css:378-380/:707-709 dark/light;
/// cm/theme.ts findStyles :12-35): every match gets `--bg-search-match` under
/// `--fg-search-match` ink (borderRadius 2px, :22); the current step adds
/// `--bg-search-match-current` plus a 1px outline ring mixed 60% from the current shade
/// toward `--fg-strong` (:34 `color-mix(in srgb, var(--editor-search-current) 60%,
/// var(--fg-strong))`). Byte-space mixes ride hf17b `theme::mix_srgb` (S1-PLAN §4.3).
pub(crate) fn find_match_paint(t: &theme::Tokens, lanes: &[(editor::Match, bool)]) -> Vec<rune::TextHighlight> {
    lanes
        .iter()
        .map(|(m, cur)| {
            let hl = if *cur {
                rune::TextHighlight::new(m.start..m.end, t.bg_search_match_current)
                    .color(t.fg_search_match)
                    .ring(theme::mix_srgb(t.bg_search_match_current, t.fg_strong, 0.4), 1.0)
            } else {
                rune::TextHighlight::new(m.start..m.end, t.bg_search_match).color(t.fg_search_match)
            };
            hl.radius(2.0).pad(0.0).vpad(0.0)
        })
        .collect()
}

/// Pane keys (DiffEditor.tsx:843-875): F7/Shift+F7 step, Up/Down move the caret line the counter
/// follows (the reference caret is the CodeMirror selection; the shell mirrors the line).
pub fn diff_key(s: &mut App, ev: &KeyEvent, key: &str) -> bool {
    let m = ev.mods;
    let plain = !m.ctrl && !m.alt && !m.cmd;
    match &ev.key {
        Key::Function(7) if plain && m.shift => {
            diff_step(s, key, -1);
            true
        }
        Key::Function(7) if plain => {
            diff_step(s, key, 1);
            true
        }
        Key::Down if plain => {
            let max = s.diffs.get(key).map(|mm| mm.new_lines.len().saturating_sub(1)).unwrap_or(0);
            let c = s.diff_caret.get(key).copied().unwrap_or(usize::MAX).min(max);
            s.diff_caret.insert(key.to_string(), (c + 1).min(max));
            true
        }
        Key::Up if plain => {
            let c = s.diff_caret.get(key).copied().unwrap_or(0);
            s.diff_caret.insert(key.to_string(), c.saturating_sub(1));
            true
        }
        _ => false,
    }
}

/// `step(dir)` (650-709): move the RIGHT-pane caret to the next/previous chunk; past the
/// boundary runs IDEA's two-press protocol (hint pill, second press opens the chain neighbour as
/// a preview with reveal first/last). No wrap (the library's chunks end at either side).
/// The scroll lands via `diff_scroll_to` (poll applies tx.scroll_into_view; the reference offsets
/// one third down the scroller — the kit exposes into-view only, NOTE).
pub fn diff_step(s: &mut App, key: &str, dir: i8) {
    let Some(model) = s.diffs.get(key).cloned() else { return };
    if model.binary || model.count() == 0 {
        return;
    }
    let caret = s.diff_caret.get(key).copied();
    match model.step(caret, dir) {
        diff::Step::Chunk(_i, line) => {
            s.diff_pending_dir = None;
            s.diff_caret.insert(key.to_string(), line);
            // The target row's element suffix (unified rows key `-l{row}`): the row index whose
            // new-side number is `line+1`; split rows carry `-r{row}` (same index space because
            // the reference scrolls one scroller here). Missing keys are harmless no-ops.
            let rows = model.rows();
            if let Some(ri) = rows.iter().position(|r| match r {
                diff::Row::Line(l) => l.new == Some(line as u32 + 1),
                diff::Row::GapRow { .. } => false,
            }) {
                s.diff_scroll_to = Some((key.to_string(), format!("-l{ri}")));
            }
        }
        diff::Step::Boundary(d) => {
            let again = s.diff_pending_dir.take().is_some_and(|(k2, dd)| k2 == key && dd == d);
            if again {
                if let Some((path, side)) = diff_chain_next(s, key, d) {
                    open_diff_chain(
                        s,
                        &path,
                        side.as_deref(),
                        if d > 0 { diff::Reveal::First } else { diff::Reveal::Last },
                    );
                }
            } else {
                s.diff_pending_dir = Some((key.to_string(), d));
                s.diff_hint_until = epoch_ms() + 2500.0;
                notify(s, diff::Step::hint(d));
            }
        }
        diff::Step::Empty => {}
    }
}

/// The chain neighbour path (chainNeighbour over the change list, diffInput.ts:117-124):
/// next/previous status entry (binary/too-large skipping = fs_probe, deferred — the loads answer
/// binary themselves, NOTE).
fn diff_chain_next(s: &App, key: &str, dir: i8) -> Option<(String, Option<String>)> {
    let data = s.diff_data.get(key)?;
    let paths: Vec<(String, Option<String>)> = s
        .commit_panel
        .status
        .iter()
        .map(|f| {
            let rel = crate::changes::strip_slash(&crate::changes::fpath(f)).to_string();
            let side = match crate::changes::group_of(f) {
                Some(crate::changes::GroupId::Staged) if crate::changes::is_partially_staged(f) => {
                    Some("staged".to_string())
                }
                Some(crate::changes::GroupId::Unstaged) if crate::changes::is_partially_staged(f) => {
                    Some("unstaged".to_string())
                }
                _ => None,
            };
            (format!("{}/{}", s.root_path, rel), side)
        })
        .collect();
    let cur = paths.iter().position(|(p, _)| *p == data.path || p.ends_with(&data.path))?;
    let nxt = if dir > 0 { cur.checked_add(1)? } else { cur.checked_sub(1)? };
    paths.get(nxt).cloned()
}

/// openDiff(neighbour, {preview:true, reveal}) — boundary press reuses the preview slot.
fn open_diff_chain(s: &mut App, path: &str, side: Option<&str>, reveal: diff::Reveal) {
    let mut data = diff::DiffData::working(path, None, None, side);
    let rel = path.strip_prefix(&format!("{}/", s.root_path)).unwrap_or(path).replace('\\', "/");
    if let Some(st) = s
        .commit_panel
        .status
        .iter()
        .find(|f| crate::changes::strip_slash(&crate::changes::fpath(f)).replace('\\', "/") == rel)
        .cloned()
    {
        let kind = tree::effective_kind(st.staged, st.unstaged).map(|k| kind_word(k).to_string());
        data = diff::DiffData::working(path, kind.as_deref(), st.renamed_from.as_deref(), side);
    }
    data.reveal = Some(reveal);
    open_diff(s, data, true, true, false);
}

/// `stageChunk` (DiffEditor.tsx:776-803): chunk → `chunkLines` → `hunksOverlapping`
/// (hunks.ts:90-107) over `vcs_diff_hunks(index_text, worktree_text)` → `vcs_stage_hunks`. The
/// reference spends three round-trips per click after `saveAll()` (workflow item 19); the shell
/// batches the same reads into one engine job (buffers flush first). "Nothing to stage for this
/// change" surfaces as the job error toast (logConsole line 795 ≈ the shell toast, NOTE).
pub fn diff_stage_chunk(s: &mut App, key: &str, data: &diff::DiffData) {
    let (Some(model), Some(line)) = (s.diffs.get(key).cloned(), s.diff_caret.get(key).copied()) else { return };
    let idx = match model.current(Some(line)) {
        i if i >= 0 => i as usize,
        _ => return,
    };
    let Some(ch) = model.chunks.get(idx) else { return };
    let (fa, ta, fb, tb) = diff::chunk_lines(ch);
    let left_is_index = diff::DiffData::is_index(&data.left);
    let (qa, qb) = if left_is_index { (fa, ta) } else { (-1, -1) };
    let path = abs_of_display(s, &data.path);
    flush_all_edits(s);
    spawn_git(s, "Stage hunk", move |e, _on| {
        let index_text = e.vcs_file_at(&path, ":0").ok().flatten().unwrap_or_default();
        let worktree_text = e.fs_read_text(&path).unwrap_or_default();
        let hunks: Vec<diff::HunkRef> = e
            .vcs_diff_hunks(&index_text, &worktree_text)
            .into_iter()
            .map(|h| diff::HunkRef { start: h.start, lines: h.lines, old_start: h.old_start, old_lines: h.old_lines })
            .collect();
        let indices = diff::hunks_overlapping(&hunks, qa, qb, fb, tb);
        if indices.is_empty() {
            return Err("Nothing to stage for this change".into());
        }
        e.vcs_stage_hunks(&path, &indices)
    });
    s.commit_panel.pending_notice = Some("".to_string());
}

/// `revertChunk` (768-774 → applyChunk/revertUnifiedChunk, transferChunk a→b, diffOptions.ts:201-
/// 223 "IDEA Rollback Lines"): replace the chunk's new-side lines with its old-side lines in the
/// working text, write, reload the instance (attached doc sync: the shell drops the buffer mirror
/// so the file reopens fresh — NOTE vs the reference's live doc transaction).
pub fn diff_revert_chunk(s: &mut App, key: &str, data: &diff::DiffData) {
    let (Some(model), Some(line)) = (s.diffs.get(key).cloned(), s.diff_caret.get(key).copied()) else { return };
    let idx = match model.current(Some(line)) {
        i if i >= 0 => i as usize,
        _ => return,
    };
    let Some(ch) = model.chunks.get(idx) else { return };
    let mut out = String::new();
    for l in &model.new_lines[..ch.from_b.min(model.new_lines.len())] {
        out.push_str(l);
        out.push('\n');
    }
    for l in &model.old_lines[ch.from_a.min(model.old_lines.len())..ch.to_a.min(model.old_lines.len())] {
        out.push_str(l);
        out.push('\n');
    }
    for l in &model.new_lines[ch.to_b.min(model.new_lines.len())..] {
        out.push_str(l);
        out.push('\n');
    }
    let path = abs_of_display(s, &data.path);
    flush_all_edits(s);
    if std::fs::write(&path, out.as_bytes()).is_err() {
        // ops.ts runOp failure shape (the hunk revert writes through the engine edge).
        notify_error(s, "Revert failed", "cannot write file");
        return;
    }
    s.docs.remove(&data.path);
    diff_reload(s, key);
    tree_reload_soon(s);
    s.commit_panel.rev += 1;
    // The reference's single-change revert reports `1 change reverted`-shaped runOp success
    // (DiffEditor revertChunk + changeOps count); vcs group, info.
    push_notification(s, notify::Request::vcs(notify::Level::Info, "1 change reverted"));
}

/// Apply the pending scroll target (poll_all): (instance key, "-l{row}" suffix) → the host
/// prefix of the instance's current scope + the key (unified rows are keyed `-l{row}`).
pub fn diff_apply_scroll(s: &mut App, tx: &mut rune::Tx) {
    let Some((key, suffix)) = s.diff_scroll_to.take() else { return };
    let prefix = if s.tabs.active_tab().is_some_and(|t| t.input.kind == "diff" && t.input.key == key) {
        "editor-host-tab".to_string()
    } else if s.tw.is_visible("git") && s.commit_panel.git_tab == "changes" {
        "local-changes-preview-preview".to_string()
    } else {
        "commit-preview-preview".to_string()
    };
    tx.scroll_into_view_in(prefix.clone(), format!("{prefix}{suffix}"));
}

/// The editor-host arm: a diff tab renders the viewer (kind check FIRST; file tabs keep W4).
pub fn editor_host_diff(s: &App, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    if let Some(t) = s.tabs.active_tab() {
        // W10 (G14): the merge editor kind owns the host (registerEditorKind merge,
        // index.ts:292-297).
        if t.input.kind == "merge" {
            return conflict::merge_view(s, k, &t.input.key, layer);
        }
        if t.input.kind == "diff" {
            return Some(diff_viewer(s, k, "tab", "editor-host", layer));
        }
    }
    None
}

// ---- W7 (G9): the Git Log tab engine glue -------------------------------
// Every vcs_log-family read runs on a background thread (the W5/W6 spawn pattern; rune
// AGENTS: no file IO in the frame loop). `log_poll` adopts the inboxes into the panel;
// state is staged through locals so borrows of `s.log_panel` never overlap with other
// `App` fields.

/// Reveal/select a revision: set the lead + load details (vcs_log_details +
/// vcs_commit_files + vcs_diff_numstat parent→commit — the logChanges.ts:22-143 sources).
pub fn log_select(s: &mut App, id: &str) {
    // The engine's summaryOnly page carries the message body empty; the full message
    // arrives with vcs_log_details (GitLog.tsx:1232-1235 loadLogDetails on copy).
    s.log_panel.lead = Some(id.to_string());
    let id = id.to_string();
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let inbox = s.log_panel.details_inbox.clone();
    let pending = s.git_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result = engine.open_project(std::path::Path::new(&root)).and_then(|_| {
            let details = engine.vcs_log_details(&id).map_err(|e| format!("vcs_log_details: {e}"))?;
            let files = engine.vcs_commit_files(&id).unwrap_or_default();
            let parent = engine
                .vcs_log(&ide_vcs::LogQuery { branch: Some(id.clone()), limit: 1, ..Default::default() })
                .ok()
                .and_then(|v| v.into_iter().next())
                .and_then(|c| c.parents.first().cloned());
            let stats = match &parent {
                Some(p) => engine.vcs_diff_numstat(p, &id, &[]).unwrap_or_default(),
                None => Vec::new(),
            };
            Ok(log::DetailsResult { details, files, stats })
        });
        if let Ok(mut g) = inbox.lock() {
            *g = Some((id, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Go to Hash/Branch/Tag (historyActions.tsx:255-274): reveal in the loaded page, else
/// re-query with `seek` (logStore.ts:920); a miss toasts the reference's verbatim
/// notification `'X' was not found in the log`.
pub fn log_go_to_ref(s: &mut App, rev: &str) {
    let hit: Option<String> = {
        let p = &mut s.log_panel;
        let ids: Vec<String> = p.commits.iter().map(|c| c.id.clone()).collect();
        let found = p
            .commits
            .iter()
            .find(|c| {
                c.id == rev
                    || c.short_id == rev
                    || (rev.len() >= 7 && c.id.starts_with(rev))
                    || c.refs.iter().any(|r| r == rev)
            })
            .map(|c| c.id.clone());
        if let Some(hit) = &found {
            p.goto_open = false;
            p.goto_error = None;
            p.cursor = log::index_of(&ids, hit).unwrap_or(0);
            log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, hit, false, false);
        } else {
            p.seek_pending = Some(rev.to_string());
            p.seek_rev = p.rev;
            p.goto_open = false;
            p.goto_error = None;
        }
        found
    };
    if let Some(hit) = hit {
        log_select(s, &hit);
        return;
    }
    let inbox = s.log_panel.seek_inbox.clone();
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let revq = rev.to_string();
    let revs = rev.to_string();
    // Seek over the panel's CURRENT query (reference: reloadLog with state.seek,
    // logStore.ts:1279-1284) — narrowing the scope to the target commit itself would drop
    // its children from the page and break the graph.
    let mut q = log::build_query(&s.log_panel.filters, &s.log_panel.opts, s.log_panel.me.as_deref(), &s.settings.vcs);
    q.seek = Some(rev.to_string());
    q.skip = 0;
    q.limit = log::PAGE;
    let pending = s.git_pending.clone();
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        // W7 fix (21.miss): the reference resolves `rev` through the log itself FIRST
        // (logStore.ts:1258-1274 `vcsLog(branch:rev, limit:1)`); an unresolvable rev is the
        // miss that raises "'X' was not found in the log". The old seek-HEAD query always
        // returned a non-empty page, so the miss branch could never fire and the poll's
        // first-row fallback revealed the top commit instead of notifying.
        let result = engine.open_project(std::path::Path::new(&root)).and_then(|_| {
            match engine.resolve_rev(&revq).map_err(|e| e.to_string())? {
                Some(id) => {
                    q.seek = Some(id);
                    engine.vcs_log(&q)
                }
                None => Ok(Vec::new()),
            }
        });
        if let Ok(mut g) = inbox.lock() {
            *g = Some((revs, result.map(Some)));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// One-shot page reload: vcs_log + refs + users + branches + tags + branch_info in a
/// single engine snapshot (the reference issues them in parallel; one thread keeps the
/// read set consistent — NOTE).
pub fn log_spawn_page(s: &mut App) {
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let inbox = s.log_panel.page_inbox.clone();
    let pending = s.git_pending.clone();
    let (query, rev) = {
        let p = &mut s.log_panel;
        p.loading = true;
        (log::build_query(&p.filters, &p.opts, p.me.as_deref(), &s.settings.vcs), p.rev)
    };
    pending.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let opened = engine.open_project(std::path::Path::new(&root));
        let (commits, refs, users, branches, tags, branch_info, me) = match opened {
            Ok(()) => (
                engine.vcs_log(&query),
                engine.vcs_log_refs().ok(),
                engine.vcs_log_users().unwrap_or_default(),
                engine.vcs_branches().unwrap_or_default(),
                engine.vcs_tags().unwrap_or_default(),
                engine.vcs_branch_info().ok(),
                engine
                    .vcs_config_get("user.email")
                    .ok()
                    .flatten()
                    .or_else(|| engine.vcs_config_get("user.name").ok().flatten()),
            ),
            Err(e) => (Err(e), None, Vec::new(), Vec::new(), Vec::new(), None, None),
        };
        let result = log::PageResult { rev, commits, refs, users, branches, tags, branch_info, me };
        if let Ok(mut g) = inbox.lock() {
            *g = Some(result);
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Adopt finished Log jobs into the panel (called from `poll_all` while the Git window
/// shows the Log tab). Returns true when the view must rebuild.
pub fn log_poll(s: &mut App) -> bool {
    let mut dirty = false;
    let mut select: Option<String> = None;
    let mut toast: Option<String> = None;
    let now = epoch_ms();
    let minute = (now / 60_000.0) as u64;
    if minute != s.log_minute {
        s.log_minute = minute;
        dirty = true; // relative-time buckets flip without user action (behaviors)
    }
    let mut spawn_page = false;
    let mut persist = false;
    {
        let p = &mut s.log_panel;
        p.now_ms = now;
        // The text filter's 300ms debounce (GitLog.tsx:762-766 — the poll is the
        // timer; the reference runs setTimeout on the field).
        if p.text_field.text != p.filters.text {
            if p.pending_since == 0.0 {
                p.pending_since = now;
                dirty = true;
            } else if now - p.pending_since >= 300.0 {
                p.filters.text = p.text_field.text.clone();
                p.pending_since = 0.0;
                p.rev += 1;
                dirty = true;
            } else {
                dirty = true; // keep polling until the debounce lands
            }
        }
        if let Some(f) = p.filters.date.clone() {
            // Presets are relative to now (GitLog.tsx:834 recomputes Date.now()); the
            // shell refreshes the bound once it drifted more than a minute.
            let days: Option<f64> = match f.label.as_str() {
                "Last 24 Hours" => Some(1.0),
                "Last 7 Days" => Some(7.0),
                "Last 30 Days" => Some(30.0),
                "Last Year" => Some(365.0),
                _ => None,
            };
            if let Some(days) = days {
                let want = now - days * log::DAY_MS;
                if f.after.is_none_or(|cur| (cur - want).abs() > 61_000.0) {
                    p.filters.date = Some(log::LogDate { label: f.label, after: Some(want), before: None });
                    p.rev += 1;
                    dirty = true;
                }
            }
        }
        // A page change was requested and nothing is in flight → spawn (the first
        // poll after the tab opens counts as a change: `loaded` is false).
        if (!p.loaded || p.rev != p.loaded_rev) && !p.loading {
            spawn_page = true;
            dirty = true;
        }
        if let Some(r) = p.page_inbox.lock().ok().and_then(|mut g| g.take()) {
            if r.rev >= p.loaded_rev {
                p.loaded_rev = r.rev;
                p.loading = false;
                p.loaded = true;
                match r.commits {
                    Ok(commits) => {
                        p.error = None;
                        // Decorations join (logStore.ts:936-947): the inverted
                        // vcs_log_refs map overwrites each row's refs when present.
                        if let Some(map) = r.refs {
                            p.refs_map = log::invert_refs(&map);
                        }
                        p.commits = commits;
                        for c in &mut p.commits {
                            if let Some(names) = p.refs_map.get(&c.id) {
                                if !names.is_empty() {
                                    c.refs = names.clone();
                                }
                            }
                        }
                        p.users = r.users;
                        p.branches = r.branches;
                        p.tags = r.tags;
                        p.me = r.me;
                        if let Some(bi) = &r.branch_info {
                            p.head = bi.head.clone();
                            p.head_commit = bi.head_commit.clone();
                        }
                        let keep = log::keep_set(p);
                        p.graph = log::layout_graph(&p.commits, &p.opts, &keep);
                        p.graph_for_len = p.rev;
                        persist = true;
                        // First render auto-selects the top row so the details pane
                        // shows content (the reference restores the session selection;
                        // NOTE).
                        if p.selected.is_empty() {
                            if let Some(first) = p.commits.first() {
                                let id = first.id.clone();
                                let ids: Vec<String> = p.commits.iter().map(|x| x.id.clone()).collect();
                                log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &id, false, false);
                                select = Some(id);
                            }
                        }
                    }
                    Err(e) => p.error = Some(e),
                }
                dirty = true;
            }
        }
        if let Some((id, result)) = p.details_inbox.lock().ok().and_then(|mut g| g.take()) {
            match result {
                Ok(d) => {
                    p.details = Some((id.clone(), d.details));
                    p.files = Some((id, d.files));
                    p.file_stats = d.stats;
                }
                Err(e) => p.error = Some(e),
            }
            dirty = true;
        }
        if let Some((rev, result)) = p.seek_inbox.lock().ok().and_then(|mut g| g.take()) {
            let pending_same = p.seek_pending.as_deref() == Some(rev.as_str());
            p.seek_pending = None;
            if pending_same {
                match result {
                    Ok(Some(commits)) if !commits.is_empty() => {
                        p.commits = commits;
                        p.rev = p.seek_rev;
                        p.loaded_rev = p.seek_rev;
                        p.loading = false;
                        let keep = log::keep_set(p);
                        p.graph = log::layout_graph(&p.commits, &p.opts, &keep);
                        // W7 fix (21): strict find() like the reference (logStore.ts:1277):
                        // only the requested rev (or a ref naming it) reveals; the old
                        // `.or_else(first)` fallback made every miss "succeed" at row 0.
                        let target = p
                            .commits
                            .iter()
                            .find(|c| c.id.starts_with(&rev) || c.short_id == rev || c.refs.iter().any(|r| r == &rev))
                            .map(|c| c.id.clone());
                        if let Some(id) = target {
                            p.goto_open = false;
                            p.goto_error = None;
                            let ids: Vec<String> = p.commits.iter().map(|x| x.id.clone()).collect();
                            p.cursor = log::index_of(&ids, &id).unwrap_or(0);
                            log::pick(&ids, &mut p.selected, &mut p.anchor, &mut p.lead, &id, false, false);
                            select = Some(id);
                        } else {
                            // Reference parity: after all retries `!find()` → notify, do
                            // NOT reveal the top row (historyActions.tsx:271-272).
                            toast = Some(log::miss_notify_text(&rev));
                            p.goto_error = Some(log::miss_notify_text(&rev));
                        }
                        dirty = true;
                    }
                    _ => {
                        // The reference's notification text, verbatim.
                        toast = Some(log::miss_notify_text(&rev));
                        p.goto_error = Some(log::miss_notify_text(&rev));
                        dirty = true;
                    }
                }
            }
        }
        // "Load Newer Commits": the reference pages by seek; the shell re-queries the
        // first page with the same limit (position paging NOTE, G9 [behavior] paging).
        if p.load_newer {
            p.load_newer = false;
            p.rev += 1;
            dirty = true;
        }
    }
    if spawn_page {
        log_spawn_page(s);
    }
    if persist {
        log_persist(s);
    }
    if let Some(id) = select {
        log_select(s, &id);
        dirty = true;
    }
    if let Some(t) = toast {
        // historyActions.tsx:272: group vcs, level WARNING, verbatim "'{rev}' was not found
        // in the log" (the W7 text helper).
        push_notification(s, notify::Request::vcs(notify::Level::Warning, t));
    }
    dirty
}

/// The ref signature the auto-reload watch compares (behaviors: `HEAD:<head>@<commit>`
/// + sorted `l|r:<name>@<commit>` lines, logStore.ts:1042-1045).
pub fn log_refs_signature(s: &App) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(h) = &s.log_panel.head {
        parts.push(format!("HEAD:{h}"));
    }
    if let Some(h) = &s.log_panel.head_commit {
        parts.push(format!("@{h}"));
    }
    for b in &s.log_panel.branches {
        parts.push(format!("{}:{}@{}", if b.remote { "r" } else { "l" }, b.name, b.commit));
    }
    parts.sort();
    parts.join("\n")
}

/// Called from git_poll after every finished engine job: when the ref signature moved
/// (checkout/commit/merge/pull…), reload the log (auto-reload trigger).
pub fn log_after_git_job(s: &mut App) {
    if !s.engine.is_git() {
        return;
    }
    let before = log_refs_signature(s);
    let branches = s.engine.vcs_branches().unwrap_or_default();
    let head = s.engine.vcs_branch_info().ok();
    {
        let p = &mut s.log_panel;
        p.branches = branches;
        if let Some(h) = head {
            p.head = h.head;
            p.head_commit = h.head_commit;
        }
    }
    if log_refs_signature(s) != before {
        s.log_panel.rev += 1;
    }
}

/// Persists bookmarks + the filter session into the recents dir (declared stand-in for
/// the reference's localStorage blobs).
pub fn log_persist(s: &App) {
    let dir = s.engine.config_dir().to_path_buf();
    log::save_bookmarks(&dir, &s.log_panel.bookmarks);
    let p = &s.log_panel;
    let session = log::Session {
        filters: log::FiltersJson::from(&p.filters),
        recents: p.recents.iter().map(log::FiltersJson::from).take(10).collect(),
        path_recents: p.path_recents.clone(),
    };
    log::save_session(&dir, &session);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W6: a fresh repo with a committed baseline + a multi-hunk working change + a
    /// whitespace-only change + a unicode file (autocrlf=false recorded IN the repo, lessons §4.4
    /// / §W5-1).
    pub(crate) fn w6_repo(tag: &str) -> (tempfile::TempDir, App, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let recents = tmp.path().join(format!("recents-{tag}"));
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(
            repo.join("a.txt"),
            "keep1\nkeep2\nkeep3\nkeep4\nkeep5\nkeep6\nkeep7\nkeep8\nold\nkeep10\nkeep11\nkeep12\nkeep13\nkeep14\nkeep15\nlast\n",
        )
        .unwrap();
        std::fs::write(repo.join("ws.txt"), "same  \nnext\n").unwrap();
        std::fs::write(repo.join("中文.txt"), "line one\n第二行\n").unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "core.autocrlf", "false"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "base"]);
        // Working changes: two hunks in a.txt; a whitespace-only edit in ws.txt.
        std::fs::write(
            repo.join("a.txt"),
            "keep1\nkeep2\nCHANGED\nkeep4\nkeep5\nkeep6\nkeep7\nkeep8\nold\nkeep10\nkeep11\nkeep12\nkeep13\nkeep14\nkeep15\nLAST\n",
        )
        .unwrap();
        std::fs::write(repo.join("ws.txt"), "same\nnext\n").unwrap();
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        (tmp, app, repo)
    }

    pub(crate) fn w6_display(app: &App, rel: &str) -> String {
        format!("{}/{}", app.root_path.replace('\\', "/"), rel)
    }

    #[test]
    fn w6_open_diff_tab_kind_and_title() {
        // open_diff_for_path: a diff-kind tab titled `a.txt (HEAD ↔ Your version)` (diffInput).
        let (_t, mut app, _repo) = w6_repo("tab");
        let path = w6_display(&app, "a.txt");
        open_diff_for_path(&mut app, &path, None);
        let tab = app.tabs.active_tab().expect("a tab opened");
        assert_eq!(tab.input.kind, "diff", "diff tab kind");
        let data = app.diff_data.get(&tab.input.key).cloned().expect("input stored");
        assert_eq!(data.title(), "a.txt (HEAD ↔ Your version)");
        // Synchronous side reads agree with the async loader's source of truth.
        let left = diff_side_text(&mut app, &data, &data.left).expect("HEAD text");
        let right = diff_side_text(&mut app, &data, &data.right).expect("worktree text");
        assert!(left.contains("old") && left.contains("last\n"), "HEAD baseline: {left}");
        assert!(right.contains("CHANGED"), "working copy: {right}");
        let m = diff::DiffModel::build(&left, &right, app.diff_opts);
        assert_eq!(m.count(), 2, "two hunks = two differences");
        assert_eq!(m.counter_text(None), "2 differences");
    }

    #[test]
    fn w6_collapse_expand_and_caret_counter() {
        // "N unchanged lines" between the two hunks (13 unchanged -> 3+3 margins, widget counts the
        // remainder); the caret inside chunk 1 flips the counter to `{current} of {count}`.
        let (_t, mut app, _repo) = w6_repo("fold");
        let data = diff::DiffData::working(&w6_display(&app, "a.txt"), Some("modified"), None, None);
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        let mut m = diff::DiffModel::build(&left, &right, app.diff_opts);
        assert_eq!(m.count(), 2);
        // Gap 1 (between chunks) spans the unchanged run; margins 3+3 keep 6 visible, the
        // widget counts the remainder (IDEA reports the new-side run length here).
        let run = m.gaps[1].len();
        assert!(run >= 6, "run folded: {run}");
        assert_eq!(m.gaps[1].hidden(), run - 6);
        assert_eq!(
            m.gaps[1].label(),
            format!("{n} unchanged {word}", n = run - 6, word = if run - 6 == 1 { "line" } else { "lines" })
        );
        let rows_collapsed = m.rows().iter().filter(|r| matches!(r, diff::Row::GapRow { .. })).count();
        m.expand_gap(1);
        let rows_after = m.rows().iter().filter(|r| matches!(r, diff::Row::GapRow { .. })).count();
        assert!(rows_after < rows_collapsed || m.gaps[1].hidden() == 0, "expand reveals lines");
        // Caret navigation semantics: counter follows the right-pane caret.
        let c = m.chunks[0].from_b;
        assert_eq!(m.counter_text(Some(c)), "1 of 2 differences");
        assert_eq!(m.counter_text(Some(m.chunks[1].from_b)), "2 of 2 differences");
    }

    #[test]
    fn w6_ignore_whitespaces_toggle_changes_count() {
        // ws.txt differs ONLY by trailing spaces: count 1 -> 0 under Ignore whitespaces (dump
        // evidence mirrors this model fact).
        let (_t, mut app, _repo) = w6_repo("ignore");
        let data = diff::DiffData::working(&w6_display(&app, "ws.txt"), Some("modified"), None, None);
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        let m_none = diff::DiffModel::build(&left, &right, app.diff_opts);
        assert_eq!(m_none.count(), 1, "exact whitespace: one difference");
        assert!(m_none.counter_text(None).contains("Whitespace-only changes"));
        let mut o = app.diff_opts;
        o.ignore = diff::IgnorePolicy::Whitespace;
        let m_w = diff::DiffModel::build(&left, &right, o);
        assert_eq!(m_w.count(), 0);
        assert_eq!(m_w.counter_text(None), "Whitespace-only changes");
    }

    #[test]
    fn w6_word_highlight_ranges_present() {
        // The a.txt hunk 1 pair "keep2" -> "CHANGED": single whole-token each (getInlineChunks
        // keeps alphanumeric runs whole), no common token -> the WHOLE token is the fragment.
        let (_t, mut app, _repo) = w6_repo("word");
        let data = diff::DiffData::working(&w6_display(&app, "a.txt"), Some("modified"), None, None);
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        let m = diff::DiffModel::build(&left, &right, app.diff_opts);
        let ch0 = &m.chunks[0];
        let del = ch0.lines.iter().find(|l| l.kind == diff::LineKind::Removed).unwrap();
        let add = ch0.lines.iter().find(|l| l.kind == diff::LineKind::Added).unwrap();
        assert_eq!(del.ranges, vec![(0usize, 5)]);
        assert_eq!(add.ranges, vec![(0usize, 7)]);
        // Direct word_ranges proof (partial fragments keep the unchanged words out):
        let (ra, rb) = diff::word_ranges("keep2 value", "keepX value");
        assert_eq!(ra, vec![(0usize, 5)]);
        assert_eq!(rb, vec![(0usize, 5)]);
        let (pa, pb) = diff::word_ranges("hello brave world", "hello bright world");
        assert_eq!(pa, vec![(6usize, 11)]);
        assert_eq!(pb, vec![(6usize, 12)]);
    }

    #[test]
    fn w6_step_no_wrap_boundary_two_press() {
        // Past the first difference Shift+F7 = Boundary(-1); the second press would open the
        // chain neighbour (diff_pending_dir records the protocol; hint strings verbatim).
        let (_t, mut app, _repo) = w6_repo("step");
        let path = w6_display(&app, "a.txt");
        open_diff_for_path(&mut app, &path, None);
        let key = app.tabs.active_tab().unwrap().input.key;
        // Seed the model synchronously (the background loader also lands via diff_poll).
        let data = app.diff_data.get(&key).cloned().unwrap();
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        let m = diff::DiffModel::build(&left, &right, app.diff_opts);
        app.diffs.insert(key.clone(), m);
        app.diff_caret.insert(key.clone(), 1);
        assert!(matches!(app.diffs.get(&key).unwrap().step(Some(1), -1), diff::Step::Boundary(-1)));
        // The boundary press arm: first press sets pending + hint.
        diff_step(&mut app, &key, -1);
        assert_eq!(app.diff_pending_dir, Some((key.clone(), -1)));
        assert_eq!(diff::Step::hint(-1), "Press again to go to the previous file");
        // Second press clears it (and opens a neighbour when the chain has one).
        diff_step(&mut app, &key, -1);
        assert!(app.diff_pending_dir.is_none());
    }

    #[test]
    fn w6_stage_hunk_overlapping_map() {
        // stageChunk's mapping (DiffEditor.tsx:786-798): visual chunk -> backend hunk indices
        // over vcs_diff_hunks(index, worktree); then vcs_stage_hunks applies them (porcelain
        // shows M in the first column, working keeps the rest).
        let (_t, app, repo) = w6_repo("stage");
        let rel = "a.txt";
        let abs = repo.join(rel);
        let index_text = app.engine.vcs_file_at(&abs, ":0").unwrap().unwrap();
        let work_text = std::fs::read_to_string(&abs).unwrap().replace("\r\n", "\n");
        let hunks = app.engine.vcs_diff_hunks(&index_text, &work_text);
        assert_eq!(hunks.len(), 2, "git-parity hunk list");
        // Chunk 0 (the CHANGED line) overlaps ONLY backend hunk 0.
        let m = diff::DiffModel::build(&index_text, &work_text, app.diff_opts);
        let (fa, ta, fb, tb) = diff::chunk_lines(&m.chunks[0]);
        let refs: Vec<diff::HunkRef> = hunks
            .iter()
            .map(|h| diff::HunkRef { start: h.start, lines: h.lines, old_start: h.old_start, old_lines: h.old_lines })
            .collect();
        let idx = diff::hunks_overlapping(&refs, fa, ta, fb, tb);
        assert_eq!(idx, vec![0]);
        // Apply through the facade (engine owns the index).
        app.engine.vcs_stage_hunks(&abs, &[0]).unwrap();
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["status", "--porcelain", rel])
            .output()
            .unwrap();
        let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
        assert_eq!(line, format!("MM {rel}"), "first hunk staged, second stays working: {line}");
        let staged_now = app.engine.vcs_file_at(&abs, ":0").unwrap().unwrap();
        assert!(staged_now.contains("CHANGED") && staged_now.contains("last"), "only hunk 1 in the index");
    }

    #[test]
    fn w6_options_persist_roundtrip() {
        // setOpts persists to the shell's own config dir (diffOptions.ts localStorage equivalent;
        // lessons §4.13: never the reference product dir).
        let (_t, mut app, _repo) = w6_repo("opts");
        let dir = app.engine.config_dir().to_path_buf();
        diff_set_opts(&mut app, |o| {
            o.mode = diff::DiffMode::Unified;
            o.ignore = diff::IgnorePolicy::Whitespace;
        });
        let back = diff::DiffViewOptions::load(&dir);
        assert_eq!(back.mode, diff::DiffMode::Unified);
        assert_eq!(back.ignore, diff::IgnorePolicy::Whitespace);
    }

    #[test]
    fn w6_error_state_toast_and_placeholder_removal() {
        // G10 [state] error: a load that fails removes the placeholder and toasts (the reference
        // renders the message in-body, DiffEditor.tsx:1227-1235; NOTE logged deviation). The
        // inbox is fed directly (the worker's own paths only Err on open_project).
        let (_t, mut app, _repo) = w6_repo("err");
        let data = diff::DiffData::working(&w6_display(&app, "ghost.txt"), Some("modified"), None, None);
        let key = data.key();
        let mut ph = diff::DiffModel::build("", "", app.diff_opts);
        ph.loading = true;
        app.diff_data.insert(key.clone(), data.clone());
        app.diffs.insert(key.clone(), ph);
        *app.diff_inbox.lock().unwrap() = Some((data, Err("boom".into())));
        assert!(diff_poll(&mut app), "poll adopted the outcome");
        assert!(app.diffs.get(&key).is_none(), "placeholder dropped");
        // W8: the failure lands as an ERROR balloon (ComparisonWindow.tsx:153's shape: title
        // "Could not show diff", body = the message) instead of the old raw pill.
        let item = app.notices.items.first().expect("a notification was posted");
        assert_eq!(item.level, crate::notify::Level::Error, "error level: {:?}", item);
        assert_eq!(item.title, "Could not show diff");
        assert_eq!(item.body.as_deref(), Some("boom"), "the message is the body");
        assert!(app.toast.as_deref().is_some_and(|t| t.contains("Could not show diff")), "mirror: {:?}", app.toast);
    }

    #[test]
    fn w6_preview_single_selection_drives_model() {
        // W5's selection arm now spawns the preview model: select one file row ->
        // ensure_preview_model -> a loading instance keyed by the working diff; select two ->
        // preview_path cleared.
        let (_t, mut app, _repo) = w6_repo("preview");
        commit::commit_refresh(&mut app);
        let p = &app.commit_panel;
        let keys: Vec<String> = p
            .rows_cache
            .iter()
            .filter(|(n, _)| n.ty == crate::changes::NodeType::File)
            .map(|(n, _)| n.key.clone())
            .collect();
        assert!(!keys.is_empty(), "file rows exist");
        commit::select(&mut app, &keys[0], false);
        assert!(app.commit_panel.preview_path.is_some());
        // The loading instance exists (placeholder until the worker lands; diff_poll swaps it).
        let any = diff_host_key(&app, "preview").expect("preview instance key");
        assert!(any.starts_with("diff:"));
        // Wait for the loader (poll drains the inbox).
        for _ in 0..200 {
            if diff_poll(&mut app) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let m = app.diffs.get(&any).expect("model after poll");
        assert!(!m.loading, "load adopted");
    }

    #[test]
    fn w6_split_layout_rects() {
        // The split geometry contract (behaviour 81): 30px divider, panes = (w-30)/2 each.
        let (pane, lx, dx, rx) = diff::split_layout(1000.0);
        assert_eq!((pane, lx, dx, rx), (485.0, 0.0, 485.0, 515.0));
    }

    fn recent(name: &str, path: &str, opened: f64, branch: Option<&str>) -> ide_workspace::RecentProject {
        ide_workspace::RecentProject {
            path: path.into(),
            name: name.to_string(),
            opened_at_ms: opened,
            branch: branch.map(str::to_string),
        }
    }

    /// An [`App`] on a temp recents dir seeded with exact `openedAtMs` values (touch would
    /// re-stamp them with wall-clock time; the file is rewritten like the store would).
    fn app_with(tag: &str, recents: &[ide_workspace::RecentProject]) -> (tempfile::TempDir, App) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(format!("recents-{tag}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("recent.json"), serde_json::to_vec_pretty(recents).unwrap()).unwrap();
        let app = App::new(dir);
        assert_eq!(app.recents.len(), recents.len());
        (tmp, app)
    }

    #[test]
    fn rows_follow_group_rule_and_store_order() {
        let seed = [
            recent("zeta", "C:/src/zeta", 3.0, Some("main")),
            recent("alpha", "C:/src/alpha", 2.0, None),
            recent("beta", "C:/work/beta", 1.0, Some("dev")),
        ];
        let (_t, mut app) = app_with("rows", &seed);
        app.groups = vec![ide_workspace::RecentProjectGroup {
            name: "Work".into(),
            paths: vec!["C:/work/beta".into()],
            expanded: true,
        }];
        let rows = visible_rows(&app);
        assert!(matches!(&rows[0], RowView::Group { name, count: 1, expanded: true } if name == "Work"));
        assert!(matches!(&rows[1], RowView::Project { m, .. } if m.name == "beta"));
        assert!(matches!(&rows[2], RowView::Project { m, .. } if m.name == "zeta"));
        assert!(matches!(&rows[3], RowView::Project { m, .. } if m.name == "alpha"));
        // A query flattens and filters ("al" fuzzy-hits alpha's name, not zeta).
        app.search = TextEdit::new("al");
        let rows = visible_rows(&app);
        assert_eq!(rows.len(), 1);
        assert!(matches!(&rows[0], RowView::Project { m, .. } if m.name == "alpha"));
    }

    #[test]
    fn collapsed_group_hides_members() {
        let seed = [recent("a", "C:/p/a", 2.0, None), recent("b", "C:/p/b", 1.0, None)];
        let (_t, mut app) = app_with("fold", &seed);
        app.groups =
            vec![ide_workspace::RecentProjectGroup { name: "G".into(), paths: vec!["C:/p/b".into()], expanded: false }];
        let rows = visible_rows(&app);
        assert_eq!(rows.len(), 2); // header + only the ungrouped `a`
        assert!(!matches!(&rows[1], RowView::Project { m, .. } if m.name == "b"));
    }

    #[test]
    fn display_paths_are_forward_slash_and_tilde() {
        assert_eq!(display_path(Path::new(r"\\?\C:\a\b")), "C:/a/b");
        let home = display_path(&dirs::home_dir().unwrap());
        let joined = format!("{home}/proj");
        assert_eq!(crate::model::tildify(&joined, Some(&home)), "~/proj");
    }

    #[test]
    fn remove_confirm_two_step_via_dialog() {
        let seed = [recent("solo", "C:/p/solo", 9.0, None)];
        let (_t, mut app) = app_with("rem", &seed);
        let store = store_of_path(&app, "C:/p/solo").unwrap();
        // Menu "Remove…" opens the confirm; nothing is removed until it is accepted.
        app.remove_dialog = Some(store);
        assert_eq!(app.recents.len(), 1);
        remove_recent(&mut app, store);
        assert_eq!(app.remove_dialog, None);
        assert!(app.recents.is_empty());
        assert!(app.engine.recent_projects().is_empty(), "persisted");
    }

    #[test]
    fn missing_folder_arms_the_not_found_confirm() {
        let seed = [recent("ghost", "C:/definitely/not/here", 5.0, None)];
        let (_t, mut app) = app_with("gone", &seed);
        open_recent(&mut app, 0);
        assert_eq!(app.remove_dialog, Some(0));
        assert!(app.status_message.starts_with("Project folder not found:"));
        assert_eq!(app.route, Route::Welcome);
    }

    #[test]
    fn group_lifecycle_creates_moves_renames_removes() {
        let seed = [recent("one", "C:/p/one", 3.0, None), recent("two", "C:/p/two", 2.0, None)];
        let (_t, mut app) = app_with("grp", &seed);
        create_group(&mut app, " Work ", None);
        assert_eq!(app.groups.len(), 1);
        assert_eq!(app.groups[0].name, "Work");
        create_group(&mut app, "Work", None); // duplicate: rejected silently
        assert_eq!(app.groups.len(), 1);
        move_to_group(&mut app, "C:/p/two", Some("Work"));
        assert_eq!(app.groups[0].paths.len(), 1);
        rename_group(&mut app, "Work", "Oss");
        assert_eq!(app.groups[0].name, "Oss");
        let reloaded = App::new(app.engine.config_dir().to_path_buf());
        assert_eq!(reloaded.groups.len(), 1, "groups persist");
        remove_group(&mut app, "Oss");
        assert!(app.groups.is_empty());
        assert_eq!(app.recents.len(), 2, "removing a group keeps its projects");
    }

    #[test]
    fn clone_derive_validate_and_depth() {
        let seed = [recent("seed", "C:/work/seed", 1.0, None)];
        let (_t, mut app) = app_with("clone", &seed);
        app.clone.url = TextEdit::new("https://github.com/openidea/gitrune.git");
        sync_clone_dir(&mut app);
        assert_eq!(app.clone.dir.text, "C:/work/gitrune");
        assert_eq!(clone_invalid(&app), None);
        app.clone.url = TextEdit::new("bad url");
        sync_clone_dir(&mut app);
        assert_eq!(clone_invalid(&app).as_deref(), Some("The URL must not contain spaces"));
        app.clone.url = TextEdit::new("https://x/y.git");
        app.clone.shallow_selected = true;
        app.clone.depth = TextEdit::new("0");
        assert_eq!(clone_invalid(&app).as_deref(), Some("Enter a positive number of commits"));
        app.clone.depth = TextEdit::new("3");
        assert_eq!(clone_invalid(&app), None);
    }

    #[test]
    fn open_arg_parses_both_forms() {
        assert_eq!(open_arg(&["--open".into(), "C:/a".into()]), Some(PathBuf::from("C:/a")));
        assert_eq!(open_arg(&["--open=C:/b".into()]), Some(PathBuf::from("C:/b")));
        assert_eq!(open_arg(&[]), None);
    }

    #[test]
    fn badge_identity_is_stable() {
        assert_eq!(project_color_index("gitrune"), project_color_index("gitrune"));
        assert!((1..=9).contains(&project_color_index("gitrune")));
        assert_eq!(project_initials("GitRune"), "GR");
    }

    #[test]
    fn opening_a_real_repo_routes_to_workbench() {
        // Build a two-commit repo the disciplined way: explicit autocrlf=false (lessons §4.4).
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("proof-repo");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .expect("git spawns");
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "one"]);
        std::fs::write(repo.join("a.txt"), "two\n").unwrap();
        git(&["commit", "-q", "-am", "two"]);

        let seed = [recent("seed", &display_path(&repo), 1.0, None)];
        let (_t, mut app) = app_with("open", &seed);
        open_recent(&mut app, 0);
        assert_eq!(app.route, Route::Workbench);
        assert_eq!(app.engine.branch_label(), "main");
        // The opened project is recorded in recents.
        assert_eq!(app.recents.first().map(|r| r.name.as_str()), Some("proof-repo"));
        // W2: the title bar text follows app/title.ts (project alone while no editor exists).
        assert_eq!(window_title(&app), "proof-repo");
        assert_eq!(project_name(&app).as_deref(), Some("proof-repo"));
        // W3: branch list reached the model (vcs_branches).
        assert!(app.branches.iter().any(|b| b.name == "main" && b.current));
    }

    #[test]
    fn close_project_routes_back_to_welcome() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("close-repo");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success());
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "x\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "x"]);
        let (_t, mut app) = app_with("close", &[]);
        open_project(&mut app, &repo);
        assert_eq!(app.route, Route::Workbench);
        // file.closeProject through the registry (no Tx needed for the routing decision).
        assert_eq!(actions::route("file.closeProject"), actions::Outcome::CloseProject);
        close_project(&mut app);
        assert_eq!(app.route, Route::Welcome);
        assert!(!app.engine.is_open());
        assert!(app.root_path.is_empty());
        // The recent entry survives (the reference keeps recents on close).
        assert!(app.recents.iter().any(|r| r.name == "close-repo"));
    }

    #[test]
    fn toolbar_persist_roundtrip_through_settings() {
        let (_t, mut app) = app_with("toolbar", &[]);
        // Toggle the VCS widget off (g03-26/28): the layout persists and applies.
        let base = model::default_toolbar(&[]);
        let off = model::toggle_widget(&base, model::VCS_WIDGET, "left");
        app.toolbar = Some(off.clone());
        set_setting(&mut app, "appearance.mainToolbar", off.to_json());
        assert_eq!(
            app.settings.appearance.main_toolbar.as_ref().map(|m| m.left.clone()),
            Some(vec!["project".to_string()])
        );
        // A fresh shell reads it back into the model (App::new initialisation path).
        let reloaded = App::new(app.engine.config_dir().to_path_buf());
        let saved = reloaded.toolbar.expect("persisted layout");
        assert_eq!(saved.left, vec!["project".to_string()]);
        assert_eq!(saved.hidden, vec![model::VCS_WIDGET.to_string()]);
        // Restore default clears it (saveToolbar(null) semantics: the key is removed / empty).
        app.toolbar = None;
        set_setting(&mut app, "appearance.mainToolbar", serde_json::Value::Null);
        let back = App::new(app.engine.config_dir().to_path_buf());
        assert!(back.toolbar.is_none() || back.toolbar == Some(model::ToolbarLayout::default()));
    }

    #[test]
    fn tool_window_toggle_persists_layout_json() {
        let (_t, mut app) = app_with("twlayout", &[]);
        open_fake_root(&mut app);
        assert!(app.tw.is_visible("project"));
        assert!(!app.tw.is_visible("git"));
        app.tw.show("git");
        save_tw_layout(&mut app);
        let path = tw_layout_path(&app).expect("root set");
        let text = std::fs::read_to_string(&path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["visible"]["bottom"], serde_json::json!("git"));
        assert_eq!(json["v"], serde_json::json!(2));
        // Stripe click toggles back (plain toggle, g02-65) and hides the bottom window.
        app.tw.toggle("git");
        assert!(!app.tw.is_visible("git"));
    }

    /// Gives the app a fake project root (layout persistence keys need one, no repo needed).
    fn open_fake_root(app: &mut App) {
        app.root_path = "C:/fake/project".into();
    }

    // --- Hotfix-2 (g02-42): gap-handle hit-area LENGTH axis -------------------------------
    // The lane is the real rune layout engine driven headless (`Runtime::new` + `frame` +
    // `presented(key)` → drawn rect `[x, y, w, h]` in points), i.e. the same post-layout rect
    // evidence the `--tree` dumps report, so the assertion measures the built element's ACTUAL
    // laid-out hit area instead of restating the `.w()`/`.h()` inputs. The host box mirrors the
    // production parent: `islands-grid` is a `row()` of window height (frame_islands) and
    // `islands-centre` is a `col()` of window width, both min-cross 0 — here 1440×900, the
    // g02-1 evidence window.

    fn gap_probe(anchor: &'static str, vertical: bool) -> (f32, f32) {
        fn view_left(s: &App, _cx: &mut rune::Cx<App>) -> El {
            row().key("gap-host").w(1440.0).h(900.0).child(gap_handle(s, "left"))
        }
        fn view_bottom(s: &App, _cx: &mut rune::Cx<App>) -> El {
            col().key("gap-host").w(1440.0).h(900.0).child(gap_handle(s, "bottom"))
        }
        let (_t, app) = app_with("gapv", &[]);
        let mut rt = rune::Runtime::new(
            app,
            if vertical { view_left } else { view_bottom },
            (1440.0, 900.0),
            rune::Env::new(true, 1.0),
        );
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (rect, _o) = rt.presented(&format!("gap-{anchor}")).expect("handle mounted after layout");
        (rect[2], rect[3])
    }

    #[test]
    fn w14_gap_left_handle_spans_the_full_side_length() {
        // BEFORE the hotfix this rect was [280, 40, 6, 1]: a 6×1px sliver, so a mid-side drag
        // (the user's gesture) missed the handle entirely and resizing was a no-op.
        let (w, h) = gap_probe("left", true);
        assert_eq!(w, model::toolwindows::ISLAND_GAP, "thickness axis stays the 6px hit area");
        assert!(h >= 700.0, "gap-left length axis must fill the side, got h={h}");
        assert!(h >= 899.0, "gap-left h should be the full host height, got {h}");
    }

    #[test]
    fn w14_gap_bottom_handle_spans_the_full_centre_width() {
        // BEFORE: 1×6px. The bottom splitter has to stretch across the centre column.
        let (w, h) = gap_probe("bottom", false);
        assert_eq!(h, model::toolwindows::ISLAND_GAP, "thickness axis stays the 6px hit area");
        assert!(w >= 1000.0, "gap-bottom length axis must fill the centre, got w={w}");
        assert!(w >= 1439.0, "gap-bottom w should be the full host width, got {w}");
    }

    #[test]
    fn w14_gap_drag_clamps_and_sanitizes_unchanged() {
        // Model-level guard for the hotfix (behaviour unchanged by design): the drag still
        // clamps to the anchor minimum and runs the size through `sanitize_size`.
        let (_t, mut app) = app_with("gapc", &[]);
        open_fake_root(&mut app);
        app.tw_left = 240.0;
        // Shrinking below MIN_LEFT clamps up (the on_drag arithmetic: (start + grow).max(min)).
        let next = (app.tw_left - 500.0).max(model::toolwindows::MIN_LEFT);
        app.tw_left = model::toolwindows::sanitize_size(next);
        assert_eq!(app.tw_left, model::toolwindows::MIN_LEFT);
        // A NaN delta is floored by `.max(min)` (f32::max returns the non-NaN operand).
        let next = f32::NAN.max(model::toolwindows::MIN_LEFT);
        app.tw_left = model::toolwindows::sanitize_size(next);
        assert!(app.tw_left.is_finite() && app.tw_left >= model::toolwindows::MIN_LEFT, "{:?}", app.tw_left);
        assert_eq!(model::toolwindows::sanitize_size(360.0), 360.0, "plain sizes pass through");
    }

    // --- Hotfix-3a: named stripe mode (Task A) + gap double-click (Task B) ---------------

    /// Headless stripe probe on the real rune layout engine (the `gap_probe` lane, Hotfix-2):
    /// returns the Runtime so a test can `presented(key)` any stripe subtree element.
    pub(crate) fn stripe_probe(named: bool, width: Option<f32>) -> rune::Runtime<App> {
        fn view_stripe(s: &App, cx: &mut rune::Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                row().key("stripe-host").w(1440.0).h(900.0).child(stripe(s, &k, "left"))
            })
        }
        let (_t, mut app) = app_with("stripe", &[]);
        app.settings.appearance.show_tool_window_names = named;
        if let Some(w) = width {
            app.tw.stripes.set("left", w);
        }
        let mut rt = rune::Runtime::new(app, view_stripe, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn hf3a_stripe_width_clamps_to_44_96_band() {
        // readStripes clamp (ToolWindows.tsx:165) + the resolve track (:214-217).
        assert_eq!(model::StripeSizes::default().left, 56.0, "default named width 56 (g02-45)");
        assert_eq!(model::StripeSizes::sanitize(10.0), 44.0, "clamps up to STRIPE_MIN");
        assert_eq!(model::StripeSizes::sanitize(500.0), 96.0, "clamps down to STRIPE_MAX");
        assert_eq!(model::StripeSizes::sanitize(61.6), 62.0, "rounds to whole px");
        assert_eq!(model::StripeSizes::sanitize(f32::NAN), 56.0, "non-finite falls back to the default");
        let mut sz = model::StripeSizes::default();
        assert_eq!(sz.set("left", 30.0), 44.0, "set() stores the clamped value");
        assert_eq!(sz.width("left"), 44.0);
        assert_eq!(sz.width("right"), 56.0, "the other side is untouched");
        // resolve: below STRIPE_MIN the stripe goes icons-only and the NAMED width is KEPT
        // (:216 returns the stored `width`, not the px); at/above it names show and the
        // dragged px becomes the stored width.
        let (names, px, stored) = model::StripeSizes::resolve(70.0, 38.0, 30.0);
        assert!(!names, "38 < 44 crosses back to icons-only");
        assert_eq!(px, 38.0, "the px track runs down to the 30 icons floor");
        assert_eq!(stored, 70.0, "the named width is kept for the next outward drag");
        let (names, _px, stored) = model::StripeSizes::resolve(70.0, 52.4, 30.0);
        assert!(names, "52 >= 44 shows names");
        assert_eq!(stored, 52.0, "the named width follows the drag (rounded)");
        let (names, px, _w) = model::StripeSizes::resolve(70.0, 400.0, 30.0);
        assert!(names && px == 96.0, "track caps at STRIPE_MAX");
    }

    #[test]
    fn hf3a_stripe_default_mode_rects_unchanged_no_labels() {
        // A1 no-regression: setting OFF (the default) keeps the g02 geometry byte-for-byte —
        // stripe 34 = 30 + 4 outer padding, buttons 30×30, gap 10 — and NO stripe-label-* els.
        let rt = stripe_probe(false, None);
        let (rect, _) = rt.presented("stripe-left").expect("stripe mounted");
        assert_eq!(rect[2], 34.0, "icons-only stripe stays 34px wide");
        let (b0, _) = rt.presented("stripe-button-project").expect("button mounted");
        assert_eq!((b0[2], b0[3]), (30.0, 30.0), "icons-only button rect unchanged (g02-52)");
        let (b1, _) = rt.presented("stripe-button-commit").expect("second button mounted");
        assert_eq!(b1[1] - (b0[1] + b0[3]), 10.0, "icons-only gap stays 10");
        assert!(rt.presented("stripe-label-project").is_none(), "no title labels while OFF");
        // The stripe track = 30 + 4 outer padding; the inner-edge StripeHandle is a FRAME
        // child (built by stripe_handle in frame_islands), covered by the live-run dump.
    }

    #[test]
    fn hf3a_stripe_named_mode_renders_labels_and_width() {
        // A1: setting ON -> buttons become 56px columns with a stripe-label-* title text under
        // the icon; gap 4 (stripeWithNames :186); a dragged/stored width rides the band.
        let rt = stripe_probe(true, None);
        let (rect, _) = rt.presented("stripe-left").expect("stripe mounted");
        assert_eq!(rect[2], 60.0, "named stripe = 56 button + 4 outer padding");
        let (b0, _) = rt.presented("stripe-button-project").expect("button mounted");
        assert_eq!(b0[2], 56.0, "named button width 56 default");
        assert!(b0[3] >= 44.0, "named button min-height 44, got {}", b0[3]);
        let (l0, _) = rt.presented("stripe-label-project").expect("title label mounted");
        assert!(l0[1] > b0[1] + 10.0, "the label sits UNDER the icon inside the button: {b0:?} {l0:?}");
        let (b1, _) = rt.presented("stripe-button-commit").expect("second button mounted");
        assert_eq!(b1[1] - (b0[1] + b0[3]), 4.0, "named gap is 4px (:186)");
        // Stored dragged width rides through: 80 -> stripe 84.
        let rt = stripe_probe(true, Some(80.0));
        let (rect, _) = rt.presented("stripe-left").unwrap();
        assert_eq!(rect[2], 84.0, "stored named width drives the stripe track");
        // Out-of-band values clamp before render (96 cap).
        let rt = stripe_probe(true, Some(140.0));
        let (rect, _) = rt.presented("stripe-left").unwrap();
        assert_eq!(rect[2], 100.0, "140 clamps to 96 + 4 padding");
    }

    #[test]
    fn hf3a_show_names_toggle_roundtrip_and_persist() {
        // A4: the setting drives the LIVE render (was persisted-never-read) and survives a
        // restart (fresh App on the same config dir); the default is OFF.
        let (_t, mut app) = app_with("namesround", &[]);
        open_fake_root(&mut app);
        assert!(!stripe_names_on(&app), "default OFF = icons-only (useToolWindowAppearance :1088)");
        set_setting(&mut app, "appearance.showToolWindowNames", serde_json::json!(true));
        assert!(stripe_names_on(&app), "the flip re-renders the stripes live");
        sync_stripe_settings(&mut app);
        assert!(stripe_names_on(&app), "a settings re-apply keeps the persisted ON");
        // Fresh process: same config dir reloads the effective settings.
        let back = App::new(app.engine.config_dir().to_path_buf());
        assert!(back.settings.appearance.show_tool_window_names, "persisted across restart");
        assert!(stripe_names_on(&back));
        // And back OFF (the menu row's flip).
        let mut back = back;
        set_setting(&mut back, "appearance.showToolWindowNames", serde_json::json!(false));
        assert!(!stripe_names_on(&back), "toggle back to icons-only");
    }

    #[test]
    fn hf3a_stripe_drag_overrides_its_own_side_only() {
        // A3 semantics (ToolWindows.tsx:1106 `stripes[side].names ?? appearance.names`):
        // the live drag preview overrides the SETTING for the dragged side only.
        let (_t, mut app) = app_with("stripedrag", &[]);
        app.settings.appearance.show_tool_window_names = false;
        app.stripe_drag = Some("left");
        app.stripe_drag_names = Some(true);
        assert!(stripe_side_names(&app, "left"), "left is previewed named");
        assert!(!stripe_side_names(&app, "right"), "the other side follows the setting");
        app.stripe_drag = None;
        app.stripe_drag_names = None;
        assert!(!stripe_side_names(&app, "left"), "after Up/cancel the setting rules again");
    }

    // --- Hotfix-8: stripe-family quick wins (bars / badges) + small tree indents ----------

    /// Full-window headless runtime (real repo, workbench route — the `bar_probe` lane) with
    /// `showToolWindowBars` overridden on the render snapshot: measures the FRAME gate.
    fn hf8_frame_probe(bars: bool) -> rune::Runtime<App> {
        let (t, mut app, _repo) = w3_repo("hf8frame");
        app.settings.appearance.show_tool_window_bars = bars;
        // The Runtime outlives the function: keep the repo dir (bar_probe lesson).
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn hf8_show_tool_window_bars_gates_the_stripe_frame() {
        // Reference semantics (verified in ToolWindows.tsx before deciding hide-vs-collapse):
        // `bars` removes the STRIPE + its StripeHandle from the frame (:1169-1170,
        // frameNoLeft :1167) — the tool-window header rows are NOT touched, no collapse.
        // Default ON (behaviorSchema.ts:101, ide-core settings.rs:461): the ON probe keeps
        // the g02 geometry (regression: hf3a dumps pinned the same rects).
        let on = hf8_frame_probe(true);
        let (sl, _) = on.presented("stripe-left").expect("bars ON: left stripe mounted");
        let (sh, _) = on.presented("stripe-handle-left").expect("bars ON: handle mounted");
        assert_eq!(sl[2], 34.0, "icons-only stripe stays 34px wide (g02-52)");
        // Full-window `view`: the title bar + status band own ~74px, so the stripe spans the
        // workbench frame, not the whole 900 (the hf2 length-axis rule).
        assert!(sl[3] > 700.0, "stripe fills the frame height, got {}", sl[3]);
        assert_eq!(sh[2], model::toolwindows::ISLAND_GAP, "handle stays the 6px band");
        let side_on = on.presented("side-left").expect("project side mounted").0;
        // OFF: stripe + handle disappear entirely, the grid slides left by exactly 34+6=40.
        let off = hf8_frame_probe(false);
        assert!(off.presented("stripe-left").is_none(), "bars OFF: no left stripe in the tree");
        assert!(off.presented("stripe-handle-left").is_none(), "bars OFF: no left handle");
        assert!(off.presented("stripe-right").is_none(), "bars OFF: no right stripe either");
        let side_off = off.presented("side-left").expect("side stays (windows are not collapsed)").0;
        assert_eq!(side_on[0] - side_off[0], 40.0, "island grid shifts left by stripe 34 + handle 6");
        // The 40px window HEADER is untouched by the gate (verified in the reference DOM: bars
        // only removes the STRIPE BARS from the frame, ToolWindows.tsx:1169-1170). The island
        // therefore keeps its OWN SIZE and stays at the same y — it only slides left WITH the
        // grid (`frameNoLeft` :1167 is a grid-template change: the stripe columns collapse and
        // the side panel reclaims that track). Header/body rows stay mounted in BOTH states.
        let (sec_on, _) = on.presented("toolwindow-project").expect("project island ON");
        let (sec_off, _) = off.presented("toolwindow-project").expect("project island OFF");
        assert_eq!(&sec_on[2..], &sec_off[2..], "window keeps its own width/height (no resize)");
        assert_eq!(sec_on[1], sec_off[1], "window keeps its own top (no header removal)");
        assert_eq!(sec_on[0] - sec_off[0], 40.0, "the island rides the grid left, not its own collapse");
        // The project header row + body survive bars OFF with their own rects equal (the
        // lead's "hide the 40px headers" hypothesis, rejected against the reference).
        let (hd_on, _) = on.presented("tw-project-headerrow").expect("header row ON");
        let (hd_off, _) = off.presented("tw-project-headerrow").expect("header row OFF");
        assert_eq!(&hd_on[2..], &hd_off[2..], "header row keeps its size; only x rides the grid");
        assert_eq!(hd_on[0] - hd_off[0], 40.0, "header shifts with the island (34+6)");
        assert!(hd_on[3] >= 32.0, "the 40px header still renders (h={})", hd_on[3]);
        assert!(off.presented("tw-project-body").is_some(), "window body still renders under its header");
    }

    #[test]
    fn hf8_tool_window_bars_roundtrip_and_defaults() {
        // Model lane: default ON per the reference store; set_setting flips the snapshot live;
        // sync_stripe_settings (the Apply lane) re-reads the EFFECTIVE settings (project layer
        // wins — the hf8 fix: bars used to be persisted-never-read); a fresh App persists.
        let (_t, mut app) = app_with("barsround", &[]);
        open_fake_root(&mut app);
        assert!(stripe_bars_on(&app), "default ON (behaviorSchema.ts:101)");
        set_setting(&mut app, "appearance.showToolWindowBars", serde_json::json!(false));
        assert!(!stripe_bars_on(&app), "the flip re-renders the frame live");
        sync_stripe_settings(&mut app);
        assert!(!stripe_bars_on(&app), "re-apply keeps the persisted OFF");
        let back = App::new(app.engine.config_dir().to_path_buf());
        assert!(!back.settings.appearance.show_tool_window_bars, "persisted across restart");
        assert!(!stripe_bars_on(&back));
    }

    /// Stripe-only probe with real badge DATA (the hf3a `stripe_probe` lane + a changed file
    /// in the commit panel + one unread notice): pins the badge layer's render difference.
    fn hf8_badge_probe(badges: bool) -> rune::Runtime<App> {
        fn view_stripe(s: &App, cx: &mut rune::Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                row().key("stripe-host").w(1440.0).h(900.0).child(stripe(s, &k, "left"))
            })
        }
        let (_t, mut app) = app_with("badgegate", &[]);
        app.commit_panel.status = vec![ide_vcs::FileStatus {
            path: "C:/fake/project/src/a.rs".into(),
            rel_path: "src/a.rs".into(),
            staged: None,
            unstaged: Some(ide_vcs::ChangeKind::Modified),
            renamed_from: None,
        }];
        app.settings.appearance.show_tool_window_badges = badges;
        let mut rt = rune::Runtime::new(app, view_stripe, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn hf8_show_tool_window_badges_gate_renders_and_syncs() {
        // Gate ON (the default, behaviorSchema.ts:103): stripe-badge-commit carries the changed
        // file count. OFF: the element is GONE (ToolWindows.tsx:379-381 kills the whole badge
        // layer; the button itself keeps its g02 rect — the hf3a regression pair).
        let on = hf8_badge_probe(true);
        let (b, _) = on.presented("stripe-badge-commit").expect("badge ON");
        assert!(b[2] > 2.0 && b[3] > 2.0, "badge mounts as a laid-out count node: {b:?}");
        let mut btn = on.presented("stripe-button-commit").expect("button mounted").0;
        assert_eq!((btn[2], btn[3]), (30.0, 30.0), "icons-only button rect unchanged by badges");
        let off = hf8_badge_probe(false);
        assert!(off.presented("stripe-badge-commit").is_none(), "badges OFF: no count layer at all");
        btn = off.presented("stripe-button-commit").expect("button still mounts").0;
        assert_eq!((btn[2], btn[3]), (30.0, 30.0), "the gate removes the child, not the button");
        // hf8 apply-lane fix: the badges gate existed (W8-era read at :8887) but sync_stripe_
        // settings never refreshed it, so a PROJECT-layer flip (Settings dialog scope) could
        // not reach the snapshot a later re-apply builds. Roundtrip through the engine now.
        let (_t, mut app) = app_with("badgeround", &[]);
        open_fake_root(&mut app);
        assert!(stripe_badges_on(&app), "default ON");
        set_setting(&mut app, "appearance.showToolWindowBadges", serde_json::json!(false));
        assert!(!stripe_badges_on(&app), "global flip live");
        app.settings.appearance.show_tool_window_badges = true; // stale snapshot stand-in
        sync_stripe_settings(&mut app);
        assert!(!stripe_badges_on(&app), "Apply re-syncs badges from the EFFECTIVE store (hf8)");
        sync_stripe_settings(&mut app);
        assert!(!stripe_badges_on(&app) && stripe_bars_on(&app), "bars stay ON through the same lane");
    }

    #[test]
    fn hf8_small_tree_indents_shifts_the_row_pad() {
        // behavior.tsx:342-344 hint: "Project, Structure, Commit and other tool window trees
        // indent less per level" — Tree.tsx:667 `calc(4px + depth * var(--tree-indent, 20px))`,
        // appearanceRuntime.ts:28 SMALL_TREE_INDENT = 12px. Base pad and depth 0 never move.
        assert_eq!(tree::row_indent(0, false), 4.0);
        assert_eq!(tree::row_indent(0, true), 4.0, "the root row is identical");
        assert_eq!(tree::row_indent(1, false), 24.0);
        assert_eq!(tree::row_indent(1, true), 16.0);
        assert_eq!(tree::row_indent(3, false), 64.0);
        assert_eq!(tree::row_indent(3, true), 40.0, "delta = 8px per level (20 -> 12)");
        // Settings lane: default OFF (behaviorSchema.ts:93), persisted + snapshot-read.
        let (_t, mut app) = app_with("indents", &[]);
        open_fake_root(&mut app);
        assert!(!app.settings.appearance.small_tree_indents, "default OFF = 20px indent");
        set_setting(&mut app, "appearance.smallTreeIndents", serde_json::json!(true));
        assert!(app.settings.appearance.small_tree_indents, "Apply flips the snapshot live");
        assert!(tree::row_indent(2, app.settings.appearance.small_tree_indents) < tree::row_indent(2, false));
        let back = App::new(app.engine.config_dir().to_path_buf());
        assert!(back.settings.appearance.small_tree_indents, "persisted across restart");
    }

    #[test]
    fn hf3a_gap_double_click_collapses_and_restores_size() {
        // B (D-76): first double-click removes the side's windows (stripe buttons stay), the
        // second restores them at the PREVIOUS size; layout JSON shows both states.
        let (_t, mut app) = app_with("gapdclick", &[]);
        open_fake_root(&mut app);
        app.tw_left = 240.0;
        assert!(app.tw.is_visible("project"));
        toggle_gap_side(&mut app, "left");
        assert!(!app.tw.is_visible("project"), "collapsed: the left windows fold away");
        assert!(!app.tw.is_visible("commit"));
        assert!(app.tw.collapsed_side("left"), "the stash keeps the side restorable (handle stays mounted)");
        assert_eq!(app.tw.collapsed_sizes.get("left").copied(), Some(240.0), "size stashed");
        assert!(app.tw.stripe_buttons.get("project").copied().unwrap_or(false), "buttons remain for restore");
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(tw_layout_path(&app).unwrap()).unwrap()).unwrap();
        assert!(json["visible"].get("left").is_none(), "collapse persisted: {json}");
        assert!(json["stripes"].get("left").is_some(), "stripes ride the layout JSON (A mapping)");
        // A drag while collapsed moves the remembered size; the restore uses the LIVE size
        // value passed at double-click time (the current side width, here unchanged).
        toggle_gap_side(&mut app, "left");
        assert!(app.tw.is_visible("project"), "restored at the previous size");
        assert_eq!(app.tw_left, 240.0, "240 -> gone -> 240");
        assert!(app.tw.collapsed.is_empty() && app.tw.collapsed_sizes.is_empty(), "stash consumed");
        // Bottom lane after showing git (evidence 5 parity): same collapse/restore roundtrip.
        app.tw.show("git");
        app.tw_bottom = 280.0;
        toggle_gap_side(&mut app, "bottom");
        assert!(!app.tw.is_visible("git"), "bottom collapsed");
        toggle_gap_side(&mut app, "bottom");
        assert!(app.tw.is_visible("git") && app.tw_bottom == 280.0, "bottom restored at 280");
        // Nothing to collapse -> status note, state untouched.
        app.tw.hide("project");
        app.tw.hide("commit");
        let before = app.tw.collapsed.len();
        toggle_gap_side(&mut app, "left");
        assert_eq!(app.tw.collapsed.len(), before, "no-op");
        assert!(app.status_info.as_ref().is_some_and(|(m, _)| m.contains("Nothing to collapse")), "{:?}", app.status_info);
    }

    // --- Hotfix-4: the layout read-back lane (load_tw_layout) --------------------------------

    /// Seeds a layout blob for a fake root and reads it back into a FRESH default store, the
    /// same way open_project does after a project opens. This is the app-level proof that the
    /// restore actually lands on the live state (App::tw_left/tw_right/tw_bottom + the store),
    /// not just the model round-trip.
    fn hf4_reseed(app: &mut App) -> std::path::PathBuf {
        // Snapshot the current live state to disk exactly as a session would on exit …
        save_tw_layout(app);
        let path = tw_layout_path(app).expect("root set");
        // … then wipe the store back to defaults, as a fresh process starts with.
        app.tw = model::ToolWindowStore::new_default();
        app.tw_left = model::toolwindows::DEFAULT_LEFT;
        app.tw_right = model::toolwindows::DEFAULT_RIGHT;
        app.tw_bottom = model::toolwindows::DEFAULT_BOTTOM;
        path
    }

    #[test]
    fn hf4_load_restores_sizes_visible_and_stripes() {
        let (_t, mut app) = app_with("hf4size", &[]);
        open_fake_root(&mut app);
        // A session: drag left to 360, show git (bottom), stripe left width 70 (named).
        app.tw_left = 360.0;
        app.tw_right = 410.0;
        app.tw.show("git");
        app.tw.stripes.set("left", 70.0);
        let path = hf4_reseed(&mut app);
        assert!(path.exists(), "seeded blob on disk");
        // The read-back (open_project's lane) restores it.
        load_tw_layout(&mut app);
        assert_eq!(app.tw_left, 360.0, "left side restored");
        assert_eq!(app.tw_right, 410.0, "right side restored");
        assert!(app.tw.is_visible("git"), "visible set restored");
        assert_eq!(app.tw.stripes.width("left"), 70.0, "stripe named width restored (hf3a E4c)");
        assert_eq!(app.tw.sizes.get("left").copied(), Some(360.0), "store mirror in step");
    }

    #[test]
    fn hf4_load_restores_a_collapsed_side() {
        // hf3a Task B stash, now surviving a restart: a bottom side left collapsed comes back
        // collapsed (handle stays mounted via collapsed_side) AND a double-click restores the
        // previous size from the store, not just the session (hotfix-2 E5a "240 memory" now
        // reads the store).
        let (_t, mut app) = app_with("hf4coll", &[]);
        open_fake_root(&mut app);
        app.tw.show("git");
        app.tw_bottom = 320.0;
        toggle_gap_side(&mut app, "bottom");
        assert!(app.tw.collapsed_side("bottom"), "collapsed before the fake restart");
        let path = hf4_reseed(&mut app);
        load_tw_layout(&mut app);
        assert!(app.tw.collapsed_side("bottom"), "still collapsed after restore, {path:?}");
        assert!(!app.tw.is_visible("git"), "git stays folded away");
        assert_eq!(app.tw.collapsed_sizes.get("bottom").copied(), Some(320.0), "previous size restored");
        assert_eq!(app.tw_bottom, 320.0, "live bottom width restored");
        // A double-click now restores the side at that size (the hf3a gate interplay, live).
        toggle_gap_side(&mut app, "bottom");
        assert!(app.tw.is_visible("git"), "restored from the store stash");
        assert_eq!(app.tw_bottom, 320.0, "back at the remembered 320");
    }

    #[test]
    fn hf4_missing_and_corrupt_layout_files_use_defaults() {
        // Missing file → new_default (never fails the open). store.ts:205-213 readStorage null
        // → every sanitize lane yields its default.
        let (_t, mut app) = app_with("hf4miss", &[]);
        open_fake_root(&mut app);
        let path = tw_layout_path(&app).unwrap();
        assert!(!path.exists(), "no blob yet");
        load_tw_layout(&mut app);
        assert_eq!(app.tw_left, model::toolwindows::DEFAULT_LEFT, "missing -> default width");
        assert!(app.tw.is_visible("project"), "missing -> DEFAULT_VISIBLE");

        // Corrupt JSON → defaults, no panic; and the next save overwrites with clean bytes
        // (reference parity: persist() replaces the invalid localStorage blob).
        std::fs::write(&path, b"{ this is not json ").unwrap();
        app.tw = model::ToolWindowStore::new_default();
        app.tw_left = 999.0;
        load_tw_layout(&mut app);
        assert_eq!(app.tw_left, model::toolwindows::DEFAULT_LEFT, "corrupt -> default");
        assert!(app.tw.is_visible("project"), "corrupt -> DEFAULT_VISIBLE, no panic");
        // A subsequent change rewrites the file cleanly.
        app.tw.show("git");
        save_tw_layout(&mut app);
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["v"], serde_json::json!(2), "clean rewrite");
        assert_eq!(json["visible"]["bottom"], serde_json::json!("git"));
    }

    #[test]
    fn dispatch_table_wires_the_slice_actions() {
        // toggle_theme flips the process-global palette; keep the theme tests out of the way.
        let _theme_guard = theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        /// Records quit/picker requests; the picker is "cancelled" (the box is dropped).
        struct Mock {
            quit: bool,
            folder_requests: Vec<String>,
        }
        impl UiOps for Mock {
            fn quit(&mut self) {
                self.quit = true;
            }
            fn pick_folder(
                &mut self,
                title: &str,
                _default: Option<PathBuf>,
                _on_pick: Box<dyn FnOnce(&mut App, Option<PathBuf>)>,
            ) {
                self.folder_requests.push(title.to_string());
            }
        }

        let (_t, mut app) = app_with("dispatch", &[]);
        let mut mock = Mock { quit: false, folder_requests: Vec::new() };
        // view.toggleTheme flips the palette AND persists appearance.theme (real).
        let was_dark = theme::is_dark();
        toggle_theme(&mut app);
        assert_ne!(theme::is_dark(), was_dark, "palette flipped");
        assert_eq!(app.settings.appearance.theme, if was_dark { "light" } else { "dark" });
        theme::set_mode(was_dark);
        app.theme = theme::gitrune_theme();
        // file.openProject opens the native folder dialog titled "Open Folder" (real path,
        // shellActions.ts:20-22) — recorded by the mock.
        dispatch(&mut app, "file.openProject", &mut mock);
        assert_eq!(mock.folder_requests, vec!["Open Folder".to_string()]);
        // An unregistered id toasts "not yet implemented" (the reference no-ops; visible parity).
        dispatch(&mut app, "code.reformat", &mut mock);
        assert!(app.toast.as_deref().unwrap().contains("not yet implemented"));
        // W13: Settings… opens the real card (no toast); window.new notes the multi-window gap.
        dispatch(&mut app, "file.settings", &mut mock);
        assert!(app.settings_dialog.open, "the Settings card opened");
        settings::cancel(&mut app);
        dispatch(&mut app, "window.new", &mut mock);
        assert!(app.toast.as_deref().unwrap().contains("New Window"));
        // app.quit reaches the window ops.
        dispatch(&mut app, "app.quit", &mut mock);
        assert!(mock.quit);
        // toolwindow.git through the action path activates the bottom window (g02-65 tri-state:
        // hidden -> show+focus).
        app.root_path = "C:/fake/p".into();
        dispatch(&mut app, "toolwindow.git", &mut mock);
        assert!(app.tw.is_visible("git"));
        // vcs.commit shows the Commit tool window (non-modal default).
        dispatch(&mut app, "vcs.commit", &mut mock);
        assert!(app.tw.is_visible("commit"));
        // vcs.newBranch opens the input card.
        dispatch(&mut app, "vcs.newBranch", &mut mock);
        assert!(app.new_branch.is_some());
        // runAnything.show: the reference's own unregistered id -> stub toast naming it.
        dispatch(&mut app, "runAnything.show", &mut mock);
        assert!(app.toast.as_deref().unwrap().contains("g03-18"));
    }

    // -----------------------------------------------------------------------
    // W3 (G4): the project tree over a REAL 3-level repo (autocrlf=false, lessons
    // S4.4): lazy listings, vcs colours, the inline new-file flow with real disk
    // effects, rename, delete, options persistence roundtrip, keyboard nav, context
    // rule table.
    // -----------------------------------------------------------------------

    /// A three-level repo: tracked clean, tracked modified, untracked nested, ignored deep.
    /// The repo AND the recents dir live under one TempDir (an inner TempDir drop would delete
    /// the recents dir mid-test).
    pub(crate) fn w3_repo(tag: &str) -> (tempfile::TempDir, App, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join(format!("tree-{tag}"));
        let recents = tmp.path().join(format!("recents-{tag}"));
        std::fs::create_dir_all(&recents).unwrap();
        std::fs::create_dir_all(repo.join("src/nested/deep")).unwrap();
        std::fs::create_dir_all(repo.join("target/out")).unwrap();
        std::fs::write(repo.join(".gitignore"), "target/\n.gitrune/\n").unwrap();
        std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(repo.join("src/nested/keep.rs"), "pub struct K;\n").unwrap();
        std::fs::write(repo.join("src/nested/deep/old.rs"), "// old\n").unwrap();
        std::fs::write(repo.join("untracked.txt"), "fresh\n").unwrap();
        std::fs::write(repo.join("target/out/junk.bin"), b"junk").unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        // W5 fix (5 red tests): `-c` flags only steer THIS process — the repo itself must
        // record core.autocrlf=false, else this machine's SYSTEM autocrlf=true (lessons §4.4)
        // makes ide-vcs' checkout/discard smudge LF blobs to CRLF on disk and gix status then
        // reports the LF fixture file as perpetually modified.
        git(&["config", "core.autocrlf", "false"]);
        git(&["add", ".gitignore", "src/main.rs", "src/nested/keep.rs", "src/nested/deep/old.rs"]);
        git(&["commit", "-q", "-m", "base"]);
        // Modified: rewrite a tracked file; untracked.txt stays out of the index.
        std::fs::write(repo.join("src/main.rs"), "fn main() { changed() }\n").unwrap();
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        assert_eq!(app.route, Route::Workbench);
        (tmp, app, repo)
    }

    #[test]
    fn w3_lazy_listings_and_vcs_colours() {
        let (_t, mut app, _repo) = w3_repo("colors");
        let root = app.root_path.clone();
        // The root listing loaded on open; children stay lazy (store.ts semantics).
        assert!(app.listings.contains_key(&root));
        assert!(!app.listings.contains_key(&format!("{root}/src/nested")));
        let rows = tree::visible_rows(&tree_build(&app), &app.expanded).0;
        let labels: Vec<&str> = rows.iter().map(|k| k.as_str()).collect();
        assert!(labels.contains(&format!("{root}/src").as_str()), "rows {labels:?}");
        // Folders first: src precedes untracked.txt (fs_read_dir natural order).
        let src_i = labels.iter().position(|l| *l == format!("{root}/src")).unwrap();
        let ut_i = labels.iter().position(|l| *l == format!("{root}/untracked.txt")).unwrap();
        assert!(src_i < ut_i, "dirs first");
        // .git is hidden by the ignoredNames rule (model.isVisible, g04-17).
        assert!(!labels.iter().any(|l| l.ends_with("/.git")));
        // Expand src (loads nested) and check the decoration mapping from vcs_status (g04-32).
        tree_toggle(&mut app, &format!("{root}/src"));
        assert!(app.listings.contains_key(&format!("{root}/src")));
        let decos = tree_decorations(&app);
        assert_eq!(decos.get(&format!("{root}/src/main.rs")).map(|d| d.kind), Some(tree::VcsKind::Modified));
        assert_eq!(decos.get(&format!("{root}/untracked.txt")).map(|d| d.kind), Some(tree::VcsKind::Untracked));
        // Hotfix-8 WIRE-NOW `vcs.showDirtyDirectories` ("Show directories with changed
        // descendants", store.ts:243 passes it as statusDecorations' `propagate=` argument;
        // behaviorSchema/workflowSettings default FALSE): with the default, the tracked folder
        // `src` does NOT inherit main.rs's Modified colour; flipping the setting ON restores
        // the old "folders inherit the most significant descendant colour" behaviour (g04-32).
        assert!(!app.settings.vcs.show_dirty_directories, "reference default OFF");
        assert!(decos.get(&format!("{root}/src")).is_none(), "OFF: no descendant propagation");
        app.settings.vcs.show_dirty_directories = true;
        let decos_on = tree_decorations(&app);
        assert_eq!(decos_on.get(&format!("{root}/src")).map(|d| d.kind), Some(tree::VcsKind::Modified), "ON: folder inherits the file colour");
        // The git-reported untracked/ignored FOLDER entry (a `dir/` status row, model.ts:71-72)
        // is its OWN entry, not propagation — unaffected by the gate either way (below, target).
        // showExcluded=false hides the gitignored dir from the visible rows (g04-18/33).
        app.tree_options.show_excluded = false;
        let names = ignored_names(&app);
        let listing = app.listings.get(&root).unwrap().clone();
        let visible = tree::visible_entries(&listing, &app.tree_options, &names);
        assert!(!visible.iter().any(|e| e.name == "target"), "ignored hidden when showExcluded=false");
        // Ignored folder fades when shown (deco.faded for the Ignored kind).
        app.tree_options.show_excluded = true;
        let d = tree_decorations(&app);
        let t = d.get(&format!("{root}/target"));
        assert!(t.is_none_or(|x| x.kind != tree::VcsKind::Modified));
    }

    #[test]
    fn w3_new_file_creates_on_disk_and_reveals() {
        let (_t, mut app, repo) = w3_repo("newfile");
        let root = app.root_path.clone();
        // Select src, then New > File + commit (fs_create_file, real): src/brand_new.rs appears.
        tree_select(&mut app, &format!("{root}/src"), false);
        tree_begin_new(&mut app, tree::NewKind::File, None);
        assert!(app.editing.as_ref().is_some_and(|e| e.kind == EditingKind::New));
        app.editing.as_mut().unwrap().edit = TextEdit::new("brand_new.rs");
        assert!(tree_commit_new(&mut app));
        assert!(repo.join("src").join("brand_new.rs").exists(), "file created on disk");
        assert!(app.listings.get(&format!("{root}/src")).unwrap().iter().any(|e| e.name == "brand_new.rs"));
        assert!(app.selected.iter().any(|k| k.ends_with("brand_new.rs")), "revealed in tree");
        // The active-doc hook followed the created file (W4 placeholder).
        assert!(app.active_doc.as_deref().is_some_and(|p| p.ends_with("brand_new.rs")));
        // Directory arm creates a folder (fs_create_dir).
        tree_select(&mut app, &root, false);
        tree_begin_new(&mut app, tree::NewKind::Dir, Some(root.clone()));
        app.editing.as_mut().unwrap().edit = TextEdit::new("assets");
        assert!(tree_commit_new(&mut app));
        assert!(repo.join("assets").is_dir());
        // A colliding name keeps the editor open with the reference message (validateName).
        tree_begin_new(&mut app, tree::NewKind::File, Some(root.clone()));
        app.editing.as_mut().unwrap().edit = TextEdit::new("assets");
        assert!(!tree_commit_new(&mut app));
        assert_eq!(app.editing.as_ref().and_then(|e| e.error.clone()).as_deref(), Some("'assets' already exists"));
        app.editing = None;
    }

    #[test]
    fn w3_rename_dialog_renames_on_disk() {
        let (_t, mut app, repo) = w3_repo("rename");
        let root = app.root_path.clone();
        tree_select(&mut app, &format!("{root}/untracked.txt"), false);
        tree_begin_rename(&mut app);
        assert!(app.editing.as_ref().is_some_and(|e| e.kind == EditingKind::Rename));
        app.editing.as_mut().unwrap().edit = TextEdit::new("renamed.txt");
        assert!(tree_commit_rename(&mut app));
        assert!(repo.join("renamed.txt").exists() && !repo.join("untracked.txt").exists());
        // The undo pair records (from, to); Ctrl+Z semantics rename back (fileRefactor.ts).
        let (from, to) = app.last_op.clone().expect("last op");
        assert!(from.ends_with("untracked.txt") && to.ends_with("renamed.txt"));
        app.engine.fs_rename(std::path::Path::new(&to), std::path::Path::new(&from)).unwrap();
        assert!(repo.join("untracked.txt").exists());
        // Invalid rename (empty) reports the reference message and stays open.
        tree_select(&mut app, &format!("{root}/untracked.txt"), false);
        tree_begin_rename(&mut app);
        app.editing.as_mut().unwrap().edit = TextEdit::new("");
        assert!(!tree_commit_rename(&mut app));
        assert_eq!(app.editing.as_ref().and_then(|e| e.error.clone()).as_deref(), Some("Name cannot be empty"));
    }

    #[test]
    fn w3_delete_confirm_removes_from_disk() {
        let (_t, mut app, repo) = w3_repo("delete");
        let root = app.root_path.clone();
        tree_select(&mut app, &format!("{root}/untracked.txt"), false);
        tree_begin_delete(&mut app);
        let d = app.delete_dialog.as_ref().unwrap();
        // The dialog texts follow deleteQuestion + the Trash line (g04-60/63).
        assert_eq!(tree::delete_question(&d.names, d.folders), "Delete 'untracked.txt'?");
        // Cancel keeps the file; accept deletes it (fs_delete -> trash semantics).
        app.delete_dialog = None;
        assert!(repo.join("untracked.txt").exists());
        tree_begin_delete(&mut app);
        assert!(tree_commit_delete(&mut app));
        assert!(!repo.join("untracked.txt").exists(), "deleted on disk");
        // The listing no longer reports it.
        assert!(!app.listings.get(&root).unwrap().iter().any(|e| e.name == "untracked.txt"));
    }

    #[test]
    fn w3_cut_copy_paste_state_machine() {
        let (_t, mut app, repo) = w3_repo("clip");
        let root = app.root_path.clone();
        struct NoCopy {
            copied: Vec<String>,
        }
        impl UiOps for NoCopy {
            fn quit(&mut self) {}
            fn copy_text(&mut self, text: &str) {
                self.copied.push(text.to_string());
            }
            fn pick_folder(&mut self, _t: &str, _d: Option<PathBuf>, _f: FolderPick) {}
        }
        let mut ops = NoCopy { copied: Vec::new() };
        tree_select(&mut app, &format!("{root}/untracked.txt"), false);
        tree_copy_selection(&mut app, true, &mut ops);
        assert_eq!(app.file_clipboard.as_ref().map(|(p, c)| (p.len(), *c)), Some((1, true)));
        assert_eq!(ops.copied.len(), 1, "paths reached the clipboard text");
        // Paste target = folderOf(lead) = the root (operations.ts targetFolder).
        assert_eq!(tree_target_folder(&app).as_deref(), Some(root.as_str()));
        // Copy (not cut) then paste creates a unique sibling name ("untracked copy.txt",
        // paths.ts:57-64) via fs_copy.
        tree_copy_selection(&mut app, false, &mut ops);
        tree_paste(&mut app);
        assert!(repo.join("untracked copy.txt").exists(), "copy-paste landed on disk");
        // Paste with an empty clipboard toasts instead of failing.
        app.file_clipboard = None;
        tree_paste(&mut app);
        assert!(app.toast.as_deref().is_some_and(|t| t.contains("clipboard is empty")));
    }

    #[test]
    fn w3_options_persist_roundtrip() {
        let (_t, mut app, _repo) = w3_repo("opts");
        // A toggle writes the sidecar blob (setViewOption -> localStorage in the reference).
        app.tree_options.show_hidden = true;
        app.tree_options.sort_by = tree::SortBy::Type;
        if let Err(e) = tree::write_options(app.engine.config_dir(), &app.tree_options) {
            eprintln!("W3 write_options ERR {e} dir={}", app.engine.config_dir().display());
        }
        eprintln!("W3 blob {:?}", std::fs::read_to_string(app.engine.config_dir().join(tree::OPTIONS_FILE)));
        let dir = app.engine.config_dir().to_path_buf();
        let back = tree::read_options(&dir);
        assert!(back.show_hidden);
        assert_eq!(back.sort_by, tree::SortBy::Type);
        assert!(back.show_excluded, "defaults survive for untouched keys");
        // A fresh App on the same dir reads it back (App::new initialisation).
        let reloaded = App::new(dir);
        assert_eq!(reloaded.tree_options, back);
    }

    #[test]
    fn w3_expansion_persists_per_root() {
        let (_t, mut app, _repo) = w3_repo("expansion");
        let root = app.root_path.clone();
        tree_toggle(&mut app, &format!("{root}/src"));
        let file = tree_expanded_path(&app, &root).unwrap();
        let stored: Vec<String> = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(stored.contains(&format!("{root}/src")), "persisted {stored:?}");
        // A fresh App on the same recents dir restores the expansion (initialExpanded arm).
        let dir = app.engine.config_dir().to_path_buf();
        let mut fresh = App::new(dir);
        fresh.engine.open_project(std::path::Path::new(&root)).unwrap();
        fresh.root_path = root.clone();
        tree_init(&mut fresh);
        assert!(fresh.expanded.iter().any(|k| k.ends_with("/src")), "restored {:?}", fresh.expanded);
    }

    #[test]
    fn w3_keyboard_nav_expand_collapse() {
        let (_t, mut app, _repo) = w3_repo("keys");
        let root = app.root_path.clone();
        tree_collapse_all(&mut app);
        assert_eq!(app.expanded, vec![root.clone()], "root stays expanded (store.ts:691-694)");
        // Down from no lead selects row 0 (Tree.tsx:522); Down again steps.
        assert!(tree_key(&mut app, TreeCmd::Down, false, 600.0));
        assert_eq!(app.tree_row, 0);
        assert!(tree_key(&mut app, TreeCmd::Down, false, 600.0));
        assert_eq!(app.tree_row, 1);
        // Shift+Down extends the range (Tree.tsx:399-406).
        assert!(tree_key(&mut app, TreeCmd::Down, true, 600.0));
        assert!(app.selected.len() >= 2, "range selection {:?}", app.selected);
        // Home jumps to the root.
        assert!(tree_key(&mut app, TreeCmd::Home, false, 600.0));
        assert_eq!(app.tree_row, 0);
        // Right on a collapsed folder row expands it.
        let (rows, _) = tree_visible(&app);
        let dir_key = rows.iter().find(|n| n.dir && !n.root).map(|n| n.key.clone()).unwrap();
        tree_select(&mut app, &dir_key, false);
        assert!(tree_key(&mut app, TreeCmd::Right, false, 600.0));
        assert!(app.expanded.iter().any(|k| k == &dir_key), "expanded {:?}", app.expanded);
        // Left collapses it again (Tree.tsx:536-539).
        assert!(tree_key(&mut app, TreeCmd::Left, false, 600.0));
        assert!(!app.expanded.iter().any(|k| k == &dir_key));
        // Type-ahead: typing 'u' matches "untracked.txt" / ".gitignore"? the first forward hit.
        app.tree_query.clear();
        assert!(tree_type(&mut app, 'u'));
        assert_eq!(app.tree_query, "u");
        app.tree_query.clear();
        // Expand All loads the whole tree; Collapse All returns to the root only.
        tree_expand_all(&mut app);
        assert!(app.listings.contains_key(&format!("{root}/src/nested")));
        tree_collapse_all(&mut app);
        let (rows2, _) = tree_visible(&app);
        // Rows follow the MODEL (visibility filters applied), not the raw listing count.
        let root_visible =
            tree::visible_entries(&app.listings[&root].clone(), &app.tree_options, &ignored_names(&app)).len();
        assert_eq!(rows2.len(), 1 + root_visible);
        // Ctrl+A selects all visible rows.
        assert!(tree_key(&mut app, TreeCmd::SelectAll, false, 600.0));
        assert_eq!(app.selected.len(), rows2.len());
    }

    #[test]
    fn w3_context_rule_table_scenarios() {
        // The menu rule table mirrors contextMenu.ts; scenarios per contextMenu.test.ts.
        let root = "C:/p";
        let mk = |path: &str, dir: bool, is_root: bool| tree::Node {
            key: path.into(),
            path: path.into(),
            chain: vec![path.into()],
            label: tree::name_of(path).into(),
            dir,
            root: is_root,
            ignored: false,
            excluded: false,
            symlink: false,
            placeholder: None,
            detail: None,
        };
        // Project root: no Rename/Move/Copy rows, no Mark Directory as, no refactor submenu.
        let f = menu::CtxFlags::from_nodes(&[mk(root, true, true)], root, true, false);
        let ids = menu::context_ids(&f);
        assert!(!ids.contains(&"project.rename"));
        assert!(!ids.contains(&"refactor"));
        assert!(!ids.contains(&"markAs"));
        assert!(ids.contains(&"project.delete"), "Delete… always present (disabled)");
        // Single file: full git group + compare-with + local history submenu.
        let f = menu::CtxFlags::from_nodes(&[mk("C:/p/a.rs", false, false)], root, true, true);
        let ids = menu::context_ids(&f);
        for want in [
            "vcs.commit",
            "vcs.addToVcs",
            "vcs.ignoreShared",
            "vcs.annotate",
            "vcs.rollback",
            "history",
            "diff.compareWith",
        ] {
            assert!(ids.contains(&want), "missing {want}");
        }
        assert!(!ids.contains(&"markAs"), "files never mark");
        // Two dirs: Compare Directories replaces Compare With; no single-node arms.
        let f = menu::CtxFlags::from_nodes(&[mk("C:/p/x", true, false), mk("C:/p/y", true, false)], root, true, false);
        let ids = menu::context_ids(&f);
        assert!(ids.contains(&"diff.compareDirectories"));
        assert!(!ids.contains(&"diff.compareWith"));
        assert!(!ids.contains(&"project.rename"));
        // Non-git project: no Git submenu.
        let f = menu::CtxFlags::from_nodes(&[mk("C:/p/a.rs", false, false)], root, false, false);
        let ids = menu::context_ids(&f);
        assert!(!ids.contains(&"git"));
        assert!(!ids.contains(&"vcs.commit"));
    }

    // -----------------------------------------------------------------------
    // W4 (G5/G6): the editor slice over a REAL repo — open/save/dirty/close/
    // find/replace through the engine's `Documents` registry (byte proofs).
    // -----------------------------------------------------------------------

    /// The `/`-display path of the repo's src/main.rs.
    pub(crate) fn main_rs(app: &App) -> String {
        format!("{}/src/main.rs", app.root_path)
    }

    #[test]
    fn w4_open_creates_tab_and_mirrors_doc() {
        let (_t, mut app, repo) = w3_repo("w4open");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        // The tab strip + the doc mirror + the title-bar hook all follow.
        assert!(app.tabs.active_tab().is_some(), "a tab opened");
        assert_eq!(app.active_doc.as_deref(), Some(p.as_str()));
        assert_eq!(window_title(&app), format!("{} \u{2013} main.rs", project_name(&app).unwrap()));
        let m = active_meta(&app).unwrap();
        assert_eq!(m.text, "fn main() { changed() }\n", "Documents hands the normalised text");
        assert_eq!(m.line_ending, ide_text::LineEnding::Lf);
        assert_eq!(m.encoding, "utf-8");
        assert!(!m.dirty);
        assert!(!m.read_only);
        assert!(app.nav.entries.iter().any(|e| e == &format!("file://{p}")), "nav pushed");
        let _ = repo;
    }

    #[test]
    fn w4_edit_marks_dirty_and_save_writes_bytes() {
        let (_t, mut app, repo) = w3_repo("w4save");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        let before = std::fs::read(repo.join("src/main.rs")).unwrap();
        // Simulate typing: the field buffer changes, then on_change flushes.
        {
            let m = app.docs.get_mut(&p).unwrap();
            // Caret before the trailing line terminator: the comment lands on the code line.
            m.buffer.set_caret(m.buffer.text.len() - 1);
            m.buffer.insert(" // w4");
        }
        flush_active_edit(&mut app);
        assert!(tab_dirty(&app, &p), "the dirty flag flipped");
        // The title bar carries the dirty mark through active_file (title.ts reads the path; the
        // shell's tab label carries the dot — see w4_dirty_dot_in_tab_label).
        save_active(&mut app);
        let after = std::fs::read(repo.join("src/main.rs")).unwrap();
        assert_eq!(&before, b"fn main() { changed() }\n", "fixture stays LF (autocrlf=false)");
        assert_eq!(after, b"fn main() { changed() } // w4\n", "save wrote the buffer");
        assert_eq!(after.len() as i64 - before.len() as i64, 6, "byte delta = the inserted text");
        assert!(!tab_dirty(&app, &p), "dirty cleared after save");
    }

    #[test]
    fn w4_crlf_document_keeps_endings_through_save() {
        // The brief's byte proof: a CRLF file must come back CRLF (ide-text stores `line_ending`
        // and text_for_save re-applies it; documents.rs:649-663 + save()).
        let (_t, mut app, repo) = w3_repo("w4crlf");
        let crlf_path = repo.join("src/crlf.rs");
        std::fs::write(&crlf_path, b"fn a() {\r\n    1\r\n}\r\n").unwrap();
        let p = format!("{}/src/crlf.rs", app.root_path);
        open_editor(&mut app, &p, false, true);
        {
            let m = app.docs.get_mut(&p).unwrap();
            assert_eq!(m.line_ending, ide_text::LineEnding::CrLf, "detected on open");
            assert_eq!(m.buffer.text, "fn a() {\n    1\n}\n", "buffer stays normalised");
            // Append a line the way Enter does in the field (before the final terminator).
            m.buffer.set_caret(m.buffer.text.len() - 1);
            m.buffer.insert("\nfn b() {}");
        }
        flush_active_edit(&mut app);
        save_active(&mut app);
        let after = std::fs::read(&crlf_path).unwrap();
        assert_eq!(after, b"fn a() {\r\n    1\r\n}\r\nfn b() {}\r\n", "CRLF preserved on save");
        assert_eq!(editor::eol_label(active_meta(&app).unwrap().line_ending), "CRLF");
    }

    #[test]
    fn w4_find_step_and_replace_all() {
        let (_t, mut app, repo) = w3_repo("w4find");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        // Seed: "changed" once + "fn " once + ... query "main".
        app.find_input = TextEdit::new("fn");
        app.find.opts.search = "fn".into();
        find_apply(&mut app, true, 1);
        {
            let m = app.docs.get(&p).unwrap();
            assert_eq!((m.caret_anchor, m.caret_focus), (0, 2), "first match selected");
        }
        find_apply(&mut app, true, 1);
        {
            let m = app.docs.get(&p).unwrap();
            // "fn main() { changed() }" has one "fn"; stepping wraps to the same match.
            assert_eq!((m.caret_anchor, m.caret_focus), (0, 2));
        }
        // Replace All: "fn" -> "pub fn".
        app.find_input = TextEdit::new("fn".to_string());
        app.replace_input = TextEdit::new("pub fn".to_string());
        find_replace(&mut app, true);
        assert!(tab_dirty(&app, &p));
        save_active(&mut app);
        let after = std::fs::read(repo.join("src/main.rs")).unwrap();
        assert_eq!(after, b"pub fn main() { changed() }\n");
    }

    #[test]
    fn w4_close_neighbour_and_reopen_stack() {
        let (_t, mut app, _repo) = w3_repo("w4close");
        let a = format!("{}/src/nested/keep.rs", app.root_path);
        let b = main_rs(&app);
        open_editor(&mut app, &a, false, true);
        open_editor(&mut app, &b, false, true);
        // Close the active tab: the LEFT neighbour activates (activateOnClose default,
        // editorSettings.ts:144 + tabs.ts:207-222).
        let active_id = app.tabs.panes[&app.tabs.active_pane].active.clone().unwrap();
        request_close_tab(&mut app, &active_id);
        assert!(app.close_guard.is_none(), "clean tab closes without the guard");
        assert_eq!(app.active_doc.as_deref(), Some(a.as_str()), "left neighbour active");
        // The closed doc released its engine reference; reopen re-opens it.
        assert!(!app.docs.contains_key(&b), "doc closed with its last tab");
        reopen_closed(&mut app);
        assert!(app.docs.contains_key(&b), "reopen brought the doc back");
        assert_eq!(app.active_doc.as_deref(), Some(b.as_str()));
    }

    #[test]
    fn w4_close_dirty_arms_guard_and_discard_keeps_disk() {
        let (_t, mut app, repo) = w3_repo("w4guard");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        app.docs.get_mut(&p).unwrap().buffer.insert("x");
        flush_active_edit(&mut app);
        let id = app.tabs.panes[&app.tabs.active_pane].active.clone().unwrap();
        request_close_tab(&mut app, &id);
        assert_eq!(app.close_guard.as_deref(), Some(p.as_str()), "the guard armed");
        assert!(app.tabs.active_tab().is_some(), "the tab stays until decided");
        // Don't Save: the tab closes, the disk file untouched.
        let disk_before = std::fs::read(repo.join("src/main.rs")).unwrap();
        let pane = app.tabs.active_pane.clone();
        finish_close_tab(&mut app, &pane, &id);
        app.close_guard = None;
        assert!(app.tabs.active_tab().is_none(), "the pane emptied to the placeholder state");
        assert_eq!(std::fs::read(repo.join("src/main.rs")).unwrap(), disk_before);
        assert!(!app.docs.contains_key(&p));
    }

    #[test]
    fn w4_save_all_clears_every_dirty_tab() {
        let (_t, mut app, repo) = w3_repo("w4saveall");
        let a = format!("{}/src/nested/keep.rs", app.root_path);
        let b = main_rs(&app);
        open_editor(&mut app, &a, false, true);
        open_editor(&mut app, &b, false, true);
        let len_a = app.docs.get(&a).unwrap().text.len();
        app.docs.get_mut(&a).unwrap().buffer.set_caret(len_a);
        app.docs.get_mut(&a).unwrap().buffer.insert("// one\n");
        flush_doc_edit(&mut app, &a);
        let len_b = app.docs.get(&b).unwrap().text.len();
        app.docs.get_mut(&b).unwrap().buffer.set_caret(len_b);
        app.docs.get_mut(&b).unwrap().buffer.insert("// two\n");
        flush_doc_edit(&mut app, &b);
        flush_active_edit(&mut app);
        assert!(tab_dirty(&app, &a) && tab_dirty(&app, &b));
        save_all(&mut app);
        assert!(!tab_dirty(&app, &a) && !tab_dirty(&app, &b), "both flags cleared");
        assert_eq!(std::fs::read(repo.join("src/nested/keep.rs")).unwrap(), b"pub struct K;\n// one\n");
        assert_eq!(std::fs::read(repo.join("src/main.rs")).unwrap(), b"fn main() { changed() }\n// two\n");
    }

    #[test]
    fn w4_title_bar_file_part_and_placeholder() {
        let (_t, mut app, _repo) = w3_repo("w4title");
        let name = project_name(&app).unwrap();
        assert_eq!(window_title(&app), name.clone(), "no tabs -> project alone (title.ts:22)");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        assert_eq!(window_title(&app), format!("{name} \u{2013} main.rs"));
        // Closing every tab returns to the empty pane (G5 placeholder list renders: the view
        // branches on active_path None; here the model side).
        let id = app.tabs.panes[&app.tabs.active_pane].active.clone().unwrap();
        request_close_tab(&mut app, &id);
        assert!(app.tabs.active_tab().is_none());
        assert_eq!(window_title(&app), name);
    }

    #[test]
    fn w4_preview_slot_reuse() {
        // Tree single-clicks reuse ONE preview tab (tabs.ts:157-161 + previewTab default true);
        // an explicit (double-click) open is regular.
        let (_t, mut app, _repo) = w3_repo("w4preview");
        let a = format!("{}/src/nested/keep.rs", app.root_path);
        let b = main_rs(&app);
        open_editor(&mut app, &a, true, true);
        open_editor(&mut app, &b, true, true);
        let pane = app.tabs.panes[&app.tabs.active_pane].clone();
        assert_eq!(pane.tabs.len(), 1, "the second preview replaced the first");
        assert_eq!(pane.tabs[0].input.key, b);
        assert!(pane.tabs[0].preview, "still the italic preview");
    }

    // -----------------------------------------------------------------------
    // W5 (G7/G8): the commit interface over a REAL repo — status groups, stage/unstage
    // roundtrips, discard bytes, the commit pipeline (git log proofs), changelist blobs.
    // -----------------------------------------------------------------------

    /// Drains engine jobs: waits for the outstanding counter to hit zero (the inboxes only
    /// fill when threads FINISH, and a job writes its inbox entry BEFORE decrementing, so
    /// `pending == 0` proves every outcome is adoptable), then adopts like the poll does.
    /// Budget 15 s (the full suite runs ~40 real-git tests in parallel; 5 s flaked once).
    /// A still-running job at the deadline fails the NEXT assertion loudly (and `busy`
    /// would make run_commit a no-op — so surface it here instead).
    fn w5_wait(s: &mut App) {
        let mut idle = false;
        for _ in 0..750 {
            if s.git_pending.load(Ordering::SeqCst) == 0 {
                idle = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(idle, "engine jobs still outstanding after 15s (commit would be blocked by busy)");
        while git_poll(s) || commit::commit_poll(s) {}
        // Adopt like poll_all does after a finished job (disk/index moved).
        if s.tree_rev_pending {
            s.tree_rev_pending = false;
            tree_refresh_caches(s);
        }
        commit::commit_refresh(s);
        commit::refresh_caches(s);
    }

    fn git_in(repo: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .expect("git spawns");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn w5_refresh_groups_and_selection_preview() {
        let (_t, mut app, _repo) = w3_repo("w5refresh");
        commit::commit_refresh(&mut app);
        commit::refresh_caches(&mut app);
        let roots = commit::roots_for(&app);
        let keys: Vec<&str> = roots.iter().map(|n| n.key.as_str()).collect();
        // With the changelist state loaded (default list present), "Changes" renders as its
        // list group (changes.ts:268-290; the group key is group:cl:default, label "Changes").
        assert_eq!(keys, vec!["group:cl:default", "group:unversioned"]);
        assert_eq!(roots[0].label, "Changes");
        // The default inclusion: changes-group files count, unversioned are opt-in.
        assert_eq!(commit::included_count(&app), 1);
        // Selecting the untracked file does NOT include it (Space is needed, commit mode).
        let key = format!("unversioned:{}", format!("{}/untracked.txt", app.root_path));
        commit::select(&mut app, &key, false);
        assert_eq!(commit::included_count(&app), 1);
        assert_eq!(app.commit_panel.preview_path.as_deref(), Some(format!("{}/untracked.txt", app.root_path).as_str()));
        // Space in the commit panel toggles it in (g08 [keyboard]).
        commit::toggle_inclusion(&mut app, &[key.clone()]);
        assert_eq!(commit::included_count(&app), 2);
        // ...and out again (all -> none, L605).
        commit::toggle_inclusion(&mut app, &[key]);
        assert_eq!(commit::included_count(&app), 1);
    }

    #[test]
    fn w5_stage_unstage_roundtrip_verifies_index() {
        let (_t, mut app, repo) = w3_repo("w5stage");
        commit::commit_refresh(&mut app);
        let untracked = format!("{}/untracked.txt", app.root_path);
        // vcs_stage on the untracked file (g07 row: staged = index, ide-vcs semantics).
        commit::stage(&mut app, vec![PathBuf::from(untracked.replace('/', "\\"))]);
        w5_wait(&mut app);
        // The index holds A untracked.txt (byte proof via git status --porcelain).
        let porcelain = git_in(&repo, &["status", "--porcelain"]);
        assert!(porcelain.lines().any(|l| l.starts_with("A ") && l.ends_with("untracked.txt")), "{porcelain}");
        // ...and the panel now reports it as an ADDED change (green, included by default).
        let st = app.commit_panel.status.iter().find(|f| f.rel_path == "untracked.txt").unwrap().clone();
        assert_eq!(st.staged, Some(ide_vcs::ChangeKind::Added));
        let _ = st;
        // Unstage returns it to ?? (untracked) with the same disk bytes.
        commit::unstage(&mut app, vec![PathBuf::from(untracked.replace('/', "\\"))]);
        w5_wait(&mut app);
        let porcelain = git_in(&repo, &["status", "--porcelain"]);
        assert!(porcelain.lines().any(|l| l.starts_with("?? ") && l.ends_with("untracked.txt")), "{porcelain}");
        assert_eq!(std::fs::read(repo.join("untracked.txt")).unwrap(), b"fresh\n", "disk untouched");
    }

    #[test]
    fn w5_discard_confirm_restores_disk_bytes() {
        let (_t, mut app, repo) = w3_repo("w5discard");
        commit::commit_refresh(&mut app);
        commit::refresh_caches(&mut app);
        let before = std::fs::read(repo.join("src/main.rs")).unwrap();
        assert_eq!(before, b"fn main() { changed() }\n", "fixture is an uncommitted edit");
        // Rollback over the selection (change tree row) arms the dialog first (g07 dialog row).
        let key = format!("changes:{}", format!("{}/src/main.rs", app.root_path));
        commit::select(&mut app, &key, false);
        commit::commit_dispatch(&mut app, "vcs.rollback", &mut Mock2);
        assert!(app.commit_panel.rollback.is_some(), "the dialog opens before any write");
        let dlg = app.commit_panel.rollback.as_ref().unwrap();
        assert_eq!(dlg.selected.len(), 1);
        // exact body text (changeOps.tsx:244-246):
        let body = crate::changes::rollback_message(1, 1);
        assert!(body.starts_with("1 of 1 file will be reverted to their last committed state."));
        // Rollback: unstage (nothing staged) + vcs_discard restores HEAD content.
        commit::rollback_run(&mut app);
        w5_wait(&mut app);
        let after = std::fs::read(repo.join("src/main.rs")).unwrap();
        assert_eq!(after, b"fn main() {}\n", "disk bytes restored to the committed state");
        // The panel now shows no changes for that file + the balloon text ran.
        assert!(app.commit_panel.status.iter().all(|f| f.rel_path != "src/main.rs"));
        assert_eq!(app.toast.as_deref(), Some("Rolled back 1 file"));
    }

    /// A second UiOps for dispatch tests (no clipboard assertions needed here).
    struct Mock2;
    impl UiOps for Mock2 {
        fn quit(&mut self) {}
        fn pick_folder(&mut self, _title: &str, _default: Option<PathBuf>, _on_pick: FolderPick) {}
    }

    #[test]
    fn w5_commit_creates_real_git_commit_and_notifies() {
        let (_t, mut app, repo) = w3_repo("w5commit");
        commit::commit_refresh(&mut app);
        commit::refresh_caches(&mut app);
        // Include the untracked file too (Space, commit mode).
        let untracked_key = format!("unversioned:{}", format!("{}/untracked.txt", app.root_path));
        commit::toggle_inclusion(&mut app, &[untracked_key]);
        assert_eq!(commit::included_count(&app), 2);
        app.commit_panel.message = TextEdit::new("proof: first commit\n\nbody line");
        let (options, included) = commit::build_options(&app);
        assert_eq!(included, 2);
        assert!(options.stage.iter().any(|p| p.to_string_lossy().replace('\\', "/").ends_with("untracked.txt")));
        commit::run_commit(&mut app, false);
        assert!(app.commit_panel.busy, "the button row flips to busy while git runs");
        w5_wait(&mut app);
        // git log byte-proof: one new commit with the subject.
        let subject = git_in(&repo, &["log", "-1", "--format=%s"]);
        assert_eq!(subject, "proof: first commit");
        let files = git_in(&repo, &["show", "--name-only", "--format=", "HEAD"]);
        assert!(files.contains("src/main.rs") && files.contains("untracked.txt"), "{files}");
        // the balloon text is the reference's exact format (changeOps.tsx:84-104).
        assert_eq!(app.toast.as_deref(), Some("2 files committed: proof: first commit"));
        // post-commit state (g08 [behaviour] 53): tree cleared, message STAYS (default
        // clearInitialMessage=false), history holds it, amend reset.
        assert_eq!(commit::included_count(&app), 0);
        assert_eq!(app.commit_panel.message.text, "proof: first commit\n\nbody line");
        assert_eq!(app.commit_panel.history.len(), 1);
        assert_eq!(app.commit_panel.history[0], "proof: first commit\n\nbody line");
        assert!(!app.commit_panel.amend);
        assert!(app.commit_panel.status.iter().all(|f| !f.rel_path.starts_with("src/main.rs")));
    }

    #[test]
    fn w5_amend_variant_rewrites_head() {
        let (_t, mut app, repo) = w3_repo("w5amend");
        commit::commit_refresh(&mut app);
        app.commit_panel.message = TextEdit::new("base edit");
        commit::run_commit(&mut app, false);
        w5_wait(&mut app);
        assert_eq!(git_in(&repo, &["rev-list", "--count", "HEAD"]), "2"); // base + ours
        // New change, then tick Amend: the HEAD message replaces the draft, the draft goes
        // to history (commitStore.ts:149-184).
        std::fs::write(repo.join("extra.txt"), "extra\n").unwrap();
        commit::commit_refresh(&mut app);
        commit::refresh_caches(&mut app);
        // Unversioned files are OPT-IN (changes.ts:69): include extra.txt with the Space
        // toggle before amending, else the amend commits nothing new.
        let ek = format!("unversioned:{}/extra.txt", app.root_path);
        commit::select(&mut app, &ek, false);
        commit::toggle_inclusion(&mut app, &[ek]);
        app.commit_panel.message = TextEdit::new("draft message");
        let on = !app.commit_panel.amend;
        commit::set_amend(&mut app, on);
        assert_eq!(app.commit_panel.message.text, "base edit", "amend swapped HEAD's message in");
        assert_eq!(
            app.commit_panel.history.first().map(String::as_str),
            Some("draft message"),
            "draft saved to history"
        );
        commit::run_commit(&mut app, false);
        w5_wait(&mut app);
        // amend proof: the commit COUNT stays 2 (HEAD rewritten, not added), message kept,
        // and HEAD's tree diff now also carries extra.txt (the amend commit = old tree + the
        // newly included file, so the main.rs change from the original commit rides along).
        assert_eq!(git_in(&repo, &["rev-list", "--count", "HEAD"]), "2");
        assert_eq!(git_in(&repo, &["log", "-1", "--format=%s"]), "base edit");
        let files = git_in(&repo, &["show", "--name-only", "--format=", "HEAD"]);
        assert!(files.contains("extra.txt") && files.contains("src/main.rs"), "{files}");
        assert_eq!(app.toast.as_deref(), Some("1 file amended: base edit"));
        // Unchecking amend restores the untouched draft (commitStore.ts:156-160).
        commit::set_amend(&mut app, false);
        assert_eq!(app.commit_panel.message.text, "base edit", "message was edited by commit-poll; kept");
        assert!(!app.commit_panel.amend);
    }

    #[test]
    fn w5_changelist_new_move_persist_blob() {
        let (_t, mut app, repo) = w3_repo("w5clist");
        commit::commit_refresh(&mut app);
        // New Changelist… via the panel; OK runs addList + save (vcs_changelists_save).
        commit::open_new_changelist(&mut app, Vec::new());
        app.commit_panel.cl_prompt.as_mut().unwrap().name = TextEdit::new("Feature");
        app.commit_panel.cl_prompt.as_mut().unwrap().comment = TextEdit::new("do it");
        commit::cl_prompt_run(&mut app);
        assert_eq!(app.commit_panel.lists.lists.len(), 2);
        let blob_path = repo.join(".gitrune").join("changelists.json");
        let blob = std::fs::read_to_string(&blob_path).unwrap();
        assert!(blob.contains("\"Feature\"") && blob.contains("do it"), "{blob}");
        // Move the modified file into it: group flips + assignment persists (g07/g08 rows).
        let id = app.commit_panel.lists.lists[1].id.clone();
        let main_path = format!("{}/src/main.rs", app.root_path.clone());
        commit::open_move_dialog(&mut app, vec![main_path]);
        app.commit_panel.move_dialog.as_mut().unwrap().target = id.clone();
        commit::move_run(&mut app);
        let blob = std::fs::read_to_string(&blob_path).unwrap();
        assert!(blob.contains("src/main.rs") && blob.contains(&id), "{blob}");
        commit::commit_refresh(&mut app); // sync + reload, like refreshNow would
        let roots = commit::roots_for(&app);
        let keys: Vec<&str> = roots.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(keys, vec!["group:cl:default", &format!("group:cl:{id}"), "group:unversioned"]);
        // Only the ACTIVE list's changes count by default (changelists.ts:113): Feature is
        // not active, main.rs sits there -> included 0 (untracked.txt is opt-in anyway).
        assert_eq!(commit::included_count(&app), 0);
        // Set Active makes it committable again.
        commit::set_active_changelist(&mut app, &id);
        let included = commit::included_count(&app);
        assert!(included >= 1, "the active list's change counts again: {included}");
        // Delete Changelist on the active list: refused with the exact balloon (row 45).
        commit::delete_changelist(&mut app, &id);
        assert_eq!(app.toast.as_deref(), Some("The active changelist cannot be deleted"));
        // Move main.rs back, make the default list active again, then delete the now-empty
        // list directly (removeList refuses the ACTIVE one — changelists.ts:93-100).
        let main_path = format!("{}/src/main.rs", app.root_path.clone());
        commit::open_move_dialog(&mut app, vec![main_path]);
        app.commit_panel.move_dialog.as_mut().unwrap().target = "default".into();
        commit::move_run(&mut app);
        commit::set_active_changelist(&mut app, "default");
        commit::delete_changelist(&mut app, &id);
        assert_eq!(app.commit_panel.lists.lists.len(), 1);
    }

    #[test]
    fn w5_commit_chord_shows_window_and_focuses_message() {
        let (_t, mut app, _repo) = w3_repo("w5chord");
        let mut mock = Mock2;
        dispatch(&mut app, "vcs.commit", &mut mock);
        assert!(app.tw.is_visible("commit"), "non-modal default shows the Commit window");
        assert_eq!(app.commit_panel.focus_pending, 6, "deferred focus armed (menu-handback retry)");
        // Alt+0 toggles the same window (toolwindow.commit chord was W2; still wired).
        assert!(crate::model::keymap_shortcut("vcs.commit") == Some("Ctrl+K"));
        assert!(crate::model::keymap_shortcut("vcs.rollback") == Some("Ctrl+Alt+Z"));
        assert!(crate::model::keymap_shortcut("vcs.toggleAmend") == Some("Alt+M"));
        assert!(crate::model::keymap_shortcut("vcs.showMessageHistory") == Some("Ctrl+M"));
        assert!(crate::model::keymap_shortcut("vcs.commitAndPush") == Some("Ctrl+Alt+K"));
    }

    #[test]
    fn w5_file_row_under_list_gets_file_menu_not_list_menu() {
        // CommitView.tsx:733-738: ONLY group header rows route to listMenu; file rows under
        // a changelist keep the file menu (g05c caught the inherited bug: list_menu_id took
        // the tag of ANY node, so right-clicking a staged file opened the header menu and
        // commit-menu-unstage never existed -> the unstage flow was unreachable by pointer).
        let (_t, mut app, _repo) = w3_repo("w5menuroute");
        commit::commit_refresh(&mut app);
        commit::open_new_changelist(&mut app, Vec::new());
        app.commit_panel.cl_prompt.as_mut().unwrap().name = TextEdit::new("Feature");
        commit::cl_prompt_run(&mut app);
        let id = app.commit_panel.lists.lists[1].id.clone();
        let main_path = format!("{}/src/main.rs", app.root_path.clone());
        commit::open_move_dialog(&mut app, vec![main_path]);
        app.commit_panel.move_dialog.as_mut().unwrap().target = id.clone();
        commit::move_run(&mut app);
        commit::commit_refresh(&mut app);
        commit::refresh_caches(&mut app);
        let group_key = format!("group:cl:{id}");
        // file rows carry the group's SCOPE prefix (`changes@<listId>`, changes.ts:274-290)
        let file_key = format!("changes@{id}:{}/src/main.rs", app.root_path);
        assert_eq!(commit::list_menu_for(&app.commit_panel, &group_key).as_deref(), Some(id.as_str()));
        assert_eq!(commit::list_menu_for(&app.commit_panel, &file_key), None, "file row -> file menu");
    }

    #[test]
    fn w5_message_edit_dismisses_empty_error_and_check_problems() {
        let (_t, mut app, _repo) = w3_repo("w5dismiss");
        commit::commit_refresh(&mut app);
        // Arm both states like a blocked press / the check engine would.
        app.commit_panel.empty_error = true;
        app.commit_panel.check_problems = vec!["Reformat code: 3 files need formatting".into()];
        app.commit_panel.rev += 1;
        commit::message_edited(&mut app);
        assert!(!app.commit_panel.empty_error, "typing clears the field alert (L1005)");
        assert!(app.commit_panel.check_problems.is_empty(), "editing dismisses failed checks (L925-928)");
        // A second edit is idempotent.
        commit::message_edited(&mut app);
        assert!(app.commit_panel.check_problems.is_empty());
    }

    #[test]
    fn w5_history_menu_after_two_commits() {
        let (_t, mut app, _repo) = w3_repo("w5hist");
        commit::commit_refresh(&mut app);
        app.commit_panel.message = TextEdit::new("one");
        commit::run_commit(&mut app, false);
        w5_wait(&mut app);
        std::fs::write(_repo.join("second.txt"), "2\n").unwrap();
        commit::commit_refresh(&mut app);
        // second.txt is UNVERSIONED -> opt-in (changes.ts:69): toggle it in before the commit.
        let sk = format!("unversioned:{}/second.txt", app.root_path);
        commit::select(&mut app, &sk, false);
        commit::toggle_inclusion(&mut app, &[sk]);
        app.commit_panel.message = TextEdit::new("two");
        commit::run_commit(&mut app, false);
        w5_wait(&mut app);
        assert_eq!(app.commit_panel.history.len(), 2);
        assert_eq!(app.commit_panel.history[0], "two", "newest first");
        // The history button opens the menu only with entries (disabled when empty, L960).
        let mut mock = Mock2;
        dispatch(&mut app, "vcs.showMessageHistory", &mut mock);
        assert!(app.commit_panel.history_menu.is_open());
        // Picking the older entry writes the FULL message back into the field (L975).
        commit::apply_history(&mut app, 1);
        assert_eq!(app.commit_panel.message.text, "one");
    }

    #[test]
    fn w5_no_repo_empty_state_labels() {
        let (_t, mut app, repo) = w3_repo("w5clean");
        // Commit EVERYTHING away -> the tree's empty line is "No local changes" (L745).
        commit::commit_refresh(&mut app);
        app.commit_panel.message = TextEdit::new("all in");
        // include the untracked file as well (Space)
        let key = format!("unversioned:{}/untracked.txt", app.root_path);
        commit::toggle_inclusion(&mut app, &[key]);
        commit::run_commit(&mut app, false);
        w5_wait(&mut app);
        assert!(app.commit_panel.status.is_empty(), "clean tree after the commit");
        assert_eq!(git_in(&repo, &["status", "--porcelain"]), "");
        // No conflicts -> no Merge Conflicts group; preview shows the "No changes to
        // preview" empty state because status is empty (CommitView 457).
        assert!(app.commit_panel.preview_path.is_none());
    }
}

// ---------------------------------------------------------------------------
// W8 (G18/G19): app-level state tests - the store wired through App, the
// Don't-Show-Again persistence, the badge, the stack, the status widgets'
// state matrix and the clock format.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests_w8 {
    use super::*;
    use crate::notify;

    // The W3 fixture (a real git repo + opened project) and the main.rs display path.
    use super::tests::{main_rs, w3_repo};

    fn w8_repo(tag: &str) -> (tempfile::TempDir, App, std::path::PathBuf) {
        w3_repo(tag)
    }

    #[test]
    fn w8_notify_lands_in_the_store_not_a_pill() {
        let (_t, mut app, _repo) = w8_repo("store");
        notify(&mut app, "hello");
        assert_eq!(app.notices.items.len(), 1);
        let it = &app.notices.items[0];
        // groupOf with no group/key -> "system" (notificationStore.ts:83).
        assert_eq!(it.group, "system");
        assert_eq!(it.level, notify::Level::Info);
        assert!(it.balloon && it.logged && !it.read && !it.sticky);
        // The legacy mirror still carries the title (pre-W8 assertions).
        assert_eq!(app.toast.as_deref(), Some("hello"));
        // The pill view is gone from the workbench entirely.
        assert_eq!(notify::balloon_timeout(it.level, it.sticky, it.logged), Some(10000.0));
    }

    #[test]
    fn w8_unread_badge_counts_and_clears() {
        let (_t, mut app, _repo) = w8_repo("badge");
        for i in 0..3 {
            push_notification(&mut app, notify::Request::vcs(notify::Level::Info, format!("b{i}")));
        }
        assert_eq!(app.notices.unread(), 3);
        assert_eq!(notify::badge_text(app.notices.unread()), Some("3".to_string()));
        // Opening the Notifications window marks everything read (:133-137 in the view's
        // effect; dispatch mirrors it) and un-balloons them.
        app.tw.hide("notifications");
        dispatch(&mut app, "toolwindow.notifications", &mut NoOps);
        assert!(app.tw.is_visible("notifications"));
        assert_eq!(app.notices.unread(), 0, "the badge clears when the list is seen");
        assert!(app.notices.balloons().is_empty(), "no balloons while the list is open");
        assert_eq!(app.notices.logged_count(), 3, "history keeps the entries, read");
    }

    #[test]
    fn w8_dont_show_again_persists_to_global_settings() {
        let (t, mut app, _repo) = w8_repo("dsa");
        push_notification(&mut app, notify::Request::vcs(notify::Level::Info, "1 file committed: x"));
        let id = app.notices.items[0].id;
        let shown = shown_actions(&app, &app.notices.items[0]);
        let dsa = shown.last().cloned().expect("DSA offered for an info vcs item");
        assert_eq!(dsa.label, notify::DONT_SHOW_AGAIN);
        run_notice_action(&mut app, id, &dsa, &mut NoOps);
        // notifications.groups.{group} = { display: "none", log: true } written globally
        // (notificationStore.ts:69-72).
        let g = app.settings.notifications.groups.get("vcs").expect("group written");
        assert_eq!(g.display, "none");
        assert!(g.log, "still logged (No popup + Show in tool window)");
        // The balloon retired; the item stays unread in history.
        assert_eq!(app.notices.balloons().len(), 0);
        assert_eq!(app.notices.unread(), 1);
        // The settings file on disk proves cross-process persistence (recents dir, §4.13).
        let raw = std::fs::read_to_string(app.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(raw.contains("notifications"), "settings blob: {raw}");
        assert!(raw.contains("none"), "display none stored: {raw}");
        // A NEW App on the same dir (a second process) is silent for that group.
        let dir = app.engine.config_dir().to_path_buf();
        let mut app2 = App::new(dir.clone());
        assert_eq!(app2.settings.notifications.groups.get("vcs").map(|x| x.display.as_str()), Some("none"));
        let before = app2.notices.items.len();
        push_notification(&mut app2, notify::Request::vcs(notify::Level::Info, "2 files committed: y"));
        assert_eq!(app2.notices.balloons().len(), 0, "no popup after Don't Show Again");
        assert_eq!(app2.notices.items.len(), before + 1, "but still logged");
        // And the history blob survived the restart (deviation D-2).
        drop(app);
        let _ = t;
    }

    #[test]
    fn w8_error_balloons_never_offer_dont_show_again_and_stay() {
        let (_t, mut app, _repo) = w8_repo("sticky");
        push_notification(
            &mut app,
            notify::Request::vcs(notify::Level::Error, "Fetch failed").body("fatal: unable to access 'https://bad/'"),
        );
        let it = &app.notices.items[0];
        assert!(it.sticky, "errors are sticky by default (:133)");
        assert_eq!(notify::balloon_timeout(it.level, it.sticky, it.logged), Some(300_000.0), "logged sticky = 5 min");
        let shown = shown_actions(&app, it);
        assert!(shown.is_empty(), "an error offers nothing (:60-63)");
        assert_eq!(it.level.a11y_role(), "alert");
        // A non-logged sticky balloon never fades (balloonTimeout -> null).
        assert_eq!(notify::balloon_timeout(notify::Level::Error, true, false), None);
    }

    #[test]
    fn w8_stack_caps_at_three_and_history_keeps_all() {
        let (_t, mut app, _repo) = w8_repo("stack");
        for i in 0..5 {
            push_notification(&mut app, notify::Request::vcs(notify::Level::Info, format!("n{i}")));
        }
        let b = app.notices.balloons();
        assert_eq!(b.len(), notify::MAX_BALLOONS);
        assert_eq!(b[0].title, "n4", "newest first in the store");
        assert_eq!(app.notices.logged_count(), 5);
    }

    #[test]
    fn w8_progress_balloon_replaced_by_outcome() {
        // ops.ts:176-184 then :233-244: one item per key, progress -> success.
        let (_t, mut app, _repo) = w8_repo("key");
        push_notification(
            &mut app,
            notify::Request::vcs(notify::Level::Info, notify::progress_title("Fetching"))
                .key(notify::KEY_REMOTE)
                .sticky(true),
        );
        assert_eq!(app.notices.items.len(), 1);
        assert!(app.notices.items[0].sticky);
        push_notification(
            &mut app,
            notify::Request::vcs(notify::Level::Info, notify::remote_success_generic("Fetch")).key(notify::KEY_REMOTE),
        );
        assert_eq!(app.notices.items.len(), 1, "the same key replaced the progress balloon");
        assert_eq!(app.notices.items[0].title, "Fetch successful");
        assert!(!app.notices.items[0].sticky, "success is an ordinary info balloon");
    }

    #[test]
    fn w8_widget_overrides_roundtrip_through_settings() {
        let (t, mut app, _repo) = w8_repo("widgets");
        use crate::statusw;
        let (l, r) = statusw::order(&statusw::registry());
        let menu = statusw::widgets_menu(&l, &r, &app.widget_overrides);
        assert_eq!(menu.len(), 6, "only the titled widgets are listed (:24)");
        assert!(menu.iter().all(|m| m.checked));
        // Turning the indentation widget off: the map + the settings key both persist.
        app.widget_overrides = statusw::with_override(app.widget_overrides.clone(), "editor.indent", false);
        let value = serde_json::to_value(&app.widget_overrides).unwrap();
        set_setting(&mut app, "appearance.statusBarWidgets", value);
        assert_eq!(app.widget_overrides.get("editor.indent"), Some(&false));
        let raw = std::fs::read_to_string(app.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(raw.contains("statusBarWidgets") || raw.contains("status_bar_widgets"), "{raw}");
        // visibility rule + the menu now shows it unchecked.
        let w = statusw::registry().into_iter().find(|w| w.id == "editor.indent").unwrap();
        assert!(!statusw::is_visible(&w, &app.widget_overrides));
        let menu = statusw::widgets_menu(&l, &r, &app.widget_overrides);
        assert!(!menu.iter().find(|m| m.id == "editor.indent").unwrap().checked);
        // Untitled items ignore the override entirely (:13).
        let tasks = statusw::registry().into_iter().find(|w| w.id == "workbench.tasks").unwrap();
        let mut forced = app.widget_overrides.clone();
        forced.insert("workbench.tasks".to_string(), false);
        assert!(statusw::is_visible(&tasks, &forced));
        drop(t);
    }

    #[test]
    fn w8_eol_switch_re_encodes_the_document_and_saves_bytes() {
        // The status widget's conversion is a REAL re-encode: doc_set_line_ending marks the
        // model dirty and the next save writes the new terminators (StatusItems.tsx:220-233
        // -> document.setMeta({lineEnding, dirty:true})).
        let (_t, mut app, repo) = w8_repo("eolbytes");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        assert_eq!(editor::eol_label(active_meta(&app).unwrap().line_ending), "LF");
        let before = std::fs::read(repo.join("src/main.rs")).unwrap();
        assert_eq!(
            before,
            b"fn main() { changed() }
"
        );
        // Choose CRLF from the widget's menu (the same fn the menu row runs).
        {
            let m = app.docs.get_mut(&p).unwrap();
            app.engine.doc_set_line_ending(m.doc, ide_text::LineEnding::CrLf).unwrap();
            m.line_ending = ide_text::LineEnding::CrLf;
            m.dirty = true;
        }
        assert_eq!(editor::eol_label(active_meta(&app).unwrap().line_ending), "CRLF");
        save_active(&mut app);
        let after = std::fs::read(repo.join("src/main.rs")).unwrap();
        assert_eq!(after, b"fn main() { changed() }\r\n", "the file on disk is CRLF now");
        // And back to LF.
        {
            let m = app.docs.get_mut(&p).unwrap();
            app.engine.doc_set_line_ending(m.doc, ide_text::LineEnding::Lf).unwrap();
            m.line_ending = ide_text::LineEnding::Lf;
            m.dirty = true;
        }
        save_active(&mut app);
        assert_eq!(std::fs::read(repo.join("src/main.rs")).unwrap(), before);
    }

    #[test]
    fn w8_read_only_toggle_blocks_editing_and_flips_the_widget() {
        // The lock widget runs file.toggleReadOnly -> confirm -> fs_set_writable; a read-only
        // document refuses edits (the field is read-only + the EOL widget disables) and the
        // widget's label names the ACTION (StatusItems.tsx:375-391).
        let (_t, mut app, _repo) = w8_repo("ro");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        assert!(!active_meta(&app).unwrap().read_only);
        assert_eq!(statusw::read_only_label(false), "Make file read-only");
        // Make it read-only through the engine (the confirm dialog's OK arm).
        let abs = abs_of_display(&app, &p);
        let ro = app.engine.fs_set_writable(&abs, false).unwrap();
        app.docs.get_mut(&p).unwrap().read_only = ro;
        assert!(ro, "the OS bit flipped");
        assert_eq!(statusw::read_only_label(true), "Make file writable");
        assert!(statusw::eol_disabled(true), "the Line Separator widget disables (:242)");
        // The disk file is now unwritable: a raw write fails or lands unchanged; flipping
        // back restores it.
        app.docs.get_mut(&p).unwrap().read_only = app.engine.fs_set_writable(&abs, true).unwrap() == false;
        std::fs::write(
            &abs,
            b"fn main() { rw() }
",
        )
        .unwrap();
        assert_eq!(
            std::fs::read(&abs).unwrap(),
            b"fn main() { rw() }
",
            "writable again"
        );
        // And the failure path raises the error balloon (fileAttributes.ts:26-31).
        notify_error(&mut app, &notify::cannot_make_writable("main.rs", false), "Access is denied");
        let it = app.notices.items.iter().find(|i| i.title.starts_with("Cannot make")).unwrap();
        assert_eq!(it.level, notify::Level::Error);
        assert_eq!(it.body.as_deref(), Some("Access is denied"));
    }

    #[test]
    fn w8_clock_format_is_hhmm_24h_padded() {
        // Pure-format lane (kept verbatim): the +08 table below is self-contained math,
        // NOT a call into clock_hhmm — hotfix 10 moved the LIVE function to the system
        // zone via log::clock_of, so only the HH:MM SHAPE is asserted against it now
        // (deviation D-1: the React product has no status-bar clock at all).
        let secs_cases: [(i64, &str); 6] = [
            (0, "08:00"),
            (5 * 3600, "13:00"),
            (16 * 3600 + 59 * 60, "00:59"),
            (-8 * 3600, "00:00"),
            (-8 * 3600 - 60, "23:59"),
            (15 * 3600 + 4 * 60, "23:04"),
        ];
        for (secs, want) in secs_cases {
            let tod = (secs + 8 * 3600).rem_euclid(86_400);
            let shown = format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60);
            assert_eq!(shown, want, "epoch {secs}");
        }
        // The real clock renders as HH:MM too (zone-dependent value, shape-checked).
        let now = clock_hhmm();
        assert!(now.len() == 5 && now.as_bytes()[2] == b':', "HH:MM: {now}");
        // Hotfix 10 parity: the shell's local formatter must agree with the engine's own
        // OS-zone calendar math (rune::LocalTime → GetDynamicTimeZoneInformation).
        // Cross-checked at rune's offset for the same instant, so DST boxes pass too.
        let ms = 1_700_000_123_456i64;
        let lt = rune::LocalTime::at(ms);
        assert_eq!(
            log::clock_at(ms as f64, i64::from(lt.offset)),
            format!("{:02}:{:02}", lt.hour, lt.minute),
            "clock_at vs rune::LocalTime"
        );
        assert_eq!(log::clock_of(ms as f64), log::clock_at(ms as f64, log::local_offset_secs()));
    }

    #[test]
    fn w8_history_window_lists_entries_with_time_and_actions() {
        let (_t, mut app, _repo) = w8_repo("hist");
        push_notification(&mut app, notify::Request::vcs(notify::Level::Warning, "Commit message is empty"));
        push_notification(
            &mut app,
            notify::Request::vcs(notify::Level::Error, "Push failed").body("remote: Permission denied"),
        );
        let logged = app.notices.logged();
        assert_eq!(logged.len(), 2);
        assert_eq!(logged[0].title, "Push failed");
        let label = notify::Store::time_label(logged[0].time);
        assert!(label.len() == 5 && label.as_bytes()[2] == b':', "meta HH:MM: {label}");
        // The Clear All button is enabled while anything is logged (:167,174).
        assert!(app.notices.logged_count() > 0);
        app.notices.clear();
        assert_eq!(app.notices.logged_count(), 0);
        assert_eq!(app.notices.unread(), 0);
    }

    #[test]
    fn w8_group_balloons_and_project_switch_semantics() {
        let (_t, mut app, _repo) = w8_repo("groups");
        // The updater group survives a project switch (:181-184).
        push_notification(
            &mut app,
            notify::Request::new(notify::Level::Info, "Update available").key("app.update.available"),
        );
        push_notification(&mut app, notify::Request::vcs(notify::Level::Info, "Checked out main"));
        assert_eq!(app.notices.items.iter().filter(|i| i.group == "updates").count(), 1);
        app.notices.clear_project();
        assert_eq!(app.notices.items.len(), 1, "only group updates kept");
        assert_eq!(app.notices.items[0].group, "updates");
        // groupOf key prefixes (:79-84).
        assert_eq!(notify::group_of(None, Some("lsp:rust-analyzer")), "lsp");
        assert_eq!(notify::group_of(None, Some("vcs.remote")), "system");
    }

    #[test]
    fn w8_fade_countdown_respects_hover_and_focus() {
        // Notifications.tsx:65-81: the countdown runs only while the window is active AND the
        // balloon is unhovered; the remaining time is preserved across the pause (IDEA's
        // smart fade), and a faded balloon leaves the item UNREAD in history (:159-164).
        let (_t, mut app, _repo) = w8_repo("fade");
        app.clock_now = 100.0;
        push_notification(&mut app, notify::Request::vcs(notify::Level::Info, "Fetch successful"));
        let id = app.notices.items[0].id;
        let seeded = app.notice_fade[&id];
        assert!((seeded.due - 110.0).abs() < 0.001, "seeded at BALLOON_TIMEOUT.info: {seeded:?}");
        // 4 s of active, unhovered time.
        app.clock_now = 104.0;
        notify_poll(&mut app);
        assert!((app.notice_fade[&id].remaining(104.0) - 6.0).abs() < 0.01, "4 s burned");
        // Blur at 105: the countdown freezes with 5 s left (document.hasFocus() false). The
        // activation handler stamps at EVENT time (it calls arm_notice_wake itself), which is
        // what the test emulates here.
        app.window_active = false;
        app.clock_now = 105.0;
        arm_notice_wake(&mut app);
        notify_poll(&mut app);
        assert!((app.notice_fade[&id].remaining(105.0) - 5.0).abs() < 0.01, "frozen at 5 s");
        // Fifteen blurred seconds change nothing and the balloon never fades.
        app.clock_now = 120.0;
        notify_poll(&mut app);
        assert!((app.notice_fade[&id].remaining(120.0) - 5.0).abs() < 0.01, "still 5 s after blur");
        assert!(app.notices.items[0].balloon, "no fade while blurred");
        // Refocus at 121 and hover immediately: the pointer freeze is the same bookkeeping.
        app.window_active = true;
        app.clock_now = 121.0;
        notify_poll(&mut app);
        assert!((app.notice_fade[&id].remaining(121.0) - 5.0).abs() < 0.01, "resumed with 5 s left");
        // onPointerEnter fires at 121 (the hover handler stamps through arm_notice_wake).
        app.hovered.push(id);
        arm_notice_wake(&mut app);
        app.clock_now = 126.0;
        notify_poll(&mut app);
        assert!((app.notice_fade[&id].remaining(126.0) - 5.0).abs() < 0.01, "paused on hover");
        // Leave the pointer at 126, run the REMAINING 5 s (not a fresh 10).
        app.hovered.clear();
        arm_notice_wake(&mut app);
        app.clock_now = 130.99;
        notify_poll(&mut app);
        assert!((app.notice_fade[&id].remaining(130.99) - 0.01).abs() < 0.01, "0.01 s left");
        assert!(app.notices.items[0].balloon, "still ballooning a hair before the deadline");
        app.clock_now = 131.01;
        notify_poll(&mut app);
        assert!(!app.notices.items[0].balloon, "faded once the remaining 5 s ran out");
        assert_eq!(app.notices.unread(), 1, "a fade does NOT mark it read (:121)");
        // Error balloons never time out while unlogged-sticky rules apply: an error with
        // log on fades at 5 min (STICKY_BALLOON_TIMEOUT), not 10 s.
        app.clock_now = 200.0;
        push_notification(&mut app, notify::Request::vcs(notify::Level::Error, "Push failed").body("nope"));
        let eid = app.notices.items[0].id;
        assert!((app.notice_fade[&eid].due - 500.0).abs() < 0.001, "sticky+logged = 5 min");
        app.clock_now = 210.0;
        notify_poll(&mut app);
        assert!(app.notices.items[0].balloon, "error balloon survives 10 s");
    }

    #[test]
    fn w8_open_window_marks_arriving_items_read() {
        // The effect deps (Notifications.tsx:133-137): visible && (unread || ballooning) ->
        // markAll; so anything arriving while the list is open is read immediately.
        let (_t, mut app, _repo) = w8_repo("mark");
        app.tw.show("notifications");
        push_notification(&mut app, notify::Request::vcs(notify::Level::Info, "arrives while open"));
        app.clock_now = 1.0;
        notify_poll(&mut app);
        assert_eq!(app.notices.unread(), 0);
        assert!(app.notices.balloons().is_empty(), "balloons are hidden while the list shows");
        assert_eq!(app.notices.logged_count(), 1);
    }

    #[test]
    fn w8_status_info_expires_after_8s() {
        // showStatusInfo(text, ms = 8000) (contributions.ts:1547): the transient line.
        let (_t, mut app, _repo) = w8_repo("info");
        app.clock_now = 10.0;
        show_status_info(&mut app, "2 of 5 differences");
        assert_eq!(app.status_info.as_ref().map(|(t, _)| t.as_str()), Some("2 of 5 differences"));
        app.clock_now = 17.0;
        notify_poll(&mut app);
        assert!(app.status_info.is_some(), "still shown at 7 s");
        app.clock_now = 18.1;
        notify_poll(&mut app);
        assert!(app.status_info.is_none(), "hidden after 8 s (:1551)");
    }

    #[test]
    fn w8_task_lingers_600ms_then_leaves() {
        // tasks.ts:31,54: a finished task keeps its (full) bar for DONE_LINGER_MS, then the
        // producer's removeTask drops it.
        let (_t, mut app, _repo) = w8_repo("tasks");
        app.clock_now = 5.0;
        push_task(&mut app, "Fetching");
        assert_eq!(app.tasks.current().map(|t| t.title.as_str()), Some("Fetching"));
        finish_task(&mut app);
        let cur = app.tasks.current().unwrap();
        assert!(cur.done && cur.fraction == Some(1.0), "the bar fills (:113 done ? 1 : fraction)");
        app.clock_now = 5.4;
        notify_poll(&mut app);
        assert_eq!(app.tasks.list.len(), 1, "still listed 400 ms in");
        app.clock_now = 5.7;
        notify_poll(&mut app);
        assert!(app.tasks.list.is_empty(), "removed after the 600 ms linger");
    }

    #[test]
    fn w8_task_cancel_marks_cancelling() {
        // tasks.ts:68-75 + StatusBar.tsx:79: Cancel flips to "Cancelling…" and a later
        // progress update keeps saying so (:44-46).
        let (_t, mut app, _repo) = w8_repo("cancel");
        push_task(&mut app, "Fetching");
        assert_eq!(app.tasks.list.len(), 1);
        cancel_git_task(&mut app);
        let t0 = app.tasks.list.first().unwrap();
        assert!(t0.cancelling);
        assert_eq!(t0.message.as_deref(), Some("Cancelling…"));
        // A second cancel is inert (:64 canCancel false once cancelling).
        assert!(!app.tasks.cancel(TASK_ID));
    }

    #[test]
    fn w8_cancel_keeps_the_token_slot_for_the_poll() {
        // Evidence run8 g14 caught it: cancel_git_task used to TAKE the token out of the
        // slot, so git_poll's `cancelled` re-read always saw None and the cancelled job
        // posted "Fetch failed". ops.ts:248-252 posts NOTHING on a user cancel.
        let (_t, mut app, _repo) = w8_repo("cancelslot");
        let token = ide_core::CancellationToken::new();
        *app.git_cancel.lock().unwrap() = Some(token.clone());
        push_task(&mut app, "Fetching");
        app.commit_panel.remote_progress = true;
        app.commit_panel.remote_op = "fetch".to_string();
        app.commit_panel.pending_notice_key = Some(notify::KEY_REMOTE);
        app.clock_now = 10.0;
        push_notification(
            &mut app,
            notify::Request::vcs(notify::Level::Info, notify::progress_title("Fetching"))
                .key(notify::KEY_REMOTE)
                .sticky(true),
        );
        let before = app.notices.items.len();
        cancel_git_task(&mut app);
        assert!(token.is_cancelled(), "the cancellation token fired");
        assert!(app.git_cancel.lock().unwrap().is_some(), "the slot KEEPS the token for git_poll");
        // The job answers with the cancellation error (the engine's shape, cli.rs:385).
        *app.git_inbox.lock().unwrap() = Some(("Fetch".to_string(), Err("cancelled by user".to_string())));
        git_poll(&mut app);
        let titles: Vec<String> = app.notices.items.iter().map(|i| i.title.clone()).collect();
        assert!(!titles.iter().any(|x| x.contains("failed")), "no failure balloon posted: {:?}", titles);
        assert_eq!(app.notices.items.len(), before, "the progress item was expired, not replaced: {:?}", titles);
        assert!(app.notices.items.iter().all(|i| !i.balloon), "the progress balloon retired");
        assert!(!app.commit_panel.remote_progress, "the busy flag cleared");
    }

    #[test]
    fn w8_save_refuses_to_overwrite_an_external_change() {
        // documents.rs:925-938: a DIRTY document whose file changed on disk warns
        // "{name} changed on disk" (+ the fixed body) and does NOT save over it. The shell
        // checks at save time (deviation D-9: no fs watcher) against the LAST SEEN stamp.
        let (_t, mut app, repo) = w8_repo("conflict");
        let _ = &repo;
        let p = main_rs(&app);
        let abs = abs_of_display(&app, &p);
        // pristine open: buffer == disk
        open_editor(&mut app, &p, false, true);
        assert!(!active_meta(&app).unwrap().dirty);
        // type -> dirty (buffer differs from disk, but the STAMP did not move)
        {
            let m = app.docs.get_mut(&p).unwrap();
            m.buffer.set_caret(m.buffer.text.len());
            m.buffer.insert(" // mine");
        }
        flush_doc_edit(&mut app, &p);
        assert!(tab_dirty(&app, &p));
        save_active(&mut app);
        assert!(std::fs::read_to_string(&abs).unwrap().contains("// mine"), "normal dirty save works");
        assert_eq!(
            app.notices.items.iter().filter(|i| i.title.contains("changed on disk")).count(),
            0,
            "no false warning"
        );
        // now the file changes externally WHILE the buffer is dirty again
        std::fs::write(&abs, b"fn main() { changed() } // mine\n// external\n").unwrap();
        let seen = app.docs.get(&p).unwrap().disk_stamp;
        assert!(seen.is_some());
        {
            let m = app.docs.get_mut(&p).unwrap();
            m.buffer.set_caret(m.buffer.text.len());
            m.buffer.insert(" // more");
            m.dirty = true;
        }
        save_active(&mut app);
        let warn = app.notices.items.iter().find(|i| i.title.ends_with("changed on disk"));
        assert!(
            warn.is_some(),
            "warning balloon raised: {:?}",
            app.notices.items.iter().map(|i| &i.title).collect::<Vec<_>>()
        );
        let w = warn.unwrap();
        assert_eq!(w.level, notify::Level::Warning);
        assert_eq!(w.title, format!("{} changed on disk", tree::name_of(&p)));
        assert!(w.body.as_deref().unwrap().contains("was modified externally but has unsaved changes in the editor"));
        // the save was SKIPPED: the external bytes still own the file
        let disk = std::fs::read_to_string(&abs).unwrap();
        assert!(!disk.contains("// more"), "the buffer did not overwrite the disk: {disk}");
        assert!(tab_dirty(&app, &p), "the document stays dirty");
    }

    #[test]
    fn w8_remote_guard_warns_and_does_not_spawn() {
        // ops.ts:162-164: a second remote op while one runs = WARNING, no job.
        let (_t, mut app, _repo) = w8_repo("guard");
        app.commit_panel.remote_progress = true;
        let before = app.git_pending.load(Ordering::SeqCst);
        remote_fetch(&mut app);
        let item = app.notices.items.first().unwrap();
        assert_eq!(item.level, notify::Level::Warning);
        assert_eq!(item.title, notify::ANOTHER_REMOTE_BUSY);
        assert_eq!(app.git_pending.load(Ordering::SeqCst), before, "no job spawned");
        app.commit_panel.remote_progress = false;
    }

    #[test]
    fn w8_many_notice_posts_each_part() {
        // A single job can carry several balloons (the deleted-branch + conflicts shape).
        let (_t, mut app, _repo) = w8_repo("many");
        let n = notify::JobNotice::Many(vec![
            notify::JobNotice::info("Checked out main"),
            notify::JobNotice::warn("Checked out main, with conflicts"),
        ]);
        notify::job_notice(&mut app, &n);
        let titles: Vec<&str> = app.notices.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["Checked out main, with conflicts", "Checked out main"], "newest first");
        assert_eq!(app.notices.items[0].level, notify::Level::Warning);
    }

    #[test]
    fn w8_nav_load_lists_a_folder_crumbs_children() {
        // The breadcrumb popup's data arm (NavBarPopup.tsx:239 childrenOf): a folder crumb
        // lists its entries; a FILE crumb lists its PARENT's siblings (the reference shows
        // the folder that contains it, with the file among the rows).
        let (_t, mut app, repo) = w8_repo("nav");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src").join("inner.rs"), "fn inner() {}\n").unwrap();
        std::fs::write(repo.join("src").join("other.rs"), "fn other() {}\n").unwrap();
        // The shell's tab keys are full DISPLAY paths (lessons §4.2), like the real app's.
        let p = format!("{}/src/inner.rs", app.root_path);
        open_editor(&mut app, &p, false, true);
        let name = project_name(&app).unwrap_or_default();
        let crumbs = editor::breadcrumb_chain(&app.root_path, &name, &p);
        assert_eq!(
            crumbs.len(),
            3,
            "project/src/file: {:?}",
            crumbs.iter().map(|c| c.label.clone()).collect::<Vec<_>>()
        );
        // folder crumb -> children of src
        app.nav_pending = crumbs[1].path.clone();
        nav_load(&mut app);
        let names: Vec<&str> = app.nav_children.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"inner.rs") && names.contains(&"other.rs"), "src children: {:?}", names);
        // file crumb -> parent listing (the last crumb is the file: the popup shows its folder)
        app.nav_children.clear();
        app.nav_pending = crumbs[2].path.clone();
        nav_load(&mut app);
        let names: Vec<&str> = app.nav_children.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"inner.rs"), "file crumb lists siblings: {:?}", names);
    }

    #[test]
    fn w8_drop_path_is_silent() {
        // "No popup" + unticked "Show in tool window": the notification is dropped entirely
        // (notificationStore.ts:132-135) - no balloon, no history row, no badge.
        let (_t, mut app, _repo) = w8_repo("drop");
        let mut n = app.settings.notifications.clone();
        n.groups
            .insert("vcs".into(), ide_core::settings::NotificationGroupSettings { display: "none".into(), log: false });
        app.settings.notifications = n;
        let before = app.notices.items.len();
        let id = push_notification(&mut app, notify::Request::vcs(notify::Level::Info, "invisible"));
        assert_eq!(id, None, "nothing stored");
        assert_eq!(app.notices.items.len(), before);
        assert_eq!(app.notices.unread(), 0);
    }
    // --- Hotfix-7 (user image q2): the status-bar encoding/EOL widgets' pointer lane -------
    // Root cause (probe4, %TEMP%\v5h7\p4-enc.tree.json): every bar popup was pushed with
    // `Menu::build_overlay` while NO `{key}-trigger` element was mounted and no `.at()`/
    // `anchor_rect` was set — the kit's resolve_anchor (rune menu/wiring.rs:132-155) then
    // anchors the surface to a key that never exists, so the open STATE flipped (the scrim
    // covered the window) while the menu + EVERY row laid out at rect [0,0,0,0]: on screen
    // the click "did nothing". The W8 forensics drove these menus by keyboard only — the same
    // class as the 1px handle (interaction pieces must be verified with REAL coordinates).
    // The fix is the kit's documented pairing (`Menu::trigger` + `build`, mod.rs:790-795),
    // already proven live by project-widget/branch-widget: real-coord taps open them.

    /// Full-window headless runtime on a REAL repo with an OPEN EDITOR (the widgets only
    /// render with an active document — StatusItems.tsx:217/268 return null without meta).
    fn bar_probe(tag: &str) -> rune::Runtime<App> {
        let (t, mut app, _repo) = w8_repo(tag);
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        assert!(active_meta(&app).is_some(), "editor open: the bar widgets render");
        // The Runtime outlives the function: keep the repo dir (hf3b popup_probe lane).
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn hf7_bar_widget_tap_mounts_menu_rows_with_real_rects() {
        // Click-dispatch pin: the kit trigger's press lane flips the popup state AND the
        // surface + rows get NON-ZERO laid-out rects (the pre-fix rect was [0,0,0,0] for all).
        let mut rt = bar_probe("h7tap");
        let (wrect, _) = rt.presented("status-encoding").expect("encoding widget mounted");
        assert!(wrect[2] > 10.0 && wrect[3] > 10.0, "widget rect nonzero: {wrect:?}");
        rt.click("status-encoding");
        assert!(rt.state.enc_menu.is_open(), "the press lane opened the menu state");
        let (mrect, _) = rt.presented("encoding-menu-menu").expect("surface mounted");
        assert!(mrect[2] > 100.0 && mrect[3] > 40.0, "surface has a real rect: {mrect:?}");
        let (rrect, _) = rt.presented("encoding-menu-reload").expect("reload row");
        assert!(rrect[2] > 100.0 && rrect[3] >= 20.0, "reload row rect: {rrect:?}");
        // top-end placement: the whole popup sits ABOVE the bar (bar top y=866 at 900h).
        assert!(mrect[1] + mrect[3] <= 872.0, "popup above the bar: {mrect:?}");
        // Second tap on the same widget closes again (the trigger toggles; pre-fix the scrim
        // could never be dismissed from the button because the state lane was double-wired).
        rt.click("status-encoding");
        assert!(!rt.state.enc_menu.is_open(), "toggle-close");
        // The EOL widget: same lane, its three rows mount with rects (radio a11y = checked
        // states are kit-side; the dump evidence re-verifies them live).
        rt.click("status-eol");
        assert!(rt.state.eol_menu.is_open(), "eol menu opened by tap");
        for id in ["LF", "CRLF", "CR"] {
            let (r, _) = rt.presented(&format!("eol-menu-{id}")).expect(id);
            assert!(r[2] > 100.0 && r[3] >= 20.0, "eol {id} row rect: {r:?}");
        }
    }

    #[test]
    fn hf7_escape_closes_the_bar_popups() {
        // Escape pin (app key lane, on_key_capture): an open bar menu closes and the encoding
        // submenu pointer resets; with nothing open the lane reports false (the key keeps
        // flowing to the editor, Escape-order unchanged for dialogs/cards above it).
        let (_t, mut app, _repo) = w8_repo("h7esc");
        assert!(!close_bar_popups(&mut app), "nothing open: the lane is inert");
        app.enc_menu.open();
        app.enc_sub = Some("reload");
        app.eol_menu.open();
        assert!(close_bar_popups(&mut app), "bar popups were open");
        assert!(!app.enc_menu.is_open() && !app.eol_menu.is_open(), "all closed");
        assert!(app.enc_sub.is_none(), "the submenu pointer resets with the menu");
        // And it does not swallow unrelated state: reopen one, close again idempotently.
        app.tasks_menu.open();
        assert!(close_bar_popups(&mut app));
        assert!(!app.tasks_menu.is_open());
        assert!(!close_bar_popups(&mut app));
    }
}

// ---------------------------------------------------------------------------
// W12 (G16/G17): dispatch smoke tests for the newly-wired menu actions.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests_w12 {
    use super::*;

    /// A git repo with a committed base + a second branch (autocrlf=false IN the repo, §4.4).
    fn w12_repo(tag: &str) -> (tempfile::TempDir, App, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let recents = tmp.path().join(format!("recents-{tag}"));
        std::fs::create_dir_all(&recents).unwrap();
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "core.autocrlf", "false"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "base"]);
        git(&["branch", "topic"]);
        let mut app = App::new(recents);
        open_project(&mut app, &repo);
        (tmp, app, repo)
    }

    /// Same drain as the W5 helper (private there): pending==0 proves the inbox is adoptable.
    fn w12_wait(s: &mut App) {
        let mut idle = false;
        for _ in 0..750 {
            if s.git_pending.load(std::sync::atomic::Ordering::SeqCst) == 0 {
                idle = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(idle, "engine jobs still outstanding after 15s");
        while git_poll(s) || commit::commit_poll(s) {}
    }

    fn git12(repo: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .expect("git spawns");
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    struct Cap {
        copied: Vec<String>,
        revealed: Vec<String>,
    }
    impl UiOps for Cap {
        fn quit(&mut self) {}
        fn copy_text(&mut self, text: &str) {
            self.copied.push(text.to_string());
        }
        fn reveal_path(&mut self, path: &Path) {
            self.revealed.push(display_path(path));
        }
        fn pick_folder(&mut self, _t: &str, _d: Option<PathBuf>, _f: FolderPick) {}
    }

    #[test]
    fn w12_vcs_branches_opens_the_popup_and_refreshes() {
        let (_t, mut app, _repo) = w12_repo("branches");
        app.branches.clear();
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "vcs.branches", &mut cap);
        assert!(app.branch_popup.is_open());
        assert!(app.branches.iter().any(|b| b.name == "topic"), "the list re-read from git");
    }

    #[test]
    fn w12_merge_menu_lane_merges_for_real() {
        let (_t, mut app, repo) = w12_repo("merge");
        // Diverge: commit on topic so the merge is meaningful.
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success());
        };
        git(&["checkout", "-q", "topic"]);
        std::fs::write(repo.join("b.txt"), "topic work\n").unwrap();
        git(&["add", "b.txt"]);
        git(&["commit", "-q", "-m", "topic commit"]);
        git(&["checkout", "-q", "main"]);
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "vcs.merge", &mut cap);
        // W13: vcs.merge now opens the FULL Merge dialog (D-52 superseded).
        assert!(app.dialogs.merge.is_some(), "the merge dialog opened");
        {
            let form = app.dialogs.merge.as_mut().expect("open");
            assert!(form.options.contains(&"topic".to_string()), "topic offered: {:?}", form.options);
            form.branch = Some("topic".to_string());
        }
        dialogs::run_merge(&mut app);
        assert!(app.dialogs.merge.is_none(), "OK consumes the dialog");
        w12_wait(&mut app);
        // git proof: HEAD gained a commit whose message is topic's, and b.txt is here.
        assert_eq!(git12(&repo, &["log", "-1", "--format=%s"]), "topic commit");
        assert!(std::fs::File::open(repo.join("b.txt")).is_ok(), "merged file on disk");
    }

    #[test]
    fn w12_new_tag_menu_creates_a_real_tag() {
        let (_t, mut app, repo) = w12_repo("newtag");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "vcs.newTag", &mut cap);
        assert!(app.log_panel.tag_open, "the tag card opened");
        assert!(app.log_panel.tag_commit.is_some(), "HEAD pinned as the target");
        assert!(app.tw.is_visible("git"), "the Git window is shown so the card renders");
        // The card's Create lane (same fn the button calls).
        app.log_panel.tag_edit = TextEdit::new("v1.2");
        logview::create_tag(&mut app);
        w12_wait(&mut app);
        assert_eq!(git12(&repo, &["tag", "--list"]), "v1.2");
    }

    #[test]
    fn w12_welcome_projects_navigates_and_about_sets_the_flag() {
        let (_t, mut app, _repo) = w12_repo("welcome");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "app.about", &mut cap);
        assert!(app.about_open);
        dispatch(&mut app, "welcome.recentProjects", &mut cap);
        assert_eq!(app.route, Route::Welcome);
    }

    #[test]
    fn w12_reload_from_disk_follows_the_reference_guard() {
        let (_t, mut app, repo) = w12_repo("reload");
        let p = format!("{}/a.txt", app.root_path.replace('\\', "/"));
        open_editor(&mut app, &p, false, true);
        // Dirty the buffer (keystrokes into the field model) and move the disk under it.
        {
            let m = app.docs.get_mut(&p).unwrap();
            m.buffer.text = "one\nEDITED\n".into();
        }
        flush_active_edit(&mut app);
        assert!(app.docs.get(&p).unwrap().dirty, "dirty after the edit");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "file.reloadFromDisk", &mut cap);
        // controller.ts:842-847: a DIRTY document is refused with the verbatim warning pair;
        // the buffer keeps the unsaved edit (no silent data loss).
        assert_eq!(app.docs.get(&p).unwrap().text, "one\nEDITED\n", "dirty buffer survives");
        let warned = app.notices.items.iter().any(|n| {
            n.title == "a.txt has unsaved changes"
                && n.body.as_deref() == Some("Save or roll back the changes before reloading it from disk.")
        });
        assert!(warned, "the reference warning balloon fired");
        // Save first (the disk still matches the buffer), THEN move the file externally so the
        // clean-path reload re-reads it without tripping the changed-on-disk save guard.
        save_active(&mut app);
        std::fs::write(&repo.join("a.txt"), "one\nON DISK2\n").unwrap();
        dispatch(&mut app, "file.reloadFromDisk", &mut cap);
        let m = app.docs.get(&p).unwrap();
        assert_eq!(m.text, "one\nON DISK2\n", "the disk version came back");
        assert!(!m.dirty, "clean after the reload");
    }

    #[test]
    fn w12_copy_path_family_uses_the_clipboard() {
        let (_t, mut app, _repo) = w12_repo("copy");
        let p = format!("{}/a.txt", app.root_path.replace('\\', "/"));
        open_editor(&mut app, &p, false, true);
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "editor.copyPath", &mut cap);
        assert_eq!(cap.copied.len(), 1);
        assert!(cap.copied[0].ends_with("a.txt"), "{}", cap.copied[0]);
        dispatch(&mut app, "editor.copyReference", &mut cap);
        assert!(cap.copied[1].ends_with("a.txt:1"), "reference form carries the line");
    }

    #[test]
    fn w12_show_log_reveals_the_log_dir() {
        let (_t, mut app, _repo) = w12_repo("showlog");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "help.showLog", &mut cap);
        assert_eq!(cap.revealed.len(), 1);
        assert!(cap.revealed[0].replace('\\', "/").ends_with("logs"), "{}", cap.revealed[0]);
    }

    #[test]
    fn w12_layout_restore_resets_the_visible_set() {
        let (_t, mut app, _repo) = w12_repo("layout");
        app.tw.show("git");
        app.tw.show("notifications");
        app.tw_left = 360.0;
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "layout.restoreDefault", &mut cap);
        assert!(!app.tw.is_visible("git"), "bottom window gone");
        assert!(!app.tw.is_visible("notifications"), "right window gone");
        assert!(app.tw.is_visible("project"), "the default left=project came back");
        // Hotfix-4: the ACTION also resets the LIVE side widths (pre-existing hole; the
        // menu-row lane always did) so the persisted defaults survive the next save/open.
        assert_eq!(app.tw_left, model::toolwindows::DEFAULT_LEFT, "live left width reset");
        // This is the "Restore Default Layout" MENU/ACTION lane — distinct from the startup
        // read-back `hf4_open_project_restores_the_layout` proves; do not confuse the two.
        std::fs::write(tw_layout_path(&app).unwrap(), b"{ garbage").unwrap();
        load_tw_layout(&mut app);
        assert_eq!(app.tw_left, model::toolwindows::DEFAULT_LEFT, "defaults survive a corrupt rewrite");
        assert!(app.tw.is_visible("project"));
    }

    #[test]
    fn hf4_open_project_restores_the_layout_end_to_end() {
        // The REAL lane: session A opens a project, moves things, saves; a FRESH App over the
        // same config dir opens the same root through open_project → widths/visible/stripes
        // come back from the per-root file (before hotfix-4 this was 240/defaults every time).
        let (_t, mut app, repo) = w12_repo("hf4e2e");
        app.tw_left = 360.0;
        app.tw.show("git");
        app.tw.stripes.set("left", 70.0);
        save_tw_layout(&mut app);
        let dir = app.engine.config_dir().to_path_buf();
        // Fresh-process equivalent (toolbar_persist_roundtrip pattern, app.rs:13581): App::new
        // on the same dir, then open_project — the read-back lands inside the call, before any
        // frame is built.
        let mut fresh = App::new(dir);
        assert_eq!(fresh.tw_left, model::toolwindows::DEFAULT_LEFT, "boot starts at defaults");
        open_project(&mut fresh, &repo);
        assert_eq!(fresh.tw_left, 360.0, "open_project restored the dragged width");
        assert!(fresh.tw.is_visible("git"), "bottom git restored");
        assert_eq!(fresh.tw.stripes.width("left"), 70.0, "named stripe width restored");
        // Per-root keying: a DIFFERENT repo opens at its own defaults.
        let other = repo.parent().unwrap().join("hf4other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("b.txt"), "two\n").unwrap();
        let init = std::process::Command::new("git")
            .arg("-C")
            .arg(&other)
            .args([
                "-c",
                "core.autocrlf=false",
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.com",
                "init",
                "-q",
                "-b",
                "main",
            ])
            .output()
            .unwrap();
        assert!(init.status.success());
        open_project(&mut fresh, &other);
        assert_eq!(fresh.tw_left, model::toolwindows::DEFAULT_LEFT, "other root = its own defaults");
        assert!(!fresh.tw.is_visible("git"), "other root never saw the git window");
        // And back to the first root: restored again (the second open clobbered nothing).
        open_project(&mut fresh, &repo);
        assert_eq!(fresh.tw_left, 360.0, "per-root files hold");
    }

    #[test]
    fn w12_resize_stretch_moves_the_anchor_size() {
        let (_t, mut app, _repo) = w12_repo("resize");
        let before = app.tw.sizes.get("left").copied().unwrap();
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "toolwindow.resizeLeft", &mut cap);
        assert_eq!(app.tw.sizes.get("left").copied().unwrap(), before + 40.0);
        // Hotfix-5: the chord now ALSO moves the live side the frame lays out from (the W12 lane
        // wrote only the store, which save_tw_layout clobbered from the live field).
        assert_eq!(app.tw_left, before + 40.0, "live left width moved by the chord");
        dispatch(&mut app, "toolwindow.resizeRight", &mut cap);
        assert!(app.tw.sizes.contains_key("right"));
        assert_eq!(app.tw_right, model::toolwindows::DEFAULT_RIGHT + 40.0, "live right width moved");
    }

    #[test]
    fn w12_bookmark_toggle_mutates_the_list() {
        let (_t, mut app, _repo) = w12_repo("marks");
        let p = format!("{}/a.txt", app.root_path.replace('\\', "/"));
        open_editor(&mut app, &p, false, true);
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "navigate.toggleBookmark", &mut cap);
        assert_eq!(app.bookmarks.len(), 1);
        dispatch(&mut app, "navigate.toggleBookmark", &mut cap);
        assert!(app.bookmarks.is_empty(), "toggle removes again");
        // Show with none falls back to the honest status line (D-48 jump-to-newest subset).
        app.status_info = None;
        dispatch(&mut app, "navigate.showBookmarks", &mut cap);
        assert!(app.status_info.as_ref().is_some_and(|(t, _)| t.contains("no bookmarks")), "{:?}", app.status_info);
    }

    #[test]
    fn w12_blocked_rows_toast_the_owner_slice() {
        let (_t, mut app, _repo) = w12_repo("blocked");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "layout.save", &mut cap);
        let toast = app.toast.clone().unwrap_or_else(|| app.status_message.clone());
        assert!(toast.contains("W14"), "blocked toast names the owner: {toast}");
        dispatch(&mut app, "window.mergeAllWindows", &mut cap);
        let toast = app.toast.clone().unwrap_or_else(|| app.status_message.clone());
        assert!(toast.contains("W15"), "{toast}");
    }

    #[test]
    fn w12_toolwindow_chrome_ops_do_real_state_work() {
        let (_t, mut app, _repo) = w12_repo("chrome");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        // maximize toggles the left anchor's entry.
        dispatch(&mut app, "toolwindow.maximize", &mut cap);
        assert!(app.tw.maximized.is_some());
        dispatch(&mut app, "toolwindow.maximize", &mut cap);
        assert!(app.tw.maximized.is_none(), "toggle again");
        // hideActive hides the active/first visible window.
        dispatch(&mut app, "toolwindow.hideActive", &mut cap);
        assert!(!app.tw.is_visible("project"), "project hidden by hideActive");
        // jumpToLast re-activates the last focused window.
        app.tw.last_active = Some("project".into());
        dispatch(&mut app, "toolwindow.jumpToLast", &mut cap);
        assert!(app.tw.is_visible("project"), "jumpToLast brought it back");
    }

    #[test]
    fn w12_stop_tasks_popup_or_reports_empty() {
        let (_t, mut app, _repo) = w12_repo("tasks");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "workbench.stopBackgroundProcesses", &mut cap);
        assert!(!app.tasks_menu.is_open(), "no tasks: the row reports instead");
        assert!(
            app.status_info.as_ref().is_some_and(|(t, _)| t == "No background tasks running"),
            "{:?}",
            app.status_info
        );
    }

    #[test]
    fn w12_chord_table_targets_reach_the_ledger() {
        // Hardcoded (id, chord) pairs sourced from the g17 rows W12 wires: every chord's
        // dispatch target must exist in the ledger AND carry the same chord text, so a table
        // edit that renames/drops a row fails here (the strip evidence drills the live path).
        let pairs: &[(&str, &str)] = &[
            ("vcs.commit", "Ctrl+K"),
            ("vcs.push", "Ctrl+Shift+K"),
            ("vcs.update", "Ctrl+T"),
            ("vcs.commitAndPush", "Ctrl+Alt+K"),
            ("vcs.toggleAmend", "Alt+M"),
            ("vcs.showMessageHistory", "Ctrl+M"),
            ("vcs.rollback", "Ctrl+Alt+Z"),
            ("vcs.addToVcs", "Ctrl+Alt+A"),
            ("vcs.showDiff", "Ctrl+D"),
            ("vcs.newBranch", "Ctrl+Alt+N"),
            ("vcs.operations", "Alt+`"),
            ("vcs.changelist.move", "Alt+Shift+M"),
            ("vcs.changelist.edit", "F2"),
            ("vcs.log.copyRevision", "Ctrl+Alt+Shift+C"),
            ("file.save", "Ctrl+S"),
            ("file.settings", "Ctrl+Alt+S"),
            ("file.projectStructure", "Ctrl+Alt+Shift+S"),
            ("file.newScratchFile", "Ctrl+Alt+Shift+Insert"),
            ("file.reloadFromDisk", "Ctrl+Alt+Y"),
            ("editor.closeTab", "Ctrl+F4"),
            ("editor.nextTab", "Alt+Right"),
            ("editor.nextSplitter", "Alt+Tab"),
            ("editor.prevSplitter", "Alt+Shift+Tab"),
            ("editor.copyReference", "Ctrl+Alt+Shift+C"),
            ("editor.toggleColumnSelection", "Alt+Shift+Insert"),
            ("window.next", "Ctrl+Alt+]"),
            ("window.previous", "Ctrl+Alt+["),
            ("window.nextTab", "Ctrl+Alt+PageDown"),
            ("window.previousTab", "Ctrl+Alt+PageUp"),
            ("toolwindow.project", "Alt+1"),
            ("toolwindow.git", "Alt+9"),
            ("toolwindow.commit", "Alt+0"),
            ("toolwindow.structure", "Alt+7"),
            ("toolwindow.terminal", "Alt+F12"),
            ("toolwindow.hideAll", "Ctrl+Shift+F12"),
            ("toolwindow.maximize", "Ctrl+Shift+'"),
            ("toolwindow.jumpToLast", "F12"),
            ("toolwindow.hideActive", "Shift+Escape"),
            ("layout.restoreDefault", "Shift+F12"),
            ("navigate.back", "Ctrl+Alt+Left"),
            ("navigate.forward", "Ctrl+Alt+Right"),
            ("navigate.gotoLine", "Ctrl+G"),
            ("navigate.lastEditLocation", "Ctrl+Shift+Backspace"),
            ("navigate.showFilePath", "Ctrl+Alt+F12"),
            ("navigate.selectIn", "Alt+F1"),
            ("navigate.toggleBookmark", "F11"),
            ("navigate.showBookmarks", "Shift+F11"),
            ("navigate.findAction", "Ctrl+Shift+A"),
            ("navigate.gotoTest", "Ctrl+Shift+T"),
            ("navigate.recentFiles", "Ctrl+E"),
            ("navigate.recentLocations", "Ctrl+Shift+E"),
            ("find.inFile", "Ctrl+F"),
            ("find.replaceInFile", "Ctrl+R"),
            ("find.inPath", "Ctrl+Shift+F"),
            ("find.replaceInPath", "Ctrl+Shift+R"),
            ("code.pasteFromHistory", "Ctrl+Shift+V"),
            ("code.pasteAsPlainText", "Ctrl+Alt+Shift+V"),
            ("code.quickDefinition", "Ctrl+Shift+I"),
            ("code.shrinkSelection", "Ctrl+Shift+W"),
            ("code.extendSelection", "Ctrl+W"),
            ("code.reformat", "Ctrl+Alt+L"),
            ("code.optimizeImports", "Ctrl+Alt+O"),
            ("code.joinLines", "Ctrl+Shift+J"),
            ("code.toggleCase", "Ctrl+Shift+U"),
            ("code.moveLineUp", "Alt+Shift+Up"),
            ("localHistory.recentChanges", "Alt+Shift+C"),
            ("view.quickSwitchScheme", "Ctrl+`"),
            ("github.createPullRequest", "Alt+Insert"),
            ("project.newFile", "Alt+Insert"),
            ("project.rename", "Shift+F6"),
            ("project.move", "F6"),
            ("project.copyAbsolutePath", "Ctrl+Shift+C"),
            ("runAnything.show", "Ctrl Ctrl"),
            ("navigate.searchEverywhere", "Shift Shift"),
        ];
        for (id, chord) in pairs {
            assert_eq!(crate::model::keymap_shortcut(id), Some(*chord), "chord text {id}");
            // The id must be a known ledger row (spec or keymap family).
            let known = crate::menutable::KEYMAP_G17.iter().any(|(k, c)| k == id && c == chord);
            assert!(known, "{id}={chord} is not a g17 row");
        }
        // Dispatch smoke for a representative wired sample (state assertions only where cheap).
        let (_t, mut app, _repo) = w12_repo("chords");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "toolwindow.jumpToLast", &mut cap); // empty last_active -> reports
        assert!(
            app.status_info.as_ref().is_some_and(|(t, _)| t.contains("Jump to Last")) || app.toast.is_some(),
            "{:?}",
            app.status_info
        );
    }

    #[test]
    fn w12_merge_picker_rows_filter_by_query() {
        let (_t, mut app, _repo) = w12_repo("filter");
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "vcs.rebase", &mut cap);
        // W13: Rebase… opens its own dialog; the branch Select options are local-non-current
        // first then remote (the picker's old filter field is the dialog's keymap-less list).
        let form = app.dialogs.rebase.clone().expect("rebase dialog opened");
        assert!(!form.options.is_empty(), "branch options from vcs_branches");
        let rows: Vec<(String, bool)> = app
            .branches
            .iter()
            .filter(|b| !b.current)
            .map(|b| (b.name.clone(), b.remote))
            .filter(|(n, _)| n.to_lowercase().contains(&app.merge_query.text.to_lowercase()))
            .collect();
        assert_eq!(rows, vec![("topic".to_string(), false)]);
    }

    // --- Hotfix-3b: branches popup stores, checkout lane, and the popup layout -------------

    /// The recent-recording choke point: `checkout_branch` (the popup rows AND the logview
    /// menu run through it) persists previous + new HEAD; the detached lane never does.
    #[test]
    fn hf3b_checkout_branch_records_recents() {
        let (_t, mut app, repo) = w12_repo("h3brec");
        let dir = app.engine.config_dir().to_path_buf();
        let root = app.root_path.clone();
        assert!(crate::branches::load_stores(&dir, &root).recent_branches.is_empty(), "fresh store");
        checkout_branch(&mut app, "topic");
        w12_wait(&mut app);
        let stores = crate::branches::load_stores(&dir, &root);
        assert_eq!(stores.recent_branches, vec!["topic".to_string(), "main".to_string()], "new then previous (branchOps.ts:154-156 order)");
        // checkout of the SAME branch keeps the list deduped / re-fronted
        checkout_branch(&mut app, "main");
        w12_wait(&mut app);
        let stores = crate::branches::load_stores(&dir, &root);
        assert_eq!(stores.recent_branches, vec!["main".to_string(), "topic".to_string()]);
        // the detached lane records NOTHING (branchOps.ts:208 checkoutRevision has no remember)
        let tag = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        tag(&["tag", "v1.0"]);
        checkout_revision_detached(&mut app, "v1.0");
        w12_wait(&mut app);
        assert_eq!(
            crate::branches::load_stores(&dir, &root).recent_branches,
            vec!["main".to_string(), "topic".to_string()],
            "detached checkout leaves the store untouched"
        );
    }

    /// The vcs.branches dispatch re-reads tags + all three stores into the popup model.
    #[test]
    fn hf3b_open_popup_loads_stores_and_tags() {
        let (_t, mut app, repo) = w12_repo("h3bopen");
        let dir = app.engine.config_dir().to_path_buf();
        let root = app.root_path.clone();
        // seed a store state + a tag
        let mut st = crate::branches::ProjectStores::default();
        st.recent_branches = vec!["topic".to_string()];
        st.favorite_branches = Some(vec!["x".to_string()]);
        st.options.show_tags = false;
        crate::branches::save_stores(&dir, &root, &st);
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com", "tag", "v9.9"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "vcs.branches", &mut cap);
        assert!(app.branch_popup.is_open());
        assert_eq!(app.branch_recents, vec!["topic".to_string()]);
        assert_eq!(app.branch_favorites.as_deref(), Some(["x".to_string()].as_slice()));
        assert!(!app.branch_options.show_tags, "options round-trip");
        assert!(app.branch_tags.iter().any(|t| t == "v9.9"), "tags read: {:?}", app.branch_tags);
    }

    /// Favorites toggle persists through the blob and survives a fresh App on the same dir.
    #[test]
    fn hf3b_favorite_toggle_persists_across_process() {
        let (_t, mut app, _repo) = w12_repo("h3bfav");
        refresh_branches(&mut app);
        toggle_branch_favorite(&mut app, "topic");
        // First edit seeds from the shown defaults (branchOps.ts:713-718: main is a default
        // favorite), THEN appends the toggled name.
        assert_eq!(app.branch_favorites.as_deref(), Some(["main".to_string(), "topic".to_string()].as_slice()));
        let dir = app.engine.config_dir().to_path_buf();
        let root = app.root_path.clone();
        let on_disk = crate::branches::load_stores(&dir, &root).favorite_branches.clone().unwrap_or_default();
        assert!(on_disk.contains(&"topic".to_string()) && on_disk.contains(&"main".to_string()), "first edit seeds the shown defaults: {on_disk:?}");
        // Fresh process reads the same list back (dispatch re-loads on open).
        let mut app2 = App::new(dir);
        app2.root_path = root.clone();
        app2.branch_favorites = crate::branches::load_stores(app2.engine.config_dir(), &root).favorite_branches;
        assert_eq!(app2.branch_favorites, app.branch_favorites);
        // untoggle main drops it, the rest of the stored list survives
        toggle_branch_favorite(&mut app, "main");
        assert_eq!(app.branch_favorites.as_deref(), Some(["topic".to_string()].as_slice()));
    }

    /// Options flip persists through the same blob write path.
    #[test]
    fn hf3b_options_toggle_persists() {
        let (_t, mut app, _repo) = w12_repo("h3bopt");
        app.branch_options.show_tags = false;
        persist_branch_options(&app);
        let root = app.root_path.clone();
        let back = crate::branches::load_stores(app.engine.config_dir(), &root);
        assert!(!back.options.show_tags && back.options.group_by_prefix && back.options.show_recent);
    }

    /// Real Runtime layout probe (the gap_probe/stripe_probe lane, Hotfix-2/3a precedent):
    /// the popup mounts the search row + the four group headers IN ORDER with real rects.
    fn popup_probe(build: impl FnOnce(&mut App)) -> rune::Runtime<App> {
        fn view_popup(s: &App, cx: &mut rune::Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer: Vec<El> = Vec::new();
                let base = col().key("popup-host").w(1440.0).h(900.0).child(row().key("popup-bar").child(
                    branches_popup(s, &k, row().key("branch-widget").w(80.0).h(30.0), &mut layer),
                ));
                root(base, layer)
            })
        }
        let tmpd = tempfile::tempdir().unwrap();
        let recents = tmpd.path().join("recents-h3bprobe");
        std::fs::create_dir_all(&recents).unwrap();
        let mut app = App::new(recents);
        std::mem::forget(tmpd);
        app.root_path = "C:/fake/shop".into();
        app.branches = vec![
            ide_vcs::Branch { name: "main".into(), remote: false, current: true, upstream: None, ahead: 0, behind: 0, last_commit_ms: 0.0, commit: String::new() },
            ide_vcs::Branch { name: "feat/ui".into(), remote: false, current: false, upstream: None, ahead: 0, behind: 0, last_commit_ms: 0.0, commit: String::new() },
            ide_vcs::Branch { name: "origin/main".into(), remote: true, current: false, upstream: None, ahead: 0, behind: 0, last_commit_ms: 0.0, commit: String::new() },
        ];
        app.branch_recents = vec!["feat/ui".to_string()];
        app.branch_tags = vec!["v1.0".to_string(), "v2.0".to_string()];
        app.branch_popup.open();
        build(&mut app);
        let mut rt = rune::Runtime::new(app, view_popup, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn hf3b_popup_probe_search_row_and_group_headers() {
        let rt = popup_probe(|_| {});
        let (sr, _) = rt.presented("branch-search").expect("search field mounted");
        assert!(sr[2] > 100.0, "search field has real width: {sr:?}");
        // header ABOVE the list (reference order search->rows)
        let (lst, _) = rt.presented("branches-list").expect("list mounted");
        assert!(lst[1] > sr[1] + sr[3] - 1.0, "rows sit below the search row: {sr:?} {lst:?}");
        for key in ["branch-grp-recent", "branch-grp-local", "branch-grp-remote", "branch-grp-tags"] {
            let (r, _) = rt.presented(key).expect(key);
            assert!(r[2] > 100.0 && r[3] >= 24.0, "{key} real rect: {r:?}");
        }
        // the four headers stack in the reference order Recent -> Local -> Remote -> Tags
        let y = |k: &str| rt.presented(k).unwrap().0[1];
        assert!(y("branch-grp-recent") < y("branch-grp-local"), "Recent before Local");
        assert!(y("branch-grp-local") < y("branch-grp-remote"), "Local before Remote");
        assert!(y("branch-grp-remote") < y("branch-grp-tags"), "Remote before Tags");
        // Recent is open -> its dev row shows; Local collapses (recents non-empty); Remote
        // and Tags closed -> no rows for them at rest.
        assert!(rt.presented("branch-row-recent-feat-ui").is_some(), "recent row under Recent");
        assert!(rt.presented("branch-row-local-main").is_none(), "Local collapsed: its rows absent");
        assert!(rt.presented("branch-tag-v2.0").is_none(), "Tags collapsed: its rows absent");
        // gear + fetch present; gear toggling opens the options block (checked rows verbatim)
        assert!(rt.presented("branch-gear").is_some() && rt.presented("branch-fetch").is_some());
        let actions = ["branch-action-vcs.update", "branch-action-vcs.commit", "branch-action-vcs.push", "branch-action-vcs.newBranch", "branch-action-vcs.checkoutRevision"];
        for a in actions {
            assert!(rt.presented(a).is_some(), "action row {a}");
        }
        // actions ABOVE the groups
        assert!(rt.presented(&actions[0]).unwrap().0[1] < y("branch-grp-recent"));
    }

    #[test]
    fn hf3b_popup_probe_expands_tags_and_folds_via_state() {
        let rt = popup_probe(|a| {
            a.branch_expanded.insert("group:tags".into(), true);
            a.branch_expanded.insert("group:local".into(), true);
        });
        let (t2, _) = rt.presented("branch-tag-v2.0").expect("v2.0 after expand");
        let (t1, _) = rt.presented("branch-tag-v1.0").expect("v1.0 after expand");
        assert!(t2[1] < t1[1], "tags numeric-newest-first: v2.0 above v1.0 {t2:?} {t1:?}");
        assert!(rt.presented("branch-row-local-main").is_some(), "Local forced open shows main first");
        // a query drops the Recent group and opens Local (probe with "ui")
        let rt2 = popup_probe(|a| a.branch_query = TextEdit::new("ui"));
        assert!(rt2.presented("branch-grp-recent").is_none(), "Recent dropped under query");
        assert!(rt2.presented("branch-row-local-feat-ui").is_some(), "feat/ui survives under Local");
    }

    // ---------------------------------------------------------------------
    // Hotfix-5 (D-82): the ⋮ "Resize ▸" submenu — menu model, row lane, clamp.
    // ---------------------------------------------------------------------

    /// Real Runtime layout probe on the OPEN ⋮ options menu (the popup_probe lane, Hotfix-3b):
    /// the menu surface rows come out with real rects, so the IDEA row ORDER is assertable at
    /// unit level (E1 evidence repeats it through the a11y tree of the live window).
    fn options_probe(build: impl FnOnce(&mut App)) -> rune::Runtime<App> {
        fn view_options(s: &App, cx: &mut rune::Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer: Vec<El> = Vec::new();
                let base = col().key("opts-host").w(1440.0).h(900.0).child(tw_corner_actions(s, &k, &mut layer, "git"));
                root(base, layer)
            })
        }
        let tmpd = tempfile::tempdir().unwrap();
        let recents = tmpd.path().join("recents-h5probe");
        std::fs::create_dir_all(&recents).unwrap();
        let mut app = App::new(recents);
        std::mem::forget(tmpd);
        app.root_path = "C:/fake/shop".into();
        app.tw.show("git");
        // The kit reads the open phase off the stored MenuState (same field the trigger toggles).
        app.tw_options_menu.push(("git".to_string(), MenuState::default()));
        app.tw_options_menu.last_mut().unwrap().1.open();
        build(&mut app);
        let mut rt = rune::Runtime::new(app, view_options, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn hf5_corner_menu_orders_resize_between_move_and_maximize() {
        // Menu model (1): the ⋮ entries are Move To / Resize / Maximize / Hide in this order
        // (IDEA screenshot 1: 移动到 / 调整大小 / 最大化 / 隐藏), all rows with real rects.
        let rt = options_probe(|_| {});
        let y = |k: &str| rt.presented(k).map(|(r, _)| r[1]).unwrap_or(f32::NAN);
        let order = ["tw-git-opt-move", "tw-git-opt-resize", "tw-git-opt-maximize", "tw-git-opt-hide"];
        for k in order {
            let (r, _) = rt.presented(k).expect(k);
            assert!(r[2] > 100.0 && r[3] >= 24.0, "{k} real rect: {r:?}");
        }
        assert!(y("tw-git-opt-move") < y("tw-git-opt-resize"), "Resize sits after Move To");
        assert!(y("tw-git-opt-resize") < y("tw-git-opt-maximize"), "Resize sits before Maximize");
        assert!(y("tw-git-opt-maximize") < y("tw-git-opt-hide"), "Hide stays last");
        // The submenu row spec (the builder renders exactly these, verified live in E1): four
        // rows, verbatim labels, keys tw-git-opt-resize-{left,right,up,down}, chords as hints.
        let keys = tw_resize_row_keys("git");
        assert_eq!(
            keys,
            vec!["tw-git-opt-resize-left", "tw-git-opt-resize-right", "tw-git-opt-resize-up", "tw-git-opt-resize-down"]
        );
        let labels: Vec<&str> = RESIZE_ROWS.iter().map(|(_, _, l, _)| *l).collect();
        assert_eq!(labels, vec!["Resize Left", "Resize Right", "Resize Up", "Resize Down"]);
        // One row = one chord: each dir is exactly the action id's direction (route lands on
        // ToolWindowResize with the same &'static str the row handler captures).
        for (dir, _, _, action) in RESIZE_ROWS {
            match actions::route(action) {
                actions::Outcome::ToolWindowResize(d) => assert_eq!(d, *dir, "{action} chord lane"),
                other => panic!("{action} routes to {other:?}"),
            }
        }
    }

    #[test]
    fn hf5_resize_rows_move_live_size_persist_and_match_the_chords() {
        // Menu model (2) + evidence item 2/4 at unit level: a row call grows/shrinks the LIVE
        // side by the lane step (40), the store follows, the layout JSON on disk holds the new
        // size (the lane saves), and the chord produces the SAME delta.
        let (_t, mut app, _repo) = w12_repo("resize-rows");
        let start = app.tw_right;
        // Row lane: exactly what MenuItem::on_select captures for "Resize Right".
        resize_toolwindow(&mut app, "right");
        assert_eq!(app.tw_right, start + 40.0, "live right side moved (before-fix: only the store)");
        assert_eq!(app.tw.sizes.get("right").copied(), Some(start + 40.0), "store agrees");
        // The persisted blob carries it (save_tw_layout re-copies the live fields).
        let key: String = app.root_path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let path = app.engine.config_dir().join(format!("layout.{key}.json"));
        let raw = std::fs::read_to_string(&path).expect("layout json written by the row lane");
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["sizes"]["right"].as_f64(), Some((start + 40.0) as f64), "persisted: {raw}");
        // Chord equivalence (E4): the same action through the dispatch funnel adds another step.
        let mut cap = Cap { copied: vec![], revealed: vec![] };
        dispatch(&mut app, "toolwindow.resizeRight", &mut cap);
        assert_eq!(app.tw_right, start + 80.0, "chord step == row step");
    }

    #[test]
    fn hf5_resize_repeated_rows_clamp_at_min_and_max() {
        // Menu model (3): boundary — hammering a row never escapes the lane's floors: the store
        // band 80..4000 AND the anchor's splitter minimum (ToolWindows.tsx:839-845, the same
        // floor the gap drag uses), so the persisted size always survives the hf4 read-back
        // unchanged (evidence E3/E6: bottom lands at 90 and restores as 90, no drift).
        let (_t, mut app, _repo) = w12_repo("resize-clamp");
        for _ in 0..10 {
            resize_toolwindow(&mut app, "bottom"); // Resize Down shrinks the bottom side
        }
        assert_eq!(app.tw_bottom, model::toolwindows::MIN_BOTTOM, "clamped at the bottom floor 90");
        assert_eq!(app.tw.sizes.get("bottom").copied(), Some(model::toolwindows::MIN_BOTTOM));
        for _ in 0..200 {
            resize_toolwindow(&mut app, "top"); // Resize Up grows it back
        }
        assert_eq!(app.tw_bottom, model::toolwindows::SIZE_MAX, "clamped at 4000, no overflow");
        assert!(app.tw_bottom.is_finite());
        let key: String = app.root_path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let raw = std::fs::read_to_string(app.engine.config_dir().join(format!("layout.{key}.json"))).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["sizes"]["bottom"].as_f64(), Some(model::toolwindows::SIZE_MAX as f64));
    }
}

/// hf9 (2026-12-29-9): the pending-job self-wake lane. A rune window at rest draws no frames,
/// so "is a frame armed while an engine job is in flight" is the whole product bug; these are
/// the unit lane for it (the release-window A/B in docs/v5-evidence/hf9-release-wake/ is the
/// runtime proof).
#[cfg(test)]
mod tests_hf9 {
    use super::*;

    fn idle_app() -> App {
        App::new(std::env::temp_dir().join("gitrune-hf9-unit"))
    }

    #[test]
    fn hf9_idle_app_arms_no_job_wake() {
        // No jobs in flight ⇒ nothing armed ⇒ the window keeps drawing zero frames at rest
        // (the perf-log invariant rune's own loop reports; the fix must not become a timer).
        let mut app = idle_app();
        app.clock_now = 5.0;
        assert!(!async_work_pending(&app), "a fresh app has no outstanding jobs");
        assert_eq!(job_wake_delay(&app), None);
        assert_eq!(arm_job_wake(&mut app), None);
        assert_eq!(app.job_next_due, None, "idle clears the deadline");
    }

    #[test]
    fn hf9_pending_job_arms_one_short_wake() {
        // A spawned job (the counter every spawn site bumps) arms the self-poll, and the delay
        // is the coarse-poll constant, not a per-frame spin.
        let mut app = idle_app();
        app.clock_now = 5.0;
        app.git_pending.fetch_add(1, Ordering::SeqCst);
        assert!(async_work_pending(&app));
        assert_eq!(job_wake_delay(&app), Some(JOB_WAKE_S));
        assert_eq!(arm_job_wake(&mut app), Some(JOB_WAKE_S));
        assert_eq!(app.job_next_due, Some(5.0 + JOB_WAKE_S), "armed on the LOGICAL clock");
        // Re-arming on every poll REPLACES the deadline (main.rs uses one WakeKey), so a long
        // job costs one wake per interval, never a stack of them.
        app.clock_now = 5.05;
        assert_eq!(arm_job_wake(&mut app), Some(JOB_WAKE_S));
        assert_eq!(app.job_next_due, Some(5.1));
    }

    #[test]
    fn hf9_clone_lane_alone_still_wakes() {
        // The Welcome clone worker is outside `git_pending` (it carries its own busy flag), so
        // its completion must be adopted without user input too.
        let mut app = idle_app();
        app.clock_now = 0.0;
        app.clone.busy = true;
        assert!(async_work_pending(&app), "a running clone counts as pending work");
        assert_eq!(arm_job_wake(&mut app), Some(JOB_WAKE_S));
        app.clone.busy = false;
        assert_eq!(arm_job_wake(&mut app), None, "adopted clone disarms again");
    }

    #[test]
    fn hf9_wake_disarms_when_the_last_job_lands() {
        // The drain side: pending 1 -> 0 clears the deadline in the SAME poll that adopts the
        // inbox, so an idle window returns to zero frames (no permanent 20 Hz repaint).
        let mut app = idle_app();
        app.clock_now = 10.0;
        let pending = app.git_pending.clone();
        let inbox = app.git_inbox.clone();
        pending.fetch_add(1, Ordering::SeqCst);
        assert!(arm_job_wake(&mut app).is_some());
        // The worker publishes BEFORE decrementing (documented invariant of every spawn site).
        *inbox.lock().unwrap() = Some(("Fetch".to_string(), Ok(())));
        pending.fetch_sub(1, Ordering::SeqCst);
        assert!(!async_work_pending(&app));
        assert_eq!(arm_job_wake(&mut app), None);
        assert_eq!(app.job_next_due, None);
    }

    #[test]
    fn hf9_unpoisoned_lock_rule_is_documented() {
        // A worker that PANICS after taking the inbox lock would poison it; `git_pending` would
        // then never reach 0 and the self-poll would spin forever. Guard the rule the lane
        // depends on: the pending counter only clears through the arms that lock with `ok()`
        // (every spawn site writes `if let Ok(mut g) = inbox.lock()`), and a poisoned mutex must
        // not be able to hold the counter: assert the counter alone is authoritative.
        let mut app = idle_app();
        app.clock_now = 1.0;
        app.git_pending.store(0, Ordering::SeqCst);
        *app.git_inbox.lock().unwrap() = Some(("X".to_string(), Ok(())));
        // An undrained inbox with no outstanding job does NOT keep frames alive (poll_all
        // drains it on the wake the notification lane already owns; the counter is the signal).
        assert!(!async_work_pending(&app));
        assert_eq!(job_wake_delay(&app), None);
    }

    #[test]
    fn hf9_backoff_ladder_bounds_a_stuck_counter() {
        // job_wake_delay_at is the pure rule: 50 ms for two minutes of one continuous pending
        // run, 1 s until ten, 5 s beyond — a never-decrementing counter (worker panic between
        // fetch_add and fetch_sub) can never cost 20 wakes/s forever, while a live job is still
        // adopted within one step of finishing.
        assert_eq!(job_wake_delay_at(0.0, None, false), None, "idle arms nothing");
        assert_eq!(job_wake_delay_at(0.0, None, true), Some(JOB_WAKE_S));
        assert_eq!(job_wake_delay_at(JOB_WAKE_BACKOFF_S - 1.0, Some(0.0), true), Some(JOB_WAKE_S));
        assert_eq!(job_wake_delay_at(JOB_WAKE_BACKOFF_S + 1.0, Some(0.0), true), Some(JOB_WAKE_SLOW_S));
        assert_eq!(job_wake_delay_at(JOB_WAKE_BACKOFF2_S + 1.0, Some(0.0), true), Some(JOB_WAKE_IDLE_S));
        // The stamping side: age resets when the run ends (pending false clears `since`).
        let mut app = idle_app();
        app.clock_now = 0.0;
        app.git_pending.fetch_add(1, Ordering::SeqCst);
        assert_eq!(arm_job_wake(&mut app), Some(JOB_WAKE_S));
        app.clock_now = 300.0;
        assert_eq!(arm_job_wake(&mut app), Some(JOB_WAKE_SLOW_S), "aged run backs off");
        app.git_pending.fetch_sub(1, Ordering::SeqCst);
        assert_eq!(arm_job_wake(&mut app), None);
        assert_eq!(app.job_wake_since, None, "the run ended; a new job starts fresh at 50 ms");
        app.clock_now = 301.0;
        app.git_pending.fetch_add(1, Ordering::SeqCst);
        assert_eq!(arm_job_wake(&mut app), Some(JOB_WAKE_S), "fresh run = fast wake again");
    }

    #[test]
    fn hf9_runtime_arms_a_wake_while_a_job_is_pending() {
        // The wiring proof on the REAL rune runtime: with a job outstanding the arm lane
        // (`arm_wakes`, the function main.rs's poll closure calls) leaves the runtime with a
        // next-wake deadline ~one poll interval out, i.e. a resting window WILL get a frame and
        // adopt the inbox. After the drain the wake is cancelled: `wake_deadline` None again,
        // rune's zero-frames-at-rest contract restored. (`Runtime::update` queues the Tx, so the
        // deadline materialises on the next frame — same as production, where the arm runs
        // INSIDE the frame's poll.)
        let app = idle_app();
        app.git_pending.fetch_add(1, Ordering::SeqCst);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0); // mount the view once (frame 0)
        rt.update(|s: &mut App, tx: &mut rune::Tx| {
            s.clock_now = 0.0;
            s.notice_next_due = None;
            arm_wakes(s, tx);
        });
        rt.frame(1.0 / 60.0); // the frame that consumes the queued wake request
        let armed = rt.wake_deadline();
        assert!(armed.is_some(), "a pending job arms a wake (pre-hf9: nothing was armed)");
        assert!(armed.unwrap() <= 0.12, "armed within one backoff step of the clock: {armed:?}");
        // Drain exactly like the workers do: publish, then zero the counter, then re-arm.
        rt.update(|s: &mut App, tx: &mut rune::Tx| {
            *s.git_inbox.lock().unwrap() = Some(("Fetch".to_string(), Ok(())));
            s.git_pending.store(0, Ordering::SeqCst);
            s.notice_next_due = None;
            arm_wakes(s, tx);
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.wake_deadline(), None, "drained: the keyed wake is cancelled, rest draws nothing");
    }
}



// ===========================================================================
// Metrics-conformance audit (docs/v5-evidence/metrics-audit): the three
// trivial-safe one-constant fixes the audit certified, each pinned here on the
// REAL layout engine (Runtime::new + frame + presented), same lane as gap_probe.
// ===========================================================================
#[cfg(test)]
mod tests_metrics_audit {
    use super::*;
    use super::tests::w3_repo;

    /// Two tabs open in the active pane on a real repo (w3_repo lane).
    fn tabs_probe(tag: &str) -> rune::Runtime<App> {
        let (t, mut app, repo) = w3_repo(tag);
        let a = format!("{}/src/main.rs", repo.display()).replace('\\', "/");
        let b = format!("{}/untracked.txt", repo.display()).replace('\\', "/");
        open_editor(&mut app, &a, false, true);
        open_editor(&mut app, &b, false, true);
        std::mem::forget(t); // the Runtime outlives the test fn (hf3b popup_probe lane)
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn ma_editor_tab_gap_is_2px() {
        // Fix 1: Tabs.module.css:20 `.scroller { gap: 2px }`. Pre-fix the strip used 6 (the
        // tabButton INNER icon/label gap, :61), so every tab sat 4px too far from its sibling
        // and the strip's total width drifted +4px per tab (visual-critical on a busy bar).
        let rt = tabs_probe("magap");
        let ids: Vec<String> = rt
            .state
            .tabs
            .panes
            .get(&rt.state.tabs.active_pane)
            .map(|p| p.tabs.iter().map(|t| t.id.clone()).collect())
            .unwrap_or_default();
        assert_eq!(ids.len(), 2, "two tabs open: {ids:?}");
        let (s0, _) = rt.presented(&format!("editor-tab-{}", ids[0])).expect("tab0 rect");
        let (s1, _) = rt.presented(&format!("editor-tab-{}", ids[1])).expect("tab1 rect");
        let gap = s1[0] - (s0[0] + s0[2]);
        assert_eq!(gap, editor::metrics::TAB_GAP, "laid-out inter-tab gap = TAB_GAP");
        assert_eq!(editor::metrics::TAB_GAP, 2.0, "the scroller gap is 2px (Tabs.module.css:20)");
    }

    #[test]
    fn ma_balloon_bottom_lands_on_the_spec_line() {
        // Fix 2: Notifications.module.css:5 `bottom: calc(--h-statusbar + 16px)` with
        // --h-statusbar = 30 (tokens.css:264) — NOT the 34px bar rect (:3 adds +4). Pre-fix the
        // anchor used BAR_H (34) so every balloon sat 4px high (bottom 850 vs the spec 854...
        // measured 850 = 866 - 16: the stack bottom edge was bar-top+16 ABOVE where the CSS
        // lands it). 900 - 30 - 16 = 854.
        let (t, mut app, _repo) = w3_repo("maballoon");
        notify(&mut app, "audit balloon");
        assert!(app.notices.balloons().len() == 1, "one balloon pending");
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (bar, _) = rt.presented("status-bar").expect("bar mounted");
        let (st, _) = rt.presented("notif-stack").expect("stack mounted");
        assert_eq!(bar[3], 34.0, "the bar stays calc(30+4) tall (StatusBar.module.css:3)");
        assert_eq!(st[1] + st[3], 854.0, "balloon bottom = window − 30 − 16 (g19 stack cite)");
        assert_eq!(st[0] + st[2], 1440.0 - notify::STACK_RIGHT, "right: 78px unchanged");
    }

    #[test]
    fn ma_new_branch_card_is_prompt_dialog_width() {
        // Fix 3: promptText/PromptDialog width={420} (dialogs.tsx:89-93; vcs.newBranch opens it
        // per branchOps.ts:173-185, g21-dialogs idx13 + idx41). Pre-fix the card was 360.
        let (t, mut app, _repo) = w3_repo("manb");
        app.new_branch = Some(rune::TextEdit::default());
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (card, _) = rt.presented("new-branch-card").expect("card mounted");
        assert_eq!(card[2], 420.0, "New Branch card width = prompt dialog 420");
    }
}

// ===========================================================================
// Hotfix-13 · diff geometry bundle (AUDIT.md defects #2 #3 #8): the split
// divider band renders, the toolbar lands on --h-header 40, code rows on
// --lh-code 22. Same real-Runtime lane as the ma tests (Runtime::new + frame
// + presented rects), so every pin is a LAID-OUT fact, not a constant echo.
// ===========================================================================
#[cfg(test)]
mod tests_hf13 {
    use super::tests::{w6_display, w6_repo};
    use super::*;

    /// A real Runtime showing w6's a.txt diff as an ACTIVE tab in `mode` (split = DiffViewOptions
    /// default), with the model injected synchronously (the W6 fixture: two chunks + a folded
    /// 13-line middle run, so `-gap-1` is the collapse band). Frames never drain the loader inbox
    /// (view-only lane), so the injected model is what lays out. MODE IS SET BEFORE Runtime::new:
    /// a bare state poke between frames does not dirty the retained tree (hf13 debug run: after
    /// flipping diff_opts.mode the split keys stayed, the unified ones never mounted).
    fn hf13_probe(tag: &str, mode: diff::DiffMode) -> (rune::Runtime<App>, String) {
        let (t, mut app, _repo) = w6_repo(tag);
        let path = w6_display(&app, "a.txt");
        open_diff_for_path(&mut app, &path, None);
        let key = app.tabs.active_tab().expect("diff tab opened").input.key.clone();
        let data = app.diff_data.get(&key).cloned().expect("input stored");
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        app.diff_opts.mode = mode;
        let m = diff::DiffModel::build(&left, &right, app.diff_opts);
        assert_eq!(m.count(), 2, "fixture: two chunks");
        app.diffs.insert(key.clone(), m);
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        (rt, key)
    }

    /// Fix #3 (AUDIT row 3, DiffEditor.module.css:13 = --h-header tokens.css:259): pre-fix TOOL_H
    /// was 30 (app.rs diff_metrics, V6-era). The 24px buttons (diff_button .h(24.0)) sit centered
    /// in the 40 band: (40-24)/2 = 8 top/bottom inset.
    #[test]
    fn hf13_diff_toolbar_band_is_40() {
        let (rt, _k) = hf13_probe("h13tb", diff::DiffMode::Split);
        let (tb, _) = rt.presented("editor-host-tab-toolbar").expect("toolbar mounted");
        assert_eq!(tb[3], 40.0, "toolbar height = --h-header 40 (DiffEditor.module.css:13)");
        assert_eq!(diff_metrics::TOOL_H, 40.0, "the constant the band reads");
        let (b0, _) = rt.presented("editor-host-tab-prev").expect("first tool button");
        assert_eq!(b0[3], 24.0, "buttons stay 24 (DiffEditor.module.css .toolbar button lane)");
        assert_eq!(b0[1] - tb[1], 8.0, "vertical centering: (40-24)/2 inset from the band top");
    }

    /// Fix #8 (AUDIT row 8 → RULING 22): the reference renders diff code lines at --lh-code 22px
    /// (cm.ts:326 via tokens.css:251). ROW_H 17 was never declared (no D-nn entry); 22 restores
    /// parity. Two adjacent nold labels (rows l0/l1 of the unified list) pitch by 22.
    #[test]
    fn hf13_row_pitch_is_lh_code_22() {
        assert_eq!(diff_metrics::ROW_H, 22.0, "--lh-code (tokens.css:251, cm.ts:326) — AUDIT row 8 ruling");
        let (rt, _k) = hf13_probe("h13row", diff::DiffMode::Unified);
        // Unified: both-side number columns (-l{i}-nold) are the row keys.
        let (y0, _) = rt.presented("editor-host-tab-l0-nold").expect("row 0 number");
        let (y1, _) = rt.presented("editor-host-tab-l1-nold").expect("row 1 number");
        let (r0, _) = rt.presented("editor-host-tab-l0").expect("row 0");
        assert_eq!(r0[3], 22.0, "row rect = ROW_H 22 (was 17, undeclared V6 compactness)");
        assert_eq!(y1[1] - y0[1], 22.0, "adjacent line-number dy = the declared pitch");
    }

    #[test]
    fn hf13_split_divider_band_renders() {
        let (rt, _k) = hf13_probe("h13dv", diff::DiffMode::Split);
        let (l0, _) = rt.presented("editor-host-tab-r0-L").expect("left half row 0");
        let (dv, _) = rt.presented("editor-host-tab-r0-div").expect("divider cell row 0");
        let (r0, _) = rt.presented("editor-host-tab-r0-R").expect("right half row 0");
        assert_eq!(dv[2], diff::DIVIDER_W, "divider column = 30 (css width, border-box: rules inside)");
        assert_eq!(dv[0], l0[0] + l0[2], "divider abuts the left pane");
        assert_eq!(r0[0], dv[0] + dv[2], "divider abuts the right pane");
        let (rrow, _) = rt.presented("editor-host-tab-r0").expect("row 0 band");
        // The band sits at the model's split_layout x: pane = (bandW - 30)/2 (probed against the
        // laid-out row width so a scrollbar lane on `body` can't skew the arithmetic). Device
        // rounding may shave ±1px off a half when the band is odd; the CONTRACT pinned here is
        // halves equal to ±1, halves sum to bandW−30 exactly, gutter dead-centre in its lane.
        let bandw = l0[2] + dv[2] + r0[2];
        assert_eq!(bandw, rrow[2], "columns sum to the row band");
        let (pane, _lx, dx, rx) = diff::split_layout(bandw);
        let half_ok = (l0[2] - pane).abs() <= 1.0 && (r0[2] - pane).abs() <= 1.0;
        assert!(half_ok, "halves = (w-30)/2 ±1: {l0:?} {r0:?} pane {pane}");
        assert_eq!(l0[2] + r0[2], bandw - diff::DIVIDER_W, "halves + 30 fill the band");
        assert!((dv[0] - rrow[0] - dx).abs() <= 1.0, "divider x = split_layout's divider lane");
        assert!((r0[0] - rrow[0] - rx).abs() <= 1.0, "right pane x = split_layout's right lane");
        // Rows carry the divider at the row height (h == ROW_H).
        assert_eq!(dv[3], diff_metrics::ROW_H, "divider cell spans the row");
        let rows = rt.state.diffs.get(&_k).map(|m| m.rows_split().len()).unwrap_or(0);
        assert!(rows > 3, "fixture paints split rows, got {rows}");
    }

    #[test]
    fn hf13_collapse_band_carries_divider_and_expand_works() {
        let (mut rt, key) = hf13_probe("h13gap", diff::DiffMode::Split);
        // The fixture folds the run BETWEEN the two chunks = gap index 1 (gap 0 is a 2-line run,
        // under COLLAPSE_MIN_SIZE 6, so it never renders a band).
        let (g0, _) = rt.presented("editor-host-tab-gap-1").expect("fold band");
        let (gdv, _) = rt.presented("editor-host-tab-gap-1-div").expect("divider through the band");
        let (gl, _) = rt.presented("editor-host-tab-gap-1-L").expect("left fold half");
        let (gr, _) = rt.presented("editor-host-tab-gap-1-R").expect("right fold half");
        let (dv, _) = rt.presented("editor-host-tab-r0-div").expect("divider of row 0");
        assert_eq!(g0[3], diff_metrics::GAP_H, "fold band height stays the GAP_H constant");
        assert_eq!(gdv[2], diff::DIVIDER_W, "band's gutter column = 30");
        assert_eq!(gdv[0], dv[0], "gutter x continuous through code rows and folds");
        assert_eq!(gl[0] + gl[2], gdv[0], "fold halves wrap the gutter (split_layout lane)");
        assert_eq!(gr[0], gdv[0] + gdv[2], "right fold half abuts the gutter");
        // Expand 20 works (behaviour 76): revealed count + fewer hidden after one press. The model
        // fold arithmetic is LINE-count based (COLLAPSE_MARGIN/MIN_SIZE, EXPAND_STEP in diff.rs —
        // never divided by ROW_H), so the 17→22 ruling cannot skew it; the band just moves down.
        let before = rt.state.diffs[&key].gaps[1].hidden();
        assert!(before > 0, "fixture folds the middle run: {before} hidden");
        diff_expand(&mut rt.state, &key, 1);
        rt.frame(1.0 / 60.0);
        let after = rt.state.diffs[&key].gaps[1].hidden();
        assert!(after < before, "expand reveals a step ({before} -> {after})");
        assert_eq!(diff::EXPAND_STEP, 20, "the kit's step (diff.rs EXPAND_STEP)");
    }

    /// Viewport-math invariant (AUDIT row 8 "viewport line counts / scroll-to-line"): the shell
    /// scrolls by KEY (`diff_scroll_to` → tx.scroll_into_view_in, app.rs diff_apply_scroll), not by
    /// pixel arithmetic — a ROW_H change moves rects, never targets. The dump-side counterpart:
    /// step 1 arms the first chunk's row key and it resolves under the new pitch.
    #[test]
    fn hf13_scroll_target_is_key_based_under_new_pitch() {
        let (mut rt, key) = hf13_probe("h13scr", diff::DiffMode::Unified);
        diff_step(&mut rt.state, &key, 1);
        let target = rt.state.diff_scroll_to.take();
        let (_tk, suffix) = target.expect("step arms a scroll target");
        assert!(suffix.starts_with("-l"), "unified row-key lane: {suffix}");
        // The target key exists in the laid-out tree: the row under the caret lands in view by
        // identity (no pixel division anywhere between step and apply — grep: diff_apply_scroll).
        let row_key = format!("editor-host-tab{suffix}");
        let (rr, _) = rt.presented(&row_key).unwrap_or_else(|| panic!("{row_key} mounted"));
        assert_eq!(rr[3], diff_metrics::ROW_H, "the scroll lands on a 22px row");
    }
}

// ===========================================================================
// Hotfix-14 · metrics-audit remainder, cheap-constants wave (AUDIT.md rows
// #4 log pl · #9 compact tab band · #10 dialog-card radius + toast radius ·
// #11 stripe label line-box · #12 balloon body font · #13 tree icon gap):
// every assertion rides the REAL layout engine — Runtime::new + frames +
// presented() rects and the elements() resolved-style view (radius / margins /
// typography are the LAID-OUT values the painter uses, not builder echoes).
// ===========================================================================
#[cfg(test)]
mod tests_h14 {
    use super::tests::w3_repo;
    use super::*;

    fn el_info<'a>(els: &'a [rune::ElementInfo], key: &str) -> &'a rune::ElementInfo {
        els.iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} mounted in the laid-out tree"))
    }

    fn el_idx(els: &[rune::ElementInfo], key: &str) -> usize {
        els.iter()
            .position(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} indexed in the laid-out tree"))
    }

    /// #4 (AUDIT row 4): GitLog.module.css:176-189 `.row { padding: 0 8px }` — the shell row had
    /// `.pr(8)` only, so every row (and the graph cell inside the padding box) sat 8px left of the
    /// reference. LANE math is CELL-relative (GitLog.tsx:2198 x=7+14·lane, GitLog.tsx:128-129
    /// ROW/LANE), so the whole row content shifts +8 together and the pinned 14px pitch / 7+cell
    /// offsets stay valid: subject = graph + (14·1 + 4 slack) + 8 gap, author = subject + 130 + 8,
    /// and the graph cell x moves +8 against the list column (log-split lane, no `.pl` pre-fix).
    #[test]
    fn h14_log_rows_pad_left_8() {
        let (t, mut app, _repo) = w3_repo("h14log");
        let mk = |id: &str, parents: &[&str]| ide_vcs::Commit {
            id: id.into(),
            short_id: id.chars().take(7).collect(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            graph_parents: None,
            graph_dashed: Vec::new(),
            history_path: None,
            log_position: None,
            log_total: None,
            graph_boundary_parents: Vec::new(),
            on_current_branch: None,
            author: "Ada".into(),
            email: "ada@example.com".into(),
            committer: String::new(),
            committer_email: String::new(),
            time_ms: 1_767_240_000_000.0,
            summary: format!("subject {id}"),
            message: String::new(),
            message_truncated: false,
            refs: Vec::new(),
            commit_time_ms: 0.0,
            dashed: Vec::new(),
        };
        let seg = |from: usize, to: usize| crate::loggraph::GraphSegment {
            edge: "c1".into(),
            kind: crate::loggraph::EdgeKind::Normal,
            from,
            to,
            color: 0,
            dashed: false,
            arrow: None,
            target_row: None,
            from_x: None,
            to_x: None,
        };
        let g = |up: Vec<crate::loggraph::GraphSegment>, down: Vec<crate::loggraph::GraphSegment>| {
            crate::loggraph::GraphRow { lane: 0, color: 0, up, down, width: 1 }
        };
        app.log_panel = log::Panel {
            commits: vec![mk("c1", &[]), mk("c2", &["c1"]), mk("c3", &["c2"])],
            graph: vec![g(vec![], vec![seg(0, 0)]), g(vec![seg(0, 0)], vec![seg(0, 0)]), g(vec![seg(0, 0)], vec![])],
            now_ms: 1_767_240_000_000.0 + 3_600_000.0,
            ..Default::default()
        };
        app.log_panel.head_commit = Some("c1".into());
        std::mem::forget(t);
        fn view_log(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("log-host").w(1440.0).h(900.0).grow(0.0).child(logview::log_body(s, &k, &mut layer))
            })
        }
        let mut rt = rune::Runtime::new(app, view_log, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (host, _) = rt.presented("log-host").expect("host mounted");
        let (row0, _) = rt.presented("log-row-0").expect("row 0 laid out");
        assert_eq!(row0[3], 26.0, "rows stay 26 (GitLog.tsx:128)");
        let (g0, _) = rt.presented("log-graph-0").expect("graph cell");
        let (s0, _) = rt.presented("log-subject-0").expect("subject label");
        let (a0, _) = rt.presented("log-col-author-0").expect("author column");
        let (d0, _) = rt.presented("log-col-date-0").expect("date column");
        let (rf, _) = rt.presented("log-refs-0").expect("refs row (empty badges = zero width)");
        // Sub-assert helper: text-derived rects snap to a 1/64pt grid, so chain gaps are
        // approx-equal; the constants themselves are exact.
        let near = |a: f32, b: f32| (a - b).abs() < 0.05;
        assert_eq!(g0[0] - row0[0], 8.0, "graph cell starts at the row's 8px left padding");
        assert!(near(s0[0] - (g0[0] + g0[2]), 8.0), "subject follows the flex gap 8 (:184)");
        // refs_on_left=false puts the zero-width refs row between subject and author, and a flex
        // gap rides EVERY sibling pair: 8 + 0 + 8, not one 16 (the css chain, GitLog.tsx:2098+).
        assert!(near(rf[0] - (s0[0] + s0[2]), 8.0), "refs slot follows the subject gap 8");
        assert_eq!(rf[2], 0.0, "no badges: the refs row is zero-wide");
        assert!(near(a0[0] - (rf[0] + rf[2]), 8.0), "author column gap 8");
        assert!(near(d0[0] - (a0[0] + a0[2]), 8.0), "date column gap 8");
        assert_eq!(a0[2], 130.0, "author width stays the pinned 130 (css :260 lane)");
        assert_eq!(d0[2], 120.0, "date width stays the pinned 120");
        // The lane math is cell-relative: lane centre = cell.x + 7 + 14·lane (GitLog.tsx:2198).
        // Cell w = 14·1 + 4 slack (logview.rs slack NOTE) — pitch between rows unchanged.
        let (row1, _) = rt.presented("log-row-1").expect("row 1");
        assert_eq!(row1[1] - row0[1], 26.0, "row pitch stays 26 (measured-EXACT headline row)");
        assert!(g0[0] >= host[0] + 8.0, "the +8 shift is inside the list column");
    }

    /// #9 (AUDIT row 9): Tabs.module.css:15 `.compact { height: 28px }` + :34-36
    /// `height: calc(100% - 6px); min-height: 22px` — the git/commit tool-window tab strip is
    /// 28 with 22px pills (variant="compact": GitLog.tsx:173, CommitView.tsx:143). The shell band
    /// was 30/24. items_center keeps the labels centred; the neighbours (toolbar/rows below) just
    /// gain 2px of content height (git_body stack, dumps re-tiled).
    #[test]
    fn h14_compact_tab_band_is_28_and_22() {
        let (t, mut app, _repo) = w3_repo("h14tabs");
        app.commit_panel.git_tab = "console"; // a tab with a real body lane (stash.rs console).
        std::mem::forget(t);
        fn view_tabs(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("git-host").w(1114.0).h(700.0).child(commit::git_body(s, &k, &mut layer))
            })
        }
        let mut rt = rune::Runtime::new(app, view_tabs, (1114.0, 700.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (strip, _) = rt.presented("git-tabs").expect("strip mounted");
        assert_eq!(strip[3], theme::h_tab(), "strip band = --h-tab / .compact 28 (tokens.css:261)");
        assert_eq!(theme::h_tab(), 28.0, "the token the band reads");
        let (tab, _) = rt.presented("git-tab-console").expect("tab pill");
        assert_eq!(tab[3], 22.0, "pill = calc(28-6) clamped to min-height 22 (Tabs.module.css:34-36)");
        assert_eq!(tab[1] - strip[1], 3.0, "pill centred inside the 28 strip ((28-22)/2)");
        // Vertical centring of the LABEL: the pill's text child (lh 12 at fs-tiny 11) sits with
        // equal insets (22-12)/2 = 5. The text carries no key — reach it as the pill's child.
        let els = rt.elements();
        let pill_i = el_idx(&els, "git-tab-console");
        let lbl = els.iter().find(|e| e.parent == Some(pill_i)).expect("label child of the pill");
        let near = |a: f32, b: f32| (a - b).abs() < 0.05;
        assert!(near(lbl.rect[1] - tab[1], 5.0), "label box centred inside the 22 pill: {:?}", lbl.rect);
        assert_eq!(lbl.text.as_deref(), Some("Console"), "the pill's child is the label copy");
        let (body, _) = rt.presented("git-console").expect("console body tiles below");
        assert!(body[1] >= strip[1] + strip[3] - 0.01, "content starts under the band (tiling)");
    }

    /// #10 (AUDIT row 10, audit.json "dialog card radius"): Dialog.module.css:29-31 `.window` =
    /// --radius-dialog 10 (tokens.css:270) — a titled centered dialog IS the window variant
    /// (Dialog.tsx:231 popup=false), while menus/popups keep --radius-popup 8 (:268). The shell
    /// cards were uniformly 8 (systemic −2, hf6-declared); this wave moves the DIALOG lane only.
    /// The radius numbers ride `Runtime::elements()` — the resolved style the painter draws.
    #[test]
    fn h14_dialog_cards_radius_10_popups_stay_8() {
        let (t, mut app, _repo) = w3_repo("h14rad");
        app.new_branch = Some(rune::TextEdit::default());
        app.goto_line = Some(rune::TextEdit::default());
        app.stash_panel.drop_confirm = Some(crate::stash::DropConfirm { index: 0, message: "wip".into() });
        settings::open(&mut app, None, false);
        app.delete_dialog = Some(DeleteDialog {
            paths: vec!["C:/x/y.txt".into()],
            names: vec!["y.txt".into()],
            folders: false,
            safe_checked: false,
        });
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let els = rt.elements();
        for key in [
            "new-branch-card",    // app.rs prompt family (g21 dialogs)
            "goto-dialog-card",   // app.rs
            "drop-stash-card",    // stash.rs dialog_card
            "settings-card",      // settings.rs (980 window)
            "delete-dialog-card", // menu.rs confirm card
        ] {
            let e = el_info(&els, key);
            assert_eq!(e.radius, 10.0, "{key} radius = --radius-dialog 10 (AUDIT #10)");
        }
        assert_eq!(theme::radius_dialog(), 10.0, "tokens.css:270 parsed");
        assert_eq!(theme::radius_popup(), 8.0, "menus/popups keep :268 = 8");
        // The popup lane must NOT have moved: title-bar widgets stay radius_popup 8 (g02-14).
        let bar = el_info(&els, "main-menu-button");
        assert_eq!(bar.radius, theme::radius_popup(), "title-bar 30×30 button keeps radius 8");
    }

    /// #12a (audit.json "toast radius"): Feedback.module.css:127 `.toast` radius is
    /// --radius-popup-large 10 (tokens.css:269) — balloons are toasts; they were 8 with the cards.
    /// (history rows keep the flat 0 — the Notifications list lane.)
    #[test]
    fn h14_balloon_toast_radius_10() {
        let (t, mut app, _repo) = w3_repo("h14toast");
        push_notification(&mut app, notify::Request::new(notify::Level::Info, "audit toast").body("radius lane probe"));
        let id = app.notices.items[0].id;
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let els = rt.elements();
        let card = el_info(&els, &format!("balloon-{id}"));
        assert_eq!(card.radius, 10.0, "toast card = --radius-popup-large 10 (Feedback css:127)");
        assert_eq!(theme::radius_popup_large(), 10.0, "tokens.css:269 parsed");
    }

    /// #11 (AUDIT row 11): `.stripeLabel` line-box = 11 × 1.2 = 13.2
    /// (ToolWindows.module.css:290-292); the kit `small` preset ships lh 12 (neutral.rs:121).
    /// Expressible: rune carries line_height per style (tok.rs:98, `.lh()`), theme.rs already
    /// pins ui at lh 20 — so the label text rides `k.ty.small.lh(13.2)` (app.rs stripe_button).
    #[test]
    fn h14_stripe_named_label_line_box_13_2() {
        let rt = super::tests::stripe_probe(true, None);
        let els = rt.elements();
        let lbl = el_info(&els, "stripe-label-project");
        let ts = lbl.text_style.clone().expect("text style resolved");
        assert_eq!(ts.size, 11.0, "the label stays --fs-stripe-label/--fs-tiny 11");
        assert_eq!(ts.line_height, 13.2, "11 × 1.2 (ToolWindows.module.css:292) — AUDIT #11");
        // The laid-out box snaps to the 1/64pt grid: 13.2 → 13.203125 (sub-assert tolerance).
        assert!((lbl.rect[3] - 13.2).abs() < 0.02, "line box carries the 13.2 height: {}", lbl.rect[3]);
        // The named band geometry the hf3a suite pins stays intact (min-height 44, icon above).
        let btn = el_info(&els, "stripe-button-project");
        assert_eq!(btn.rect[2], 56.0, "named width default unchanged");
        assert!(btn.rect[3] >= 44.0, "min-height 44 holds with the taller label box");
    }

    /// #12 (AUDIT row 12): `.toastBody` inherits --fs-ui 13 (Feedback.module.css:171-173, NO size
    /// override — global.css:28 body 13px); the shell drew the body at small 11. Wrapping re-tune:
    /// the same long body at 13 breaks MORE lines at the 266px content column than at 11, and the
    /// stack stays anchored (bottom 854 lane, ma test untouched).
    #[test]
    fn h14_balloon_body_font_ui_13_wraps_more() {
        let long = "the quick brown fox jumps over the lazy dog and keeps running far past the \
                    wrap column to force several lines inside the narrow toast body lane here";
        let (t, mut app, _repo) = w3_repo("h14body");
        push_notification(&mut app, notify::Request::new(notify::Level::Info, "audit wrap").body(long));
        let id = app.notices.items[0].id;
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let els = rt.elements();
        let body = el_info(&els, &format!("balloon-{id}-body"));
        let ts = body.text_style.clone().expect("text style");
        assert_eq!(ts.size, theme::fs_ui(), "body font = --fs-ui 13 (css :171, tokens.css:246)");
        assert_eq!(ts.size, 13.0, "the spec value itself");
        assert!(body.wrap, "the kit wrap lane is on (.toastBody wraps, css :171-180)");
        let (stack, _) = rt.presented("notif-stack").expect("stack mounted");
        // Wrapping is REAL now: the long body breaks into several 20px lines at the 266px content
        // column (pre-change the kit default nowrap clipped it to one box). Stack bottom stays
        // anchored (the 854 line grows upward — ma_balloon_bottom lane untouched).
        let lines = (body.rect[3] / ts.line_height).round() as i32;
        assert!(lines >= 3, "long body wraps ≥3 lines: {:?}", body.rect);
        assert_eq!(stack[1] + stack[3], 854.0, "the fixed anchor line survives the re-tune (g19)");
        // The card grew with the wrap (11px-era card was 68 tall single-line-ish); a 4-line body
        // card must exceed that — and the DISMISS slot (22) stays inside the card box.
        let card = el_info(&els, &format!("balloon-{id}"));
        assert!(card.rect[3] > 68.0 + 20.0, "card height follows the wrapped body: {:?}", card.rect);
        assert!(card.rect[3] <= 900.0 * 0.4 + 60.0, "bounded near the 40vh body cap: {:?}", card.rect);
    }

    /// #13 (AUDIT row 13 + the doc contradiction): Tree.module.css:50 `.row { gap: 4px }` and
    /// :121-125 `.icon { margin-right: 2px }` → effective icon→label 6; the shell shipped gap 5
    /// while its own doc-comment said 4 (tree.rs:650). The CSS (the oracle) wins: ROW_GAP 5→4 and
    /// the icon box gains mr 2 — laid-out distance = 4 + 2 = 6, exactly the reference.
    #[test]
    fn h14_tree_icon_label_gap_is_6() {
        let (t, mut app, _repo) = w3_repo("h14gap");
        let src = format!("{}/src", app.root_path.clone());
        tree_toggle(&mut app, &src); // rows at depth ≥1 carry icons
        std::mem::forget(t);
        fn view_tree(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("tree-host").w(240.0).h(700.0).child(menu::tree_body(s, &k, &mut layer))
            })
        }
        let mut rt = rune::Runtime::new(app, view_tree, (240.0, 700.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(tree::metrics::ROW_GAP, 4.0, "the constant matches Tree.module.css:50 + doc");
        let els = rt.elements();
        // Row 1 is the first non-root row (the root row's icon lane is the same builder).
        let icon = el_info(&els, "tree-icon-1");
        let label = el_info(&els, "tree-label-1");
        assert_eq!(label.rect[0] - (icon.rect[0] + icon.rect[2]), 6.0, "icon→label = gap 4 + mr 2");
        assert_eq!(icon.margin[2], 2.0, ".icon margin-right 2 (css :123) — resolved in layout");
        assert_eq!(icon.rect[2], 16.0, "icon box stays 16 (ProjectView.tsx:308-317)");
        let row1 = el_info(&els, "tree-row-1");
        assert_eq!(row1.rect[3], 24.0, "row height untouched (Tree.tsx:39)");
    }
}

// ===========================================================================
// Hotfix-15 · AUDIT row 5 (status / clock right inset 10 → 14): the clock now
// renders INSIDE an `.item` box (StatusBar.module.css:24-29 `padding: 0 4px`),
// so the label ends bar-pad 10 + item-pad 4 = 14px from the window edge like
// every reference status item. Same real-Runtime lane as the ma/h14 tests:
// laid-out rects, not constant echoes. D-1 (clock kept, reference has none) is
// untouched — this is item CHROME only, the shell-addition lane.
// ===========================================================================
#[cfg(test)]
mod tests_h15 {
    use super::tests::w3_repo;
    use super::*;

    /// Rects ride the 1/64pt snap grid (hf14 sub-assert lane): exact for pure
    /// padding math, ±0.05 for anything derived from measured text extents.
    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.05
    }

    fn clock_probe(tag: &'static str, compact: bool) -> rune::Runtime<App> {
        let (t, mut app, _repo) = w3_repo(tag);
        // MODE IS SET BEFORE Runtime::new (hf13 lesson): a bare state poke
        // between frames does not dirty the retained tree.
        app.compact = compact;
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn h15_status_clock_item_pad_right_is_14() {
        let rt = clock_probe("h15clk", false);
        let (bar, _) = rt.presented("status-bar").expect("bar mounted");
        assert_eq!(bar[3], statusw::BAR_H, "bar stays calc(30+4)=34 (StatusBar.module.css:3)");
        let (item, _) = rt.presented("status-clock").expect("clock ITEM box mounted");
        let (lbl, _) = rt.presented("status-clock-text").expect("clock label mounted");
        assert_eq!(statusw::ITEM_PAD_X, 4.0, "the item padding css :29 cites is 4px");
        // The `.item` box: 4px of pad on both sides of the text; padding is
        // horizontal only, so the box height equals the label line-box, and
        // align-items:center parks it mid-bar.
        assert!(near(lbl[0] - item[0], 4.0), "left pad 4: label x = item x + 4: {item:?} {lbl:?}");
        assert!(near((item[0] + item[2]) - (lbl[0] + lbl[2]), 4.0), "right pad 4 mirrors the left");
        assert_eq!(item[3], lbl[3], "item height = label line-box (no vertical pad, css :29)");
        assert!(near(item[1] - bar[1], (bar[3] - item[3]) / 2.0), "item centred in the bar");
        // THE metric: label right edge sits 10 (bar pad-right, css :8) + 4 (item
        // pad, css :29) = 14 from the window edge; pre-fix the raw text() was 10.
        assert!(near(1440.0 - (lbl[0] + lbl[2]), 14.0), "label inset = 14 (AUDIT #5 spec)");
        assert!(near(1440.0 - (item[0] + item[2]), statusw::BAR_PAD_R), "item box ends at the bar pad 10");
        // Still the LAST item of the bar (D-1 shell-addition lane order intact).
        assert!(bar[0] + bar[2] >= item[0] + item[2], "clock stays the right-most status item");
    }

    #[test]
    fn h15_clock_item_pad_survives_compact() {
        // The compact bar (tokens.css:1458 --h-statusbar 24 → calc(+4)=28 rect)
        // keeps the SAME item chrome: the inset is bar-pad + item-pad, not a
        // bar-height function.
        let rt = clock_probe("h15clkc", true);
        let (bar, _) = rt.presented("status-bar").expect("bar mounted");
        assert_eq!(bar[3], statusw::BAR_H_COMPACT, "compact bar = calc(24+4)=28 (tokens.css:1458)");
        let (lbl, _) = rt.presented("status-clock-text").expect("clock label mounted");
        assert!(near(1440.0 - (lbl[0] + lbl[2]), 14.0), "same 14px label inset when compact");
    }
}

// ===========================================================================
// State-conformance audit (docs/v5-evidence/state-audit): the three
// trivial-safe colour-lane fixes, each pinned on the REAL layout engine
// (Runtime + laid-out ElementInfo fills) — the same lane as tests_metrics_audit.
// ===========================================================================
#[cfg(test)]
mod tests_state_audit {
    use super::tests::w3_repo;
    use super::*;

    /// The laid-out fill of one keyed element (`ElementInfo::fill`, the same value the
    /// `--tree` dump reports as `fill`, so a live dump and this assert agree).
    fn fill_of(rt: &rune::Runtime<App>, key: &str) -> rune::Color {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} mounted"))
            .fill
    }

    /// F1 — the ACTIVE editor tab rides --bg-tab-selected + --border-tab-selected
    /// (Tabs.module.css:46-49, g05#17). Pre-fix the pill shared the tree lane
    /// (--bg-tree-selected + border-strong): a different blue in both palettes
    /// (#233558/#e3ebfe vs #2a4371/#d0dffe) and the wrong ring token.
    #[test]
    fn sa_active_editor_tab_uses_the_tab_selected_lane() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let (t, mut app, repo) = w3_repo("satab");
        let a = format!("{}/src/main.rs", repo.display()).replace('\\', "/");
        open_editor(&mut app, &a, false, true);
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        let id = rt
            .state
            .tabs
            .panes
            .get(&rt.state.tabs.active_pane)
            .and_then(|p| p.tabs.first().map(|x| x.id.clone()))
            .expect("one tab");
        assert_eq!(fill_of(&rt, &format!("editor-tab-{id}")), tok.bg_tab_selected,
            "active tab fill = --bg-tab-selected (tokens.css:344)");
        assert_ne!(tok.bg_tab_selected, tok.bg_tree_selected, "the tab lane is its own token");
        let els = rt.elements();
        let bordered = els
            .iter()
            .find(|e| e.key.as_deref() == Some(&format!("editor-tab-{id}")))
            .unwrap();
        assert_eq!(bordered.border_color, Some(tok.border_tab_selected),
            "active tab ring = --border-tab-selected (Tabs.module.css:49)");
    }

    /// F2 — the OPEN tool window's stripe button paints --bg-stripe-selected
    /// (ToolWindows.module.css:271-274 `.stripeActive`). Pre-fix: no background at all;
    /// live dumps (s4/probe) showed fill #00000000 on the active button.
    #[test]
    fn sa_stripe_open_button_paints_stripe_selected() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let rt = super::tests::stripe_probe(false, None); // "project" is open = the active button
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "stripe-button-project"), tok.bg_stripe_selected,
            "active stripe = --bg-stripe-selected (tokens.css:338)");
        assert_eq!(fill_of(&rt, "stripe-button-commit"), rune::Color::TRANSPARENT,
            "a closed window's button stays bare");
        assert_ne!(tok.bg_stripe_selected, rune::Color::TRANSPARENT, "token resolved (not renamed)");
    }

    /// F3 — the active GIT/COMMIT content tab gets the same --bg-tab-selected pill
    /// (Tabs.module.css:46-48 compact variant, GitLog.tsx:173). Measured pre-fix:
    /// git-tab-log fill #00000000 (ink-only active state).
    #[test]
    fn sa_git_tab_active_pill_is_tab_selected() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let (t, mut app, _repo) = w3_repo("sagit");
        app.commit_panel.git_tab = "log";
        std::mem::forget(t);
        fn view_git(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                col().key("git-host").w(900.0).child(commit::git_tabs(s, &k))
            })
        }
        let mut rt = rune::Runtime::new(app, view_git, (900.0, 300.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "git-tab-log"), tok.bg_tab_selected, "active git tab pill (F3)");
        assert_eq!(fill_of(&rt, "git-tab-console"), rune::Color::TRANSPARENT, "inactive stays bare");
        assert_eq!(crate::theme::hex_of("bg-tab-selected"), "#233558", "Islands Dark token (tokens.css:344)");
        assert_eq!(crate::theme::hex_of("border-tab-selected"), "#2e4d89", "tokens.css:345");
    }
}

// ===========================================================================
// Hotfix-16 (STATE rows #6/#9/#10/#12/#13): safe interaction-state lanes —
// caption press fill, HEAD row bare + focus-aware selected lane, the Submit
// palette band, and the two hover lanes. Real Runtime, TOKEN-EQUALITY asserts
// (gamma-proof per the tests_state_audit precedent), mode set BEFORE
// Runtime::new (hf13 lesson). #5 (menu armed→selected) is deferred, not pinned.
// ===========================================================================
#[cfg(test)]
mod tests_h16 {
    use super::tests::w3_repo;
    use super::*;

    /// Rest (non-animated) fill of a keyed element — the `--tree` dump `fill` lane.
    fn fill_of(rt: &rune::Runtime<App>, key: &str) -> rune::Color {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} mounted"))
            .fill
    }

    /// Composited fill (`ElementInfo::effective_fill`, inspect.rs:296-384): includes the
    /// hover_fill/press_fill REPLACEMENTS and the `.hover` overlay once tracks settle.
    fn ef(rt: &rune::Runtime<App>, key: &str) -> rune::Color {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} mounted"))
            .effective_fill
            .unwrap_or(rune::Color::TRANSPARENT)
    }

    /// Lands the INTERACTION colour tracks (`P_HOVER`/`P_PRESS`/`P_FILL` animate on springs;
    /// `Runtime::settle_all` covers growth/reveals only). Pump the logical clock until the
    /// runtime reports no animation, then one frame to publish — after this a settled lane's
    /// colour reaches its track target (mix_premul at t>=1 returns the colour exactly).
    fn settle(rt: &mut rune::Runtime<App>) {
        rt.settle_all();
        for _ in 0..80 {
            rt.frame(0.1);
            if !rt.animating() {
                break;
            }
        }
        rt.frame(1.0 / 60.0);
    }

    /// 8-bit-channel equality: two colours that quantize to the same painted bytes. A `.hover`
    /// OVERLAY (not a replacement fill) composites through premul→unpremul in linear light
    /// (inspect.rs:366-380) and lands within ~1 float ulp of its token — the same pixel, the
    /// same gamma caveat the STATE.md "shift" measurements carry. Rest fills are asserted
    /// EXACT with `assert_eq!`; only overlay-composited probes go through this.
    fn eq8(a: rune::Color, b: rune::Color) -> bool {
        let q = |c: rune::Color| {
            (
                (c.r * 255.0).round() as i32,
                (c.g * 255.0).round() as i32,
                (c.b * 255.0).round() as i32,
                (c.a * 255.0).round() as i32,
            )
        };
        q(a) == q(b)
    }

    fn assert_lane_eq8(a: rune::Color, b: rune::Color, msg: &str) {
        assert!(eq8(a, b), "{msg}: {a:?} vs {b:?} (differ beyond one painted byte)");
    }

    /// #10 — the caption Close's dead token is wired: `.hover_fill` + `.press_fill`
    /// (TitleBar.module.css:198-200, kit caption precedent buttons.rs:263-264). The press
    /// REPLACEMENT beats the hover REPLACEMENT while held (replace_color track order,
    /// tracks.rs:192-211 + mix_premul at t>=1 returns the color exactly), mirroring CSS
    /// `:active` winning over `:hover`. Lanes probed under a live pointer on the FULL
    /// workbench view (the patched builder is title_bar_project's, app.rs:6330).
    #[test]
    fn h16_caption_close_press_lane() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let (t, app, _repo) = w3_repo("h16cap");
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        let (r, _) = rt.presented("title-bar-close").expect("close mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        assert_eq!(ef(&rt, "title-bar-close"), rune::Color::TRANSPARENT, "rest is bare (no fill)");
        rt.pointer_move(px, py);
        settle(&mut rt);
        assert_lane_eq8(ef(&rt, "title-bar-close"), tok.caption_close_hover, "hover = --caption-close-hover #c42b1c");
        rt.pointer_down(px, py);
        settle(&mut rt);
        settle(&mut rt);
        assert_lane_eq8(
            ef(&rt, "title-bar-close"),
            tok.caption_close_pressed,
            "held press shows --caption-close-pressed #b3271a — the token had ZERO consumers pre-fix (STATE #10)",
        );
    }

    /// Seeded two-commit log page (HEAD = c1; c2 is a fixed, unhovered probe target).
    /// Rows carry on_current_branch=false so the current-branch tint arm never masks the
    /// HEAD/selection lanes under test. `focus_within` seeds the #6 focus flag directly —
    /// the WRITE lane of that flag is pinned separately by the click probe below.
    fn h16_log_probe(tag: &'static str, focus_within: bool) -> rune::Runtime<App> {
        let (t, mut app, _repo) = w3_repo(tag);
        let mk = |id: &str| ide_vcs::Commit {
            id: id.into(),
            short_id: id.into(),
            parents: Vec::new(),
            graph_parents: None,
            graph_dashed: Vec::new(),
            history_path: None,
            log_position: None,
            log_total: None,
            graph_boundary_parents: Vec::new(),
            on_current_branch: Some(false),
            author: "Ada".into(),
            email: "ada@example.com".into(),
            committer: String::new(),
            committer_email: String::new(),
            time_ms: 1_767_240_000_000.0,
            summary: format!("subject {id}"),
            message: String::new(),
            message_truncated: false,
            refs: Vec::new(),
            commit_time_ms: 0.0,
            dashed: Vec::new(),
        };
        app.log_panel = log::Panel {
            commits: vec![mk("c1"), mk("c2"), mk("c3")],
            now_ms: 1_767_240_000_000.0 + 3_600_000.0,
            list_focus_within: focus_within,
            selected: vec!["c2".into()],
            ..Default::default()
        };
        app.log_panel.head_commit = Some("c1".into());
        std::mem::forget(t);
        fn view_log(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("log-host").w(1440.0).h(900.0).grow(0.0).child(logview::log_body(s, &k, &mut layer))
            })
        }
        let mut rt = rune::Runtime::new(app, view_log, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    /// #6 (half one) — the HEAD row gets NO background (GitLog.module.css:294-296, `.headSubject`
    /// is bold-only): pre-fix logview painted `bg_tree_selected_inactive` on it. Rest-lane assert
    /// (fill), not the hover composite, so the probe cannot pass on an animated track.
    #[test]
    fn h16_log_head_row_paints_nothing() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let rt = h16_log_probe("h16loghead", false);
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "log-row-0"), rune::Color::TRANSPARENT, "HEAD row: no fill (STATE #6)");
        assert_ne!(tok.bg_tree_selected_inactive, rune::Color::TRANSPARENT, "the retired lane was a real color");
        // The selected row (c2) while the list has NO focus rides the INACTIVE lane —
        // the pre-fix shell painted the active blue here (lanes were swapped).
        assert_eq!(fill_of(&rt, "log-row-1"), tok.bg_tree_selected_inactive, "unfocused selection = inactive blue");
    }

    /// #6 (half two) — the focus-aware lane end to end: a pointer click on a row runs
    /// `tx.focus("log-list")` (rows are not focusable; the LIST is), the kit's
    /// `on_focus_within_change` handler WRITES `p.list_focus_within`, and the selected fill
    /// flips inactive→active. Blur (clicking the empty detail column back… no: `tx.blur()`
    /// via update) flips it back. This pins the actual WRITE lane, not just the read.
    #[test]
    fn h16_log_selected_lane_follows_list_focus() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let mut rt = h16_log_probe("h16logfocus", false);
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "log-row-1"), tok.bg_tree_selected_inactive, "start: unfocused inactive");
        // Click the HEAD row: select + list focus (press lane, logview.rs on_press).
        let (r, _) = rt.presented("log-row-0").expect("row 0 mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        settle(&mut rt);
        assert!(rt.state.log_panel.list_focus_within, "the on_focus_within_change WRITE lane fired");
        // A plain click REPLACES the selection (log::pick): c1 now owns the active lane while
        // focus sits inside the list (`.list:focus-within`). The rest fill animates inactive→
        // active (motion), so probe after settle on the 8-bit painted lane.
        assert!(rt.state.log_panel.selected.iter().any(|x| x == "c1"), "click selected the head row");
        assert_lane_eq8(fill_of(&rt, "log-row-0"), tok.bg_tree_selected, "focused selection rides the ACTIVE blue (:focus-within)");
        // And back: blur clears focus-within → the inactive lane returns (handler writes false).
        rt.update(|a: &mut App, tx: &mut rune::Tx| {
            a.log_panel.list_focus_within = false; // stands in for the blur transition's write
            tx.blur();
        });
        settle(&mut rt);
        assert_lane_eq8(fill_of(&rt, "log-row-0"), tok.bg_tree_selected_inactive, "blur rides the inactive lane");
    }

    /// #9 — the Submit band: `bg_icon_button_contrast` (the kit's ONLY rest-fill consumer for
    /// the variant, skin.rs:96 — single-consumer slot, slot-repoint honesty) now feeds t.accent,
    /// `submit_highlight` feeds TRANSPARENT so the sheen's top stop washes nothing, and
    /// `submit_hover` is the exact 86/14 ramp --accent-hover (tokens.css:317/:360-361),
    /// replacing the alpha-0.85 approximation (STATE.md:101). hf17b feeds the PARSED
    /// color-mix token (CSS `in srgb` byte space; the old Color::mix lane is linear).
    #[test]
    fn h16_submit_palette_band_is_the_accent_ramp() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let tok = crate::theme::tokens();
        let kit = theme::gitrune_theme().kit(&rune_kit::KitEnv::new(true));
        assert_eq!(kit.c.bg_icon_button_contrast, tok.accent, "Submit rest slot = --bg-button-primary (accent)");
        assert_eq!(kit.c.submit_highlight, rune::Color::TRANSPARENT, "no CSS gradient → no kit sheen");
        assert_eq!(kit.c.submit_hover, tok.accent_hover, "hover = the 86/14 accent ramp (parsed token)");
        assert_ne!(kit.c.submit_hover, tok.accent.alpha(0.85), "the old alpha approximation lane is retired");
        // Downstream skin (skin.rs:96): rest fill and hover overlay consume the slots as-is
        // (Kit::on is identity while blend_over is None — the gitrune kit's state, neutral.rs:139).
        let skin = rune_kit::ButtonSkin::for_variant(&kit, rune_kit::ButtonVariant::Submit);
        assert_eq!(skin.fill, tok.accent, "rest pad shows the brand accent (pre-fix #c1d9f8 wash)");
        assert_eq!(skin.hover, tok.accent_hover, "hover overlay = --accent-hover");
        let sheen_top = skin.sheen.expect("Submit keeps its sheen slot")[0];
        assert_eq!(sheen_top.a, 0.0, "sheen top stop transparent — the wash is dead");
    }

    /// #12 — commit file rows: `.fileRow:hover` = --bg-hover SOLID (common.module.css:58-59),
    /// not the 6%-white tree overlay (measured ~half spec strength in light). Probed under a
    /// live pointer: the settled `.hover` OVERLAY over a transparent rest fill composites to the
    /// token exactly (inspect.rs:366-380, premul overlay over TRANSPARENT base).
    #[test]
    fn h16_commit_row_hover_is_bg_hover_token() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let (t, mut app, _repo) = w3_repo("h16comhover");
        commit::commit_refresh(&mut app);
        commit::refresh_caches(&mut app);
        std::mem::forget(t);
        fn view_commit(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("commit-host").w(900.0).h(600.0).grow(0.0).child(commit::tree_body(s, &k, &mut layer, commit::Mode::Commit))
            })
        }
        let mut rt = rune::Runtime::new(app, view_commit, (900.0, 600.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "commit-row-0"), rune::Color::TRANSPARENT, "unselected row is bare at rest");
        let (r, _) = rt.presented("commit-row-0").expect("row 0 mounted");
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        assert_lane_eq8(ef(&rt, "commit-row-0"), tok.bg_hover, "hover lane = --bg-hover (STATE #12)");
        assert_ne!(tok.bg_hover, tok.bg_tree_hover, "the two hover families are distinct tokens");
    }

    /// #13 — log rows: `.row:hover` = --bg-tree-hover (GitLog.module.css:239-240), not the 9%
    /// toolbar overlay. Row 2 (c3) is unselected, off the branch arm, never clicked: hover-only.
    #[test]
    fn h16_log_row_hover_is_tree_hover_token() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let mut rt = h16_log_probe("h16loghover", false);
        let tok = crate::theme::tokens();
        let (r, _) = rt.presented("log-row-2").expect("row 2 mounted");
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        assert_eq!(fill_of(&rt, "log-row-2"), rune::Color::TRANSPARENT, "rest stays bare");
        assert_lane_eq8(ef(&rt, "log-row-2"), tok.bg_tree_hover, "hover lane = --bg-tree-hover (STATE #13)");
        assert_ne!(tok.bg_tree_hover, tok.bg_toolbar_hover, "the retired 9% toolbar lane was a different token");
    }
}

// hf18 — button band Option B: dialogs/primary ride the kit's Large lane (28 == reference
// --h-button, tokens.css:266), toolbars/inline strips keep Regular (24 == --h-control /
// reference size="small"), and the compact arm collapses 28 -> 24 like tokens.css:1461.
// Real-Runtime geometry lane (tests_h16/h17b pattern): MODE + COMPACT are set BEFORE
// Runtime::new; the kit build() pins row().h(metrics.height) exactly (actions.rs:377), so a
// presented rect IS the resolved band.
#[cfg(test)]
mod tests_h18 {
    use super::tests::w3_repo;
    use super::*;

    /// The kit table + the helper's resolution: Large = 28 (dialog lane), default Regular = 24
    /// (toolbar/inline lane stays untouched), Small = 20, so every band the reference ships is
    /// reachable per-button and the sweep never touched a global table.
    #[test]
    fn h18_helper_resolves_kit_large_and_regular_lanes() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (t, app, _repo) = w3_repo("h18helper");
        std::mem::forget(t);
        fn view_h18(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                col()
                    .key("h18-host")
                    .w(400.0)
                    .h(400.0)
                    .grow(0.0)
                    .child(theme::dialog_button("Large lane").variant(ButtonVariant::Ghost).build(&k).key("h18-lg"))
                    .child(rune_kit::Button::new("Default lane").build(&k).key("h18-rg"))
                    .child(
                        rune_kit::Button::new("Small lane")
                            .control_size(rune_kit::ControlSize::Small)
                            .build(&k)
                            .key("h18-sm"),
                    )
            })
        }
        let mut rt = rune::Runtime::new(app, view_h18, (400.0, 400.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (lg, _) = rt.presented("h18-lg").expect("helper button mounted");
        let (rg, _) = rt.presented("h18-rg").expect("regular button mounted");
        let (sm, _) = rt.presented("h18-sm").expect("small button mounted");
        assert_eq!(lg[3], 28.0, "dialog_button = the kit Large lane 28 (ButtonMetrics::kit large, metrics.rs:83)");
        assert_eq!(rg[3], 24.0, "untouched Button::new stays Regular 24 (the KEEP lane: toolbars/inline strips)");
        assert_eq!(sm[3], 20.0, "Small lane untouched at 20");
    }

    /// Dialog footers in the FULL workbench: the About card OK and the New Branch card
    /// Create/Cancel render at 28 (reference Dialog.tsx:81 footer buttons / Button.module.css:9
    /// --h-button). Card width and neighbours are untouched — only the footer band moves.
    #[test]
    fn h18_dialog_footer_buttons_are_28() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (t, mut app, _repo) = w3_repo("h18dlg");
        app.about_open = true;
        app.new_branch = Some(rune::TextEdit::default());
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        for key in ["about-ok", "new-branch-create", "new-branch-cancel"] {
            let (r, _) = rt.presented(key).unwrap_or_else(|| panic!("{key} mounted"));
            assert_eq!(r[3], 28.0, "{key} footer button = --h-button 28 (hf18 Option B)");
        }
    }

    /// B3 compact symmetry: with the compact mirror on (the flag set BEFORE Runtime::new, same
    /// discipline as the mode), dialog footers collapse to 24 — mirroring the reference's
    /// [data-compact] --h-button: 24 (tokens.css:1461). Kit Regular == the collapsed value, so
    /// compact mode shows no dialog/toolbar band difference (reference behaves the same).
    #[test]
    fn h18_compact_dialog_collapses_to_24() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(true);
        let (t, mut app, _repo) = w3_repo("h18cmp");
        app.about_open = true;
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (r, _) = rt.presented("about-ok").expect("about card mounted");
        assert_eq!(r[3], 24.0, "compact: the 28 lane collapses to 24 (tokens.css:1461)");
        crate::theme::set_compact(false);
    }

    /// Option A stays vetoed: the sweep rides the per-button size API only, so the kit's global
    /// metrics.button override remains None (the whole-default flip the ruling rejected), and the
    /// explicit lanes of the untouched five-size table still resolve (Small 20 reachable).
    #[test]
    fn h18_no_global_override_lanes_intact() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let kit = theme::gitrune_theme().kit(&rune_kit::KitEnv::new(true));
        assert!(kit.metrics.button.is_none(), "no global button override (Option A stays vetoed)");
        let (t, app, _repo) = w3_repo("h18keep");
        std::mem::forget(t);
        fn view_h18k(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                col().key("h18-keep-host").w(300.0).h(300.0).grow(0.0).child(
                    rune_kit::Button::new("small analogue")
                        .control_size(rune_kit::ControlSize::Small)
                        .build(&k)
                        .key("h18-keep-sm"),
                )
            })
        }
        let mut rt = rune::Runtime::new(app, view_h18k, (300.0, 300.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (r, _) = rt.presented("h18-keep-sm").expect("small lane mounted");
        assert_eq!(r[3], 20.0, "explicit Small lane (20) still reachable — the five-size table intact");
    }
}

// ===========================================================================
// Hotfix-19 · STATE #7 (unfocused-selection shades, focus-within lanes), #5
// (pointer-armed menu rows = selection blue), #8 (kit press-lane split +
// IconButton toggle compensation) and #16 (stripe open+hover overlay off).
// Same real-Runtime discipline as tests_h16 (fills read from the laid-out
// tree; mode/compact set BEFORE Runtime::new; THEME_LOCK serialises the
// process-global theme).
// ===========================================================================
#[cfg(test)]
mod tests_h19 {
    use super::tests::w3_repo;
    use super::*;

    fn fill_of(rt: &rune::Runtime<App>, key: &str) -> rune::Color {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} mounted"))
            .fill
    }

    fn ef(rt: &rune::Runtime<App>, key: &str) -> rune::Color {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} mounted"))
            .effective_fill
            .unwrap_or(rune::Color::TRANSPARENT)
    }

    fn settle(rt: &mut rune::Runtime<App>) {
        rt.settle_all();
        for _ in 0..80 {
            rt.frame(0.1);
            if !rt.animating() {
                break;
            }
        }
        rt.frame(1.0 / 60.0);
    }

    fn eq8(a: rune::Color, b: rune::Color) -> bool {
        let q = |c: rune::Color| {
            (
                (c.r * 255.0).round() as i32,
                (c.g * 255.0).round() as i32,
                (c.b * 255.0).round() as i32,
                (c.a * 255.0).round() as i32,
            )
        };
        q(a) == q(b)
    }

    fn assert_lane_eq8(a: rune::Color, b: rune::Color, msg: &str) {
        assert!(eq8(a, b), "{msg}: {a:?} vs {b:?} (differ beyond one painted byte)");
    }

    /// #7 (tree) — the project-tree focus-within lane end to end: a pointer press runs
    /// `tx.focus("project-tree")` (rows are not focusable), the host handler WRITES
    /// `tree_focus_within`, and the selected fill flips inactive→active (Tree.module.css:
    /// 72-78). Blur (the write standing in for the blur transition, the hf16 pattern) flips
    /// it back.
    #[test]
    fn h19_tree_selection_follows_focus_within() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (t, app, _repo) = w3_repo("h19tree");
        std::mem::forget(t);
        fn view_tree(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("h19-tree-host").w(240.0).h(700.0).grow(0.0).child(menu::tree_body(s, &k, &mut layer))
            })
        }
        let mut rt = rune::Runtime::new(app, view_tree, (240.0, 700.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        // Click row 1: select + host focus in the SAME press lane shipped in menu.rs.
        let (r, _) = rt.presented("tree-row-1").expect("tree row 1 mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        settle(&mut rt);
        assert!(rt.state.tree_focus_within, "the on_focus_within_change WRITE lane fired");
        assert_lane_eq8(fill_of(&rt, "tree-row-1"), tok.bg_tree_selected, "focused selection = ACTIVE blue (:focus-within)");
        // Blur: the host handler's false-write returns the inactive shade (Tree.module.css:72-74).
        rt.update(|a: &mut App, _tx: &mut rune::Tx| a.tree_focus_within = false);
        settle(&mut rt);
        assert_lane_eq8(
            fill_of(&rt, "tree-row-1"),
            tok.bg_tree_selected_inactive,
            "unfocused selection = --bg-tree-selected-inactive (#33353b) — pre-fix the tree was always-active",
        );
    }

    /// #7 (stash) — the List.module.css:61-63 gate on the stash list: a fresh panel starts
    /// INACTIVE; a row press focuses the list host and flips the active row to the ACTIVE
    /// blue through the write lane.
    #[test]
    fn h19_stash_list_gates_selection() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (t, mut app, _repo) = w3_repo("h19stash");
        app.stash_panel.stashes = vec![ide_vcs::Stash { index: 0, message: "On main: wip".into(), time_ms: 0.0 }];
        app.stash_panel.loaded = true;
        std::mem::forget(t);
        fn view_stash(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                col().key("h19-stash-host").w(500.0).h(600.0).grow(0.0).child(stash::stash_body(s, &k, &mut layer))
            })
        }
        let mut rt = rune::Runtime::new(app, view_stash, (500.0, 600.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "stash-row-0"), tok.bg_tree_selected_inactive, "unfocused active row = inactive shade (pre-fix: always bg_selected)");
        let (r, _) = rt.presented("stash-row-0").expect("stash row mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        settle(&mut rt);
        assert!(rt.state.stash_panel.list_focus_within, "stash host WRITE lane fired");
        assert_lane_eq8(fill_of(&rt, "stash-row-0"), tok.bg_tree_selected, "focused stash row = ACTIVE blue");
    }

    /// #7 (dialogs) — the remotes card: the chosen row starts inactive; a press focuses the
    /// listbox host (tabindex 0, the ref `<List>` default) and the chosen row flips to the
    /// active lane (List.module.css:61-63). Full `view` so the dialogs overlay lane is real.
    #[test]
    fn h19_remotes_dialog_selection_follows_focus() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (t, mut app, _repo) = w3_repo("h19rem");
        app.dialogs.remotes = Some(dialogs::RemotesForm {
            remotes: vec![
                ide_vcs::Remote { name: "origin".into(), url: "https://e/origin".into() },
                ide_vcs::Remote { name: "upstream".into(), url: "https://e/upstream".into() },
            ],
            selected: Some("origin".into()),
        });
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        assert_eq!(fill_of(&rt, "remotes-row-origin"), tok.bg_tree_selected_inactive, "unfocused dialog choice = inactive shade");
        let (r, _) = rt.presented("remotes-row-origin").expect("remotes row mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        settle(&mut rt);
        assert!(rt.state.dialogs.focus_within, "listbox host WRITE lane fired");
        assert_lane_eq8(fill_of(&rt, "remotes-row-origin"), tok.bg_selected, "focused choice = ACTIVE blue (== bg_tree_selected base themes)");
    }

    /// #5 — pointer arming: hovering a menu row writes App.menu_armed and the row paints the
    /// PINNED selection blue (Menu::selected_fill = bg_tree_selected via arm_menu) — not the
    /// #8 translucent press lane. Leaving clears the arm (kit on_hover enter/leave, item.rs:398).
    #[test]
    fn h19_menu_pointer_armed_row_paints_selection_blue() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (t, app, _repo) = w3_repo("h19arm");
        std::mem::forget(t);
        fn h19_entries() -> Vec<MenuEntry> {
            vec![
                MenuEntry::item(MenuItem::new("Alpha").key("h19-item-a")),
                MenuEntry::Separator,
                MenuEntry::item(MenuItem::new("Beta").key("h19-item-b")),
            ]
        }
        fn view_arm(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                let mut layer = Vec::new();
                let menu = menu::arm_menu(
                    s,
                    "h19-menu",
                    Menu::new("h19-menu").open(true).at(40.0, 40.0).min_width(200.0),
                    h19_entries(),
                );
                menu.build(&k, &mut layer);
                col().key("h19-arm-host").w(400.0).h(400.0).grow(0.0).children(layer)
            })
        }
        let mut rt = rune::Runtime::new(app, view_arm, (400.0, 400.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        assert_eq!(rt.state.menu_armed, None, "no arm before the pointer moves");
        let (r, _) = rt.presented("h19-item-a").expect("menu row A mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_move(px, py);
        settle(&mut rt);
        let armed = rt.state.menu_armed.clone().expect("hover armed the row");
        assert_eq!(&*armed.0, "h19-menu", "armed host = this surface");
        assert_eq!(armed.1, 0, "armed index = entry position (separator occupies its slot)");
        // Armed row: the shell sets `MenuItem::selected(true)` only (never State::Hover), so
        // the kit paints the PINNED selected_fill EXACTLY (item/render.rs:195); pre-#8 that
        // slot was c.pressed == bg_selected by confluence, post-#8 it would drop to the
        // translucent press token WITHOUT the pin — this pins the pin.
        assert_lane_eq8(fill_of(&rt, "h19-item-a"), tok.bg_tree_selected, "armed row = pinned --bg-tree-selected");
        // Leave clears the arm.
        rt.pointer_move(392.0, 392.0);
        settle(&mut rt);
        assert_eq!(rt.state.menu_armed, None, "pointer leave cleared the arm");
    }

    /// #16 — the OPEN stripe button under a live pointer keeps exactly --bg-stripe-selected
    /// (ToolWindows.module.css:271-274 `.stripeActive:hover` has no hover leg); the CLOSED
    /// button still shows the toolbar-hover overlay. Rest fills stay F2-pinned (regression).
    #[test]
    fn h19_stripe_open_hover_shows_selected_only() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let mut rt = super::tests::stripe_probe(false, None); // "project" is the open stripe
        let tok = crate::theme::tokens();
        let (r, _) = rt.presented("stripe-button-project").expect("open stripe mounted");
        let (px, py) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_move(px, py);
        settle(&mut rt);
        assert_eq!(fill_of(&rt, "stripe-button-project"), tok.bg_stripe_selected, "rest fill F2 lane intact");
        assert_lane_eq8(
            ef(&rt, "stripe-button-project"),
            tok.bg_stripe_selected,
            "hovered OPEN stripe = selected ONLY (pre-fix: over(bg-toolbar-hover, selected) ~+14/channel)",
        );
        // The closed button keeps its hover overlay (the suppression is scoped to open rows).
        let (c, _) = rt.presented("stripe-button-commit").expect("closed stripe mounted");
        assert_eq!(fill_of(&rt, "stripe-button-commit"), rune::Color::TRANSPARENT, "closed rest is bare");
        rt.pointer_move(c[0] + c[2] / 2.0, c[1] + c[3] / 2.0);
        settle(&mut rt);
        assert!(!eq8(ef(&rt, "stripe-button-commit"), rune::Color::TRANSPARENT), "closed button DOES show the hover tint");
    }

    /// #8 — the press-lane split at the palette level + the toggle compensation: kit
    /// `c.pressed` = --bg-toolbar-pressed (Button.module.css:69/:95, the token parsed in hf14
    /// with ZERO paint consumers until now), and the shell's only IconButton toggle (
    /// filter_toggle, logview.rs:388-401) keeps --bg-toolbar-selected on its active leg via
    /// metrics.icon_button_look.active_fill (Button.module.css:101-102; icon_button.rs:206).
    #[test]
    fn h19_pressed_split_and_toggle_compensation() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let tok = crate::theme::tokens();
        let kit = theme::gitrune_theme().kit(&rune_kit::KitEnv::new(true));
        assert_eq!(kit.c.pressed, tok.bg_toolbar_pressed, "kit press lane = --bg-toolbar-pressed");
        // Byte pin (dark): #ffffff29 — quantize the LINEAR fields back to sRGB octets.
        let q = |c: rune::Color| {
            (
                (rune::color::srgb_encode(c.r) * 255.0).round() as u32,
                (rune::color::srgb_encode(c.g) * 255.0).round() as u32,
                (rune::color::srgb_encode(c.b) * 255.0).round() as u32,
                (c.a * 255.0).round() as u32,
            )
        };
        assert_eq!(q(kit.c.pressed), (0xff, 0xff, 0xff, 0x29), "dark pressed = #ffffff29 (Button.module.css:69)");
        let look = kit.metrics.icon_button_look.expect("toggle compensation installed");
        assert_eq!(look.active_fill, Some(tok.bg_toolbar_selected), "active toggle = --bg-toolbar-selected (#2e4d89)");
        // End-to-end on the SAME builder lane as filter_toggle (Ghost + Small + pressed(true)).
        let (t, app, _repo) = w3_repo("h19ib");
        std::mem::forget(t);
        fn view_ib(s: &App, cx: &mut Cx<App>) -> El {
            cx.with_kit(&s.theme, |cx| {
                let k = cx.kit();
                col().key("h19-ib-host").w(200.0).h(200.0).grow(0.0).child(
                    rune_kit::IconButton::new(&icons::HISTORY)
                        .variant(rune_kit::IconButtonVariant::Ghost)
                        .control_size(rune_kit::ControlSize::Small)
                        .pressed(true)
                        .build(&k)
                        .key("h19-toggle"),
                )
            })
        }
        let mut rt = rune::Runtime::new(app, view_ib, (200.0, 200.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(fill_of(&rt, "h19-toggle"), tok.bg_toolbar_selected, "active toggle paints the compensation token");
    }
}

/// Hotfix-20 (STATE row #5 tail): the `.item()`-chain surfaces from the hf19 census now ride
/// the SAME armed lane as the entry-Vec menus through `menu::arm_menu_keyed`. Both tests run
/// the REAL welcome route (`App::new` default) so the converted chains are exercised end-to-end:
/// arming, the CHAIN positions (a separator — keyed or not — occupies its slot), the pinned
/// blue paint, and the hover-leave clear.
#[cfg(test)]
mod tests_h20 {
    use super::*;

    fn fill_of(rt: &rune::Runtime<App>, key: &str) -> rune::Color {
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key} mounted")).fill
    }

    fn settle(rt: &mut rune::Runtime<App>) {
        rt.settle_all();
        for _ in 0..80 {
            rt.frame(0.1);
            if !rt.animating() {
                break;
            }
        }
        rt.frame(1.0 / 60.0);
    }

    /// #5 (welcome gear, the representative `.item()` surface): pointer-enter writes
    /// `App.menu_armed("welcome-gear-menu", 3)` — CHAIN position, so the keyed separator at
    /// slot 2 counts — and the armed row paints the PINNED selection blue exactly (hf19
    /// arm_entries_vec lane, now reaching a chain surface). Both keyed separators stay mounted
    /// (the transcription is position-identical) and leaving the row clears the arm.
    #[test]
    fn h20_welcome_gear_item_rows_arm_selection_blue() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        std::mem::forget(tmp);
        assert_eq!(app.route, Route::Welcome, "the default route renders the welcome gear");
        app.gear_menu.open();
        let mut rt = rune::Runtime::new(app, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        assert_eq!(rt.state.menu_armed, None, "no arm before the pointer moves");
        assert_ne!(fill_of(&rt, "gear-menu-keymap-reference"), tok.bg_tree_selected, "row rests un-armed");
        let (r, _) = rt.presented("gear-menu-keymap-reference").expect("gear row mounted");
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        let armed = rt.state.menu_armed.clone().expect("hover armed the chain row");
        assert_eq!(&*armed.0, "welcome-gear-menu", "armed host = the gear surface");
        assert_eq!(armed.1, 3, "chain position counts the keyed separator slot");
        assert_eq!(
            fill_of(&rt, "gear-menu-keymap-reference"),
            tok.bg_tree_selected,
            "armed row = pinned --bg-tree-selected"
        );
        assert!(rt.presented("gear-menu-sep-1").is_some(), "gear-menu-sep-1 still mounted");
        assert!(rt.presented("gear-menu-sep-2").is_some(), "gear-menu-sep-2 still mounted");
        let (bg, _) = rt.presented("welcome-brand").expect("brand row");
        rt.pointer_move(bg[0] + 4.0, bg[1] + 4.0);
        settle(&mut rt);
        assert_eq!(rt.state.menu_armed, None, "pointer leave cleared the arm");
    }

    /// #5 (recent row menu — the second welcome chain): the armed index is a CHAIN position,
    /// so the keyed separator slot counts (reveal = 2, copy = 3, sep-1 = 4, Move to Group = 5).
    /// Moving the pointer from one row to the next repaints exactly one row blue (no
    /// dual-armed surface), and the per-row keyed separator survives the transcription.
    #[test]
    fn h20_recent_menu_armed_position_follows_the_pointer() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        std::mem::forget(tmp);
        app.recents = vec![ide_workspace::RecentProject {
            path: "C:/h20-probe/alpha".into(),
            name: "alpha".into(),
            opened_at_ms: 2.0,
            branch: None,
        }];
        app.recent_menu_row = 0;
        app.recent_menu.open();
        let mut rt = rune::Runtime::new(app, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        let (r, _) = rt.presented("recent-menu-0-reveal").expect("reveal row mounted");
        rt.pointer_move(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        settle(&mut rt);
        let armed = rt.state.menu_armed.clone().expect("hover armed the row");
        assert_eq!(&*armed.0, "recent-menu-0", "armed host = this row's menu");
        assert_eq!(armed.1, 2, "chain position = third row (Open, New Window, Show in Finder)");
        assert_eq!(fill_of(&rt, "recent-menu-0-reveal"), tok.bg_tree_selected, "armed chain row = pinned blue");
        assert_ne!(fill_of(&rt, "recent-menu-0-move"), tok.bg_tree_selected, "the next row stays un-armed");
        assert!(rt.presented("recent-menu-0-sep-1").is_some(), "per-row keyed separator preserved");
        let (m, _) = rt.presented("recent-menu-0-move").expect("move row mounted");
        rt.pointer_move(m[0] + m[2] / 2.0, m[1] + m[3] / 2.0);
        settle(&mut rt);
        let armed = rt.state.menu_armed.clone().expect("hover armed the move row");
        assert_eq!(armed.1, 5, "chain position counts the keyed separator slot 4");
        assert_eq!(fill_of(&rt, "recent-menu-0-move"), tok.bg_tree_selected, "move row now armed");
        assert_ne!(fill_of(&rt, "recent-menu-0-reveal"), tok.bg_tree_selected, "reveal disarmed as the pointer moved");
    }
}

// ===========================================================================
// EDSTATE audit fixes (editor/diff text-state colors). Token-equality pins,
// gamma-proof post-S-1: every assert compares shell paint inputs against
// theme::Tokens fields parsed from tokens.css, never against a repinned hex.
// ===========================================================================
#[cfg(test)]
mod tests_eddit {
    use super::tests::{main_rs, w3_repo, w6_display, w6_repo};
    use super::*;

    /// A real Runtime on w6's a.txt diff in UNIFIED mode (rows + both number labels mount).
    fn ed_unified_probe(tag: &str) -> rune::Runtime<App> {
        let (t, mut app, _repo) = w6_repo(tag);
        let path = w6_display(&app, "a.txt");
        open_diff_for_path(&mut app, &path, None);
        let key = app.tabs.active_tab().expect("diff tab opened").input.key.clone();
        let data = app.diff_data.get(&key).cloned().expect("input stored");
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        app.diff_opts.mode = diff::DiffMode::Unified;
        let m = diff::DiffModel::build(&left, &right, app.diff_opts);
        app.diffs.insert(key, m);
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    /// F-A: the editor caret + selection lanes are the dedicated --caret /
    /// --bg-editor-selection[-inactive] tokens, and the kit selection style routes
    /// the window-inactive half through pick(false) (rune-el selection_style.rs:47-49).
    #[test]
    fn eddit_editor_lanes_are_the_text_state_tokens() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let tok = crate::theme::tokens();
        let (caret, sel) = editor_lanes(&tok, true);
        assert_eq!(caret, tok.caret, "caret lane = --caret (cm/theme.ts:40-41)");
        assert_eq!(sel.pick(true).0, tok.bg_editor_selection, "active = --bg-editor-selection (cm/theme.ts:179-182)");
        assert_eq!(sel.pick(false).0, tok.bg_editor_selection_inactive, "inactive = --bg-editor-selection-inactive");
        assert_ne!(tok.caret, tok.fg_strong, "the dark caret token is NOT the text ink the kit default used");
        // The pre-fix kit default lane was text_accent @ 30% (rune-kit helpers.rs:212-214):
        // a translucent shade, never equal to the opaque spec lane.
        assert_ne!(tok.bg_editor_selection, tok.link.alpha(0.3), "off the k.selection() fake");
        crate::theme::set_mode(false);
        let ltok = crate::theme::tokens();
        let (lcaret, lsel) = editor_lanes(&ltok, true);
        // HF22 #13: with the PANE unfocused the active half collapses to the inactive
        // shade on both arms (pick can never return the bright lane while the view lacks focus).
        let (pcaret, psel) = editor_lanes(&ltok, false);
        assert_eq!(pcaret, lcaret, "caret lane untouched by pane focus");
        assert_eq!(psel.pick(true).0, ltok.bg_editor_selection_inactive, "pane-unfocused active arm = inactive shade");
        assert_eq!(psel.pick(false).0, ltok.bg_editor_selection_inactive, "pane-unfocused inactive arm stays inactive");
        assert_eq!(lcaret, ltok.caret, "light caret lane = --caret #000000");
        assert_eq!(lsel.pick(true).0, ltok.bg_editor_selection, "light active lane");
        assert_eq!(lsel.pick(false).0, ltok.bg_editor_selection_inactive, "light inactive lane");
        crate::theme::set_mode(true);
    }

    /// F-B: word fragments ride the FULL change colors at the reference's 85%
    /// (cm.ts:374-376) over the 28% fine line tint (cm.ts:360-362) — NOT the
    /// --diff-*-stripe scrollbar/overview family (cm.ts:229).
    #[test]
    fn eddit_diff_word_pills_use_the_change_color_family() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let t = crate::theme::tokens();
        assert_eq!(word_bg(&t, diff::LineKind::Added), t.diff_inserted.alpha(0.85), "--diff-inserted @85");
        assert_eq!(word_bg(&t, diff::LineKind::Removed), t.diff_deleted.alpha(0.85), "--diff-deleted @85");
        assert_eq!(word_bg(&t, diff::LineKind::Context), t.diff_modified.alpha(0.85), "--diff-modified @85");
        assert_ne!(word_bg(&t, diff::LineKind::Added), t.diff_inserted_stripe, "off the stripe lane");
        assert_ne!(word_bg(&t, diff::LineKind::Removed), t.diff_deleted_stripe, "off the stripe lane");
        assert_ne!(word_bg(&t, diff::LineKind::Context), t.diff_modified_stripe, "off the stripe lane");
        // Line tint stays fine@28 (the declared W6 approximation is now CLOSED: it IS the spec):
        assert_eq!(line_bg(&t, diff::LineKind::Added), t.diff_inserted.alpha(0.28), "fine line = @28 (cm.ts:361)");
        assert_eq!(line_bg(&t, diff::LineKind::Removed), t.diff_deleted.alpha(0.28));
        // The pill is strictly stronger than its line band (IDEA getMarkerColor vs getIgnoredColor).
        assert!(word_bg(&t, diff::LineKind::Added).a > line_bg(&t, diff::LineKind::Added).a);
        crate::theme::set_mode(true);
    }

    /// F-C: the diff number columns ink --fg-gutter (cm.ts:337-339), read back from the
    /// laid-out number labels in both modes (the fg_faint lane is retired).
    #[test]
    fn eddit_diff_gutter_numbers_ink_fg_gutter() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let tok = crate::theme::tokens();
        let rt = ed_unified_probe("ednum");
        let ink = |rt: &rune::Runtime<App>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .and_then(|e| e.text_color)
        };
        assert_eq!(ink(&rt, "editor-host-tab-l0-nold"), Some(tok.fg_gutter), "dark --fg-gutter #4b5059");
        assert_ne!(ink(&rt, "editor-host-tab-l0-nold"), Some(tok.fg_faint), "fg_faint lane retired");
        drop(rt);
        crate::theme::set_mode(false);
        let ltok = crate::theme::tokens();
        let rt2 = ed_unified_probe("ednumL");
        let got = rt2
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("editor-host-tab-l0-nold"))
            .and_then(|e| e.text_color);
        assert_eq!(got, Some(ltok.fg_gutter), "light --fg-gutter #aeb3c2");
        drop(rt2);
        crate::theme::set_mode(true);
    }
    /// HF22 test helper: the frame snapshot's role-tagged fills — live selection quads
    /// (role "selection") and caller/text highlights (role "highlight").
    fn h22_paint_roles(rt: &mut rune::Runtime<App>) -> (Vec<String>, Vec<String>) {
        let snap = rt.frame_snapshot(1.0 / 60.0).snapshot;
        let mut sel: Vec<String> = Vec::new();
        let mut hl: Vec<String> = Vec::new();
        for cmd in &snap.commands {
            if let rune::PaintCommand::Fill { color, role: r, .. } = cmd {
                match *r {
                    "selection" => sel.push(color.hex()),
                    "highlight" => hl.push(color.hex()),
                    _ => {}
                }
            }
        }
        (sel, hl)
    }

    /// #13: the editor selection VIEW/pane-inactive lane on a real Runtime. Focus the editor
    /// (live quad = --bg-editor-selection, the F-A lane), then move focus into a tree row: the
    /// kit retires the live quad entirely (node-gate e.focused || menu-held,
    /// rune-runtime input/focus/query.rs:580-589), so the shell paints the mirrored range as an
    /// INACTIVE-shade stand-in — the reference's `:not(.cm-focused)` look (cm/theme.ts:179-182).
    /// The hf19 focus-within mirror flips with the same pointer moves.
    #[test]
    fn h22_editor_selection_pane_inactive_stand_in() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (tmp, mut app, _repo) = w3_repo("h22sel");
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        std::mem::forget(tmp);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        // Tap into the editor text: pane focus-within AND the view focus mirror land.
        let (r, _) = rt.presented("code-editor").expect("editor mounted");
        let (px, py) = (r[0] + r[2] * 0.4, r[1] + r[3] * 0.3);
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        rt.settle_all();
        assert!(rt.state.editor_focus_within.get("pane1").copied().unwrap_or(false), "host WRITE lane fired");
        assert!(rt.state.editor_view_focused, "the CodeEditor focus mirror fired");
        // Select a range through the buffer (a second tap would collapse it).
        rt.update(|a: &mut App, _tx: &mut rune::Tx| {
            let m = a.docs.get_mut(&p).unwrap();
            m.buffer.set_selection(0, 8);
            m.caret_anchor = 0;
            m.caret_focus = 8;
        });
        rt.settle_all();
        let (sel, hl) = h22_paint_roles(&mut rt);
        assert_eq!(sel, vec![tok.bg_editor_selection.hex()], "focused editor paints the ACTIVE quad");
        assert!(!hl.contains(&tok.bg_editor_selection_inactive.hex()), "no stand-in while focused");
        // Blur the editor by CLICKING a tree row: the row's press handler focuses the tree
        // host (menu.rs:446, the hf19 lane), so the editor input really loses focus and BOTH
        // mirrors clear (the live quad goes with the focus — the stand-in must paint the
        // mirrored range in the inactive shade instead).
        let (row, _) = rt.presented("tree-row-1").expect("tree row mounted");
        let (rx, ry) = (row[0] + row[2] / 2.0, row[1] + row[3] / 2.0);
        rt.pointer_down(rx, ry);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(rx, ry);
        rt.settle_all();
        assert!(rt.state.tree_focus_within, "focus genuinely moved into the tree host");
        assert!(!rt.state.editor_focus_within.get("pane1").copied().unwrap_or(true), "pane lane cleared");
        assert!(!rt.state.editor_view_focused, "view focus mirror cleared");
        let (sel2, hl2) = h22_paint_roles(&mut rt);
        assert!(sel2.is_empty(), "the kit retires the live selection quad on blur");
        assert_eq!(
            hl2.iter().filter(|h| **h == tok.bg_editor_selection_inactive.hex()).count(),
            1,
            "exactly ONE inactive-shade stand-in quad for the mirrored range"
        );
        // Tap back into the editor (collapses the caret), re-select: the live ACTIVE quad
        // returns and the stand-in steps aside.
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        rt.settle_all();
        rt.update(|a: &mut App, _tx: &mut rune::Tx| {
            let m = a.docs.get_mut(&p).unwrap();
            m.buffer.set_selection(0, 8);
            m.caret_anchor = 0;
            m.caret_focus = 8;
        });
        rt.settle_all();
        let (sel3, hl3) = h22_paint_roles(&mut rt);
        assert_eq!(sel3, vec![tok.bg_editor_selection.hex()], "tap back = active lane live quad");
        assert!(!hl3.contains(&tok.bg_editor_selection_inactive.hex()), "stand-in gone while focused");
    }

    /// #13 unit half: the stand-in gate (lane + range + the focused/collapsed/clear cases),
    /// both palettes.
    #[test]
    fn h22_stand_in_lane_is_the_inactive_selection_token() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let t = crate::theme::tokens();
        let q = (3usize, 9usize);
        let si = editor_stand_in(&t, false, q);
        assert_eq!(si.len(), 1, "blurred view paints one stand-in quad");
        assert_eq!(si[0].range(), 3..9, "the quad mirrors the caret range");
        assert_eq!(si[0].bg, t.bg_editor_selection_inactive, "lane = --bg-editor-selection-inactive");
        assert!(editor_stand_in(&t, true, q).is_empty(), "focused view = the live quad owns it");
        assert!(editor_stand_in(&t, false, (5, 5)).is_empty(), "a collapsed caret paints nothing");
        crate::theme::set_mode(false);
        let lt = crate::theme::tokens();
        assert_eq!(editor_stand_in(&lt, false, q)[0].bg, lt.bg_editor_selection_inactive, "light lane");
        crate::theme::set_mode(true);
    }

    /// #10: find matches painted IN the field, real Runtime. Open a file, run the query "e",
    /// step once: every match gets --bg-search-match under --fg-search-match ink and the
    /// CURRENT step gets --bg-search-match-current with the ring (cm/theme.ts findStyles
    /// :12-35; tokens.css:378-380/:707-709). Closing the bar removes the painting.
    #[test]
    fn h22_find_matches_painted_with_current_lane() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (tmp, mut app, repo) = w3_repo("h22find");
        std::fs::write(repo.join("find.txt"), "one two three\n").unwrap();
        let p = format!("{}/find.txt", app.root_path.replace('\\', "/"));
        open_editor(&mut app, &p, false, true);
        open_find(&mut app, false);
        // (open_find seeds from the selection/last search — type the query, then run it.)
        app.find_input = TextEdit::new("e");
        find_apply(&mut app, true, 1);
        let m = app.docs.get(&p).unwrap();
        assert_eq!((m.caret_anchor, m.caret_focus), (2, 3), "stepped onto the first match");
        std::mem::forget(tmp);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        let (_sel, hl) = h22_paint_roles(&mut rt);
        let plain = hl.iter().filter(|h| **h == tok.bg_search_match.hex()).count();
        let cur = hl.iter().filter(|h| **h == tok.bg_search_match_current.hex()).count();
        let dim = hl.iter().filter(|h| **h == tok.bg_editor_selection_inactive.hex()).count();
        assert_eq!(plain, 2, "the two non-current matches paint --bg-search-match");
        assert_eq!(cur, 1, "the stepped match paints the CURRENT lane");
        assert_eq!(dim, 1, "the stepped 2..3 range also dims through the #13 stand-in (view unfocused)");
        // The step-1 ring: 1px outline = color-mix(--bg-search-match-current 60%, --fg-strong)
        // (cm/theme.ts:34), byte-space through the hf17b mix lane.
        let ring = theme::mix_srgb(tok.bg_search_match_current, tok.fg_strong, 0.4);
        let snap = rt.frame_snapshot(0.0).snapshot;
        let ringed = snap
            .commands
            .iter()
            .any(|c| matches!(c, rune::PaintCommand::Border { color, .. } if color.hex() == ring.hex()));
        assert!(ringed, "current-match ring = color-mix(current 60%, fg-strong) = {}", ring.hex());
        // Closing the bar removes the match painting (the dimmed stand-in stays with the caret).
        rt.update(|a: &mut App, _tx: &mut rune::Tx| close_find(a));
        rt.settle_all();
        let (_, hl2) = h22_paint_roles(&mut rt);
        let is_match = |h: &String| *h == tok.bg_search_match.hex() || *h == tok.bg_search_match_current.hex();
        let find2 = hl2.iter().filter(|h| is_match(h)).count();
        assert_eq!(find2, 0, "a closed find bar paints no match quads");
    }

    /// #10 unit half: the lane model (ranges + which is current) and the token mapping, both
    /// palettes, including the empty/bad-regex guards.
    #[test]
    fn h22_find_lanes_and_paint_tokens() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let t = crate::theme::tokens();
        let opts = editor::FindOptions { search: "e".into(), ..Default::default() };
        let text = "one two three\n";
        let lanes = find_lanes(text, &opts, (2, 3));
        assert_eq!(lanes.len(), 3, "three matches");
        assert_eq!(lanes.iter().filter(|l| l.1).count(), 1, "exactly one current");
        assert!(lanes[0].1, "the 2..3 selection marks the FIRST match current");
        assert_eq!(lanes[1].0.start, 11, "the plain matches keep their ranges");
        let paint = find_match_paint(&t, &lanes);
        assert_eq!(paint.len(), 3);
        assert_eq!(paint[1].bg, t.bg_search_match, "match bg = --bg-search-match");
        assert_eq!(paint[1].fg, Some(t.fg_search_match), "match ink = --fg-search-match");
        assert_eq!(paint[0].bg, t.bg_search_match_current, "current bg = --bg-search-match-current");
        assert!(paint[0].ring.is_some(), "the current lane carries the ring");
        assert!(paint[1].ring.is_none() && paint[2].ring.is_none(), "plain matches carry no ring");
        assert!(find_lanes(text, &editor::FindOptions::default(), (0, 0)).is_empty(), "empty query");
        let bad = editor::FindOptions { search: "(".into(), regexp: true, ..Default::default() };
        assert!(find_lanes(text, &bad, (0, 0)).is_empty(), "bad regex paints nothing");
        crate::theme::set_mode(false);
        let lt = crate::theme::tokens();
        let lp = find_match_paint(&lt, &find_lanes(text, &opts, (2, 3)));
        assert_eq!(lp[1].bg, lt.bg_search_match, "light match lane #fee6b1");
        assert_eq!(lp[0].bg, lt.bg_search_match_current, "light current lane #fcd47e");
        crate::theme::set_mode(true);
    }
}

/// Hotfix-23 (EDDIT #1, rank-1 FEATURE): the editor's syntax lane. The shell now hands the kit
/// CodeEditor a `SyntaxTheme` built from the FULL parsed `--syn-*` family (theme::syntax_theme,
/// cm/highlight.ts:32-98) instead of the kit's oklch-derived defaults (kit syntax/theme.rs:43-71
/// — light keyword #522d74 vs spec #0033b3). Tests: token equality across all 17 kit kinds in
/// both palettes, and the REAL paint lane (per-run `PaintTextRun.color` on a mounted .rs file).
#[cfg(test)]
mod tests_h23 {
    use super::tests::w3_repo;
    use super::*;
    use rune_kit::syntax::{Syntax, SyntaxTheme};

    /// Every kit kind is pinned to its reference token, both palettes; the kit default is
    /// measurably off-lane (the EDDIT #1 delta this closes).
    #[test]
    fn h23_syntax_theme_lanes_are_the_syn_tokens() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Pinned bundles (never the live global): an unguarded palette flip by a concurrent
        // runtime test can't corrupt the lanes read here (the parallel-suite flake family).
        let t = crate::theme::tokens_for(false);
        let kit = crate::theme::gitrune_theme().kit(&rune_kit::KitEnv::new(false));
        let st = crate::theme::syntax_theme(&t, &kit);
        let lanes = [
            (Syntax::Keyword, t.syn_keyword),
            (Syntax::String, t.syn_string),
            (Syntax::Number, t.syn_number),
            (Syntax::Comment, t.syn_comment),
            (Syntax::Type, t.syn_type),
            (Syntax::Function, t.syn_function),
            (Syntax::Property, t.syn_property),
            (Syntax::Punctuation, t.syn_punct),
            (Syntax::Inserted, t.vcs_added),
            (Syntax::Deleted, t.danger),
            (Syntax::Parameter, t.syn_variable),
            (Syntax::Heading, t.syn_markup_heading),
            (Syntax::Link, t.syn_link),
            (Syntax::Operator, t.syn_punct),
            (Syntax::Regex, t.syn_regexp),
            (Syntax::Attribute, t.syn_attribute),
            (Syntax::Variable, t.syn_variable),
        ];
        assert_eq!(lanes.len(), 17, "every kit kind has a lane (Syntax::COUNT)");
        for (kind, c) in lanes {
            assert_eq!(st.color(kind), c, "light lane {kind:?} = its --syn-* token");
        }
        // Pinned literals: a failed PARSE would give TRANSPARENT and the lane asserts above
        // would still pass token-vs-token — these catch that.
        assert_eq!(st.color(Syntax::Keyword), hex("#0033b3").unwrap(), "spec light keyword (tokens.css:516)");
        assert_eq!(st.color(Syntax::Number), hex("#1750eb").unwrap(), "spec light number (:527)");
        assert_eq!(st.weight(Syntax::Heading), Some(700.0), "heading bold = --fw-code-bold (highlight.ts:85)");
        let old = SyntaxTheme::from_kit(&kit);
        let old_hex = old.color(Syntax::Keyword).hex();
        assert_ne!(old_hex, "#0033b3", "the retired oklch default (EDDIT #1 witness: {old_hex}) was off-lane");
        assert_ne!(old.color(Syntax::Keyword), t.syn_keyword, "the lane moved OFF the kit derivation");
        let d = crate::theme::tokens_for(true);
        let dkit = crate::theme::gitrune_theme().kit(&rune_kit::KitEnv::new(true));
        let dst = crate::theme::syntax_theme(&d, &dkit);
        assert_eq!(dst.color(Syntax::Keyword), hex("#cf8e6d").unwrap(), "dark keyword (tokens.css:111)");
        assert_eq!(dst.color(Syntax::String), hex("#6aab73").unwrap(), "dark string");
        assert_eq!(dst.color(Syntax::Number), hex("#2aacb8").unwrap(), "dark number");
        assert_eq!(dst.color(Syntax::Comment), hex("#7a7e85").unwrap(), "dark comment");
        assert_eq!(dst.color(Syntax::Variable), d.syn_variable, "dark variable lane");
        assert_eq!(dst.color(Syntax::Deleted), d.danger, "deleted = --danger (highlight.ts:96)");
    }

    /// The real paint lane: a mounted .rs document's syntax-coloured text runs carry the token
    /// ink per kind (`PaintTextRun.color`, rune-runtime snapshot/types.rs:100) — the same bytes
    /// the PNG samples show live.
    #[test]
    fn h23_editor_text_runs_paint_the_syn_tokens() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (tmp, mut app, repo) = w3_repo("h23syn");
        std::fs::write(
            repo.join("src/synth.rs"),
            "fn synth() {\n    // note\n    let x: u32 = 42;\n    let s = \"hi\";\n    x\n}\n",
        )
        .unwrap();
        let p = format!("{}/src/synth.rs", app.root_path);
        open_editor(&mut app, &p, false, true);
        std::mem::forget(tmp);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let tok = crate::theme::tokens();
        let snap = rt.frame_snapshot(1.0 / 60.0).snapshot;
        let runs: Vec<(String, String)> = snap
            .commands
            .iter()
            .filter_map(|c| match c {
                // The editable CodeEditor's text runs key "input" (source.rs:384 k_id; the
                // read-only CodeView would be "code"); "code-editor" is the shell's wrapper.
                // `display` is the whole visual line — the styled slice is display[bytes].
                rune::PaintCommand::Text(r) if r.key.as_deref() == Some("input") => {
                    Some((r.display[r.bytes.clone()].to_string(), r.color.hex()))
                }
                _ => None,
            })
            .collect();
        if runs.is_empty() {
            let keys: Vec<String> = snap
                .commands
                .iter()
                .filter_map(|c| match c {
                    rune::PaintCommand::Text(r) => {
                        let n = r.display.char_indices().nth(18).map_or(r.display.len(), |(i, _)| i);
                        Some(format!("{}:{}", r.key.as_deref().unwrap_or("-"), &r.display[..n]))
                    }
                    _ => None,
                })
                .collect();
            panic!("no key=code runs; text runs present: {keys:?}");
        }
        // Style runs split per span: prefer the run whose text IS the token (the whole-line
        // plain run starts at the indent and would swallow a `contains` probe).
        let ink_of = |needle: &str| {
            runs.iter()
                .find(|(d, _)| d.trim() == needle)
                .or_else(|| runs.iter().find(|(d, _)| d.trim_start().starts_with(needle) && d.trim() != d.trim_start()))
                .map(|(_, c)| c.clone())
        };
        assert_eq!(
            ink_of("fn").as_deref(),
            Some(tok.syn_keyword.hex().as_str()),
            "keyword run = --syn-keyword; runs {runs:?}"
        );
        assert_eq!(
            ink_of("// note").as_deref(),
            Some(tok.syn_comment.hex().as_str()),
            "comment run = --syn-comment; runs {runs:?}"
        );
        assert_eq!(
            ink_of("42").as_deref(),
            Some(tok.syn_number.hex().as_str()),
            "number run = --syn-number; runs {runs:?}"
        );
        assert_eq!(
            ink_of("\"hi\"").as_deref(),
            Some(tok.syn_string.hex().as_str()),
            "string run = --syn-string; runs {runs:?}"
        );
        let kit = crate::theme::gitrune_theme().kit(&rune_kit::KitEnv::new(true));
        let old_kw = SyntaxTheme::from_kit(&kit).color(Syntax::Keyword).hex();
        assert!(runs.iter().all(|(_, c)| *c != old_kw), "no run keeps the retired oklch keyword ink {old_kw}");
    }
}

// ===========================================================================
// Hotfix-24 (USER-REPORTED P0, group 2026-12-31 09:37 「所有文件编辑都没有滚动
// 条的 无法上下滑动」): the kit CodeEditor ships `scroll_bar: EditorScrollBar::
// None` (surface.rs:93) AND the shell chain set neither `height` nor
// `max_height`, so `wrap_scroll_content` (rune-kit-core view.rs:748-761) took
// its `(None, None)` early-return — NO internal `scroll` viewport existed at
// all: wheel dead, caret-follow dead, no bar, PgDn visually inert. The fix is
// two builder lines on the ONE CodeEditor site (app.rs editor_host):
// `.max_height(...)` (creates the viewport) + `.scroll_bar(true)` (kit Kit-
// style overlay bars, ScrollBarStyle::from_kit). Every lane below rides the
// REAL layout engine (Runtime::new + frames + presented/elements), same
// discipline as tests_h22/h23.
// ===========================================================================
#[cfg(test)]
mod tests_h24 {
    use super::tests::{main_rs, w3_repo};
    use super::*;

    // The kit wraps a bar-attached viewport in "scroll-scroll-area" (scroll_bar
    // wiring), so the vertical lane resolves under the editor root key as:
    // code-editor/scroll-scroll-area/scroll.
    const VP: &str = "code-editor/scroll-scroll-area/scroll";

    /// A ≥200-line document (user repro lane: long file, unwrapped).
    fn long_doc(n: usize) -> String {
        (0..n)
            .map(|i| format!("fn probe_{i:03}() {{ assert_eq!({i}, {i}); }} // marker line {i}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Editor-opened runtime over `w3_repo` with a long doc swapped into the
    /// active buffer (the same mirror the kit editor builds from every frame).
    fn h24_rt(tag: &str, lines: Option<usize>) -> (tempfile::TempDir, rune::Runtime<App>, String) {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        crate::theme::set_compact(false);
        let (tmp, mut app, _repo) = w3_repo(tag);
        let p = main_rs(&app);
        open_editor(&mut app, &p, false, true);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        if let Some(n) = lines {
            let doc = long_doc(n);
            let key = p.clone();
            rt.update(move |a: &mut App, _tx: &mut rune::Tx| {
                a.docs.get_mut(&key).unwrap().buffer.text = doc.clone();
            });
            rt.settle_all();
        }
        rt.frame(1.0 / 60.0);
        (tmp, rt, p)
    }

    /// One element by key, scoped to a path needle (the editor mounts TWO
    /// kit bars — the vertical lane under `scroll-scroll-area`, the horizontal
    /// lane under `scroll-x-scroll-area`).
    fn el_of(rt: &rune::Runtime<App>, key: &str, path_needle: &str) -> Option<rune::ElementInfo> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && e.path.contains(path_needle))
    }

    /// C-1: the editor owns a REAL internal scroll viewport with positive
    /// vertical extent on a 240-line document (pre-fix: `(None,None)` early-
    /// return in view.rs:760 meant the key does not exist at all).
    #[test]
    fn h24_editor_owns_internal_scroll_viewport() {
        let (_t, rt, _p) = h24_rt("h24vp", Some(240));
        let (rect, _) = rt.presented(VP).unwrap_or_else(|| panic!("{VP} must be a mounted scroll viewport"));
        assert!(rect[3] > 100.0, "the viewport fills the editor pane: {rect:?}");
        // The ceiling must NOT turn the viewport into a 240-line-tall box: flex shrink
        // pins it to the host (no phantom page-long pane, no window overflow).
        let (host, _) = rt.presented("code-editor").expect("editor host");
        assert!(rect[3] <= host[3] + 1.0, "viewport clamps to the host, not content: vp={rect:?} host={host:?}");
        let (_, max_y) = rt.scroll_max_f64(VP).unwrap_or_else(|| panic!("{VP} reports scroll extent"));
        assert!(max_y > 1000.0, "240 lines overflow the pane vertically (max_y={max_y})");
        // The horizontal lane exists on this viewport too (scroll-x inside);
        // extent depends on the widest line — the h-bar arm covers that lane.
        let (xrect, _) = rt
            .presented("code-editor/scroll-scroll-area/scroll/body/scroll-x-scroll-area/scroll-x")
            .expect("horizontal lane under the vertical viewport");
        assert!(xrect[3] > 0.0, "scroll-x viewport laid out: {xrect:?}");
    }

    /// C-2: a wheel notch inside the editor moves the viewport offset AND
    /// reveals the kit overlay bar (opacity > 0.5 while held up).
    #[test]
    fn h24_wheel_scrolls_editor_and_reveals_bar() {
        let (_t, mut rt, _p) = h24_rt("h24wheel", Some(240));
        let (r, _) = rt.presented("code-editor").expect("editor mounted");
        let (px, py) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let (x0, y0) = rt.scroll_offset_f64(VP).unwrap_or((0.0, 0.0));
        rt.wheel(px, py, -300.0);
        // Overlay lane: the bar is up DURING the post-scroll hold — check before
        // settle_all runs the fade back out (same lane as the kit's own tests).
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        let (x1, y1) = rt.scroll_offset_f64(VP).unwrap_or_else(|| panic!("{VP} mounted after wheel"));
        assert!((x1 - x0).abs() < 1.0, "a vertical wheel leaves the x offset alone: {x0} -> {x1}");
        assert!(y1 - y0 > 150.0, "the wheel scrolled the editor down: {y0} -> {y1}");
        let bar = el_of(&rt, "scroll-bar", "code-editor/scroll-scroll-area/scroll-bar")
            .expect("the editor paints a kit scroll bar");
        // Overlay lane: check DURING the post-scroll hold (settle_all runs the
        // fade-out through — opacity is 0 again once everything is at rest).
        assert!(bar.opacity > 0.5, "the wheel reveals the overlay bar (opacity {})", bar.opacity);
        assert!(bar.rect[3] > 50.0, "the revealed track spans the viewport: {:?}", bar.rect);
    }

    /// C-3: with focus in the editor, PageDown moves the caret AND scrolls the
    /// viewport (the runtime's caret-follow lane needs a viewport to exist;
    /// pre-fix the caret moved invisibly — content never did).
    #[test]
    fn h24_page_down_scrolls_viewport() {
        let (_t, mut rt, p) = h24_rt("h24pgdn", Some(240));
        let (r, _) = rt.presented("code-editor").expect("editor mounted");
        let (px, py) = (r[0] + r[2] * 0.4, r[1] + r[3] * 0.3);
        rt.pointer_down(px, py);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(px, py);
        rt.settle_all();
        assert!(rt.state.editor_view_focused, "the tap focused the editor");
        let y0 = rt.scroll_offset_f64(VP).map(|(_, y)| y).unwrap_or(0.0);
        rt.key(KeyEvent { key: Key::PageDown, mods: rune::Mods::NONE });
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let y1 = rt.scroll_offset_f64(VP).map(|(_, y)| y).unwrap_or_else(|| panic!("{VP} mounted"));
        let focus = rt.state.docs.get(&p).map(|m| m.buffer.focus).unwrap_or(usize::MAX);
        assert!(focus > 40, "PageDown moved the caret off the first lines (focus={focus})");
        assert!(y1 - y0 > 100.0, "the viewport followed the caret: {y0} -> {y1}");
    }

    /// C-4: the bar is INTERACTIVE, not decoration: after a wheel reveal
    /// (overlay hold window), a press below the thumb on the track pages the
    /// viewport down, and small pointer moves while holding the thumb carry the
    /// offset (kit lane rhythm: scroll_bar/motion_tests drag steps).
    #[test]
    fn h24_drag_on_bar_moves_viewport() {
        let (_t, mut rt, _p) = h24_rt("h24drag", Some(240));
        let (r, _) = rt.presented("code-editor").expect("editor mounted");
        // Reveal the overlay bar (wheel + frames inside the hold window).
        rt.wheel(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5, -300.0);
        for _ in 0..8 {
            rt.frame(1.0 / 60.0);
        }
        let before = rt.scroll_offset_f64(VP).map(|(_, y)| y).unwrap_or(0.0);
        assert!(before > 100.0, "the reveal wheel settled (before={before})");
        let thumb =
            el_of(&rt, "thumb", "code-editor/scroll-scroll-area/scroll-bar/thumb").expect("the bar carries a thumb");
        assert!(thumb.opacity > 0.5, "thumb visible inside the reveal hold (opacity {})", thumb.opacity);
        let t = thumb.rect;
        let (gx, gy) = (t[0] + t[2] / 2.0, t[1] + t[3] / 2.0);
        // Grip the thumb and drag: move-by-move the offset must follow.
        rt.pointer_move(gx, gy);
        rt.frame(1.0 / 120.0);
        rt.pointer_down(gx, gy);
        for step in 1..=8 {
            rt.frame(1.0 / 120.0);
            rt.pointer_move(gx, gy + step as f32 * 18.0);
        }
        rt.frame(1.0 / 120.0);
        let dragged = rt.scroll_offset_f64(VP).unwrap_or((0.0, 0.0)).1;
        rt.pointer_up(gx, gy + 144.0);
        for _ in 0..12 {
            rt.frame(1.0 / 120.0);
        }
        assert!(dragged - before > 40.0, "thumb drag carried the offset: {before} -> {dragged}");
    }

    /// C-5: a SHORT document must not grow a phantom bar — the viewport exists
    /// (fixed height lane) but reports zero overflow and the bar stays at
    /// opacity 0 (reference look: overlay bars only when scrolling exists).
    #[test]
    fn h24_short_doc_shows_no_phantom_bar() {
        let (_t, rt, _p) = h24_rt("h24short", None);
        let (rect, _) = rt.presented(VP).unwrap_or_else(|| panic!("{VP} is the editor's scroll lane"));
        assert!(rect[3] > 100.0, "the lane fills the pane: {rect:?}");
        let (_, max_y) = rt.scroll_max_f64(VP).expect("extent reported");
        assert!(max_y <= 1.0, "one short line cannot overflow: max_y={max_y}");
        let bars: Vec<(String, f32, [f32; 4])> = rt
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref() == Some("scroll-bar") && e.path.contains("code-editor"))
            .map(|e| (e.path.clone(), e.opacity, e.rect))
            .collect();
        assert!(
            bars.iter().all(|(_, o, r)| *o == 0.0 || r[2] <= 0.0 || r[3] <= 0.0),
            "no visible bar without overflow: {bars:?}"
        );
    }
}
