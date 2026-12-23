//! GitRune desktop shell library.
//!
//! T-004 adds [`theme`]: GitRune's `src/styles/tokens.css` (the single colour authority) parsed
//! into rune-kit's [`rune_kit::KitTheme`] / [`rune_kit::Kit`] palette. T-101 adds [`engine`]:
//! the synchronous, UI-free facade over the Git engine crates (`ide-vcs`, `ide-vfs`,
//! `ide-workspace`). T-102 adds [`app`]: the application state, the route dispatch and the
//! welcome page (`gitrune-desktop`'s `main.rs` only hosts [`app`]).

#![forbid(unsafe_code)]

pub mod app;
pub mod engine;
pub mod menu;
pub mod settings;
pub mod theme;

/// Version reported by `--version` and the About panel: `GITRUNE_VERSION` injected at build
/// time (set by `scripts/build-macos-app.sh` from the same value it writes into Info.plist, so
/// the binary output equals the bundle version by construction), else `CARGO_PKG_VERSION`.
pub fn version() -> &'static str {
    option_env!("GITRUNE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
