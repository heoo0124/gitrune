//! GitRune on Rune — the v3 shell's entry point.
//!
//! This first cut is deliberately empty: one window, one label. It exists so the Rune pin, the
//! component library and the GPU backend are proved to build and to open a window before any
//! product code lands on top of them.

#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, text};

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
    rune::run(AppSpec::new("GitRune", (900.0, 600.0), App::default, view));
}
