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
    // W2/W3 add: the app-wide chord + lone-Alt handling (`on_key_capture`,
    // `App::modifier_keys` so bare Alt arrives as `Key::Modifier`, `on_key_up_capture` for the
    // release) mirroring MainMenu.tsx onLoneAlt + the intellij-windows dispatcher, and
    // `poll_all` adopting background git jobs + repainting the native window title (title.ts
    // pushes `<project> – <file>` to the window itself).
    let spec = AppSpec {
        min_size: Some((800.0, 500.0)),
        // Bare modifiers arrive here as `Key::Modifier` thanks to `App::modifier_keys`, so the
        // lone-Alt release also fires when no element holds focus (the capture hook sees the
        // same events first when one does).
        on_key: Some(app::on_key_capture),
        poll: Some(|s: &mut app::App, _t: f64, tx: &mut rune::Tx| {
            let dirty = app::poll_all(s);
            // Native title only while a project is open (the welcome frame shows its own).
            if s.route == app::Route::Workbench {
                let title = app::window_title(s);
                if title != s.title_shown {
                    s.title_shown = title.clone();
                    tx.set_title(title);
                }
            }
            dirty
        }),
        ..AppSpec::without_init("GitRune", (1440.0, 900.0), app::view)
    };
    App::new(spec)
        .modifier_keys()
        .titlebar(Titlebar::new(40.0).controls(false))
        .on_key_capture(app::on_key_capture)
        .on_key_up_capture(app::on_key_up_capture)
        .with_state(state)
        .run();
}
