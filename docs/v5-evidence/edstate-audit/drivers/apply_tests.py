import io, os

MOD = '''
// ===========================================================================
// EDSTATE audit fixes (editor/diff text-state colors). Token-equality pins,
// gamma-proof post-S-1: every assert compares shell paint inputs against
// theme::Tokens fields parsed from tokens.css, never against a repinned hex.
// ===========================================================================
#[cfg(test)]
mod tests_eddit {
    use super::tests::{w6_display, w6_repo};
    use super::*;

    /// A real Runtime on w6's a.txt diff in UNIFIED mode (rows + both number labels mount).
    fn ed_unified_probe(tag: &str) -> rune::Runtime<App> {
        let (t, mut app, _repo) = w6_repo(tag);
        let path = w6_display(&app, "a.txt");
        open_diff_for_path(&mut app, &path, None);
        let key = app.tabs.active_tab().expect("diff tab opened").input.key.clone();
        let data = app.diff_data.get(&key).cloned().expect("input stored");
        let left = diff_side_text(&mut app, &data, &data.left).unwrap();
        let right = diff_side_text(&mut app, &data, &data.right).unwrap();
        app.diff_opts.mode = diff::DiffMode::Unified;
        let m = diff::DiffModel::build(&left, &right, app.diff_opts);
        app.diffs.insert(key, m);
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    /// F-A: the editor caret + selection lanes are the dedicated --caret /
    /// --bg-editor-selection[-inactive] tokens, and the kit selection style routes
    /// the window-inactive half through pick(false) (rune-el selection_style.rs:47-49).
    #[test]
    fn eddit_editor_lanes_are_the_text_state_tokens() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let tok = crate::theme::tokens();
        let (caret, sel) = editor_lanes(&tok);
        assert_eq!(caret, tok.caret, "caret lane = --caret (cm/theme.ts:40-41)");
        assert_eq!(sel.pick(true).0, tok.bg_editor_selection, "active = --bg-editor-selection (cm/theme.ts:179-182)");
        assert_eq!(sel.pick(false).0, tok.bg_editor_selection_inactive, "inactive = --bg-editor-selection-inactive");
        assert_ne!(tok.caret, tok.fg_strong, "the dark caret token is NOT the text ink the kit default used");
        // The pre-fix kit default lane was text_accent @ 30% (rune-kit helpers.rs:212-214):
        // a translucent shade, never equal to the opaque spec lane.
        assert_ne!(tok.bg_editor_selection, tok.link.alpha(0.3), "off the k.selection() fake");
        crate::theme::set_mode(false);
        let ltok = crate::theme::tokens();
        let (lcaret, lsel) = editor_lanes(&ltok);
        assert_eq!(lsel.pick(true).0, ltok.bg_editor_selection, "light active lane");
        assert_eq!(lsel.pick(false).0, ltok.bg_editor_selection_inactive, "light inactive lane");
        crate::theme::set_mode(true);
    }

    /// F-B: word fragments ride the FULL change colors at the reference's 85%
    /// (cm.ts:374-376) over the 28% fine line tint (cm.ts:360-362) — NOT the
    /// --diff-*-stripe scrollbar/overview family (cm.ts:229).
    #[test]
    fn eddit_diff_word_pills_use_the_change_color_family() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let t = crate::theme::tokens();
        assert_eq!(word_bg(&t, diff::LineKind::Added), t.diff_inserted.alpha(0.85), "--diff-inserted @85");
        assert_eq!(word_bg(&t, diff::LineKind::Removed), t.diff_deleted.alpha(0.85), "--diff-deleted @85");
        assert_eq!(word_bg(&t, diff::LineKind::Context), t.diff_modified.alpha(0.85), "--diff-modified @85");
        assert_ne!(word_bg(&t, diff::LineKind::Added), t.diff_inserted_stripe, "off the stripe lane");
        assert_ne!(word_bg(&t, diff::LineKind::Removed), t.diff_deleted_stripe, "off the stripe lane");
        assert_ne!(word_bg(&t, diff::LineKind::Context), t.diff_modified_stripe, "off the stripe lane");
        // Line tint stays fine@28 (the declared W6 approximation is now CLOSED: it IS the spec):
        assert_eq!(line_bg(&t, diff::LineKind::Added), t.diff_inserted.alpha(0.28), "fine line = @28 (cm.ts:361)");
        assert_eq!(line_bg(&t, diff::LineKind::Removed), t.diff_deleted.alpha(0.28));
        // The pill is strictly stronger than its line band (IDEA getMarkerColor vs getIgnoredColor).
        assert!(word_bg(&t, diff::LineKind::Added).a > line_bg(&t, diff::LineKind::Added).a);
        crate::theme::set_mode(true);
    }

    /// F-C: the diff number columns ink --fg-gutter (cm.ts:337-339), read back from the
    /// laid-out number labels in both modes (the fg_faint lane is retired).
    #[test]
    fn eddit_diff_gutter_numbers_ink_fg_gutter() {
        let _g = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::theme::set_mode(true);
        let tok = crate::theme::tokens();
        let rt = ed_unified_probe("ednum");
        let ink = |rt: &rune::Runtime<App>, key: &str| {
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.color)
        };
        assert_eq!(ink(&rt, "editor-host-tab-l0-nold"), Some(tok.fg_gutter), "dark --fg-gutter #4b5059");
        assert_ne!(ink(&rt, "editor-host-tab-l0-nold"), Some(tok.fg_faint), "fg_faint lane retired");
        drop(rt);
        crate::theme::set_mode(false);
        let ltok = crate::theme::tokens();
        let rt2 = ed_unified_probe("ednumL");
        let got = rt2.elements().into_iter().find(|e| e.key.as_deref() == Some("editor-host-tab-l0-nold")).and_then(|e| e.color);
        assert_eq!(got, Some(ltok.fg_gutter), "light --fg-gutter #aeb3c2");
        drop(rt2);
        crate::theme::set_mode(true);
    }
}
'''

p = os.path.join("E:", os.sep, "AIProjects", "gitrune", "apps", "desktop", "src", "app.rs")
src = io.open(p, encoding="utf-8").read()
assert "mod tests_eddit" not in src
assert src.rstrip().endswith("}"), "tail shape"
out = src.rstrip("\n") + "\n" + MOD
io.open(p, "w", encoding="utf-8", newline="\n").write(out)
print("appended eddit module:", len(MOD), "chars; new size", len(out))
