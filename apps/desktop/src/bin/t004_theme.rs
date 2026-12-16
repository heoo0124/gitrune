//! T-004 probe: GitRune's `src/styles/tokens.css` → rune-kit `KitTheme` → rendered swatches.
//!
//! The window is wrapped in `cx.with_kit(&state.theme, …)` once; the `Kit` read from
//! `cx.kit()` supplies the page fill, the text roles and every swatch fill. A sheet of core colour
//! swatches (keyed `swatch-{css-variable}`, filled from the parsed [`GitRuneTokens`]) is followed by
//! three kit controls built from the same kit, which shows the theme reaching real components.
//!
//! The independent proof that the rendered fills equal `tokens.css` is
//! `scripts/t004-theme.sh`: it parses the CSS itself and compares each `swatch-*` element's `fill`
//! in `--tree` output against the CSS hex value. The Rust tests assert structure and invariants
//! only (no colour literals).

#![forbid(unsafe_code)]

use gitrune_desktop::theme::{self, GitRuneTokens};
use rune::{AppSpec, Cx, El, col, el, row, text};
use rune_kit::{Button, Checkbox, Kit, KitCx, KitTheme, Switch};

/// The probe window's initial logical size (points).
const WINDOW: (f32, f32) = (1200.0, 760.0);

pub struct State {
    /// Created once and reused; `KitTheme::new` on every frame would defeat kit caching and
    /// allocate a new memo identity each time.
    theme: KitTheme,
}

impl Default for State {
    fn default() -> Self {
        State { theme: theme::gitrune_theme() }
    }
}

/// The core colour tokens shown as swatches: `(css-variable-name, value)`.
fn swatch_list(t: &GitRuneTokens) -> Vec<(&'static str, rune::Color)> {
    vec![
        // surfaces
        ("bg-app", t.bg_app),
        ("bg-elev", t.bg_elev),
        ("bg-popup", t.bg_popup),
        ("bg-floating-toolbar", t.bg_floating_toolbar),
        ("bg-hover", t.bg_hover),
        ("bg-selected", t.bg_selected),
        ("bg-selected-strong", t.bg_selected_strong),
        ("bg-current-line", t.bg_current_line),
        ("bg-debug-line", t.bg_debug_line),
        ("bg-breakpoint-line", t.bg_breakpoint_line),
        ("bg-backdrop", t.bg_backdrop),
        ("bg-input", t.bg_input),
        // lines
        ("border", t.border),
        ("border-popup", t.border_popup),
        ("border-strong", t.border_strong),
        ("border-window", t.border_window),
        ("control-off", t.control_off),
        // text
        ("fg-strong", t.fg_strong),
        ("fg-emphasis", t.fg_emphasis),
        ("fg", t.fg),
        ("fg-secondary", t.fg_secondary),
        ("fg-muted", t.fg_muted),
        ("fg-subtle", t.fg_subtle),
        ("fg-faint", t.fg_faint),
        ("fg-gutter", t.fg_gutter),
        ("fg-icon", t.fg_icon),
        // accent
        ("accent", t.accent),
        ("link", t.link),
        ("link-hover", t.link_hover),
        ("chart-series", t.chart_series),
        // status
        ("danger", t.danger),
        ("warning", t.warning),
        ("success", t.success),
        ("info", t.info),
        // version control
        ("vcs-modified", t.vcs_modified),
        ("vcs-added", t.vcs_added),
        ("vcs-deleted", t.vcs_deleted),
        ("vcs-untracked", t.vcs_untracked),
        ("vcs-ignored", t.vcs_ignored),
        ("vcs-conflict", t.vcs_conflict),
        ("gutter-added", t.gutter_added),
        ("gutter-modified", t.gutter_modified),
        ("gutter-deleted", t.gutter_deleted),
        // diff
        ("diff-modified", t.diff_modified),
        ("diff-inserted", t.diff_inserted),
        ("diff-deleted", t.diff_deleted),
        ("diff-modified-stripe", t.diff_modified_stripe),
        ("diff-inserted-stripe", t.diff_inserted_stripe),
        ("diff-deleted-stripe", t.diff_deleted_stripe),
        ("diff-conflict-stripe", t.diff_conflict_stripe),
    ]
}

