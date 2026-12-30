//! GitRune's design tokens (`src/styles/tokens.css`, the single colour authority per AGENTS.md)
//! become a rune-kit [`KitTheme`]: parsed at run time from the embedded CSS, no colour literals
//! authored in Rust source (V4's verified approach, trimmed to the tokens W1 consumes).
//!
//! Parsing rules: only theme-agnostic blocks count — the first bare `:root {` (Islands Dark,
//! lines 17-395, which also carries the metrics `--fs-*`/`--radius-*`/`--h-*` and the PyCharm
//! "Islands contract" `--bg-island`/`--bg-tree-*`/`--project-gradient-*` declarations) and the
//! shared `:root, :root[data-theme=…], …` selector-list blocks (the nine `--project-color-N`
//! avatar slots). Blocks gated to light/contrast/plugin themes (`:root[data-theme="light"]`)
//! are skipped: the Welcome window ships Islands Dark chrome.

use std::sync::OnceLock;

use rune::Color;
use rune_kit::{Kit, KitEnv, KitTheme, Palette, StateColors};

/// The single colour authority, embedded at compile time.
const TOKENS_CSS: &str = include_str!("../../../src/styles/tokens.css");

/// Core GitRune colour tokens, parsed from the embedded CSS (cached; a missing token becomes
/// transparent so a rename fails visibly in tests).
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    /// `--bg-app` (#191a1c)
    pub bg_app: Color,
    /// `--bg-elev` (#212326) — sidebar / title bar chrome
    pub bg_elev: Color,
    /// `--bg-popup` (#26282c)
    pub bg_popup: Color,
    /// `--bg-island` (#191a1c) — welcome content pane
    pub bg_island: Color,
    /// `--bg-frame` (#26282c dark / #e9eaee light) — the project window frame (g02-37)
    pub bg_frame: Color,
    /// `--fg-emphasis` (#d1d3d9) — tool window header ink (g02-56)
    pub fg_emphasis: Color,
    /// `--fg` (#d1d3d9 dark / #000000 light) — the base text ink (tokens.css:30/450); the
    /// reference styles Log rows with plain `var(--fg)` (GitLog.module.css:250-296).
    pub fg: Color,
    /// `--caption-close-hover` (#c42b1c, every theme; g02-3)
    pub caption_close_hover: Color,
    /// `--caption-close-pressed` (#b3271a)
    pub caption_close_pressed: Color,
    /// `--bg-hover` (#2e2f30)
    pub bg_hover: Color,
    /// `--bg-selected` / `--bg-tree-selected` (#2a4371)
    pub bg_selected: Color,
    /// `--bg-tree-hover` (#ffffff10)
    pub bg_tree_hover: Color,
    /// `--bg-toolbar-hover` (#ffffff17)
    pub bg_toolbar_hover: Color,
    /// `--bg-input` (#191a1c)
    pub bg_input: Color,
    /// `--border` (#26282c)
    pub border: Color,
    /// `--border-popup` (tokens.css:45, #33353b dark): the balloon's border.
    pub border_popup: Color,
    /// `--border-strong` (#40434a)
    pub border_strong: Color,
    /// `--border-button` (#40434a)
    pub border_button: Color,
    /// `--fg-strong` (#dfe1e5)
    pub fg_strong: Color,
    /// `--fg-secondary` (#9fa2a8)
    pub fg_secondary: Color,
    /// `--fg-muted` (#8c8f95)
    pub fg_muted: Color,
    /// `--fg-faint` (#5f6269)
    pub fg_faint: Color,
    /// `--fg-icon` (#ced0d6)
    pub fg_icon: Color,
    /// `--accent` (#3871e1) — the one cool accent
    pub accent: Color,
    /// `--link` (#71a1fe)
    pub link: Color,
    /// `--danger` (#f57e84)
    pub danger: Color,
    /// `--fg-button-primary` (#ffffff) — badge ink
    pub fg_button_primary: Color,
    /// `--bg-search-match` (#ba9752)
    pub bg_search_match: Color,
    /// `--fg-search-match` (#191a1c)
    pub fg_search_match: Color,
    /// `--success` (#6db083)
    pub success: Color,
    /// `--warning` (#d59637)
    pub warning: Color,
    /// `--info` (#548af7)
    pub info: Color,
    /// `--fg-subtle` — folder glyphs / detail text / empty state (Tree.module.css,
    /// ProjectView.module.css .detail/.folderIcon/.empty).
    pub fg_subtle: Color,
    /// `--bg-tree-selected` (#2a4371 dark / #d0dffe light) — focused selection row.
    pub bg_tree_selected: Color,
    /// `--bg-tree-selected-inactive` (#33353b / #e9eaee).
    pub bg_tree_selected_inactive: Color,
    /// `--bg-tab-selected` (#233558 dark / #e3ebfe light, tokens.css:344/:678) — the ACTIVE
    /// editor tab pill (Tabs.module.css:46-48; state-audit F1 — was on the tree lane).
    pub bg_tab_selected: Color,
    /// `--border-tab-selected` (#2e4d89 / #a7c5ff, tokens.css:345/:679) — the active tab's
    /// inset 1px ring (Tabs.module.css:49; state-audit F1).
    pub border_tab_selected: Color,
    /// `--bg-toolbar-pressed` (#ffffff29 / #00000020, tokens.css:357/:688) — the translucent
    /// press overlay of toolbar/ghost controls (Button.module.css:69/:95, BarButton :18;
    /// state-audit F3 — kit `Palette::pressed`).
    pub bg_toolbar_pressed: Color,
    /// `--bg-stripe-selected` (#ffffff29 / #00000020, tokens.css:338/:675) — the OPEN tool
    /// window's stripe button background (ToolWindows.module.css:271-274; state-audit F2).
    pub bg_stripe_selected: Color,
    /// `--accent-soft` — the drop-target background (ProjectView.module.css .dropTarget).
    pub accent_soft: Color,
    /// `--bg-control` — the badge chip background (ProjectView.module.css .badge; no provider
    /// renders one in this build, vendored for parity).
    pub bg_control: Color,
    /// VCS label colours, the exact tokens.css pair per mode (tokens.css:79-84/498-503):
    /// `--vcs-modified` / `--vcs-added` / `--vcs-deleted` / `--vcs-untracked` / `--vcs-ignored`
    /// / `--vcs-conflict` (features/vcs/model.ts:27-35 maps the kinds onto these).
    pub vcs_modified: Color,
    pub vcs_added: Color,
    pub vcs_deleted: Color,
    pub vcs_untracked: Color,
    pub vcs_ignored: Color,
    pub vcs_conflict: Color,
    /// W6 (G10): the diff palette (tokens.css:85-96 dark block / 498+ light): line tints
    /// `--diff-modified` / `--diff-inserted` / `--diff-deleted` and the overview stripes.
    pub diff_modified: Color,
    pub diff_inserted: Color,
    pub diff_deleted: Color,
    pub diff_modified_stripe: Color,
    pub diff_inserted_stripe: Color,
    pub diff_deleted_stripe: Color,
    /// W7 (G9): `--bg-toolbar-selected` (#2e4d89 dark / #d0dffe light, tokens.css:358/689) —
    /// the active filter-chip fill (GitLog.module.css:101-105).
    pub bg_toolbar_selected: Color,
    /// Hotfix-3a: `--fg-stripe-label` (tokens.css:341 dark #9fa2a8 / :677 light #5f6269 /
    /// :937 dark-hc #ccced3) — the named stripe button's title text colour.
    pub fg_stripe_label: Color,
    /// W7 (G9): the graph-lane palette beyond the core bundle — the 8-token cycle of
    /// `graph.ts:577-586` (`--accent`, `--vcs-added`, `--vcs-modified`, `--syn-annotation`,
    /// `--syn-number`, `--syn-string`, `--syn-type`, `--danger`) needs the syntax colours, and
    /// `--bg-log-current-branch` (tokens.css:316) tints rows on the current branch.
    pub syn_annotation: Color,
    pub syn_number: Color,
    pub syn_string: Color,
    pub syn_type: Color,
    /// `--bg-log-current-branch: color-mix(in srgb, var(--accent) 8%, var(--bg-app))`.
    pub bg_log_current_branch: Color,
}

