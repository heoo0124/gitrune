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
    // W13 (G20): boot the stored theme (appearanceRuntime.ts applyTheme parity). Only
    // the real launch path touches the global palette here — App::new stays inert so the
    // parallel unit tests (which share theme::DARK) keep their own discipline.
    {
        let dark = match state.settings.appearance.theme.as_str() {
            "dark" | "dark-hc" | "one-dark" | "solarized-dark" => Some(true),
            "light" | "one-light" | "solarized-light" => Some(false),
            _ => None,
        };
        if let Some(dark) = dark {
            if dark != gitrune_desktop::theme::is_dark() {
                gitrune_desktop::theme::set_mode(dark);
                state.theme = gitrune_desktop::theme::gitrune_theme();
            }
        }
        // hf18: the compact mirror joins the boot lane (same discipline as the palette: only
        // the real launch path touches globals; App::new stays inert for parallel unit tests).
        gitrune_desktop::theme::set_compact(state.settings.appearance.compact_mode);
    }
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
    // W9 evidence hook: dispatch actions after the project opened (W13: repeatable
    // --evidence-action so a run can open a dialog and drive its OK).
    for id in app::evidence_action_args(rune::extra_args()) {
        state.pending_actions.push(id);
    }
    // W13 (g20 [toggle] general.reopenLastProject): launch re-opens the newest recent when
    // the toggle is on and no --open was given (the reference's autoOpenLastProject parity;
    // --open still wins — open_project ran above when the arg was present).
    if app::open_arg(rune::extra_args()).is_none() && state.route == app::Route::Welcome {
        app::maybe_reopen_last(&mut state);
    }
    // W11 evidence hook: --evidence-url <file> makes every "open in browser" append its URL there
    // (rune's Tx::open_url has no observable result; the reference's window.open is equally
    // unobservable — harness-only, declared in coverage).
    if let Some(f) = app::evidence_url_arg(rune::extra_args()) {
        state.evidence_url_file = Some(f);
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
            let mut dirty = app::poll_all(s);
            // W11: a queued openInBrowser (github.openInBrowser while connecting) fires now.
            if let Some(url) = s.github_panel.pending_open_url.take() {
                gitrune_desktop::github::open_url(s, tx, &url);
                dirty = true;
            }
            // W9 evidence hook: drain `--evidence-action` ids through the SAME dispatch
            // funnel the menu rows and chords run (main.rs owns the Tx here).
            if !s.pending_actions.is_empty() {
                let ids: Vec<String> = std::mem::take(&mut s.pending_actions);
                for id in ids {
                    app::dispatch(s, &id, tx);
                    dirty = true;
                }
            }
            // hf9: the wake lane (notification deadlines + the pending-job self-poll) lives in
            // app::arm_wakes so the unit runtime test drives the SAME code. A rune window at rest
            // draws no frames, so without the job wake a result that lands after the last input
            // event sits unadopted until the next mouse move or the ≤60 s notification tick —
            // the release Log "Loading… forever". Evidence: docs/v5-evidence/hf9-release-wake
            // (live-window A/B, zero input: old 60.18 s vs new 0.93 s; at-rest CPU back to 0.0 %).
            app::arm_wakes(s, tx);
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
            // W13: deferred SETTINGS / dialog-field focus (kit lesson: a freshly mounted
            // card field needs an explicit retry — every poll re-issues until it holds).
            if let Some((scope, left)) = s.dialog_focus.take() {
                let owned = tx
                    .focused()
                    .is_some_and(|f| f == scope || f.ends_with(&format!("/{scope}")) || f.ends_with("/input"));
                if !owned && left > 0 && (s.settings_dialog.open || s.dialogs.focus_pending()) {
                    tx.focus_when_shown(scope.clone(), false);
                    s.dialog_focus = Some((scope, left - 1));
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
            // W9: deferred STASH-DIALOG message focus (stashChanges opens with
            // data-autofocus on the Message input, changeOps.tsx:365 — the kit field's
            // focusable node needs the explicit retry, W5 lesson).
            if s.stash_panel.focus_pending > 0 {
                let owned = tx
                    .focused()
                    .is_some_and(|f| f == "stash-message" || f.ends_with("/stash-message") || f.ends_with("/input"));
                if owned && s.stash_panel.stash_dialog.is_some() {
                    s.stash_panel.focus_pending = 0;
                } else if s.stash_panel.stash_dialog.is_some() {
                    tx.focus_when_shown("stash-message", false);
                    s.stash_panel.focus_pending -= 1;
                    return true;
                } else {
                    s.stash_panel.focus_pending = 0;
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
