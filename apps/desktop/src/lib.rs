//! GitRune desktop shell library.
//!
//! T-004 adds [`theme`]: GitRune's `src/styles/tokens.css` (the single colour authority) parsed
//! into rune-kit's [`rune_kit::KitTheme`] / [`rune_kit::Kit`] palette. Nothing else lives here yet.

#![forbid(unsafe_code)]

pub mod theme;
