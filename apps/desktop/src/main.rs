// @author: yangtaiwei
//! GitRune, the Rune shell.
//!
//! The window is IDEA's Local Changes: the change list and the commit panel on the left, the
//! selected file's diff on the right. Everything that touches a repository goes through
//! `ide-vcs`; everything that draws a diff goes through `opencode-code-view`.
//!
//!   cargo run -- [repo-path]                    interactive
//!   cargo run -- [repo-path] --snap out.png     headless still

mod app;
mod blame;
mod branch_actions;
mod branches;
mod change_list;
mod changelists;
mod cleanup;
mod commands;
mod compare;
mod credentials;
mod dock;
mod editor;
mod git;
mod git_ops;
mod github;
mod graph;
mod groups;
mod history;
mod history_ops;
mod hunks;
mod in_progress;
mod keymap;
mod menu_bar;
mod log;
mod log_actions;
mod merge;
mod new_pr;
mod notifications;
mod ops;
mod pr_notes;
mod push;
mod rebase;
mod revisions;
mod settings;
mod shelf;
mod stashes;
mod tabs;
mod theme;
mod tree;
mod trust;
mod ui;
mod ui_actions;
mod views;
mod worktrees;

use std::path::PathBuf;

use app::App;
use rune::{App as RuneApp, AppSpec, Cx, El, Key, KeyEvent, Tx};
use theme::Theme;

/// The shell's own faces: `FONTS` carries Inter and OpenMono, and a settings value overrides the
/// mono one at runtime.
const DEFAULT_SANS: &str = "Inter";
const DEFAULT_MONO: &str = "OpenMono";

