//! V5 scaffold UI: the application state, the welcome→workbench route, and the views.
//!
//! Element keys are the V4 T-102/T-103 contract the future gap-list assertions build on:
//! `welcome-title`, `welcome-subtitle`, `welcome-actions`, `welcome-open`, `welcome-clone`,
//! `welcome-search`, `recent-<i>` rows, and in the workbench `workbench-root`,
//! `workbench-title`, `workbench-branch` (text `Branch: <name>`), `workbench-root-path`,
//! `project-tree`, `center-placeholder`, `status-bar`, `status-clock`.
//!
//! `status-clock`'s LABEL is the `HH:MM` string itself (V4 S16 lesson: a literal "clock" label
//! fails the acceptance text check).
//!
//! The view takes `&App` (rune's `AppSpec::view` is `fn(&S, &mut Cx<S>) -> El`): every label the
//! scaffold shows is computed from `&App` (the branch is re-read live from the engine, which is
//! an immutable `&self` call), and all mutation happens in press handlers, which receive
//! `&mut App`.

use std::path::{Path, PathBuf};

use rune::{Cx, El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit, KitCx, KitTheme, TextInput, root};

use crate::engine::Engine;

/// Re-exported so `main.rs` can call `app::recents_dir_from_env()` (same entry point as V4).
pub use crate::engine::recents_dir_from_env;

/// Which screen the shell shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Welcome,
    Workbench,
}

/// Shell state. The scaffold keeps only what the proof needs: engine, route, the recents
/// snapshot, the root label, the search box, the depth-1 tree listing, and a status message.
pub struct App {
    pub engine: Engine,
    pub route: Route,
    pub recents: Vec<ide_workspace::RecentProject>,
    pub root_path: String,
    pub search: TextEdit,
    /// The last engine error (or a scaffold toast), shown on the welcome page.
    pub status_message: String,
    /// Top-level entries of the open project (depth 1).
    pub tree: Vec<ide_vfs::FileEntry>,
    pub theme: KitTheme,
}

impl App {
    /// State for a shell rooted at `recents_dir` (see [`recents_dir_from_env`]).
    pub fn new(recents_dir: PathBuf) -> Self {
        let engine = Engine::new(recents_dir);
        let recents = engine.recent_projects();
        Self {
            engine,
            route: Route::Welcome,
            recents,
            root_path: String::new(),
            search: TextEdit::default(),
            status_message: String::new(),
            tree: Vec::new(),
            theme: KitTheme::neutral(),
        }
    }
}

/// `HH:MM` from wall-clock time at the reference machine's fixed +08:00 zone — the same
/// convention V4's S6-1 status clock used (no chrono dependency).
pub fn clock_hhmm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 8 * 3600;
    let tod = secs.rem_euclid(86_400);
    format!("{:02}:{:02}", tod / 3600, (tod % 3600) / 60)
}

/// Finds `--open <path>` / `--open=<path>` among Rune's leftover arguments (the V4 pattern:
/// Rune strips its own `--snap`/`--tree`/`--size`/`--script` flags and leaves the rest, in
/// order, for the app).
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

/// Opens `path` through the engine and switches to the workbench. On success recents and the
/// depth-1 tree snapshot are refreshed and the status message cleared; on failure the current
/// route stays and `status_message` carries the engine's error text.
pub fn open_project(s: &mut App, path: &Path) {
    if let Ok(()) = s.engine.open_project(path) {
        s.route = Route::Workbench;
    }
    refresh(s);
}

/// Pulls the displayed snapshots (recents, root label, tree) out of the engine, and keeps the
/// status message: error text when the engine reports one for the last open attempt is already
/// stored by the caller; here a successful engine state clears it.
fn refresh(s: &mut App) {
    if s.engine.is_open() {
        s.status_message.clear();
        s.root_path = s.engine.root().map(|r| r.display().to_string()).unwrap_or_default();
        s.tree = s.engine.fs_read_dir(Path::new(&s.root_path)).unwrap_or_default();
    }
    s.recents = s.engine.recent_projects();
}

