//! GitRune V5 desktop shell library.
//!
//! Modules: [`engine`] — the synchronous, UI-free facade over the Git engine crates
//! (`ide-vcs`, `ide-vfs`, `ide-workspace`), method-for-method mirroring the Tauri IPC commands;
//! [`model`] — the pure Welcome/chrome model (fuzzy filter, group rows, tildify, project colour
//! slots, clone validation, tool-window store, keymap table; ported from the reference `src/`
//! one function at a time); [`tree`] — the pure project-tree model (W3: listings, options,
//! compact chains, VCS decorations, icon + speed-search + keyboard rules); [`menu`] — the W3
//! Project tool-window (header, tree render, context menu, dialogs, action execution);
//! [`editor`] — the W4 editor surface: tab model (G5) + find/replace + EOL/breadcrumb pure
//! rules + the CodeEditor view; [`changes`] — the W5 pure commit/Local-Changes model (groups,
//! inclusion, changelists, plan); [`commit`] — the W5 Commit tool window + Local Changes panel
//! (state, dialogs, view); [`theme`] — `src/styles/tokens.css` parsed into a rune-kit
//! `KitTheme`; [`icons`] +
//! [`fileicons`] — the reference expui glyphs vendored as Rune static icons; [`actions`] — the
//! g16 menu/action registry; [`app`] — the application state, routes and the view.

#![forbid(unsafe_code)]

pub mod actions;
pub mod app;
pub mod branches;
pub mod changes;
pub mod commit;
pub mod conflict;
pub mod dialogs;
pub mod diff;
pub mod editor;
pub mod engine;
pub mod fileicons;
pub mod github;
pub mod icons;
pub mod log;
pub mod loggraph;
pub mod logview;
pub mod menu;
pub mod menutable;
pub mod model;
pub mod notifview;
pub mod notify;
pub mod settings;
pub mod stash;
pub mod statusw;
pub mod theme;
pub mod tree;
pub mod worktree;

/// Test-only focus-retry predicate (main.rs's poll closure owns the real one; this
/// mirrors it so `w7_deferred_focus_gate` can pin the behavior).
#[doc(hidden)]
pub fn focus_retry_wanted(s: &app::App) -> bool {
    s.editing.is_some()
        || s.log_panel.goto_open
        || s.log_panel.tag_open
        || s.log_panel.rename_branch.is_some()
        || s.settings_dialog.open
        || s.dialogs.focus_pending()
}

/// Version reported by `--version` and the About panel: `GITRUNE_VERSION` injected at build
/// time (the release script sets it from the same value it writes into the bundle metadata),
/// else `CARGO_PKG_VERSION`.
pub fn version() -> &'static str {
    option_env!("GITRUNE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests_lib {
    use crate::focus_retry_wanted;

    /// W7: the deferred-focus gate in main.rs's poll must ALSO serve the Log dialogs
    /// (the W4 fix was tree-inline-only; goto/tag/rename fields would never focus).
    #[test]
    fn w7_deferred_focus_gate_covers_log_dialogs() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = crate::app::App::new(dir.path().to_path_buf().clone());
        assert!(!focus_retry_wanted(&s), "idle shell retries nothing");
        s.log_panel.goto_open = true;
        assert!(focus_retry_wanted(&s));
        s.log_panel.goto_open = false;
        s.log_panel.tag_open = true;
        assert!(focus_retry_wanted(&s));
        s.log_panel.tag_open = false;
        s.log_panel.rename_branch = Some("x".into());
        assert!(focus_retry_wanted(&s));
    }
}
