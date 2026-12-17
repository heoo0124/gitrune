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