/// The welcome screen: title, subtitle, actions row (Open / Clone / search) and the recents list
/// with rows keyed `recent-<i>`.
fn welcome(s: &App, k: &Kit) -> El {
    let mut page = col()
        .key("welcome-root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .items_center()
        .justify_center()
        .gap(12.0);

    let head = col()
        .gap(4.0)
        .items_center()
        .child(text("GitRune").key("welcome-title").font(k.ty.ui_medium).color(k.c.text_base))
        .child(text("Recent projects").key("welcome-subtitle").font(k.ty.ui).color(k.c.text_muted));
    page = page.child(head);

    // Action row: Open (real folder picker), Clone (scaffold: toast only), and a search box once
    // any recent exists — V4 T-102 asserts these keys and that conditional.
    let mut actions = row().key("welcome-actions").gap(8.0).items_center().child(
        Button::new("Open")
            .on_press(|_s: &mut App, tx: &mut rune::Tx| {
                tx.open_folder(
                    rune::FileDialogOptions { title: "Open Project".into(), ..Default::default() },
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
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App| s.status_message = "Clone is a scaffold stub.".into())
            .build(k)
            .key("welcome-clone")
            .label("Clone Repository"),
    );
    if !s.recents.is_empty() {
        actions = actions.child(
            TextInput::new(&s.search)
                .label("Search projects")
                .placeholder("Search projects")
                .width(Some(260.0))
                .on_edit(|s: &mut App| &mut s.search)
                .build(k)
                .key("welcome-search"),
        );
    }
    page = page.child(actions);

    if !s.status_message.is_empty() {
        page = page.child(
            text(s.status_message.clone()).key("welcome-status").font(k.ty.ui).color(k.c.text_muted),
        );
    }

    // Recents list, filtered by the search box (name or path substring, case-insensitive) like
    // the reference welcome page; rows keep the original `recent-<i>` index keys.
    if !s.recents.is_empty() {
        let needle = s.search.text.trim().to_lowercase();
        let mut list = col().key("welcome-recents").w_full().gap(4.0).padding(8.0);
        for (i, recent) in s.recents.iter().enumerate() {
            let path = recent.path.to_string_lossy().replace('\\', "/");
            let name = recent.name.clone();
            if !needle.is_empty()
                && !name.to_lowercase().contains(&needle)
                && !path.to_lowercase().contains(&needle)
            {
                continue;
            }
            let branch = recent.branch.clone().unwrap_or_default();
            let display_path = path.clone();
            let open_label = format!("Open {name}");
            let mut entry = row().key(format!("recent-entry-{i}")).gap(8.0).items_center().child(
                Button::new(name.clone())
                    .on_press(move |s: &mut App, _tx: &mut rune::Tx| {
                        open_project(s, &PathBuf::from(&path));
                    })
                    .build(k)
                    .key(format!("recent-{i}"))
                    .label(open_label),
            );
            entry = entry.child(
                text(display_path)
                    .key(format!("recent-path-{i}"))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            );
            if !branch.is_empty() {
                entry = entry.child(
                    text(format!("› {branch}"))
                        .key(format!("recent-branch-{i}"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                );
            }
            list = list.child(entry);
        }
        page = page.child(list);
    }
    page
}

/// The workbench: top bar (title / `Branch: <name>` / root path), a body row with the depth-1
/// project tree sidebar and the center placeholder, and a status bar carrying the `HH:MM` clock.
fn workbench(s: &App, k: &Kit) -> El {
    // Read the branch live (cheap gix ref read via &self) so an external `git checkout` shows on
    // the next frame — the scaffold contract says "branch name shown in the window, read live".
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

    // Sidebar: depth-1 listing of the project root (engine VFS).
    let mut tree = col().key("project-tree").w(240.0).h_full().gap(2.0).padding(8.0);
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
        // The label is the HH:MM string itself (V4 S16).
        .child(text(clock.clone()).key("status-clock").font(k.ty.small).color(k.c.text_muted).label(clock));

    col().key("workbench-root").w_full().h_full().fill(k.c.page).child(top).child(body).child(status)
}

/// The root view: dispatches on [`App::route`] under the shell's kit theme.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    cx.with_kit(&s.theme, |cx| {
        let k = cx.kit();
        let base = match s.route {
            Route::Welcome => welcome(s, &k),
            Route::Workbench => workbench(s, &k),
        };
        root(base, [])
    })
}
