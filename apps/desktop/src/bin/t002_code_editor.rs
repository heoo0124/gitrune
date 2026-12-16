//! T-002 probe: `rune_kit::CodeEditor` mounted in the production-style window shell.
//!
//! The source is the real `crates/ide-vcs/src` Rust code, concatenated read-only at compile
//! time through `include_str!`: `status.rs` + `lib.rs` + `history.rs` + `write.rs` + `cli.rs`
//! (one `"\n"` inserted between files). The module documents the fixture's exact line/byte
//! count in [`PROBE_SOURCE`]'s test, and drives the same `view` through a headless `Runtime`
//! to check the T-002 exit criteria: content height fits the viewport, the editor scrolls,
//! the line-number gutter / fold control / Rust syntax highlighting are present, and typing
//! reaches the model.

#![forbid(unsafe_code)]

use rune::{Cx, El, TextEdit, col};
use rune_kit::{CodeEditor, FoldRange, Kit};

/// Real Rust source, read at compile time. 5 files from `crates/ide-vcs/src`, each already
/// ending with a newline; joining with one `"\n"` yields 215,717 bytes / 5,159 newlines
/// (`wc -l` count; `TextEdit` sees 5,160 logical lines because of the trailing newline).
const PROBE_SOURCE: &str = concat!(
    include_str!("../../../../crates/ide-vcs/src/status.rs"),
    "\n",
    include_str!("../../../../crates/ide-vcs/src/lib.rs"),
    "\n",
    include_str!("../../../../crates/ide-vcs/src/history.rs"),
    "\n",
    include_str!("../../../../crates/ide-vcs/src/write.rs"),
    "\n",
    include_str!("../../../../crates/ide-vcs/src/cli.rs"),
);

/// 0-based line range of `pub(crate) fn status(...)` in `crates/ide-vcs/src/status.rs`
/// (1-based source lines 17..=143), the first real brace block in the concatenated fixture.
const FOLD_START_LINE: usize = 16;
const FOLD_END_LINE: usize = 142;

/// State of the probe app: the editor model, an edit counter fed by `on_change`, and the
/// minimal static fold ranges handed to `CodeEditor::folds`.
pub struct ProbeState {
    pub code: TextEdit,
    pub edits: usize,
    pub folds: Vec<FoldRange>,
}

impl Default for ProbeState {
    fn default() -> Self {
        let mut code = TextEdit::new(PROBE_SOURCE);
        code.set_caret(0);
        let folds = vec![FoldRange::expanded(FOLD_START_LINE, FOLD_END_LINE)];
        Self { code, edits: 0, folds }
    }
}

/// The probe's view: the whole window is the code editor, occupying the remaining/window
/// height via its explicit `height` so it owns a bounded internal vertical scroll viewport.
pub fn view(state: &ProbeState, cx: &mut Cx<ProbeState>) -> El {
    let k = Kit::neutral(true);
    let (_, height) = cx.window_size();
    col().w_full().h_full().key("probe-root").child(
        CodeEditor::new(&state.code)
            .label("Code")
            .language("rust")
            .line_numbers(true)
            .height(height)
            .folds(&state.folds)
            .on_edit(|s: &mut ProbeState| &mut s.code)
            .on_change(|s: &mut ProbeState, _tx| s.edits += 1)
            .build(&k)
            .key("code-editor"),
    )
}

