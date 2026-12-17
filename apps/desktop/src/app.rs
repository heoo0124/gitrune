//! Application state, view and event handling for GitRune's v3 desktop shell (M1).
//!
//! [`App`] owns the synchronous [`Engine`], the current [`Route`], the one shared
//! [`KitTheme`] and the welcome page's recent-project list.
//!
//! # Routes
//!
//! * [`Route::Welcome`] is what a launch without an `--open` argument shows. The welcome
//!   page lists the projects recorded in `recent.json` (newest first) as clickable kit
//!   buttons keyed `recent-<i>`; clicking one calls [`open_recent`] → [`open_project`].
//!   With no recents it shows the empty placeholder (`welcome-empty`), and a failed open
//!   leaves the route unchanged while showing `welcome-error`.
//! * [`Route::Workbench`] is entered when [`open_project`] succeeds. For now it is a
//!   placeholder that shows the open repository root and branch; it only proves the route
//!   switch until the real three-pane workbench replaces it.
//!
//! # Configuration directory
//!
//! [`recents_dir_from_env`] resolves the real configuration directory: a non-empty
//! `GITRUNE_RECENTS_DIR` environment variable wins (tests and acceptance scripts point it
//! at a temporary directory so the user's real file is never touched); otherwise
//! `dirs::data_dir().join("dev.gitrune.app")` is used — on macOS
//! `~/Library/Application Support/dev.gitrune.app`, the identifier 0.1.39 used, so the app
//! reads the existing real `recent.json` directly.
//!
//! # Launch arguments
//!
//! Rune strips its own tooling flags (`--snap`, `--tree`, `--script`, `--size`, …) and
//! leaves every other argument, in order, to the app via [`rune::extra_args`].
//! [`open_arg`] looks for `--open <path>` (or `--open=<path>`) among those; when present
//! the entry point opens that repository at launch and skips the welcome page. Unknown
//! arguments are left for the app, so `--open` does not disturb Rune's flags.

use std::path::{Path, PathBuf};

use rune::{Cx, El, ScrollSpec, col, row, text};
use rune_kit::{Button, Kit, KitCx, KitTheme};

use crate::engine::Engine;
use crate::theme;

/// Which screen the app is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The welcome page: recent projects, or the empty placeholder.
    Welcome,
    /// The workbench. A placeholder until the three-pane layout lands; shows the open root.
    Workbench,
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
        }
    }
}