/// `#rgb` / `#rrggbb` / `#rrggbbaa` → Color.
fn parse_hex(v: &str) -> Option<Color> {
    let digits: Vec<u32> = v.chars().filter_map(|c| c.to_digit(16)).collect();
    let ch = |x: u32| x as f32 / 255.0;
    Some(match digits.as_slice() {
        [r, g, b] => Color { r: ch(r * 17), g: ch(g * 17), b: ch(b * 17), a: 1.0 },
        [r, g, b, a] => Color { r: ch(r * 17), g: ch(g * 17), b: ch(b * 17), a: ch(a * 17) },
        [r1, r0, g1, g0, b1, b0] => Color { r: ch(r1 * 16 + r0), g: ch(g1 * 16 + g0), b: ch(b1 * 16 + b0), a: 1.0 },
        [r1, r0, g1, g0, b1, b0, a1, a0] => {
            Color { r: ch(r1 * 16 + r0), g: ch(g1 * 16 + g0), b: ch(b1 * 16 + b0), a: ch(a1 * 16 + a0) }
        }
        _ => return None,
    })
}

/// The theme currently in effect for this process (`view.toggleTheme` flips it; the single window
/// makes a process global honest — the reference's `data-theme` attribute is equally global).
/// Tests that flip the mode must hold `THEME_LOCK` (the token tests read the same static).
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub static THEME_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Which palette the parsed tokens reflect.
pub fn is_dark() -> bool {
    DARK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Switches the palette (`appearance.theme` is persisted by the caller; `theme.rs` supports the
/// two base kinds Islands ships — light/dark; the colour-theme variants (solarized/one) keep the
/// base kind, NOTE in coverage).
pub fn set_mode(dark: bool) {
    DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a `:root` selector list contributes to one theme mode's cascade:
/// * dark: the bare `:root` blocks (Islands Dark base + the shared metric/avatar lists); blocks
///   gated to attributes alone (`[data-compact]`, `[data-theme="dark-hc"]`, `[data-color-theme]`
///   plugin palettes) are theme-private and never count;
/// * light: the same base plus the `:root[data-theme="light"]` block and lists containing it
///   (Islands Light, tokens.css:404-734 — it redefines every colour token; later wins).
fn block_counts(selectors: &[&str], dark: bool) -> bool {
    let bare = selectors.iter().any(|s| s.trim() == ":root");
    let light = selectors.iter().any(|s| s.contains("data-theme=\"light\""));
    let plugin = selectors.iter().any(|s| s.contains("data-color-theme"));
    if plugin {
        return false;
    }
    if dark { bare } else { bare || light }
}

/// Collect `--name: raw` declarations for one theme mode. Later wins, as the CSS cascade does.
fn declarations(dark: bool) -> Vec<(String, String)> {
    let src = strip_comments(TOKENS_CSS);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = src[pos..].find(":root") {
        let start = pos + rel;
        let Some(open) = src[start..].find('{') else { break };
        let open = start + open;
        let selector = src[start..open].replace('\n', " ");
        let selectors: Vec<&str> = selector.split(',').collect();
        let Some(close) = src[open..].find('}') else { break };
        if block_counts(&selectors, dark) {
            for stmt in src[open + 1..open + close].split(';') {
                if let Some((name, value)) = stmt.split_once(':') {
                    let name = name.trim().strip_prefix("--").unwrap_or("").to_string();
                    if !name.is_empty() {
                        out.push((name, value.trim().to_string()));
                    }
                }
            }
        }
        pos = open + close;
    }
    out
}

/// Removes `/* … */` block comments.
fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Every colour token for one mode: `#hex` values, plus `var(--other)` resolved to a fixed point.
/// The LAST declaration of a name wins (the CSS cascade across blocks).
fn build_colors(dark: bool) -> Vec<(String, Color)> {
    let decls = declarations(dark);
    let mut colors: Vec<(String, Color)> = Vec::new();
    for (name, value) in &decls {
        if value.starts_with('#')
            && let Some(c) = parse_hex(value)
        {
            push(&mut colors, name.clone(), c);
        }
    }
    let mut rounds = 0;
    let mut changed = true;
    while changed && rounds <= decls.len() {
        changed = false;
        rounds += 1;
        for (name, value) in &decls {
            if let Some(target) = value.strip_prefix("var(--").and_then(|v| v.strip_suffix(')')) {
                let target = target.trim();
                if get(&colors, name).is_none()
                    && let Some(c) = get(&colors, target)
                {
                    push(&mut colors, name.clone(), c);
                    changed = true;
                }
            }
        }
    }
    colors
}

fn colors(dark: bool) -> &'static Vec<(String, Color)> {
    static DARK_COLORS: OnceLock<Vec<(String, Color)>> = OnceLock::new();
    static LIGHT_COLORS: OnceLock<Vec<(String, Color)>> = OnceLock::new();
    if dark { DARK_COLORS.get_or_init(|| build_colors(true)) } else { LIGHT_COLORS.get_or_init(|| build_colors(false)) }
}

fn push(v: &mut Vec<(String, Color)>, name: String, c: Color) {
    match v.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = c,
        None => v.push((name, c)),
    }
}

fn get(v: &[(String, Color)], name: &str) -> Option<Color> {
    v.iter().find(|(n, _)| n == name).map(|(_, c)| *c)
}

fn lookup(name: &str) -> Color {
    get(colors(is_dark()), name).unwrap_or(Color::TRANSPARENT)
}

/// The cached token bundle for the current mode (both modes cache separately so a theme toggle
/// repaints from the right palette).
pub fn tokens() -> Tokens {
    static DARK_TOKENS: OnceLock<Tokens> = OnceLock::new();
    static LIGHT_TOKENS: OnceLock<Tokens> = OnceLock::new();
    let slot = if is_dark() { &DARK_TOKENS } else { &LIGHT_TOKENS };
    *slot.get_or_init(|| Tokens {
        bg_app: lookup("bg-app"),
        bg_elev: lookup("bg-elev"),
        bg_popup: lookup("bg-popup"),
        bg_island: lookup("bg-island"),
        bg_frame: lookup("bg-frame"),
        fg_emphasis: lookup("fg-emphasis"),
        fg: lookup("fg"),
        caption_close_hover: lookup("caption-close-hover"),
        caption_close_pressed: lookup("caption-close-pressed"),
        bg_hover: lookup("bg-hover"),
        bg_selected: lookup("bg-selected"),
        bg_tree_hover: lookup("bg-tree-hover"),
        bg_toolbar_hover: lookup("bg-toolbar-hover"),
        bg_input: lookup("bg-input"),
        border: lookup("border"),
        border_popup: lookup("border-popup"),
        border_strong: lookup("border-strong"),
        border_button: lookup("border-button"),
        fg_strong: lookup("fg-strong"),
        fg_secondary: lookup("fg-secondary"),
        fg_muted: lookup("fg-muted"),
        fg_faint: lookup("fg-faint"),
        fg_icon: lookup("fg-icon"),
        accent: lookup("accent"),
        link: lookup("link"),
        danger: lookup("danger"),
        fg_button_primary: lookup("fg-button-primary"),
        bg_search_match: lookup("bg-search-match"),
        fg_search_match: lookup("fg-search-match"),
        success: lookup("success"),
        warning: lookup("warning"),
        info: lookup("info"),
        fg_subtle: lookup("fg-subtle"),
        bg_tree_selected: lookup("bg-tree-selected"),
        bg_tree_selected_inactive: lookup("bg-tree-selected-inactive"),
        bg_tab_selected: lookup("bg-tab-selected"),
        border_tab_selected: lookup("border-tab-selected"),
        bg_toolbar_pressed: lookup("bg-toolbar-pressed"),
        bg_stripe_selected: lookup("bg-stripe-selected"),
        // `--accent-soft: color-mix(in srgb, var(--accent) 16%, transparent)` (tokens.css:315) —
        // over an opaque surface the mix equals the accent at 16% alpha.
        accent_soft: lookup("accent").alpha(0.16),
        bg_control: lookup("bg-control"),
        vcs_modified: lookup("vcs-modified"),
        vcs_added: lookup("vcs-added"),
        vcs_deleted: lookup("vcs-deleted"),
        vcs_untracked: lookup("vcs-untracked"),
        vcs_ignored: lookup("vcs-ignored"),
        vcs_conflict: lookup("vcs-conflict"),
        // cm.ts:344-399 paints the changed LINE with these bases; the word tint is the stripe
        // colour (the reference dims whole lines to `--diff-*` and marks inner fragments
        // brighter; the shell maps lines onto `--diff-*-stripe`-mixed approximations — the
        // exact cm.ts alpha math is NOTE in coverage).
        diff_modified: lookup("diff-modified"),
        diff_inserted: lookup("diff-inserted"),
        diff_deleted: lookup("diff-deleted"),
        diff_modified_stripe: lookup("diff-modified-stripe"),
        diff_inserted_stripe: lookup("diff-inserted-stripe"),
        diff_deleted_stripe: lookup("diff-deleted-stripe"),
        bg_toolbar_selected: lookup("bg-toolbar-selected"),
        fg_stripe_label: lookup("fg-stripe-label"),
        syn_annotation: lookup("syn-annotation"),
        syn_number: lookup("syn-number"),
        syn_string: lookup("syn-string"),
        syn_type: lookup("syn-type"),
        // tokens.css:316 — color-mix(in srgb, accent 8%, bg-app): over the opaque surface the
        // mix equals bg-app blended 8% toward the accent (same math as accent_soft's NOTE above).
        bg_log_current_branch: lookup("bg-app").mix(lookup("accent"), 0.08),
    })
}

/// A token as `#rrggbb` (for the settings' accent string comparison).
pub fn hex_of(name: &str) -> String {
    let c = lookup(name);
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    format!("#{:02x}{:02x}{:02x}", q(c.r), q(c.g), q(c.b))
}

/// A project-avatar colour slot: `--project-color-{n}` / `-end` (tokens.css 406-423), 1-based.
pub fn project_slot(n: usize) -> (Color, Color) {
    let n = n.clamp(1, 9);
    (lookup(&format!("project-color-{n}")), lookup(&format!("project-color-{n}-end")))
}

/// CSS length of a `--name: Npx` declaration (metrics authority lives in the same file).
fn css_px(name: &str, fallback: f32) -> f32 {
    let want = name.replace('_', "-");
    for (n, value) in declarations(true) {
        if n != want {
            continue;
        }
        if let Some(v) = value.strip_suffix("px")
            && let Ok(x) = v.trim().parse::<f32>()
        {
            return x;
        }
    }
    fallback
}

/// `--fs-ui` (13).
pub fn fs_ui() -> f32 {
    css_px("fs-ui", 13.0)
}
/// `--fs-tiny` (11).
pub fn fs_tiny() -> f32 {
    css_px("fs-tiny", 11.0)
}
/// `--h-titlebar` (40).
pub fn h_titlebar() -> f32 {
    css_px("h-titlebar", 40.0)
}
/// `--titlebar-tool-button` (30) — the gear button box (g02-18).
pub fn titlebar_tool_button() -> f32 {
    css_px("titlebar-tool-button", 30.0)
}
/// `--radius-popup` (8) — the title-bar widget radius (g02-14).
pub fn radius_popup() -> f32 {
    css_px("radius-popup", 8.0)
}
/// `--radius-dialog` (10) — the titled centered dialog card (Dialog.module.css:29-31 `.window`
/// is the `--radius-dialog` variant; the shell's in-app cards ARE those windows minus the
/// frame chrome — hotfix-14 #10; menus/popups keep `radius_popup` 8, tokens.css:268/:270).
pub fn radius_dialog() -> f32 {
    css_px("radius-dialog", 10.0)
}
/// `--radius-popup-large` (10) — the toast/balloon card (Feedback.module.css:127; tokens.css:269),
/// distinct token from `--radius-dialog` though equal today — hotfix-14 #10/#12 lane.
pub fn radius_popup_large() -> f32 {
    css_px("radius-popup-large", 10.0)
}
/// `--h-tab` (28) — the tab strip band; the compact variant hard-codes the same 28
/// (Tabs.module.css:15, tokens.css:261) — hotfix-14 #9.
pub fn h_tab() -> f32 {
    css_px("h-tab", 28.0)
}
/// `--fs-small` (12) — the compact tab label (tokens.css:247; the tool-window tab strip renders
/// its labels at small/12 while the h-tab band shrinks to 28, hotfix-14 #9 ruling).
pub fn fs_small() -> f32 {
    css_px("fs-small", 12.0)
}
/// `--h-field` (28).
pub fn h_field() -> f32 {
    css_px("h-field", 28.0)
}

fn state_colors(token: Color) -> StateColors {
    StateColors { bg: token.alpha(0.16), fg: token, border: token.alpha(0.6), icon: token }
}

/// GitRune's [`KitTheme`] for the current mode: Islands Dark (the welcome/boot default) or
/// Islands Light after `view.toggleTheme` (V5 W2 makes the toggle real; W1 shipped dark only).
pub fn gitrune_theme() -> KitTheme {
    fn build(_env: &KitEnv) -> Kit {
        let dark = is_dark();
        let t = tokens();
        let base = if dark { Kit::neutral(true) } else { Kit::neutral(false) };
        let c = base.c;
        let mut kit = Kit {
            dark,
            c: Palette {
                page: t.bg_app,
                bg_base: t.bg_elev,
                bg_deep: t.bg_app,
                layer_01: t.bg_elev,
                layer_02: t.bg_popup,
                layer_03: t.bg_hover,
                layer_04: t.bg_popup,
                bg_inverse: t.fg_strong,
                bg_contrast: t.fg_strong,
                bg_button_neutral: t.bg_popup,
                // Hotfix-16 #9 (STATE row #9): the kit's Submit variant rest fill is
                // `bg_icon_button_contrast` (rune-kit-core controls/actions/skin.rs:96 — re-grep
                // verified: its ONLY paint consumer at fe9b5cf). Spec REST is --bg-button-primary
                // = accent (tokens.css:360), not bg_popup: the old feed made the rest pad a grey
                // plate washed by the sheen (measured #c1d9f8 pre-fix). submit_highlight feeds
                // the sheen top-stop `k.on(submit_highlight, fill)`; the CSS has NO gradient, so
                // TRANSPARENT kills the wash. submit_hover feeds the hover overlay — spec
                // --bg-button-primary-hover = --accent-hover = color-mix(accent 86%, fg-strong)
                // (tokens.css:317/:361); mix(a, b, 0.14) IS that 86/14 ramp (was an alpha-0.85
                // approximation, STATE.md:101 — now exact token math). parse_hex untouched (S-1).
                bg_icon_button_contrast: t.accent,
                bg_accent: t.accent,
                submit_highlight: Color::TRANSPARENT,
                submit_hover: t.accent.mix(t.fg_strong, 0.14),
                submit_fg: t.fg_button_primary,
                submit_icon: t.fg_button_primary,
                text_base: t.fg_strong,
                text_muted: t.fg_muted,
                text_faint: t.fg_faint,
                text_inverse: t.bg_app,
                text_contrast: t.fg_button_primary,
                text_accent: t.link,
                icon_base: t.fg_icon,
                icon_muted: t.fg_muted,
                icon_faint: t.fg_faint,
                icon_inverse: t.bg_app,
                icon_contrast: t.fg_strong,
                icon_accent: t.accent,
                border_muted: t.border,
                border_base: t.border,
                border_strong: t.border_strong,
                border_focus: t.accent,
                hover: t.bg_tree_hover,
                pressed: t.bg_selected,
                contrast_hover: t.fg_strong.alpha(0.12),
                contrast_pressed: t.fg_strong.alpha(0.2),
                scrim: t.bg_popup.alpha(0.6),
                depth_top: t.fg_strong.alpha(0.08),
                depth_bottom: t.fg_strong.alpha(0.0),
                white: c.white,
                black: c.black,
                knob: t.fg_faint,
                knob_on: t.accent,
                success: state_colors(t.success),
                warning: state_colors(t.warning),
                danger: state_colors(t.danger),
                info: state_colors(t.info),
                surface_base: t.bg_popup,
                surface_weak: t.bg_app,
                surface_hover: t.bg_hover,
                surface_raised: t.bg_popup,
                surface_raised_base: t.bg_popup,
                surface_raised_hover: t.bg_hover,
                surface_float: t.bg_popup,
                surface_disabled: t.bg_app,
                border_weak: t.border,
                border_hover: t.border_strong,
                border_active: t.accent,
                border_disabled: t.border,
                text_strong: t.fg_strong,
                text_weak: t.fg_secondary,
                text_invert_strong: t.bg_app,
                icon_weaker: t.fg_faint,
                std_border: t.border_strong,
                std_icon: t.fg_icon,
                std_icon_invert: t.bg_app,
                std_icon_strong: t.fg_strong,
                std_text: t.fg_strong,
            },
            invalid_text: true,
            ..base
        };
        // Type scale from tokens.css: --fs-ui 13/20, --fs-tiny 11 (welcome chrome is 13px copy).
        kit.ty.ui = rune::TextStyle { size: fs_ui(), line_height: 20.0, ..kit.ty.ui };
        kit.ty.ui_medium = rune::TextStyle { weight: 600.0, ..kit.ty.ui };
        kit.ty.ui_compact = rune::TextStyle { size: fs_ui(), ..kit.ty.ui_compact };
        kit.ty.small = rune::TextStyle { size: fs_tiny(), ..kit.ty.small };
        kit.ty.small_medium = rune::TextStyle { weight: 600.0, ..kit.ty.small };
        kit
    }
    KitTheme::new(build)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn islands_dark_tokens_are_parsed_exactly() {
        // The mode is process-global (view.toggleTheme); hold the lock and pin dark.
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        let t = tokens();
        // Exact Islands Dark values (src/styles/tokens.css:30-62, 333, 350-356, 362, 364, 377-379).
        let eq = |c: Color, r: u32, g: u32, b: u32, a: f32| {
            let q = |x: f32| (x * 255.0).round() as u32;
            assert_eq!((q(c.r), q(c.g), q(c.b), c.a), (r, g, b, a), "colour mismatch");
        };
        eq(t.bg_app, 0x19, 0x1a, 0x1c, 1.0);
        eq(t.bg_elev, 0x21, 0x23, 0x26, 1.0);
        eq(t.accent, 0x38, 0x71, 0xe1, 1.0);
        eq(t.fg_strong, 0xdf, 0xe1, 0xe5, 1.0);
        eq(t.fg_muted, 0x8c, 0x8f, 0x95, 1.0);
        eq(t.bg_selected, 0x2a, 0x43, 0x71, 1.0);
        eq(t.bg_search_match, 0xba, 0x97, 0x52, 1.0);
        eq(t.border_button, 0x40, 0x43, 0x4a, 1.0);
        // --bg-tree-hover: #ffffff10 → white at 16/255 alpha.
        eq(t.bg_tree_hover, 0xff, 0xff, 0xff, 16.0 / 255.0);
    }

    #[test]
    fn light_theme_tokens_must_not_leak() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        // `:root[data-theme="light"]` redefines --bg-elev to #f7f8f9; the dark cascade must keep
        // Islands Dark.
        assert_eq!(hex_of("bg-elev"), "#212326");
    }

    #[test]
    fn light_mode_switches_the_frame_and_surfaces() {
        // W2's real theme toggle: the light cascade (tokens.css:404-734) replaces the colours.
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(false);
        assert_eq!(hex_of("bg-elev"), "#f7f8f9");
        assert_eq!(hex_of("bg-frame"), "#e9eaee");
        assert_eq!(hex_of("bg-island"), "#ffffff");
        assert_eq!(hex_of("bg-app"), "#ffffff");
        // Shared blocks stay identical (the caption red is theme-independent, g02-3).
        assert_eq!(hex_of("caption-close-hover"), "#c42b1c");
        set_mode(true);
        assert_eq!(hex_of("bg-frame"), "#26282c");
    }

    #[test]
    fn project_slots_match_the_nine_avatar_colours() {
        let (a, b) = project_slot(1);
        assert_eq!(hex_of("project-color-1"), "#e08855");
        assert_eq!(hex_of("project-color-9-end"), "#3d968b");
        assert_eq!(a, project_slot(0).0);
        assert_ne!(b, Color::TRANSPARENT);
    }

    #[test]
    fn metrics_follow_tokens_css() {
        assert_eq!(fs_ui(), 13.0);
        assert_eq!(fs_tiny(), 11.0);
        assert_eq!(h_titlebar(), 40.0);
        assert_eq!(h_field(), 28.0);
    }
}
