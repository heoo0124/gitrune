//! GitRune V5 desktop entry point (scaffold): hosts the app in [`gitrune_desktop::app`].
//! Keep this file thin: state and view live in the library.

#![forbid(unsafe_code)]

use gitrune_desktop::app;
use rune::{App, AppSpec};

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
    // No native menu in the scaffold (V4 M2 added it; V5 adds it with the real UI slices).
    let spec = AppSpec {
        min_size: Some((900.0, 600.0)),
        ..AppSpec::without_init("GitRune", (1200.0, 800.0), app::view)
    };
    App::new(spec).with_state(state).run();
}
