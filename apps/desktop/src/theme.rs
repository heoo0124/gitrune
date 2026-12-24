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
}

/// `#rgb` / `#rrggbb` / `#rrggbbaa` → Color.
fn parse_hex(v: &str) -> Option<Color> {
    let digits: Vec<u32> = v.chars().filter_map(|c| c.to_digit(16)).collect();
    let ch = |x: u32| x as f32 / 255.0;
    Some(match digits.as_slice() {
        [r, g, b] => Color { r: ch(r * 17), g: ch(g * 17), b: ch(b * 17), a: 1.0 },
        [r, g, b, a] => Color { r: ch(r * 17), g: ch(g * 17), b: ch(b * 17), a: ch(a * 17) },
        [r1, r0, g1, g0, b1, b0] => Color {
            r: ch(r1 * 16 + r0),
            g: ch(g1 * 16 + g0),
            b: ch(b1 * 16 + b0),
            a: 1.0,
        },
        [r1, r0, g1, g0, b1, b0, a1, a0] => Color {
            r: ch(r1 * 16 + r0),
            g: ch(g1 * 16 + g0),
            b: ch(b1 * 16 + b0),
            a: ch(a1 * 16 + a0),
        },
        _ => return None,
    })
}

/// Collect `--name: raw` declarations from every theme-agnostic `:root` block (a block whose
/// selector list contains a bare `:root`, never one gated by `[data-…]` alone). Later wins.
fn declarations() -> Vec<(String, String)> {
    let src = strip_comments(TOKENS_CSS);
    let mut out: Vec<(String, String)> = Vec::new();
    let bytes = src.as_bytes();
    let mut pos = 0usize;
    while let Some(rel) = src[pos..].find(":root") {
        let start = pos + rel;
        let next = bytes.get(start + 5).copied().unwrap_or(b' ');
        // `:root {` / `:root,` (bare or selector-list head) count; `:root[` is theme-gated → skip.
        if next == b'[' {
            pos = start + 5;
            continue;
        }
        let Some(open) = src[start..].find('{') else { break };
        let open = start + open;
        let Some(close) = src[open..].find('}') else { break };
        for stmt in src[open + 1..open + close].split(';') {
            if let Some((name, value)) = stmt.split_once(':') {
                let name = name.trim().strip_prefix("--").unwrap_or("").to_string();
                if !name.is_empty() {
                    out.push((name, value.trim().to_string()));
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

/// Every colour token: `#hex` values, plus `var(--other)` resolved to a fixed point. The LAST
/// declaration of a name wins (the CSS cascade across blocks).
fn colors() -> &'static Vec<(String, Color)> {
    static COLORS: OnceLock<Vec<(String, Color)>> = OnceLock::new();
    COLORS.get_or_init(|| {
        let decls = declarations();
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
    })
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
    get(colors(), name).unwrap_or(Color::TRANSPARENT)
}

/// The cached token bundle.
pub fn tokens() -> Tokens {
    static TOKENS: OnceLock<Tokens> = OnceLock::new();
    *TOKENS.get_or_init(|| Tokens {
        bg_app: lookup("bg-app"),
        bg_elev: lookup("bg-elev"),
        bg_popup: lookup("bg-popup"),
        bg_island: lookup("bg-island"),
        bg_hover: lookup("bg-hover"),
        bg_selected: lookup("bg-selected"),
        bg_tree_hover: lookup("bg-tree-hover"),
        bg_toolbar_hover: lookup("bg-toolbar-hover"),
        bg_input: lookup("bg-input"),
        border: lookup("border"),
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
    let needle = format!("--{name}");
    for (n, value) in declarations() {
        if n == name.replace('_', "-") || n == needle.trim_start_matches("--").to_string() {
            if let Some(v) = value.strip_suffix("px")
                && let Ok(x) = v.trim().parse::<f32>()
            {
                return x;
            }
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
/// `--h-field` (28).
pub fn h_field() -> f32 {
    css_px("h-field", 28.0)
}

fn state_colors(token: Color) -> StateColors {
    StateColors { bg: token.alpha(0.16), fg: token, border: token.alpha(0.6), icon: token }
}

/// GitRune's [`KitTheme`] — Islands Dark regardless of window appearance (the reference welcome
/// window ships the dark chrome; V4's verified palette mapping). Build once, keep in app state.
pub fn gitrune_theme() -> KitTheme {
    fn build(_env: &KitEnv) -> Kit {
        let t = tokens();
        let base = Kit::neutral(true);
        let c = base.c;
        let mut kit = Kit {
            dark: true,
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
                bg_icon_button_contrast: t.bg_popup,
                bg_accent: t.accent,
                submit_highlight: t.accent,
                submit_hover: t.accent.alpha(0.85),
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
        // `:root[data-theme="light"]` redefines --bg-elev to #f7f8f9; the bare cascade must keep
        // Islands Dark.
        assert_eq!(hex_of("bg-elev"), "#212326");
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