fn main() {
    rune::run(rune::AppSpec::new(
        "GitRune",
        (1200.0, 800.0),
        ProbeState::default,
        view,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use rune_kit::syntax::{Syntax, SyntaxTheme};

    const WINDOW: (f32, f32) = (1200.0, 800.0);

    fn find<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<rune::runtime::ElementInfo> {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key))
    }

    fn find_text<S: 'static>(rt: &Runtime<S>, key: &str) -> String {
        find(rt, key)
            .and_then(|e| e.text)
            .unwrap_or_else(|| panic!("no text on element {key:?}"))
    }

    fn probe_runtime() -> Runtime<ProbeState> {
        let mut rt = Runtime::new(ProbeState::default(), view, WINDOW, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    #[test]
    fn code_editor_0_fixture_is_over_5000_lines() {
        let newlines = PROBE_SOURCE.bytes().filter(|&b| b == b'\n').count();
        let bytes = PROBE_SOURCE.len();
        let lines = PROBE_SOURCE.lines().count();
        let code = TextEdit::new(PROBE_SOURCE);
        let logical_lines = code.text.bytes().filter(|&b| b == b'\n').count() + 1;
        println!(
            "[T-002 fixture] source=crates/ide-vcs/src/{{status,lib,history,write,cli}}.rs bytes={bytes} \
             newlines={newlines} str::lines={lines} editor_logical_lines={logical_lines}"
        );
        assert_eq!(bytes, 215_717, "fixture byte count changed");
        assert!(newlines >= 5000, "fixture must be at least 5000 lines; got {newlines}");
        assert_eq!(logical_lines, newlines + 1, "editor logical line count includes trailing line");
    }

    #[test]
    fn code_editor_1_viewport_is_bounded_by_window() {
        let rt = probe_runtime();
        let input = find(&rt, "input").expect("input element");
        let scroll = find(&rt, "scroll").expect("vertical scroll viewport (`scroll`)");
        let root = find(&rt, "code-editor").expect("code-editor root");
        let probe_root = find(&rt, "probe-root").expect("probe-root");
        let warnings = rt.overflow_warnings();
        println!(
            "[T-002 #1] window=1200x800 input.rect={:?} input.visible={:?} scroll.rect={:?} \
             code-editor.rect={:?} probe-root.rect={:?} overflow_warnings={} {:?}",
            input.rect,
            input.visible,
            scroll.rect,
            root.rect,
            probe_root.rect,
            warnings.len(),
            warnings
        );
        // T-002's failure mode is v2's: content growing the outer layout/viewport past the
        // window. The editor root, its vertical scroll viewport and the probe root must all
        // stay bounded by the 800pt window.
        assert!(
            root.rect[3] <= 800.0,
            "code-editor must be bounded by the 800pt window; code-editor.rect={:?}",
            root.rect
        );
        assert!(
            scroll.rect[3] <= 800.0,
            "scroll viewport must be bounded by the 800pt window; scroll.rect={:?}",
            scroll.rect
        );
        assert!(
            probe_root.rect[3] <= 800.0,
            "probe-root must be bounded by the 800pt window; probe-root.rect={:?}",
            probe_root.rect
        );
        // The code input's visible height is clipped inside the viewport.
        assert!(
            input.visible[3] <= 800.0 && input.visible[3] > 0.0,
            "input visible height must be clipped into (0, 800]; input.visible={:?} input.rect={:?}",
            input.visible,
            input.rect
        );
        // No layout overflow warnings (same list headless `--tree` reports as `warnings`).
        assert!(
            rt.overflow_warnings().is_empty(),
            "expected no overflow warnings; got {:?}",
            rt.overflow_warnings()
        );
        // CodeEditor 0519b5b2 内部输入面是内容全高布局盒、由外层 scroll 视口裁剪（R-10），不是 v2 那种撑破视口
        assert!(
            input.rect[3] > 800.0,
            "pinned CodeEditor (0519b5b2) keeps its inner input as a full-content-height layout box clipped by the outer scroll viewport (R-10); input.rect={:?}",
            input.rect
        );
    }

    #[test]
    fn code_editor_2_wheel_scrolls_editor() {
        let mut rt = probe_runtime();
        let scroll = find(&rt, "scroll").expect("vertical scroll viewport (`scroll`)");
        let gutter_before = find(&rt, "gutter-numbers").expect("gutter-numbers").rect;
        let before = rt.scroll_offset_f64("scroll");
        let max = rt.scroll_max_f64("scroll");
        println!(
            "[T-002 #2] before: scroll_offset(scroll)={before:?} scroll_max(scroll)={max:?} \
             scroll.rect={:?} gutter.rect={gutter_before:?}",
            scroll.rect
        );

        let x = scroll.rect[0] + scroll.rect[2] * 0.5;
        let y = scroll.rect[1] + scroll.rect[3] * 0.5;
        rt.wheel(x, y, -600.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }

        let after = rt.scroll_offset_f64("scroll");
        let gutter_after = find(&rt, "gutter-numbers").expect("gutter-numbers").rect;
        let gutter_text = find_text(&rt, "gutter-numbers");
        let head: Vec<&str> = gutter_text.lines().take(3).collect();
        println!(
            "[T-002 #2] after:  scroll_offset(scroll)={after:?} gutter.rect={gutter_after:?} \
             gutter.head={head:?} wheel_at=({x:.1},{y:.1}) dy=-600"
        );

        let before_y = before.map_or(0.0, |(_, y)| y);
        let after_y = after.map_or(0.0, |(_, y)| y);
        assert!(
            after_y > before_y,
            "wheel over the editor must change the vertical scroll offset: before={before:?} after={after:?} max={max:?}"
        );
        assert!(
            gutter_after[1] < gutter_before[1] - 1.0,
            "gutter content must move up after scrolling down: before={gutter_before:?} after={gutter_after:?}"
        );
    }

    #[test]
    fn code_editor_3_gutter_line_numbers_present() {
        let rt = probe_runtime();
        let gutter = find(&rt, "gutter-numbers").expect("gutter-numbers element");
        let text = gutter.text.clone().expect("gutter-numbers text");
        let prefix: String = text.chars().take(12).collect();
        let numbers = text.lines().count();
        println!(
            "[T-002 #3] gutter-numbers rect={:?} text_len={} number_lines={} prefix={prefix:?} find={:?}",
            gutter.rect,
            text.len(),
            numbers,
            rt.find("gutter-numbers")
        );
        assert!(rt.find("gutter-numbers").is_some(), "rt.find(\"gutter-numbers\") must exist");
        assert!(
            text.starts_with("1\n2\n3"),
            "gutter-numbers must start with \"1\\n2\\n3\"; got prefix {prefix:?}"
        );
    }

    #[test]
    fn code_editor_4_fold_control_present() {
        let rt = probe_runtime();
        let key = format!("fold-{FOLD_START_LINE}");
        let fold = find(&rt, &key).unwrap_or_else(|| {
            let keys: Vec<String> = rt
                .elements()
                .into_iter()
                .filter_map(|e| e.key.filter(|k| k.starts_with("fold-")))
                .collect();
            panic!("fold control {key:?} must exist; fold keys in tree: {keys:?}");
        });
        println!(
            "[T-002 #4] {key} rect={:?} role={} label={:?} expanded={:?} find={:?}",
            fold.rect,
            fold.role,
            fold.label,
            fold.expanded,
            rt.find(&key)
        );
        assert_eq!(fold.role, "button", "fold control must be a button");
        assert_eq!(fold.expanded, Some(true), "FoldRange::expanded fold must start expanded");
    }

    #[test]
    fn code_editor_5_syntax_highlighting_present() {
        let mut rt = Runtime::new(ProbeState::default(), view, WINDOW, Env::new(true, 1.0));
        rt.set_srgb_blend(false);
        rt.frame(0.0);

        let k = rune::theme::with_blend(false, || Kit::neutral(true));
        let kw = SyntaxTheme::from_kit(&k).color(Syntax::Keyword);
        let glyphs = rt.instances.iter().filter(|i| i.params[1] == rune::render::KIND_GLYPH).count();
        let keywords = rt
            .instances
            .iter()
            .filter(|i| {
                i.params[1] == rune::render::KIND_GLYPH
                    && (i.fill[0] - kw.r).abs() < 0.02
                    && (i.fill[1] - kw.g).abs() < 0.02
                    && (i.fill[2] - kw.b).abs() < 0.02
            })
            .count();
        println!(
            "[T-002 #5] glyph_instances={glyphs} keyword_coloured={keywords} \
             keyword_color=({:.3},{:.3},{:.3}) instances_total={}",
            kw.r,
            kw.g,
            kw.b,
            rt.instances.len()
        );
        assert!(glyphs > 0, "editor must paint glyph instances");
        assert!(
            keywords > 0,
            "built-in rune-highlights must colour Rust keyword glyphs (wanted {kw:?}); glyphs={glyphs} total={}",
            rt.instances.len()
        );
    }

    #[test]
    fn code_editor_6_typing_updates_model() {
        let mut rt = probe_runtime();
        let before_len = rt.state.code.text.len();
        let input = find(&rt, "input").expect("input element");
        let x = input.rect[0] + 8.0;
        let y = input.rect[1] + 8.0;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Text("x".into()), mods: Mods::default() });
        rt.frame(0.0);
        let after_len = rt.state.code.text.len();
        let focus = rt.presented_focus_key();
        println!(
            "[T-002 #6] click=({x:.1},{y:.1}) focus={focus:?} edits={} text_len {before_len} -> {after_len} \
             starts_with_x={}",
            rt.state.edits,
            rt.state.code.text.starts_with('x')
        );
        assert_ne!(after_len, before_len, "typing 'x' must change the model text length");
        assert!(rt.state.edits > 0, "on_change must increment ProbeState::edits");
    }
}
