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

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rune::{
    Current, Cx, El, HasPopup, Icon, Key, KeyEvent, PillStyle, Pixels, ScrollSpec, TextEdit, col, hex, icon, row, text,
};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, KitCx, Menu, MenuEntry, MenuItem, MenuState, Placement,
    TextInput, root,
};

use crate::actions;
use crate::engine::Engine;
use crate::icons;
use crate::menu;
use crate::tree;
use crate::model::{
    self, RecentRow, clone_dir_name, group_name_error, join_path, parse_clone_depth, project_color_index,
    project_initials, recent_rows, validate_clone,
};
use crate::theme;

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
    /// Git progress line for the running engine job (fetch/pull/push/checkout/branch).
    pub git_progress: Arc<Mutex<String>>,
    /// Git job outcome slot: (label, Ok/Err).
    pub git_inbox: GitInbox,
    /// Last rendered git progress (repaint trigger, like clone_progress_shown).
    pub git_progress_shown: String,
    /// Toast line shown under the top bar (Balloon/notification stand-in until W19).
    pub toast: Option<String>,
    /// Window-point anchor for the pointer-anchored tool-bar context menu (g02-21).
    pub menu_at: Option<(f32, f32)>,
    /// New Branch prompt (input dialog stand-in): name being typed.
    pub new_branch: Option<TextEdit>,
    /// The toolbar layout persisted at appearance.mainToolbar (None = default).
    pub toolbar: Option<model::ToolbarLayout>,
    /// Title bar is Compact (32px) — setting hook per appearance.compactMode (g02-0).
    pub compact: bool,
    /// The title last pushed to the native window (poll diff, title.ts:24-51's `last`).
    pub title_shown: String,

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
            git_progress: Arc::new(Mutex::new(String::new())),
            git_inbox: Arc::new(Mutex::new(None)),
            git_progress_shown: String::new(),
            toast: None,
            menu_at: None,
            new_branch: None,
        }
    }
}