/// Real configuration directory: a non-empty `GITRUNE_RECENTS_DIR` wins; otherwise
/// `dirs::data_dir().join("dev.gitrune.app")` (the 0.1.39 tauri identifier, so the real
/// `recent.json` is read directly).
pub fn recents_dir_from_env() -> PathBuf {
    if let Some(dir) = std::env::var_os("GITRUNE_RECENTS_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::data_dir()
        .map(|data| data.join("dev.gitrune.app"))
        .unwrap_or_else(|| PathBuf::from("dev.gitrune.app"))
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

/// Opens a project through the engine. On success the recents list is refreshed, the
/// status message cleared and the route switched to [`Route::Workbench`]. On failure the
/// current route stays as it was and `status_message` carries the engine's error text.
pub fn open_project(s: &mut App, path: &Path) {
    match s.engine.open(path) {
        Ok(()) => {
            s.recents = s.engine.recent_projects();
            s.status_message.clear();
            s.route = Route::Workbench;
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

/// View entry point: binds GitRune's theme into the kit and dispatches on [`Route`].
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    cx.with_kit(&s.theme, |cx| {
        let k = cx.kit();
        match s.route {
            Route::Welcome => welcome(s, &k),
            Route::Workbench => workbench_placeholder(s, &k),
        }
    })
}

/// The welcome page: title, "Recent projects", an optional error line, then either the
/// scrollable list of clickable recents (`recent-<i>`) or the empty placeholder.
fn welcome(s: &App, k: &Kit) -> El {
    let mut page = col()
        .key("welcome-root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .padding(40.0)
        .gap(12.0)
        .child(text("GitRune").key("welcome-title").font(k.ty.ui_medium).color(k.c.text_base))
        .child(text("Recent projects").key("welcome-subtitle").font(k.ty.ui).color(k.c.text_muted));

    if !s.status_message.is_empty() {
        page = page.child(
            text(s.status_message.clone())
                .key("welcome-error")
                .font(k.ty.ui)
                .color(k.c.danger.fg),
        );
    }

    if s.recents.is_empty() {
        page = page
            .child(text("No recent projects").key("welcome-empty").font(k.ty.ui).color(k.c.text_muted))
            .child(
                text("Open a repository with --open <path>")
                    .key("welcome-empty-hint")
                    .font(k.ty.small)
                    .color(k.c.text_faint),
            );
    } else {
        // The list owns the remaining height and scrolls: with up to 30 recents the rows do
        // not fit an 800pt window, and the scroll viewport keeps the page overflow-free.
        let mut list = col()
            .key("welcome-list")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(8.0)
            .scroll(ScrollSpec { stick_bottom: false });
        for (i, recent) in s.recents.iter().enumerate() {
            let entry = row()
                .key(format!("recent-row-{i}"))
                .w_full()
                .gap(12.0)
                .items_center()
                .child(
                    Button::new(recent.name.clone())
                        .on_press(move |s: &mut App| open_recent(s, i))
                        .build(k)
                        .key(format!("recent-{i}")),
                )
                .child(
                    text(recent.path.display().to_string())
                        .key(format!("recent-path-{i}"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                );
            list = list.child(entry);
        }
        page = page.child(list);
    }

    page
}

/// Workbench placeholder (replaced by the real three-pane workbench later): shows the title,
/// the open repository root and its branch when a project is open.
fn workbench_placeholder(s: &App, k: &Kit) -> El {
    let mut page = col()
        .key("workbench-root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .padding(16.0)
        .gap(6.0)
        .child(text("Workbench").key("workbench-title").font(k.ty.ui_medium).color(k.c.text_base));

    if let Some(root) = s.engine.root() {
        page = page.child(
            text(root.display().to_string())
                .key("workbench-root-path")
                .font(k.ty.ui)
                .color(k.c.text_muted),
        );
        let branch = s
            .engine
            .branch_info()
            .map(|info| info.head.unwrap_or_else(|| "detached".to_owned()))
            .unwrap_or_default();
        page = page.child(
            text(format!("Branch: {branch}"))
                .key("workbench-branch")
                .font(k.ty.ui)
                .color(k.c.text_muted),
        );
    }

    page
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

        let elements = live_elements(&rt);
        let live_keys = keys(&elements);
        let live_texts = texts(&elements);
        println!(
            "[T-102] after click route={:?} root={} keys={live_keys:?}",
            rt.state.route,
            target.display()
        );

        assert!(live_keys.iter().any(|k| k == "workbench-root"), "missing workbench-root in {live_keys:?}");
        assert!(live_keys.iter().any(|k| k == "workbench-title"));
        assert!(live_keys.iter().any(|k| k == "workbench-root-path"));
        assert!(
            !live_keys.iter().any(|k| k == "welcome-root"),
            "welcome-root must be gone after the switch: {live_keys:?}"
        );
        assert!(live_texts.iter().any(|t| t == "Workbench"), "workbench title missing: {live_texts:?}");
        let under = texts_under(&elements, "workbench-root");
        assert!(
            under.iter().any(|t| t.contains(&target.display().to_string())),
            "workbench-root subtree must show the opened root {}: {under:?}",
            target.display()
        );
        assert!(
            under.iter().any(|t| t.contains("Branch:")),
            "workbench-root subtree must show the branch: {under:?}"
        );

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
        assert!(
            live_texts.iter().any(|t| t == "No recent projects"),
            "empty placeholder text missing: {live_texts:?}"
        );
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
        let payload = format!(
            "[{{\"path\":\"{}\",\"name\":\"gone\",\"openedAtMs\":0.0,\"branch\":null}}]",
            gone.display()
        );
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
        println!(
            "[T-102] missing recent -> route={:?} status_message={:?}",
            rt.state.route, rt.state.status_message
        );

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
        println!(
            "[T-102] open_project({}) -> route={:?} recents={}",
            repo_b.display(),
            app.route,
            app.recents.len()
        );

        open_project(&mut app, Path::new("/nonexistent/zzz"));
        assert_eq!(app.route, Route::Workbench, "a failed open keeps the current route");
        assert!(!app.status_message.is_empty(), "a failed open sets status_message");
        assert_eq!(app.engine.root(), Some(repo_b.as_path()), "a failed open keeps the previous project");
        assert!(app.recents.iter().any(|r| r.path.to_path_buf() == repo_b));
        println!(
            "[T-102] failed open -> route={:?} status_message={:?}",
            app.route, app.status_message
        );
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
}
