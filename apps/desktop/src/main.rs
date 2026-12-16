//! GitRune on Rune — the v3 shell's application entry point.
//!
//! This is the skeleton M1's T-101 grows on: one window, the "GitRune" title, and the dark
//! appearance of 0.1.39 read from `tok::theme(true)`. No menus, no theme module, no features:
//! it exists so the Rune pin, the window and the headless `--snap` / `--tree` tooling the
//! acceptance script drives are proved to work before product code lands on top.

#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, text};

/// The window's state. Empty until T-101 hangs the workbench off it.
#[derive(Default)]
struct App;

fn view(_: &App, _: &mut Cx<App>) -> El {
    let t = tok::theme(true);
    col()
        .w_full()
        .h_full()
        .center()
        .fill(t.bg)
        .child(text("GitRune").font(type_::TITLE).color(t.text))
}

fn main() {
    // Start Metal and the render pipelines before AppKit does, so a cold launch isn't spent
    // compiling shaders once the window is already up.
    rune::prewarm_gpu();
    rune::run(AppSpec {
        min_size: Some((900.0, 600.0)),
        ..AppSpec::new("GitRune", (1200.0, 800.0), App::default, view)
    });
}
