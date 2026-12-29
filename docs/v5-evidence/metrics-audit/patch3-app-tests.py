# -*- coding: utf-8 -*-
src = open("app.rs", encoding="utf-8").read()
add = r"""
// ===========================================================================
// Metrics-conformance audit (docs/v5-evidence/metrics-audit): the three
// trivial-safe one-constant fixes the audit certified, each pinned here on the
// REAL layout engine (Runtime::new + frame + presented), same lane as gap_probe.
// ===========================================================================
#[cfg(test)]
mod tests_metrics_audit {
    use super::*;

    /// Two tabs open in the active pane on a real repo (w3_repo lane).
    fn tabs_probe(tag: &str) -> rune::Runtime<App> {
        let (t, mut app, repo) = w3_repo(tag);
        let a = format!("{}/src/main.rs", repo.display()).replace('\\', "/");
        let b = format!("{}/untracked.txt", repo.display()).replace('\\', "/");
        open_editor(&mut app, &a, false, true);
        open_editor(&mut app, &b, false, true);
        std::mem::forget(t); // the Runtime outlives the test fn (hf3b popup_probe lane)
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn ma_editor_tab_gap_is_2px() {
        // Fix 1: Tabs.module.css:20 `.scroller { gap: 2px }`. Pre-fix the strip used 6 (the
        // tabButton INNER icon/label gap, :61), so every tab sat 4px too far from its sibling
        // and the strip's total width drifted +4px per tab (visual-critical on a busy bar).
        let rt = tabs_probe("magap");
        let ids: Vec<String> = rt
            .state
            .tabs
            .panes
            .get(&rt.state.tabs.active_pane)
            .map(|p| p.tabs.iter().map(|t| t.id.clone()).collect())
            .unwrap_or_default();
        assert_eq!(ids.len(), 2, "two tabs open: {ids:?}");
        let (s0, _) = rt.presented(&format!("editor-tab-{}", ids[0])).expect("tab0 rect");
        let (s1, _) = rt.presented(&format!("editor-tab-{}", ids[1])).expect("tab1 rect");
        let gap = s1[0] - (s0[0] + s0[2]);
        assert_eq!(gap, editor::metrics::TAB_GAP, "laid-out inter-tab gap = TAB_GAP");
        assert_eq!(editor::metrics::TAB_GAP, 2.0, "the scroller gap is 2px (Tabs.module.css:20)");
    }

    #[test]
    fn ma_balloon_bottom_lands_on_the_spec_line() {
        // Fix 2: Notifications.module.css:5 `bottom: calc(--h-statusbar + 16px)` with
        // --h-statusbar = 30 (tokens.css:264) — NOT the 34px bar rect (:3 adds +4). Pre-fix the
        // anchor used BAR_H (34) so every balloon sat 4px high (bottom 850 vs the spec 854...
        // measured 850 = 866 - 16: the stack bottom edge was bar-top+16 ABOVE where the CSS
        // lands it). 900 - 30 - 16 = 854.
        let (t, mut app, _repo) = w3_repo("maballoon");
        notify(&mut app, "audit balloon");
        assert!(app.notices.balloons().len() == 1, "one balloon pending");
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (bar, _) = rt.presented("status-bar").expect("bar mounted");
        let (st, _) = rt.presented("notif-stack").expect("stack mounted");
        assert_eq!(bar[3], 34.0, "the bar stays calc(30+4) tall (StatusBar.module.css:3)");
        assert_eq!(st[1] + st[3], 854.0, "balloon bottom = window − 30 − 16 (g19 stack cite)");
        assert_eq!(st[0] + st[2], 1440.0 - notify::STACK_RIGHT, "right: 78px unchanged");
    }

    #[test]
    fn ma_new_branch_card_is_prompt_dialog_width() {
        // Fix 3: promptText/PromptDialog width={420} (dialogs.tsx:89-93; vcs.newBranch opens it
        // per branchOps.ts:173-185, g21-dialogs idx13 + idx41). Pre-fix the card was 360.
        let (t, mut app, _repo) = w3_repo("manb");
        app.new_branch = Some(rune::TextEdit::default());
        std::mem::forget(t);
        let mut rt = rune::Runtime::new(app, view, (1440.0, 900.0), rune::Env::new(true, 1.0));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let (card, _) = rt.presented("new-branch-card").expect("card mounted");
        assert_eq!(card[2], 420.0, "New Branch card width = prompt dialog 420");
    }
}
"""
open("app.rs", "w", encoding="utf-8", newline="\n").write(src + add)
print("appended")