/// Wall clock in epoch ms (no chrono dependency).
pub fn epoch_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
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
pub fn tree_decorations(s: &App) -> tree::Decorations {
    tree::Decorations::from_status(&s.vcs_status)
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

/// `openFile` (operations.ts:149-160): the reference opens an editor tab; with no editor
/// feature shipped yet the shell records the active document path - the title-bar file part and
/// `active_file` (title.ts:12-22) follow the tree from this slice (editor tabs = W4, NOTE).
pub fn open_file_in_tree(s: &mut App, path: &str) {
    s.active_doc = Some(path.to_string());
    s.nav.push(&format!("file://{path}"));
    notify(s, &format!("Opened {} in the editor (editor UI arrives with W4)", tree::name_of(path)));
}

/// Enter / double-click: `activate` (Tree.tsx:472-477, ProjectView.tsx:525-529) - folders
/// toggle, files open.
pub fn tree_activate(s: &mut App, key: &str) {
    let model = tree_build(s);
    let Some(node) = model.by_key.get(key) else { return };
    if node.dir {
        tree_toggle(s, key);
    } else if node.placeholder.is_none() {
        open_file_in_tree(s, &node.path);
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
        s.toast = Some(format!("Cannot create {what}: {err}"));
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
        s.toast = Some(format!("Cannot rename: {err}"));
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
        s.toast = Some(format!("Some items could not be deleted: {}", errors.join("; ")));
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
            s.toast = Some(format!("Paste failed: {e}"));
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
    s.toast = Some(format!("Copied {joined}"));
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
    s.active_doc.as_deref()
}
/// `HH:MM` at the reference machine's fixed +08:00 zone (V4 S6-1 convention).
pub fn clock_hhmm() -> String {
    let secs = (epoch_ms() as i64) / 1000 + 8 * 3600;
    let tod = secs.rem_euclid(86_400);
    format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60)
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
    match s.engine.open_project(path) {
        Ok(()) => {
            s.route = Route::Workbench;
            s.recent_menu.close();
            s.gear_menu.close();
            s.group_menu.close();
            s.clone.open = false;
        }
        Err(e) => s.status_message = e,
    }
    refresh(s);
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

/// Snapshot refresh after engine mutations (recents/groups/root/tree/selection).
fn refresh(s: &mut App) {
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
pub fn spawn_git(s: &mut App, label: &str, job: impl Fn(&Engine, &dyn Fn(String)) -> Result<(), String> + Send + 'static) {
    let label = label.to_string();
    let inbox = Arc::clone(&s.git_inbox);
    let progress = Arc::clone(&s.git_progress);
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    if let Ok(mut g) = progress.lock() {
        *g = format!("{label}…");
    }
    std::thread::spawn(move || {
        let result: Result<(), String> = (|| {
            let mut engine = Engine::new(dir);
            engine.open_project(std::path::Path::new(&root))?;
            job(&engine, &move |line: String| {
                let text = line.replace('\r', "\n");
                if let Some(last) = text.lines().next_back().map(str::trim)
                    && !last.is_empty()
                    && let Ok(mut g) = progress.lock()
                {
                    *g = last.to_string();
                }
            })
        })();
        if let Ok(mut g) = inbox.lock() {
            *g = Some((label, result));
        }
    });
}

/// Jobs without a streaming callback (checkout, create branch): adapt to the same shape.
#[allow(dead_code)] // W5/W7 call it for rename/delete branch rows.
pub fn spawn_git_quiet(s: &mut App, label: &str, job: impl Fn(&Engine) -> Result<(), String> + Send + 'static) {
    spawn_git(s, label, move |e: &Engine, _on| job(e));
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
    s.git_progress_shown.clear();
    match result {
        Ok(()) => s.toast = Some(format!("{label} finished")),
        Err(e) => s.toast = Some(format!("{label} failed: {e}")),
    }
    // HEAD/branches may have moved: refresh what the chrome shows (g03-11 widget + popup list).
    if s.engine.is_open() {
        s.branches = s.engine.vcs_branches().unwrap_or_default();
    }
    dirty = true;
    dirty
}

/// W2/W3 poll entry: git jobs, the clone worker, the finished file-op reload and the tree
/// row caches, from `AppSpec::poll`.
pub fn poll_all(s: &mut App) -> bool {
    let mut dirty = git_poll(s) || clone_poll(s);
    // A finished engine job moved the disk or the index: reload the loaded listings once here,
    // off the paint path (rune AGENTS), then refresh the decorations (g04-115 fsChanged arm).
    if s.tree_rev_pending {
        s.tree_rev_pending = false;
        for d in s.listings.keys().cloned().collect::<Vec<_>>() {
            read_dir(s, &d);
        }
        s.vcs_status = s.engine.vcs_status().unwrap_or_default();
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
    s.tree_cut_cache =
        s.file_clipboard.as_ref().filter(|(_, c)| *c).map(|(p, _)| p.clone()).unwrap_or_default();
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

/// The toast/status line for an unimplemented or stub action (the shell's stand-in for the
/// reference's notification balloon; logged to the console too, per the slice brief).
pub fn notify(s: &mut App, msg: &str) {
    eprintln!("gitrune: {msg}");
    s.toast = Some(msg.to_string());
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
    let key: String = s.root_path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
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

/// Writes one global settings key and refreshes the cached snapshot (settings_set returns the
/// new effective settings; the view never reads files itself).
pub fn set_setting(s: &mut App, key: &str, value: serde_json::Value) {
    match s.engine.settings_set(key, value) {
        Ok(settings) => s.settings = settings,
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
    /// The folder picker standing in for the reference's plugin-dialog open({directory:true}).
    fn pick_folder(&mut self, title: &str, default: Option<PathBuf>, on_pick: FolderPick);
}

impl UiOps for rune::Tx {
    fn quit(&mut self) {
        rune::Tx::quit(self);
    }
    fn copy_text(&mut self, text: &str) {
        rune::Tx::copy(self, text.to_string());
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
pub fn checkout_branch(s: &mut App, branch: &str) {
    let name = branch.to_string();
    spawn_git(s, &format!("Checking out {name}"), move |e: &Engine, _on| e.vcs_checkout(&name, false));
}

/// The New Branch prompt: the popup's row opens an input card; Create runs
/// `vcs_create_branch(name, None, true)` (the reference's dialog checks out by default).
pub fn create_branch(s: &mut App, name: &str) {
    let n = name.trim().to_string();
    if n.is_empty() {
        return;
    }
    spawn_git(s, &format!("Creating branch {n}"), move |e: &Engine, _on| e.vcs_create_branch(&n, None, true));
}

/// Dispatches an action id through the registry table (`actions::route`) and performs it.
/// Menu rows, the branch popup and the chord handler all come here, matching the reference's
/// single `executeAction` funnel.
pub fn dispatch(s: &mut App, id: &str, tx: &mut dyn UiOps) {
    // W3 (G4): the project-view ids run against the tree state first (executeAction reaches
    // every feature through one funnel, src/platform/actions.ts).
    if menu::tree_dispatch(s, id, tx) {
        return;
    }
    let Some(tw) = model::tool_window(id.strip_prefix("toolwindow.").unwrap_or("")) else {
        match actions::route(id) {
            actions::Outcome::AppQuit => tx.quit(),
            actions::Outcome::ToggleTheme => toggle_theme(s),
            actions::Outcome::Settings => notify(s, "Settings open in a separate window (W15)"),
            actions::Outcome::OpenProject => open_project_dialog(s, tx),
            actions::Outcome::CloseProject => close_project(s),
            actions::Outcome::NavBack => {
                if s.nav.can_back() {
                    // Executing the move needs the editor (W4); the stack + enabled state match
                    // the spec meanwhile (g02-77/78).
                    s.nav.back();
                    notify(s, "Back: the editor lands in W4 (history stack moved)");
                }
            }
            actions::Outcome::NavForward => {
                if s.nav.can_forward() {
                    s.nav.forward();
                    notify(s, "Forward: the editor lands in W4 (history stack moved)");
                }
            }
            actions::Outcome::WindowNew => notify(s, "New Window: rune multi-window is not wired yet (NOTE)"),
            actions::Outcome::VcsFetch => spawn_git(s, "Fetching", |e, on| e.vcs_fetch(on)),
            actions::Outcome::VcsUpdate => spawn_git(s, "Updating project", |e, on| e.vcs_update(false, on)),
            actions::Outcome::VcsPush => spawn_git(s, "Pushing", |e, on| e.vcs_push(on)),
            actions::Outcome::VcsNewBranch => s.new_branch = Some(TextEdit::default()),
            actions::Outcome::VcsCheckoutRevision => notify(s, "Checkout Tag or Revision… arrives with the W9 log"),
            actions::Outcome::VcsCheckout => {}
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
            actions::Outcome::ToggleCompact => {
                // appearance.compactMode (the reference toggles :root[data-compact]; the bar
                // follows 40 → 32px, g02-0).
                s.compact = !s.compact;
                set_setting(s, "appearance.compactMode", serde_json::json!(s.compact));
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
    s.new_popup = false;
    s.local_history = None;
    s.tree_query.clear();
    s.tree_menu.close();
    s.tree_title_menu.close();
    s.tree_options_menu.close();
    s.nav = model::NavHistory::default();
    s.branches.clear();
    s.branch_popup.close();
    s.project_menu.close();
    s.workbench_gear.close();
    s.toolbar_menu.close();
    s.menu_open = None;
    s.menu_expanded = false;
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

fn glyph(i: &'static Icon, size: f32) -> El {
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
    let manage = Menu::new("welcome-gear-menu")
        .label("Manage")
        .trigger(gear_trigger())
        .open_state(&s.gear_menu, |a: &mut App| &mut a.gear_menu)
        .placement(Placement::TopStart)
        .min_width(280.0)
        .item(
            MenuItem::new("Settings…")
                .key("gear-menu-settings")
                .icon(&icons::SETTINGS)
                .shortcut("Ctrl+Alt+S")
                .on_select(|a: &mut App| {
                    a.status_message = "Settings open in the workbench window (later W slice)".into()
                }),
        )
        .item(MenuItem::new("Keymap…").key("gear-menu-keymap").icon(&icons::KEYBOARD).on_select(|a: &mut App| {
            a.status_message = "Keymap settings open in the workbench window (later W slice)".into()
        }))
        .separator_keyed("gear-menu-sep-1")
        .item(
            MenuItem::new("Keymap Reference")
                .key("gear-menu-keymap-reference")
                .icon(&icons::KEYBOARD)
                .on_select(|a: &mut App| a.status_message = "Keymap Reference (later W slice)".into()),
        )
        .item(MenuItem::new("Show Log in Explorer").key("gear-menu-show-log").icon(&icons::FOLDER_OPEN).on_select_tx(
            |a: &mut App, tx: &mut rune::Tx| {
                let dir = a.engine.app_log_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = tx.open_path(&dir);
            },
        ))
        .separator_keyed("gear-menu-sep-2")
        .item(
            MenuItem::new("About GitRune")
                .key("gear-menu-about")
                .on_select(|a: &mut App| a.status_message = format!("About GitRune — version {}", a.version.clone())),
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
        let mut menu = Menu::new(format!("recent-menu-{row_i}"))
            .label("Project actions")
            .trigger(trigger())
            .open_state(&s.recent_menu, |a: &mut App| &mut a.recent_menu)
            .on_toggle(move |a: &mut App| {
                a.recent_menu_row = row_i;
            })
            .min_width(280.0)
            .item(
                MenuItem::new("Open")
                    .key(format!("recent-menu-{row_i}-open"))
                    .icon(&icons::FOLDER_OPEN)
                    .on_select(move |a: &mut App| open_recent(a, store)),
            )
            .item(
                MenuItem::new("Open in New Window")
                    .key(format!("recent-menu-{row_i}-new-window"))
                    .icon(&icons::FOLDER_OPEN)
                    .aria_disabled(true)
                    .help("window_open_project(newWindow) arrives with the workbench slices")
                    .on_select(|_a: &mut App| {}),
            )
            .item(
                MenuItem::new("Show in Finder")
                    .key(format!("recent-menu-{row_i}-reveal"))
                    .icon(&icons::EXTERNAL_LINK)
                    .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                        let _ = a;
                        // revealItemInDir parity (RecentList.tsx:141-146); failures swallow.
                        let _ = tx.reveal_path(PathBuf::from(&path_reveal));
                    }),
            )
            .item(MenuItem::new("Copy Path").key(format!("recent-menu-{row_i}-copy")).icon(&icons::COPY).on_select_tx(
                move |a: &mut App, tx: &mut rune::Tx| {
                    let _ = a;
                    tx.copy(path_copy.clone());
                },
            ))
            .separator_keyed(format!("recent-menu-{row_i}-sep-1"))
            .item(
                MenuItem::new("Move to Group")
                    .key(format!("recent-menu-{row_i}-move"))
                    .icon(&icons::FOLDER)
                    .submenu_entries(move_entries),
            )
            .separator_keyed(format!("recent-menu-{row_i}-sep-2"))
            .item(
                MenuItem::new("Remove from Recent Projects…")
                    .key(format!("recent-menu-{row_i}-remove"))
                    .icon(&icons::CLOSE)
                    .danger(true)
                    .on_select(move |a: &mut App| {
                        a.remove_dialog = Some(store);
                    }),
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
        .fill(if selected { t.bg_selected.mix(t.bg_island, 0.3) } else { rune::Color::TRANSPARENT })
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
        .on_secondary_press(move |a: &mut App, _p, _tx| {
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
        let mut menu = Menu::new(format!("recent-group-menu-{row_i}"))
            .label("Group actions")
            .trigger(trigger())
            .open_state(&s.group_menu, |a: &mut App| &mut a.group_menu)
            .on_toggle(move |a: &mut App| a.group_menu_row = row_i)
            .min_width(260.0)
            .item(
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
            )
            .item(
                MenuItem::new("New Project Group…")
                    .key(format!("recent-group-menu-{row_i}-new"))
                    .icon(&icons::PLUS)
                    .on_select(|a: &mut App| {
                        a.group_prompt = Some(GroupPrompt { rename: None, edit: TextEdit::default(), move_path: None });
                    }),
            )
            .separator()
            .item(
                MenuItem::new("Remove Group")
                    .key(format!("recent-group-menu-{row_i}-remove"))
                    .icon(&icons::CLOSE)
                    .danger(true)
                    .on_select(move |a: &mut App| remove_group(a, &remove_name)),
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
        .fill(if selected { t.bg_selected.mix(t.bg_island, 0.3) } else { rune::Color::TRANSPARENT })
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
        .on_secondary_press(move |a: &mut App, _p, _tx| {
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
            Button::new("Open")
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
            Button::new("Clone Repository")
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
                a.status_message = "Settings open in the workbench window (later W slice)".into()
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
                        Button::new("Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.remove_dialog = None)
                            .build(k)
                            .key("remove-dialog-cancel"),
                    )
                    .child(
                        Button::new("Remove")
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
                        Button::new("Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| a.group_prompt = None)
                            .build(k)
                            .key("group-dialog-cancel"),
                    )
                    .child(
                        Button::new(ok_label)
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
                        Button::new("Cancel")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                a.clone.open = false;
                                a.clone.error = None;
                            })
                            .build(k)
                            .key("welcome-clone-cancel"),
                    )
                    .child(
                        Button::new("Clone")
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
        .hover(t.caption_close_hover)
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
            let menu = push_entries(
                Menu::new(format!("menu-popup-{id}"))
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
            if s.menu_expanded {
                s.menu_expanded = false;
                s.menu_open = None;
                return true;
            }
            if s.new_branch.is_some() {
                s.new_branch = None;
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
    if ev.is_command('n') && m.alt && !m.shift {
        dispatch(s, "vcs.newBranch", tx);
        return true;
    }
    if ev.is_command('s') && m.alt && !m.shift {
        dispatch(s, "file.settings", tx);
        return true;
    }
    if m.cmd && m.shift && !m.alt && matches!(&ev.key, Key::Function(12)) {
        // Ctrl+Shift+F12 = toolwindow.hideAll (intellij-windows.ts:235; stash toggle, g02-68).
        s.tw.hide_all();
        save_tw_layout(s);
        return true;
    }
    if m.alt && !m.shift && !m.ctrl {
        match &ev.key {
            Key::Text(t) if t == "1" => return chord_toolwindow(s, "project", tx),
            Key::Text(t) if t == "9" => return chord_toolwindow(s, "git", tx),
            Key::Text(t) if t == "0" => return chord_toolwindow(s, "commit", tx),
            _ => {}
        }
        if matches!(ev.key, Key::Home) {
            // Alt+Home = Jump to Navigation Bar; on this shell the nearest living affordance is
            // the main menu strip (the reference's Alt also opens it) — wired to the toggle.
            toggle_menu_strip(s);
            return true;
        }
    }
    false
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
    let menu = push_entries(
        Menu::new("project-menu")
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
        let menu = Menu::new("vcs-fallback-menu")
            .label("Version Control")
            .trigger(button)
            .open_state(&s.branch_popup, |a: &mut App| &mut a.branch_popup)
            .placement(Placement::BottomStart)
            .min_width(240.0)
            .item(
                MenuItem::new("Clone…")
                    .key("vcs-fallback-clone")
                    .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "vcs.clone", tx)),
            )
            .item(
                MenuItem::new("Local History")
                    .key("vcs-fallback-local-history")
                    .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "vcs.localHistory", tx)),
            )
            .item(
                MenuItem::new("Show Git Log")
                    .key("vcs-fallback-show-log")
                    .on_select_tx(|a: &mut App, tx: &mut rune::Tx| dispatch(a, "vcs.showLog", tx)),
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

/// The Branches popup (g03-12..15): search placeholder "Search branches and actions" (its field
/// lives in the popup header in the reference; here the rows filter on the typed query through
/// the kit menu's own search — NOTE: kit Menu has no search field, the query TextEdit drives
/// `branch_rows` instead, so type-to-filter works via the tree), the five top actions with their
/// chords, then Local/Remote grouped rows with the current marker. Row click = Checkout (real);
/// the full per-row context menu (merge/rebase/rename/delete, g03-15) is partial → NOTE.
fn branches_popup(s: &App, k: &Kit, trigger: El, layer: &mut Vec<El>) -> El {
    let q = s.branch_query.text.trim().to_lowercase();
    let rows = model::branch_rows(
        &s.branches
            .iter()
            .filter(|b| q.is_empty() || b.name.to_lowercase().contains(&q))
            .map(|b| (b.name.clone(), b.remote, b.current))
            .collect::<Vec<_>>(),
    );
    let mut entries: Vec<MenuEntry> = Vec::new();
    // POPUP_ACTIONS exact order + labels (BranchWidget.tsx:128-134).
    for (id, label) in [
        ("vcs.update", "Update Project…"),
        ("vcs.commit", "Commit…"),
        ("vcs.push", "Push…"),
        ("vcs.newBranch", "New Branch…"),
        ("vcs.checkoutRevision", "Checkout Tag or Revision…"),
    ] {
        let item = MenuItem::new(label).key(format!("branch-action-{id}"));
        let item = match model::shortcut_label(id) {
            Some(h) => item.shortcut(h.to_string()),
            None => item,
        };
        entries.push(MenuEntry::item(item.on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
            a.branch_popup.close();
            dispatch(a, id, tx);
        })));
    }
    entries.push(MenuEntry::Separator);
    for (i, row) in rows.iter().enumerate() {
        match row.kind {
            model::BranchRowKind::Section => {
                // branches.ts section headers: exactly "Local" / "Remote".
                entries.push(MenuEntry::Label(row.label.clone()));
            }
            _ => {
                let name = row.branch.clone().unwrap_or_default();
                let current = row.current;
                // Current branch: the accent marker; others (local or remote) the plain branch
                // glyph (BranchWidget.tsx:866-884 — favorites/star is the W7 row polish).
                let icon = if current { &icons::CURRENT_BRANCH } else { &icons::BRANCH };
                let item = MenuItem::new(name.clone())
                    .key(format!("branch-row-{i}"))
                    .icon(icon)
                    .radio(current)
                    .help(if current {
                        "Current branch"
                    } else if row.remote {
                        "Check out this remote branch"
                    } else {
                        "Check out this branch"
                    })
                    .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                        a.branch_popup.close();
                        if !current {
                            a.nav.push(&format!("branch://{name}"));
                            checkout_branch(a, &name);
                        }
                        let _ = tx;
                    });
                entries.push(MenuEntry::item(item));
            }
        }
    }
    if let Some(err) = &s.branches_error {
        entries.push(MenuEntry::Label(format!("Cannot read branches: {err}")));
    }
    let menu = push_entries(
        Menu::new("branches-popup")
            .label("Git Branches")
            .trigger(trigger)
            .open_state(&s.branch_popup, |a: &mut App| &mut a.branch_popup)
            .placement(Placement::BottomStart)
            .min_width(280.0),
        entries,
    );
    menu.build(k, layer)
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
    let menu = push_entries(
        Menu::new("workbench-gear-menu")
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
    centre = centre.child(editor_island(s, k).grow(1.0).min_h(model::toolwindows::EDITOR_MIN_H));
    if bottom_visible {
        centre = centre.child(gap_handle(s, "bottom")).child(
            col().key("tw-git-slot").h(s.tw_bottom).shrink().w_full().child(tool_window_section(s, k, layer, "git")),
        );
    }
    let mut grid = row()
        .key("islands-grid")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .pl(gap)
        .pr(if right_window { 0.0 } else { gap })
        .pb(gap);
    if left_visible {
        grid = grid.child(left_side(s, k, layer)).child(gap_handle(s, "left"));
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
    frame = frame.child(stripe(s, "left")).child(grid);
    // g02-49: the right stripe only exists while a right/bottom-split window shows.
    if right_visible {
        frame = frame.child(stripe(s, "right"));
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
fn stripe(s: &App, side: &str) -> El {
    let width = model::toolwindows::STRIPE_ICON_BUTTON + model::toolwindows::STRIPE_OUTER_PADDING;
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
        .gap(10.0)
        .items_center();
    for tw in model::TOOL_WINDOWS
        .iter()
        .filter(|w| primary_side.contains(&w.anchor) && s.tw.stripe_buttons.get(w.id).copied().unwrap_or(false))
    {
        el = el.child(stripe_button(s, tw));
    }
    if side == "left" {
        el = el.child(col().key("stripe-left-spacer").grow(1.0).w_full());
        for tw in model::TOOL_WINDOWS
            .iter()
            .filter(|w| w.anchor == model::Anchor::Bottom && s.tw.stripe_buttons.get(w.id).copied().unwrap_or(false))
        {
            el = el.child(stripe_button(s, tw));
        }
    }
    el
}

fn stripe_button(s: &App, tw: &'static model::ToolWindowSpec) -> El {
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
    row()
        .key(format!("stripe-button-{}", tw.id))
        .role("button")
        .label(label.clone())
        .help(match tw.shortcut {
            Some(sc) => format!("{} ({})", tw.title, sc),
            None => tw.title.to_string(),
        })
        .w(model::toolwindows::STRIPE_ICON_BUTTON)
        .h(model::toolwindows::STRIPE_ICON_BUTTON)
        .shrink()
        .radius(6.0)
        .center()
        .a11y_selected(pressed)
        .child(glyph(icon, 20.0).color(if pressed { t.fg_strong } else { t.fg_muted }))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            // Stripe click = plain toggle (g02-65).
            dispatch(a, &format!("toolwindow.{}", tw.id), tx);
        })
}

/// A side gap splitter (g02-42: role=separator, aria-orientation, label "Resize {anchor} tool
/// window", tabIndex 0, col/row-resize cursor, 6px hit area). Drag clamps to the anchor minimum
/// (g02-39) — left 140 / right 160 / bottom 90 — and keeps the editor at ≥200×60 implicitly
/// because the centre column also has min sizes.
fn gap_handle(s: &App, anchor: &'static str) -> El {
    let _ = s;
    let vertical = anchor != "bottom";
    let label = format!("Resize {anchor} tool window");
    let min: f32 = match anchor {
        "left" => model::toolwindows::MIN_LEFT,
        "right" => model::toolwindows::MIN_RIGHT,
        _ => model::toolwindows::MIN_BOTTOM,
    };
    let base = col();
    base.key(format!("gap-{anchor}"))
        .role("separator")
        .label(label.clone())
        .help(label.clone())
        .orientation(if vertical { rune::Orientation::Vertical } else { rune::Orientation::Horizontal })
        .w(if vertical { model::toolwindows::ISLAND_GAP } else { 1.0 })
        .h(if vertical { 1.0 } else { model::toolwindows::ISLAND_GAP })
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
}

/// One tool window (g02-61 `<section data-toolwindow aria-label=title>`): 40px header
/// (g02-56 --h-header, --fg-emphasis, padding 0 6px 0 8px, gap 6) + body (g02-66
/// data-toolwindow-body). Island surface: --bg-island, radius 10 (g02-41).
fn tool_window_section(s: &App, k: &Kit, layer: &mut Vec<El>, id: &str) -> El {
    let t = theme::tokens();
    let Some(tw) = model::tool_window(id) else { return col().key(format!("tw-{id}-missing")) };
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
        .child(tool_window_body(s, k, tw.id))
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
    let opts_state: MenuState = s
        .tw_options_menu
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, m)| m.clone())
        .unwrap_or_default();
    let options_menu = Menu::new(format!("tw-{id}-options-menu"))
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
        MenuItem::new("Restore Default Layout")
            .key(format!("tw-{id}-opt-move-reset"))
            .on_select(|a: &mut App| {
                a.tw = model::ToolWindowStore::new_default();
                a.tw_left = model::toolwindows::DEFAULT_LEFT;
                a.tw_right = model::toolwindows::DEFAULT_RIGHT;
                a.tw_bottom = model::toolwindows::DEFAULT_BOTTOM;
                save_tw_layout(a);
            }),
    ));
    let options_menu = push_entries(options_menu, own_entries)
        .item(MenuItem::new("Move To").key(format!("tw-{id}-opt-move")).submenu_entries(move_items))
        .item(
            MenuItem::new(if maximized { "Restore Size" } else { "Maximize" })
                .key(format!("tw-{id}-opt-maximize"))
                .on_select(move |a: &mut App| {
                    a.tw.toggle_maximized(tw.anchor);
                    save_tw_layout(a);
                }),
        )
        .separator()
        .item(MenuItem::new("Hide").key(format!("tw-{id}-opt-hide")).shortcut("Shift+Escape").on_select(
            move |a: &mut App| {
                a.tw.hide(tw.id);
                save_tw_layout(a);
            },
        ));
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

/// Bodies: project = the depth-1 tree from W1 (now inside its tool window); commit/git/
/// notifications arrive in later slices and say so (honest placeholders + keys).
fn tool_window_body(s: &App, k: &Kit, id: &str) -> El {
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
        "commit" => body("Commit").child(
            text("The commit form arrives with W8")
                .key("tw-commit-placeholder")
                .font(k.ty.ui)
                .color(t.fg_muted)
                .pt(12.0),
        ),
        "git" => body("Git")
            .child(text("Git log arrives with W9").key("tw-git-placeholder").font(k.ty.ui).color(t.fg_muted).pt(12.0)),
        "notifications" => body("Notifications").child(
            text("Notifications arrive with W19")
                .key("tw-notifications-placeholder")
                .font(k.ty.ui)
                .color(t.fg_muted)
                .pt(12.0),
        ),
        _ => body(""),
    }
}

/// The editor island (g02-97/101): `div[data-editor-area]`, min 200×60, the empty state's hint
/// list — Commit…(Ctrl+K) / Update Project(Ctrl+T) / Show Git Log / Branches(Ctrl+Shift+`) /
/// Local History / the drop hint — each row dispatching its action (g02: hint rows carry
/// shortcutLabel text).
fn editor_island(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let _ = s;
    let hints: &[(&str, &str, &str)] = &[
        ("Commit…", "vcs.commit", "Ctrl+K"),
        ("Update Project", "vcs.update", "Ctrl+T"),
        ("Show Git Log", "vcs.showLog", ""),
        ("Branches", "vcs.branches", "Ctrl+Shift+`"),
        ("Local History", "vcs.localHistory", ""),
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
    for (label, id, hint) in hints {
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
                .on_press(move |a: &mut App, tx: &mut rune::Tx| dispatch(a, id, tx)),
        );
    }
    el.child(text("Drop files here to open them").key("editor-drop-hint").font(k.ty.small).color(t.fg_faint))
}

/// The status bar (g02-95): footer "Status bar", 34px (28 compact), padding 0 10px 0 12px, gap 4,
/// --fs-ui --fg-muted; the clock keeps its W1 key (g18 slice owns the full item set — NOTE).
fn workbench_status(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let clock = clock_hhmm();
    let height = if s.compact { 28.0 } else { 34.0 };
    row()
        .key("status-bar")
        .role("contentinfo")
        .label("Status bar")
        .w_full()
        .h(height)
        .shrink()
        .items_center()
        .pl(12.0)
        .pr(10.0)
        .gap(4.0)
        .fill(t.bg_elev)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(text(s.root_path.clone()).key("status-root").font(k.ty.ui).color(t.fg_muted).label(s.root_path.clone()))
        .child(row().key("status-spacer").grow(1.0).shrink().min_w(8.0).w_full())
        .child(text(clock.clone()).key("status-clock").font(k.ty.ui).color(t.fg_muted).label(clock))
}

/// The toast pill: this shell's stand-in for the reference's notification balloons (W19 owns
/// those) — a bottom banner above the status bar; tapping dismisses. Every unimplemented action
/// answers through it (g03: rows clickable; parity = registry + toast).
fn toast_card(_s: &App, k: &Kit, msg: String) -> El {
    let t = theme::tokens();
    row()
        .key("workbench-toast")
        .role("status")
        .label(msg.clone())
        .w_full()
        .shrink()
        .items_center()
        .justify_end()
        .pl(12.0)
        .pr(12.0)
        .pt(4.0)
        .pb(4.0)
        .gap(8.0)
        .fill(t.bg_popup)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(text(msg.clone()).font(k.ty.ui).color(t.fg_strong).label(msg.clone()).truncate())
        .child(
            row()
                .key("workbench-toast-dismiss")
                .role("button")
                .label("Dismiss")
                .help("Dismiss")
                .w(22.0)
                .h(22.0)
                .shrink()
                .radius(4.0)
                .center()
                .child(glyph(&icons::CLOSE, 14.0).color(t.fg_muted))
                .hover(t.bg_toolbar_hover)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.toast = None),
        )
}

/// New Branch input card — the reference's promptInput flow for vcs.newBranch (g03-13
/// "New Branch…"). Create runs `vcs_create_branch(name, None, checkout=true)`.
fn new_branch_card(s: &App, k: &Kit) -> Option<El> {
    let _ = s.new_branch.as_ref()?;
    let t = theme::tokens();
    Some(
        col()
            .key("new-branch-dialog")
            .role("dialog")
            .label("New Branch")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("new-branch-card")
                    .w(360.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    .radius(theme::radius_popup())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .child(text("New Branch").font(k.ty.ui_medium).color(t.fg_strong))
                    .child(
                        TextInput::new(s.new_branch.as_ref()?)
                            .label("Branch name")
                            .placeholder("Branch name")
                            .plain()
                            .width(None)
                            .on_edit(|a: &mut App| a.new_branch.as_mut().expect("branch edit"))
                            .build(k)
                            .key("new-branch-name"),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                Button::new("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| a.new_branch = None)
                                    .build(k)
                                    .key("new-branch-cancel"),
                            )
                            .child(
                                Button::new("Create")
                                    .variant(ButtonVariant::Submit)
                                    .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                                        let name = a.new_branch.as_ref().map(|e| e.text.clone()).unwrap_or_default();
                                        a.new_branch = None;
                                        create_branch(a, &name);
                                    })
                                    .build(k)
                                    .key("new-branch-create"),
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
        push_entries(
            Menu::new("toolbar-context-menu")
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
    if let Some(msg) = s.toast.clone() {
        col_el = col_el.child(toast_card(s, k, msg));
    }
    col_el = col_el.child(workbench_status(s, k));
    if let Some(card) = new_branch_card(s, k) {
        col_el = col_el.child(card);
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
        };
        root(base, layer)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // Settings… is the W15 stub toast; window.new notes the multi-window gap.
        dispatch(&mut app, "file.settings", &mut mock);
        assert!(app.toast.as_deref().unwrap().contains("W15"));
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
    fn w3_repo(tag: &str) -> (tempfile::TempDir, App, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join(format!("tree-{tag}"));
        let recents = tmp.path().join(format!("recents-{tag}"));
        std::fs::create_dir_all(&recents).unwrap();
        std::fs::create_dir_all(repo.join("src/nested/deep")).unwrap();
        std::fs::create_dir_all(repo.join("target/out")).unwrap();
        std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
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
        // Folders inherit the most significant descendant colour (propagate arm).
        assert_eq!(decos.get(&format!("{root}/src")).map(|d| d.kind), Some(tree::VcsKind::Modified));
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
        assert_eq!(
            app.editing.as_ref().and_then(|e| e.error.clone()).as_deref(),
            Some("'assets' already exists")
        );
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
        let root_visible = tree::visible_entries(&app.listings[&root].clone(), &app.tree_options, &ignored_names(&app)).len();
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
        for want in ["vcs.commit", "vcs.addToVcs", "vcs.ignoreShared", "vcs.annotate", "vcs.rollback", "history", "diff.compareWith"] {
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
}
