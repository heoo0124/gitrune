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
    // W8 evidence hooks (harness-only; the reference has no equivalents - NOTE):
    // --notice-fade-ms N shortens the NEXT balloon's countdown so the fade-out can be
    // observed in seconds instead of the spec's 10 s / 5 min; --git-cancel runs the remote
    // job's Cancel path (ops.ts:138-143 cancelRemote).
    if let Some(ms) = app::notice_fade_override(rune::extra_args()) {
        state.notice_fade_ms = Some(ms);
    }
    if let Some(w) = app::external_write_arg(rune::extra_args()) {
        state.external_write = Some(w);
    }
    if app::git_cancel_arg(rune::extra_args()) {
        app::cancel_git_task(&mut state);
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
        poll: Some(|s: &mut app::App, t: f64, tx: &mut rune::Tx| {
            // W8: the balloon countdown runs on the LOGICAL clock (rune AGENTS: timers are
            // events fed back through poll; `Tx::wake_at` arms on the same clock).
            s.clock_now = t;
            let dirty = app::poll_all(s);
            if let Some(due) = s.notice_next_due {
                tx.wake_at(due);
            }
            // W6: apply the pending diff scroll target (F7 step) once the rows are mounted.
            app::diff_apply_scroll(s, tx);
            // W3 leftover ① (W4 fix): deferred focus RE-ISSUED on the next polls until it wins —
            // the closing menu hands focus back to its trigger a frame or two after the handler,
            // and the kit field's focusable element is keyed `input` INSIDE the keyed wrapper, so
            // the focus is scoped (W3 evidence scripts focus_key "input" for the same reason).
            // W3 leftover ① (W4 fix): deferred focus RE-ISSUED every poll until the field wins.
            // Two facts drive it: (a) the closing menu's return_focus lands a frame or two AFTER
            // the handler, and (b) the kit field's focusable element is keyed `input` (shared with
            // the editor) while the WRAPPER carries our unique key — scoped focus onto the inner
            // `input` no-ops (it reports focusable=false), the UNSCOPED focus on the wrapper key is
            // what actually moves caret typing (proven by the find field / Ctrl+F). So: retry a few
            // polls, unscoped, self-terminating when the field holds it or the editor closes.
            if let Some((scope, left)) = s.pending_focus.take() {
                let owned = tx.focused().is_some_and(|f| f == scope || f.ends_with("/input") || f == "input");
                // W7: the Log dialogs (goto/tag/rename) reuse this retry slot; the
                // tree-only cache bump stays gated on `editing`.
                let want = s.editing.is_some()
                    || s.log_panel.goto_open
                    || s.log_panel.tag_open
                    || s.log_panel.rename_branch.is_some();
                if !owned && left > 0 && want {
                    tx.focus_when_shown(scope.clone(), false);
                    s.pending_focus = Some((scope, left - 1));
                    if s.editing.is_some() {
                        app::tree_bump(s);
                    }
                    return true;
                }
            }
            // W5: deferred COMMIT-MESSAGE focus (vcs.commit ⌃K, history pick, Commit File…):
            // the field's focusable element is the wrapper key `commit-message` (unscoped
            // focus wins per the W4 find-field proof); retry every poll until it holds.
            if s.commit_panel.focus_pending > 0 {
                let owned = tx.focused().is_some_and(|f| f == "commit-message" || f.ends_with("/commit-message"));
                if owned {
                    s.commit_panel.focus_pending = 0;
                } else {
                    tx.focus_when_shown("commit-message", false);
                    s.commit_panel.focus_pending -= 1;
                    return true;
                }
            }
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