/// One swatch: the colour chip (keyed `swatch-{css}`) with its CSS variable name below it.
fn swatch(css: &'static str, color: rune::Color, k: &Kit) -> El {
    col()
        .gap(4.0)
        .child(el().key(format!("swatch-{css}")).w(96.0).h(36.0).radius(4.0).fill(color))
        .child(text(css).color(k.c.text_muted))
}

/// A wrapping sheet of every core colour token, each filled with its parsed CSS colour.
fn swatches(t: &GitRuneTokens, k: &Kit) -> El {
    let mut sheet = row().key("swatches").w_full().gap(12.0).flex_wrap().items_start();
    for (css, color) in swatch_list(t) {
        sheet = sheet.child(swatch(css, color, k));
    }
    sheet
}

/// Three kit controls built from the themed kit, proving the palette reaches components.
fn controls_row(k: &Kit) -> El {
    row()
        .key("controls")
        .gap(12.0)
        .items_center()
        .child(Button::new("Commit").build(k).key("ctl-button"))
        .child(Checkbox::new(true).label("Stage all").build(k).key("ctl-checkbox"))
        .child(Switch::new(true).label("Auto-fetch").build(k).key("ctl-switch"))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.with_kit(&s.theme, |cx| {
        let k = cx.kit();
        let t = theme::tokens_of(&k);
        col()
            .key("t004-root")
            .w_full()
            .h_full()
            .padding(16.0)
            .gap(12.0)
            .fill(k.c.page)
            .child(text("GitRune tokens → KitTheme").color(k.c.text_base))
            .child(swatches(&t, &k))
            .child(controls_row(&k))
    })
}

