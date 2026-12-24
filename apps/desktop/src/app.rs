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
    col, hex, icon, row, text, Current, Cx, El, HasPopup, Icon, Key, KeyEvent, PillStyle, Pixels, ScrollSpec, TextEdit,
};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, KitCx, Menu, MenuEntry, MenuItem, MenuState,
    Placement, TextInput, root,
};

use crate::engine::Engine;
use crate::icons;
use crate::model::{
    self, clone_dir_name, group_name_error, join_path, parse_clone_depth, project_color_index, project_initials,
    recent_rows, validate_clone, RecentRow,
};
use crate::theme;

/// Re-exported so `main.rs` can call `app::recents_dir_from_env()` (same entry point as V4).
pub use crate::engine::recents_dir_from_env;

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
            settings,
            clone_progress_shown: String::new(),
        }
    }
}

/// Wall clock in epoch ms (no chrono dependency).
pub fn epoch_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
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
    let triples: Vec<(String, String, f64, Option<String>)> = s
        .recents
        .iter()
        .map(|r| (display_path(&r.path), r.name.clone(), r.opened_at_ms, r.branch.clone()))
        .collect();
    let group_triples: Vec<(String, Vec<String>, bool)> = s
        .groups
        .iter()
        .map(|g| (g.name.clone(), g.paths.iter().map(|p| display_path(p.as_ref())).collect(), g.expanded))
        .collect();
    recent_rows(&triples, &group_triples, &s.search.text, s.home.as_deref())
        .into_iter()
        .map(|r| match r {
            RecentRow::Group { name, count, expanded } => RowView::Group { name, count, expanded },
            RecentRow::Project { m, .. } => RowView::Project { store: store_of_path(s, &m.path).unwrap_or(usize::MAX), m },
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
    validate_clone(&s.clone.url.text, &dir)
        .map(str::to_string)
        .or_else(|| (s.clone.shallow_selected && parse_clone_depth(&s.clone.depth.text).is_none()).then_some("Enter a positive number of commits".into()))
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

/// Writes one global settings key and refreshes the cached snapshot (settings_set returns the
/// new effective settings; the view never reads files itself).
fn set_setting(s: &mut App, key: &str, value: serde_json::Value) {
    match s.engine.settings_set(key, value) {
        Ok(settings) => s.settings = settings,
        Err(e) => s.status_message = format!("Cannot save setting: {e}"),
    }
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
        Some(p) => rune::el().key("welcome-logo".to_string()).size(32.0, 32.0).shrink().pixels(&p).a11y_hidden(),
        None => icon(&icons::FOLDER, 32.0).key("welcome-logo".to_string()).color(theme::tokens().fg_strong).a11y_hidden(),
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
    let brand = row()
        .key("welcome-brand")
        .items_center()
        .gap(12.0)
        .pl(6.0)
        .pb(8.0)
        .shrink()
        .child(logo_el())
        .child(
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
        .item(
            MenuItem::new("Keymap…")
                .key("gear-menu-keymap")
                .icon(&icons::KEYBOARD)
                .on_select(|a: &mut App| {
                    a.status_message = "Keymap settings open in the workbench window (later W slice)".into()
                }),
        )
        .separator_keyed("gear-menu-sep-1")
        .item(
            MenuItem::new("Keymap Reference")
                .key("gear-menu-keymap-reference")
                .icon(&icons::KEYBOARD)
                .on_select(|a: &mut App| a.status_message = "Keymap Reference (later W slice)".into()),
        )
        .item(
            MenuItem::new("Show Log in Explorer")
                .key("gear-menu-show-log")
                .icon(&icons::FOLDER_OPEN)
                .on_select_tx(|a: &mut App, tx: &mut rune::Tx| {
                    let dir = a.engine.app_log_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = tx.open_path(&dir);
                }),
        )
        .separator_keyed("gear-menu-sep-2")
        .item(
            MenuItem::new("About GitRune")
                .key("gear-menu-about")
                .on_select(|a: &mut App| {
                    a.status_message = format!("About GitRune — version {}", a.version.clone())
                }),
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
        text(path_disp.clone())
            .key(format!("recent-path-{row_i}"))
            .font(k.ty.ui.lh(20.0))
            .color(t.fg_muted)
            .truncate(),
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
        let current_group: Option<String> =
            s.groups.iter().find(|g| g.paths.iter().any(|p| display_path(p.as_ref()) == m.path)).map(|g| g.name.clone());
        let others: Vec<String> =
            s.groups.iter().filter(|g| Some(&g.name) != current_group.as_ref()).map(|g| g.name.clone()).collect();
        let mut move_entries: Vec<MenuEntry> = Vec::new();
        for name in &others {
            let target = name.clone();
            move_entries.push(MenuEntry::item(
                MenuItem::new(name.clone())
                    .key(format!("recent-menu-{row_i}-move-{target}"))
                    .on_select(move |a: &mut App| {
                        if let Some(p) = a.recents.get(store).map(|r| display_path(&r.path)) {
                            move_to_group(a, &p, Some(&target));
                        }
                    }),
            ));
        }
        if !others.is_empty() {
            move_entries.push(MenuEntry::Separator);
        }
        move_entries.push(MenuEntry::item(
            MenuItem::new("New Group…")
                .key(format!("recent-menu-{row_i}-move-new"))
                .on_select(move |a: &mut App| {
                    let path = a.recents.get(store).map(|r| display_path(&r.path));
                    a.group_prompt = Some(GroupPrompt { rename: None, edit: TextEdit::default(), move_path: path });
                }),
        ));
        if let Some(cur) = current_group {
            move_entries.push(MenuEntry::item(
                MenuItem::new(format!("Remove from '{cur}'"))
                    .key(format!("recent-menu-{row_i}-move-out"))
                    .on_select(move |a: &mut App| {
                        if let Some(p) = a.recents.get(store).map(|r| display_path(&r.path)) {
                            move_to_group(a, &p, None);
                        }
                    }),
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
            .item(
                MenuItem::new("Copy Path")
                    .key(format!("recent-menu-{row_i}-copy"))
                    .icon(&icons::COPY)
                    .on_select_tx(move |a: &mut App, tx: &mut rune::Tx| {
                        let _ = a;
                        tx.copy(path_copy.clone());
                    }),
            )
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
                .child(landing_tile(k, "welcome-open", "Open", &icons::FOLDER_OPEN, |a: &mut App, tx: &mut rune::Tx| {
                    a.page = WelcomePage::Projects;
                    tx.open_folder(
                        rune::FileDialogOptions { title: "Open Folder".into(), ..Default::default() },
                        |a: &mut App, result, _tx| {
                            if let Ok(Some(p)) = result {
                                open_project(a, &p);
                            }
                        },
                    );
                }))
                .child(landing_tile(k, "welcome-clone", "Clone Repository", &icons::BRANCH, |a: &mut App, _tx: &mut rune::Tx| {
                    a.page = WelcomePage::Projects;
                    a.clone.open = true;
                    sync_clone_dir(a);
                })),
        )
        .child(
            row()
                .key("welcome-landing-hint")
                .gap(8.0)
                .mt(8.0)
                .items_center()
                .child(text("Open a folder").font(k.ty.ui).color(t.fg_faint))
                .child(text("Ctrl+K Ctrl+O").key("welcome-open-key").font(k.ty.small).color(t.fg_faint).label("Ctrl+K Ctrl+O")),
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

    let active_key = rows
        .get(s.active_row.min(rows.len().saturating_sub(1)))
        .map(|r| match r {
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
            RowView::Group { name, count, expanded } => list.child(group_row(s, k, layer, row_i, name, *count, *expanded)),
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

    let theme_options = col()
        .key("customize-theme-select")
        .role("listbox")
        .label("Color theme")
        .gap(2.0)
        .w(220.0)
        .shrink()
        .children(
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

    let accents = row()
        .key("customize-accents")
        .role("radiogroup")
        .label("Accent color")
        .gap(8.0)
        .shrink()
        .children(
            [("#3871e1", "Blue"), ("#24a394", "Teal"), ("#955ae0", "Purple"), ("#e08855", "Orange")]
                .into_iter()
                .map(|(value, label)| {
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
                }),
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
        .child(
            text("All settings…")
                .key("customize-all-settings")
                .role("button")
                .font(k.ty.ui)
                .color(t.link)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.status_message = "Settings open in the workbench window (later W slice)".into()),
        )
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
    Some(
        row()
            .key("welcome-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(t.bg_popup.alpha(0.45))
            .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                a.remove_dialog = None;
                a.group_prompt = None;
                a.clone.open = false;
            }),
    )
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
            .child(
                if trimmed.is_empty() || error.is_none() {
                    row().h(0.0)
                } else {
                    text(error.unwrap_or_default())
                        .key("group-dialog-error")
                        .font(k.ty.small)
                        .color(t.danger)
                        .label("Invalid group name")
                },
            )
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
                            .label(if url_history_empty { "No recent repository URLs" } else { "Recent repository URLs" }),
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
                .child(text("Drop a folder to open it as a project, or files to edit them").font(k.ty.ui).color(t.fg_strong)),
        );
    }
    let mut root_col = col()
        .key("welcome-root")
        .w_full()
        .h_full()
        .fill(t.bg_island)
        .child(title_bar(k, cx))
        .child(
            row()
                .key("welcome-body")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .child(sidebar(s, k, layer))
                .child(content),
        );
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
    root_col
        .on_drop_hover(|a: &mut App, over, _tx| a.dropping = over)
        .on_drop_files(|a: &mut App, paths, _tx| {
            a.dropping = false;
            if let Some(p) = paths.first() {
                if p.is_dir() {
                    open_project(a, p);
                } else {
                    a.status_message =
                        format!("Files open in the editor once the workbench slice lands: {}", p.display());
                }
            }
        })
}

/// The workbench (scaffold kept verbatim; W2 replaces it): top bar, depth-1 tree, centre
/// placeholder, status bar with the `HH:MM` clock.
fn workbench(s: &App, k: &Kit) -> El {
    let branch = s.engine.branch_label();
    let top = row()
        .key("workbench-topbar")
        .w_full()
        .gap(12.0)
        .items_center()
        .padding(8.0)
        .child(text("GitRune").key("workbench-title").font(k.ty.ui_medium).color(k.c.text_base))
        .child(
            text(format!("Branch: {branch}"))
                .key("workbench-branch")
                .font(k.ty.small)
                .color(k.c.text_muted)
                .label(format!("Branch: {branch}")),
        )
        .child(text(s.root_path.clone()).key("workbench-root-path").font(k.ty.small).color(k.c.text_muted));

    let mut tree = col().key("project-tree").w(240.0).h_full().shrink().gap(2.0).padding(8.0);
    for entry in &s.tree {
        let label =
            if entry.kind == ide_vfs::EntryKind::Dir { format!("{}/", entry.name) } else { entry.name.clone() };
        tree = tree.child(text(label).font(k.ty.small).color(k.c.text_base));
    }
    if s.tree.is_empty() {
        tree = tree.child(text("(empty)").key("project-tree-empty").font(k.ty.small).color(k.c.text_muted));
    }

    let body = row()
        .key("workbench-body")
        .w_full()
        .h_full()
        .child(tree)
        .child(
            col()
                .key("workbench-center")
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .child(text("No file open").key("center-placeholder").font(k.ty.ui).color(k.c.text_muted)),
        );

    let clock = clock_hhmm();
    let status = row()
        .key("status-bar")
        .w_full()
        .gap(12.0)
        .items_center()
        .padding(4.0)
        .child(text(s.root_path.clone()).key("status-root").font(k.ty.small).color(k.c.text_muted))
        .child(text(clock.clone()).key("status-clock").font(k.ty.small).color(k.c.text_muted).label(clock));

    col().key("workbench-root").w_full().h_full().fill(k.c.page).child(top).child(body).child(status)
}

/// The root view: dispatches on [`App::route`] under the shell's GitRune kit theme.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    cx.with_kit(&s.theme, |cx| {
        let k = cx.kit();
        let mut layer: Vec<El> = Vec::new();
        let base = match s.route {
            Route::Welcome => welcome(s, &k, cx, &mut layer),
            Route::Workbench => workbench(s, &k),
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
        app.groups = vec![ide_workspace::RecentProjectGroup {
            name: "G".into(),
            paths: vec!["C:/p/b".into()],
            expanded: false,
        }];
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
    }
}
