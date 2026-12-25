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
pub mod changes;
pub mod commit;
pub mod diff;
pub mod editor;
pub mod engine;
pub mod fileicons;
pub mod icons;
pub mod menu;
pub mod model;
pub mod theme;
pub mod tree;

/// Version reported by `--version` and the About panel: `GITRUNE_VERSION` injected at build
/// time (the release script sets it from the same value it writes into the bundle metadata),
/// else `CARGO_PKG_VERSION`.
pub fn version() -> &'static str {
    option_env!("GITRUNE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