fn main() {
    rune::run(AppSpec::new("GitRune", WINDOW, State::default, view));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::runtime::ElementInfo;
    use rune::{Env, Runtime};

    fn runtime() -> Runtime<State> {
        let mut rt = Runtime::new(State::default(), view, WINDOW, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    fn swatch_keys(rt: &Runtime<State>) -> Vec<String> {
        rt.elements()
            .into_iter()
            .filter_map(|e: ElementInfo| e.key)
            .filter(|k| k.starts_with("swatch-"))
            .collect()
    }

    #[test]
    fn css_parses_into_enough_colour_tokens() {
        let stats = theme::stats();
        println!("[T-004] tokens.css stats: {stats:?}");
        assert!(stats.declarations >= 330, "expected >= 330 declarations in first :root, got {stats:?}");
        assert!(stats.colors >= 210, "expected >= 210 resolved colour tokens, got {stats:?}");
    }

    #[test]
    fn core_tokens_are_opaque_and_present() {
        let t = theme::tokens();
        for (name, color) in swatch_list(&t) {
            assert!(color.a > 0.99, "core token --{name} must be opaque, got alpha {}", color.a);
        }
        assert!(t.bg_app.a > 0.99);
        assert!(t.bg_elev.a > 0.99);
        assert!(t.bg_popup.a > 0.99);
        assert!(t.bg_hover.a > 0.99);
        assert!(t.bg_selected.a > 0.99);
        assert!(t.border.a > 0.99);
        assert!(t.border_strong.a > 0.99);
        assert!(t.fg.a > 0.99);
        assert!(t.fg_strong.a > 0.99);
        assert!(t.fg_muted.a > 0.99);
        assert!(t.fg_faint.a > 0.99);
        assert!(t.fg_icon.a > 0.99);
        assert!(t.accent.a > 0.99);
        assert!(t.link.a > 0.99);
        assert!(t.danger.a > 0.99);
        assert!(t.warning.a > 0.99);
        assert!(t.success.a > 0.99);
        assert!(t.info.a > 0.99);
        assert!(t.vcs_modified.a > 0.99);
        assert!(t.vcs_added.a > 0.99);
        assert!(t.vcs_deleted.a > 0.99);
        assert!(t.vcs_untracked.a > 0.99);
        assert!(t.vcs_conflict.a > 0.99);
        assert!(t.diff_modified.a > 0.99);
        assert!(t.diff_inserted.a > 0.99);
        assert!(t.diff_deleted.a > 0.99);
        assert!(t.control_off.a > 0.99);
        assert!(t.bg_current_line.a > 0.99);
        assert_eq!(swatch_list(&t).len(), 50, "50 core swatches exposed");
    }

    #[test]
    fn build_maps_tokens_into_the_palette() {
        let t = theme::tokens();
        let k = theme::build(&rune_kit::KitEnv::new(true));

        assert_eq!(k.c.page, t.bg_app);
        assert_eq!(k.c.bg_base, t.bg_elev);
        assert_eq!(k.c.bg_deep, t.bg_app);
        assert_eq!(k.c.layer_01, t.bg_elev);
        assert_eq!(k.c.layer_02, t.bg_popup);
        assert_eq!(k.c.layer_03, t.bg_hover);
        assert_eq!(k.c.layer_04, t.bg_floating_toolbar);
        assert_eq!(k.c.bg_inverse, t.fg);
        assert_eq!(k.c.bg_contrast, t.fg_strong);
        assert_eq!(k.c.bg_accent, t.accent);

        assert_eq!(k.c.text_base, t.fg);
        assert_eq!(k.c.text_muted, t.fg_muted);
        assert_eq!(k.c.text_faint, t.fg_faint);
        assert_eq!(k.c.text_inverse, t.bg_app);
        assert_eq!(k.c.text_contrast, t.fg_strong);
        assert_eq!(k.c.text_accent, t.link);

        assert_eq!(k.c.icon_base, t.fg_icon);
        assert_eq!(k.c.icon_muted, t.fg_muted);
        assert_eq!(k.c.icon_faint, t.fg_faint);

        assert_eq!(k.c.border_muted, t.border);
        assert_eq!(k.c.border_base, t.border_popup);
        assert_eq!(k.c.border_strong, t.border_strong);
        assert_eq!(k.c.border_focus, t.accent);

        assert_eq!(k.c.hover, t.bg_hover);
        assert_eq!(k.c.pressed, t.bg_selected);
        assert_eq!(k.c.knob, t.control_off);
        assert_eq!(k.c.knob_on, t.accent);

        assert_eq!(k.c.danger.fg, t.danger);
        assert_eq!(k.c.warning.fg, t.warning);
        assert_eq!(k.c.success.fg, t.success);
        assert_eq!(k.c.info.fg, t.info);
        assert_eq!(k.c.danger.icon, t.danger);
        assert_eq!(k.c.danger.bg, t.danger.alpha(0.16));
        assert_eq!(k.c.danger.border, t.danger.alpha(0.6));

        // Derived translucent roles.
        assert_eq!(k.c.submit_highlight, t.accent.alpha(0.25));
        assert_eq!(k.c.submit_hover, t.accent.alpha(0.85));
        assert_eq!(k.c.contrast_hover, t.fg_strong.alpha(0.12));
        assert_eq!(k.c.contrast_pressed, t.fg_strong.alpha(0.2));
        assert_eq!(k.c.scrim, t.bg_backdrop.alpha(0.6));
        assert_eq!(k.c.depth_top, t.fg_strong.alpha(0.08));
        assert_eq!(k.c.depth_bottom, t.fg_strong.alpha(0.0));
        assert!(k.c.scrim.a < 0.99 && k.c.scrim.a > 0.0, "scrim is translucent: {}", k.c.scrim.a);

        // Legacy standard-appearance roles.
        assert_eq!(k.c.surface_base, t.bg_elev);
        assert_eq!(k.c.surface_weak, t.bg_app);
        assert_eq!(k.c.surface_raised, t.bg_popup);
        assert_eq!(k.c.surface_float, t.bg_floating_toolbar);
        assert_eq!(k.c.text_strong, t.fg_strong);
        assert_eq!(k.c.text_weak, t.fg_secondary);
        assert_eq!(k.c.std_border, t.border_strong);
        assert_eq!(k.c.std_icon, t.fg_icon);
        assert_eq!(k.c.std_text, t.fg);
    }

    #[test]
    fn tokens_ext_round_trips_through_the_kit() {
        let t = theme::tokens();
        let k = theme::build(&rune_kit::KitEnv::new(true));
        assert_eq!(theme::tokens_of(&k), t);
        assert_eq!(k.ext::<GitRuneTokens>().into_owned(), t);
        assert!(k.ext_override::<GitRuneTokens>().is_some(), "build attaches GitRuneTokens as an explicit override");
        // Without an override, derive() falls back to the same CSS tokens.
        assert!(Kit::neutral(true).ext_override::<GitRuneTokens>().is_none());
        assert_eq!(theme::tokens_of(&Kit::neutral(true)), t);
    }

    #[test]
    fn gitrune_theme_differs_from_neutral_and_is_dark() {
        let t = theme::tokens();
        let k = theme::build(&rune_kit::KitEnv::new(true));
        assert!(k.dark, "GitRune is always the Islands Dark palette");
        let neutral = Kit::neutral(true);
        assert_ne!(k.c.page, neutral.c.page, "page must come from tokens.css, not the neutral kit");
        assert_ne!(k.c.bg_accent, neutral.c.bg_accent, "accent must come from tokens.css");
        // env.dark is ignored: the light environment yields the same Islands Dark kit.
        let k_light_env = theme::build(&rune_kit::KitEnv::new(false));
        assert!(k_light_env.dark);
        assert_eq!(k_light_env.c.page, t.bg_app);
        assert_eq!(k_light_env.c.page, k.c.page);
    }

    #[test]
    fn gitrune_theme_caches_one_kit_per_env() {
        let t = theme::tokens();
        let th = theme::gitrune_theme();
        let env = rune_kit::KitEnv::new(true);
        let kk = th.kit(&env);
        let kk2 = th.kit(&env);
        assert_eq!(kk.c.page, t.bg_app);
        assert!(std::rc::Rc::ptr_eq(&kk, &kk2), "same theme + same env returns the cached Rc");
        assert_eq!(theme::tokens_of(&kk), t);
        // A fresh theme is a fresh identity.
        let th2 = theme::gitrune_theme();
        assert_ne!(th.id(), th2.id(), "each gitrune_theme() call allocates a new id");
    }

    #[test]
    fn view_renders_all_swatches_without_overflow() {
        let rt = runtime();
        let keys = swatch_keys(&rt);
        for expected in [
            "swatch-bg-app",
            "swatch-bg-elev",
            "swatch-bg-popup",
            "swatch-accent",
            "swatch-vcs-modified",
            "swatch-diff-inserted",
            "swatch-danger",
        ] {
            assert!(keys.iter().any(|k| k == expected), "missing {expected} in {keys:?}");
        }
        let dist: std::collections::BTreeSet<&String> = keys.iter().collect();
        assert!(dist.len() >= 24, "expected at least 24 distinct swatches, got {}", dist.len());
        assert_eq!(dist.len(), 50, "all 50 core swatches are rendered");

        let warnings = rt.overflow_warnings();
        println!(
            "[T-004] swatches={} declarations={} colors={} warnings={}",
            dist.len(),
            theme::stats().declarations,
            theme::stats().colors,
            warnings.len()
        );
        assert!(warnings.is_empty(), "overflow warnings: {warnings:?}");

        let elements = rt.elements();
        for ctl in ["controls", "ctl-button", "ctl-checkbox", "ctl-switch", "t004-root", "swatches"] {
            assert!(
                elements.iter().any(|e| e.key.as_deref() == Some(ctl)),
                "missing element keyed {ctl:?}"
            );
        }
    }
}
