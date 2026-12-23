//! GitRune on Rune — the v3 desktop entry point: the `gitrune-desktop` binary hosts the app in
//! [`gitrune_desktop::app`] (welcome page -> workbench). Keep this file thin: state and view live in the library.

#![forbid(unsafe_code)]

use gitrune_desktop::app;
use rune::{App, AppSpec};

fn main() {
    // `--version` prints the bundle version and exits before any GPU warm-up, window or
    // recents access. Checked off `std::env::args()` directly, not `rune::extra_args()`: Rune's
    // flag table (rev 0519b5b) has no `--version`, and a release build without `tooling` parses
    // no process flags — the env-args scan works in every feature/profile combination.
    if std::env::args().any(|a| a == "--version") {
        println!("gitrune-desktop {}", gitrune_desktop::version());
        return;
    }
    // 预热 Metal/渲染管线（M0 T-009 已验证）。
    rune::prewarm_gpu();
    let mut state = app::App::new(app::recents_dir_from_env());
    // `rune::extra_args()` parses the process arguments on first read (leaving Rune's own
    // `--snap`/`--tree`/`--size`/… flags out), so `--open <path>` is available before `run`.
    if let Some(path) = app::open_arg(rune::extra_args()) {
        app::open_project(&mut state, &path);
    }
    let spec = AppSpec {
        min_size: Some((900.0, 600.0)),
        on_key: Some(app::on_key),
        ..AppSpec::new("GitRune", (1200.0, 800.0), || unreachable!(), app::view)
    };
    // Native menu first, then the state: `with_state` + `menu_item` are both builder steps on
    // `App<App>`, so the order between them does not matter; items are folded in like T-003.
    let mut app = App::new(spec).with_state(state);
    for item in gitrune_desktop::menu::menu_items() {
        app = app.menu_item(item);
    }
    app.run();
}
