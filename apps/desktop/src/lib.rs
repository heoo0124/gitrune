//! GitRune V5 desktop shell library.
//!
//! Modules: [`engine`] — the synchronous, UI-free facade over the Git engine crates
//! (`ide-vcs`, `ide-vfs`, `ide-workspace`), method-for-method mirroring the Tauri IPC commands;
//! [`model`] — the pure Welcome-screen model (fuzzy filter, group rows, tildify, project colour
//! slots, clone validation; ported from the reference `src/` one function at a time);
//! [`theme`] — `src/styles/tokens.css` parsed into a rune-kit `KitTheme`; [`icons`] — the
//! reference expui glyphs vendored as Rune static icons; [`app`] — the application state, the
//! welcome→workbench route and the view (W1 = the full Welcome screen).

#![forbid(unsafe_code)]

pub mod actions;
pub mod app;
pub mod engine;
pub mod icons;
pub mod model;
pub mod theme;

/// Version reported by `--version` and the About panel: `GITRUNE_VERSION` injected at build
/// time (the release script sets it from the same value it writes into the bundle metadata),
/// else `CARGO_PKG_VERSION`.
pub fn version() -> &'static str {
    option_env!("GITRUNE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
