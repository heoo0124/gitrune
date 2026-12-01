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
mod branch_actions;
mod branches;
mod change_list;
mod credentials;
mod git;
mod git_ops;
mod graph;
mod groups;
mod history;
mod history_ops;
mod hunks;
mod log;
mod log_actions;
mod merge;
mod push;
mod shelf;
mod theme;
mod ui_actions;
mod views;

use std::path::PathBuf;

use app::App;
use rune::{App as RuneApp, AppSpec, Cx, El, Key, KeyEvent, Tx};
use theme::Theme;

/// The change list and commit panel together, as wide as IDEA's tool window.
const SIDEBAR_W: f32 = 320.0;

thread_local! {
    /// `AppSpec` takes a plain `fn() -> S`, so the repository path is handed over on the thread
    /// that creates the app.
    static START: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn init_app() -> App {
    let path = START.with(|p| p.borrow_mut().take()).unwrap_or_else(|| PathBuf::from("."));
    App::open_repository(&path)
}

fn view(app: &App, _cx: &mut Cx<App>) -> El {
    let t = Theme::dark();
    let k = t.kit();

    // Menus are overlays: the toolbar's dropdown and the change list's context menu both land
    // in the same layer stack.
    let mut layer: Vec<El> = views::menu::layer(app, &t, &k, app.menu);
    views::dialog::layer(app, &t, &k, &mut layer);

    // IDEA's Git log fills the window: its columns (graph, refs, summary, author, date, id) do
    // not fit a 320-point tool window. Local Changes keeps the sidebar-and-diff split.
    let body = match app.tab {
        app::Tab::LocalChanges => {
            let sidebar = rune::col()
                .w(SIDEBAR_W)
                .h_full()
                .child(views::changes::build(app, &t, &k))
                .child(views::commit::build(app, &t, &k));
            rune::row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(sidebar)
                .child(rune::el().w(1.0).h_full().fill(t.border))
                .child(views::diff::build(app, &t, &k))
        }
        app::Tab::Log => views::log::build(app, &t, &k),
        app::Tab::Shelf => views::shelf::build(app, &t, &k),
    };

    // The tabs sit above the body, so switching between the two shapes is one click.
    let tabs = views::changes::tab_bar(app, &t);

    let base = rune::col()
        .w_full()
        .h_full()
        .fill(t.bg_app)
        .child(views::titlebar::build(app, &t, &k, &mut layer))
        .child(tabs)
        .child(body);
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
    if app.poll_push() || app.poll_history_op() || app.poll_checkout() || app.poll_shelf_op() || app.poll_merge() {
        return true;
    }
    if app.poll_credentials() {
        return true;
    }
    // A credential prompt takes the caret when it opens, as the name dialog does.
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
    match &k.key {
        // Up and Down move whichever list the current tab shows.
        Key::Down => {
            match app.tab {
                app::Tab::Log => app.move_commit(1),
                // The change list and the shelf list both have one focus; neither moves on a
                // tab that does not own it.
                app::Tab::LocalChanges => app.move_selection(1),
                app::Tab::Shelf => {}
            }
            true
        }
        Key::Up => {
            match app.tab {
                app::Tab::Log => app.move_commit(-1),
                app::Tab::LocalChanges => app.move_selection(-1),
                app::Tab::Shelf => {}
            }
            true
        }
        // ⌘↩ commits, as IDEA's commit window does.
        Key::Text(t) if t == "\r" && k.mods.cmd => {
            app.commit();
            true
        }
        // ⌘K puts the caret in the message, as GitRune's own shortcut does.
        Key::Command('k') => {
            tx.focus(views::commit::MESSAGE_KEY, false);
            true
        }
        // ⌘1 / ⌘2 / ⌘3 switch tabs, the order IDEA numbers its tool windows.
        Key::Command('1') => {
            app.show_tab(app::Tab::LocalChanges);
            true
        }
        Key::Command('2') => {
            app.show_tab(app::Tab::Log);
            true
        }
        Key::Command('3') => {
            app.show_tab(app::Tab::Shelf);
            true
        }
        // ⌘R refreshes, replacing the toolbar's button for the common case.
        Key::Command('r') => {
            app.notice = None;
            app.refresh();
            true
        }
        _ => false,
    }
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
        families: ("Inter", "OpenMono"),
        on_key: Some(on_key),
        poll: Some(poll),
        setup: Some(setup),
        ..AppSpec::new("GitRune", (1100.0, 720.0), init_app, view)
    };
    RuneApp::new(spec).gpu_backend(rune::GpuBackend::Metal).run();
}