thread_local! {
    /// `AppSpec` takes a plain `fn() -> S`, so the repository path is handed over on the thread
    /// that creates the app.
    static START: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn init_app() -> App {
    let path = START.with(|p| p.borrow_mut().take()).unwrap_or_else(|| PathBuf::from("."));
    App::open_repository(&path)
}

fn view(app: &App, cx: &mut Cx<App>) -> El {
    // Appearance › Zoom is a percentage; Rune takes a factor, 1 being the size the points were
    // designed at. It is set on every run, as `Cx::zoom` asks: a run that does not is unzoomed.
    if let Some(settings) = &app.settings {
        cx.zoom(crate::ui::combined_zoom(Some(settings)));
    }
    // The appearance follows the settings, so changing the theme takes effect on the next frame.
    let theme_name = app.settings.as_ref().map(|s| s.appearance.theme.clone()).unwrap_or_default();
    let t = Theme::for_setting(Some(&theme_name));
    let k = t.kit();

    // Menus are overlays: the toolbar's dropdown and the change list's context menu both land
    // in the same layer stack.
    let mut layer: Vec<El> = views::menu::layer(app, &t, &k, app.menu);
    views::dialog::layer(app, &t, &k, &mut layer);
    views::palette::layer(app, &t, &k, &mut layer);
    views::settings::layer(app, &t, &k, &mut layer);
    views::hunks::layer(app, &t, &k, &mut layer);
    views::merge_editor::layer(app, &t, &k, &mut layer);
    views::worktrees::layer(app, &t, &k, &mut layer);
    views::review::layer(app, &t, &k, &mut layer);
    views::rebase::layer(app, &t, &k, &mut layer);
    views::github::comment_box(app, &t, &k, &mut layer);
    views::new_pr::layer(app, &t, &k, &mut layer);

    // IDEA's Git log fills the window: its columns (graph, refs, summary, author, date, id) do
    // not fit a 320-point tool window. Local Changes keeps the sidebar-and-diff split.
    let body = match app.tab {
        app::Tab::LocalChanges => {
            let sidebar = rune::col()
                .w_full()
                .h_full()
                .child(views::changes::build(app, &t, &k))
                .child(views::commit::build(app, &t, &k));
            // A draggable divider rather than a fixed width: IDEA's tool windows resize, and the
            // change list and the diff want different shares depending on what is in them.
            rune_kit::SplitPane::horizontal(app.sidebar_ratio, sidebar, views::diff::build(app, &t, &k))
                .key("main-split")
                .min_sizes(240.0, 320.0)
                .divider_color(t.border)
                .active_color(t.accent)
                .on_change(|app: &mut App, ratio| app.sidebar_ratio = ratio)
                // A Tab stop with arrows moves the divider without a drag, which is also how the
                // scripted tests reach it:  wants an element key, not a point.
                .tab_stop(true)
                .step(0.02, 0.10)
                .build(&k)
        }
        app::Tab::Log => views::log::build(app, &t, &k),
        app::Tab::Shelf => views::shelf::build(app, &t, &k),
        app::Tab::GitHub => views::github::build(app, &t, &k),
        app::Tab::Blame => views::blame::build(app, &t, &k),
        app::Tab::Compare => views::compare::build(app, &t, &k),
        app::Tab::Revision => views::revisions::build(app, &t, &k),
    };

    // The tabs sit above the body, so switching between the two shapes is one click.
    // The tab bar and the panel's body are built per use: an `El` is owned, and the two
    // branches below each need one.
    let tab_bar = || views::changes::tab_bar(app, &t);

    // With no project open the shell shows its welcome screen instead of an empty tool window.
    if app.welcome || app.open.is_none() {
        let mut base =
            rune::col()
                .w_full()
                .h_full()
                .fill(t.bg_app)
                .child(views::titlebar::build(app, &t, &k, &mut layer))
                .child(menu_bar::build(app, &t, &k, &mut layer));
        base = base.child(views::welcome::build(app, &t, &k));
        return rune_kit::root(base, layer);
    }

    // The panels sit where the layout says: the tree and the tool window each on an edge, with
    // the diff taking what is left. A panel on the bottom becomes a strip under the body.
    // The editor is the main area. The tool window is a panel on an edge, and swapping between
    // them is what the tool window's own tabs do: an IDE shows one at a time, not both stacked.
    let showing_editor = app.open_in_editor && !app.tabs.is_empty();
    // With a file open the editor is the main area and the tool window is a list beside it;
    // otherwise the tool window is the main area, as it was before the editor existed.
    let main: El = if showing_editor {
        rune::col().w_full().h_full().child(views::editor::build(app, &t, &k))
    } else {
        rune::col()
            .w_full()
            .h_full()
            .fill(t.bg_elev)
            .child(tab_bar())
            .child(rune::el().w_full().grow(1.0).min_h(0.0).child(body))
    };
    let tool = rune::col()
        .w_full()
        .h_full()
        .fill(t.bg_elev)
        .child(tab_bar())
        .child(rune::el().w_full().grow(1.0).min_h(0.0).child(views::changes::build(app, &t, &k)));
    let tree = if app.tree_visible { Some(views::tree::build(app, &t, &k)) } else { None };
    let body = crate::views::dock_layout::arrange(app.dock, tree, main, tool, &t, &k);
    // The tool window bars along the left edge, which reopen a panel that was closed.
    let body = if views::bars::enabled(app) {
        rune::row()
            .w_full()
            .h_full()
            .child(views::bars::build(app, &t, &k))
            .child(rune::el().grow(1.0).min_w(0.0).child(body))
    } else {
        body
    };

    // The menu bar sits under the title bar, as an IDE's does: the title bar is the window's, the
    // menu is the application's.
    let mut base = rune::col()
        .w_full()
        .h_full()
        .fill(t.bg_app)
        .child(views::titlebar::build(app, &t, &k, &mut layer))
        .child(menu_bar::build(app, &t, &k, &mut layer));
    // A repository the shell will not write to says so above everything else it shows.
    if let Some(bar) = views::welcome::trust_bar(app, &t, &k) {
        base = base.child(bar);
    }
    // A merge or rebase in progress is named above everything, with its three ways out.
    if let Some(bar) = views::welcome::progress_bar(app, &t, &k) {
        base = base.child(bar);
    }
    let base = base
        // The body takes what is left; the status bar keeps its own height at the bottom.
        .child(rune::col().w_full().grow(1.0).min_h(0.0).child(body))
        .child(views::statusbar::build(app, &t, &k));
    rune_kit::root(base, layer)
}

// Wakers for the background push, captured in `setup` so a worker can reach the window.
thread_local! {
    static WAKER: std::cell::RefCell<Option<rune::Waker>> = const { std::cell::RefCell::new(None) };
}

fn setup(app: &mut App, waker: rune::Waker) {
    WAKER.with(|w| *w.borrow_mut() = Some(waker.clone()));
    // The askpass server names this executable, so `git`'s prompt comes back here.
    if let Ok(exe) = std::env::current_exe() {
        app.credentials = crate::credentials::Prompter::start(exe, waker);
    }
    // The settings store must know the project too: a project layer lives in .gitrune/settings.toml.
    let root = app.open.as_ref().map(|o| o.root.clone());
    app.settings_store = crate::settings::open_store(root.as_deref());
    app.reload_settings();
    // The trust store sits beside the settings, so both shells see one set of decisions.
    if let Some(config) = crate::settings::config_dir_for_trust() {
        let store = crate::dock::Store::load(&config);
        app.dock = store.get();
        app.dock_store = Some(store);
        app.trust_store = Some(crate::trust::Store::load(&config));
        app.read_trust();
    }
}

/// The waker the push worker calls when it is done.
fn waker() -> rune::Waker {
    WAKER.with(|w| w.borrow().clone()).expect("setup stored the waker")
}

/// Runs before every frame: collects a finished push, then places the opening focus.
///
/// IDEA's commit window opens with the caret in its message and GitRune's ⌘K does the same, so
/// typing a message needs no click. `El::autofocus` is not the tool here — it only applies to a
/// modal, and this is a plain window — so `focus_when_shown` waits until the field's first
/// layout exists and focuses it then.
fn poll(app: &mut App, _t: f64, tx: &mut Tx) -> bool {
    if app.poll_ops() {
        return true;
    }
    if app.poll_new_pr() {
        return true;
    }
    // The editor's mono family is a runtime setting; the sans face stays the shell's own.
    if let Some(settings) = &app.settings {
        let mono = settings.editor.font_family.clone();
        if mono != app.applied_mono {
            app.applied_mono = mono.clone();
            let family = if mono.trim().is_empty() { DEFAULT_MONO } else { mono.as_str() };
            tx.set_font_families(DEFAULT_SANS, family);
            return true;
        }
    }
    if app.poll_credentials() {
        return true;
    }
    // A credential prompt takes the caret when it opens, as the name dialog does.
    if app.new_pr.is_some() && !app.focused_new_pr {
        app.focused_new_pr = true;
        tx.focus_when_shown(views::new_pr::TITLE_KEY, false);
        return true;
    }
    if app.review.is_some() && !app.focused_review {
        app.focused_review = true;
        tx.focus_when_shown(views::review::BODY_KEY, false);
        return true;
    }
    if app.palette.is_some() && !app.focused_palette {
        app.focused_palette = true;
        tx.focus_when_shown(views::palette::FILTER_KEY, false);
        return true;
    }
    if app.credential_prompt.is_some() && !app.focused_credential {
        app.focused_credential = true;
        tx.focus_when_shown(views::dialog::CREDENTIAL_FOCUS_KEY, false);
        return true;
    }
    // A dialog's field takes the caret when it opens; `El::autofocus` cannot do it because the
    // focusable element is the `input` inside `TextField`'s wrapper, not the wrapper itself.
    if app.name_dialog.is_some() && !app.focused_dialog {
        app.focused_dialog = true;
        tx.focus_when_shown(views::dialog::FOCUS_KEY, false);
        return true;
    }
    if app.focused_message {
        return false;
    }
    app.focused_message = true;
    tx.focus_when_shown(views::commit::MESSAGE_KEY, false);
    true
}

fn on_key(app: &mut App, k: &KeyEvent, tx: &mut Tx) -> bool {
    // While the keymap page is capturing, the next press becomes the binding rather than running
    // a command -- otherwise pressing ⌘R would refresh instead of being recorded.
    if app.capturing.is_some() {
        if matches!(k.key, Key::Escape) {
            app.cancel_capture();
            return true;
        }
        let chord = crate::keymap::chord_from_press(&k.key, k.mods);
        app.finish_capture(chord);
        return true;
    }
    // Undo and redo belong to the open document's model, not to a command: `rune-edit` keeps the
    // history and no rune runtime key handler calls it, so the shell has to. Shift decides which.
    let undo_redo = match &k.key {
        Key::Command('z') if k.mods.cmd => {
            Some(if k.mods.shift { commands::Shortcut::Redo } else { commands::Shortcut::Undo })
        }
        _ => None,
    };
    if let Some(what) = undo_redo
        && let Some(doc) = app.tabs.active_mut()
    {
        match what {
            commands::Shortcut::Undo => doc.model.undo(),
            _ => doc.model.redo(),
        }
        doc.dirty = true;
        return true;
    }
    // The key is resolved against the command registry rather than a match here, so a command's
    // shortcut, its title and its palette entry are one fact.
    let shortcut = match &k.key {
        Key::Text(t) if t == "\r" && k.mods.cmd => Some(commands::Shortcut::CommandEnter),
        Key::Command(c) => Some(commands::Shortcut::Command(*c)),
        Key::Up => Some(commands::Shortcut::Up),
        Key::Down => Some(commands::Shortcut::Down),
        _ => None,
    };
    let Some(shortcut) = shortcut else {
        return false;
    };
    let Some(command) = commands::by_shortcut(shortcut) else {
        return false;
    };
    // ⌘K is about focus, not state, so it is the one command the registry cannot run alone.
    if command.id == commands::Id::FocusMessage {
        tx.focus(views::commit::MESSAGE_KEY, false);
        return true;
    }
    app.run_command(command.id, waker());
    true
}

fn main() {
    // `git` runs this program as its askpass helper; when it does, answer and stop before any
    // window is created. The Tauri shell does the same in its own `main`.
    if let Some(code) = ide_ssh::askpass::run_helper() {
        std::process::exit(code);
    }

    let args: Vec<String> = std::env::args().collect();
    let path = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--") && !a.ends_with(".png"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().expect("current directory"));
    START.with(|p| *p.borrow_mut() = Some(path));

    let spec = AppSpec {
        fonts: rune_theme_opencode::FONTS,
        families: (DEFAULT_SANS, DEFAULT_MONO),
        on_key: Some(on_key),
        poll: Some(poll),
        setup: Some(setup),
        ..AppSpec::new("GitRune", (1100.0, 720.0), init_app, view)
    };
    RuneApp::new(spec).gpu_backend(rune::GpuBackend::Metal).run();
}
