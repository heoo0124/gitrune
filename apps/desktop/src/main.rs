//! GitRune V5 desktop entry point. Keep this file thin: state and view live in the library.

#![forbid(unsafe_code)]

use gitrune_desktop::app;
use rune::{App, AppSpec, Titlebar};

fn main() {
    // `--version` prints the bundle version and exits BEFORE any GPU warm-up, window or
    // recents access (V4 pattern): checked off `std::env::args()` directly, not
    // `rune::extra_args()` — rune's flag table has no `--version` and the env-args scan works
    // in every feature/profile combination.
    if std::env::args().any(|a| a == "--version") {
        println!("gitrune-desktop {}", gitrune_desktop::version());
        return;
    }
    // Warm the Windows GPU backend (wgpu/DX12 here; lessons §4.11) before the first frame.
    rune::prewarm_gpu();
    let mut state = app::App::new(app::recents_dir_from_env());
    // `rune::extra_args()` parses the process arguments on first read (leaving rune's own
    // `--snap`/`--tree`/`--size`/`--script` flags out), so `--open <path>` is available here.
    if let Some(path) = app::open_arg(rune::extra_args()) {
        app::open_project(&mut state, &path);
    }
    // g01-1: default 1440×900, minimum 800×500, and on Windows the window is frameless with
    // the app drawing the 40px title bar (`decorations:false`, tauri.windows.conf.json:7-13).
    // `Titlebar::new(40.0).controls(false)` = Rune's custom Windows frame (resize edges, Aero
    // Snap, window menu) while the APP draws the caption buttons (welcome/title-bar-*).
    let spec = AppSpec {
        min_size: Some((800.0, 500.0)),
        poll: Some(|s: &mut app::App, _t: f64, _tx: &mut rune::Tx| app::clone_poll(s)),
        ..AppSpec::without_init("GitRune", (1440.0, 900.0), app::view)
    };
    App::new(spec).titlebar(Titlebar::new(40.0).controls(false)).with_state(state).run();
}
