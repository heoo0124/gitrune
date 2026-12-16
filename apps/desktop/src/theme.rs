//! T-004: GitRune's design tokens (`src/styles/tokens.css`) become a rune-kit [`KitTheme`].
//!
//! `src/styles/tokens.css` is the single colour authority. At compile time the file is embedded
//! with `include_str!`; at run time (once, cached in a `OnceLock`) this module reads **only** the
//! first bare `:root { … }` block (Islands Dark), strips `/* … */` comments, splits `--name: value`
//! declarations on `;`, and turns colour values into [`rune::Color`]s:
//!
//! * a value starting with `#` is parsed with [`rune::hex`] (3-, 6- and 8-digit forms);
//! * a value that is exactly `var(--other)` resolves to the colour of `--other` (fixed point over
//!   the same block; a missing target or a non-colour target resolves to nothing);
//! * every other value (px lengths, font stacks, `color-mix(…)`, multi-token shorthands, shadows,
//!   timings) is not a colour and is skipped.
//!
//! No Rust source file in this crate contains a colour literal: every colour comes from the
//! embedded CSS, and translucency is derived with [`Color::alpha`].
//!
//! # Mapping: `Palette` field ← `tokens.css` variable
//!
//! | `Palette` field | `tokens.css` variable | note |
//! |---|---|---|
//! | `page` | `--bg-app` | |
//! | `bg_base` | `--bg-elev` | |
//! | `bg_deep` | `--bg-app` | |
//! | `layer_01` | `--bg-elev` | |
//! | `layer_02` | `--bg-popup` | |
//! | `layer_03` | `--bg-hover` | |
//! | `layer_04` | `--bg-floating-toolbar` | |
//! | `bg_inverse` | `--fg` | |
//! | `bg_contrast` | `--fg-strong` | |
//! | `bg_button_neutral` | `--bg-elev` | |
//! | `bg_icon_button_contrast` | `--bg-popup` | |
//! | `bg_accent` | `--accent` | |
//! | `submit_highlight` | `--accent` | derived: `alpha(0.25)` |
//! | `submit_hover` | `--accent` | derived: `alpha(0.85)` |
//! | `submit_fg` | `--bg-app` | |
//! | `submit_icon` | `--bg-app` | |
//! | `text_base` | `--fg` | |
//! | `text_muted` | `--fg-muted` | |
//! | `text_faint` | `--fg-faint` | |
//! | `text_inverse` | `--bg-app` | |
//! | `text_contrast` | `--fg-strong` | |
//! | `text_accent` | `--link` | |
//! | `icon_base` | `--fg-icon` | |
//! | `icon_muted` | `--fg-muted` | |
//! | `icon_faint` | `--fg-faint` | |
//! | `icon_inverse` | `--bg-app` | |
//! | `icon_contrast` | `--fg-strong` | |
//! | `icon_accent` | `--accent` | |
//! | `border_muted` | `--border` | |
//! | `border_base` | `--border-popup` | |
//! | `border_strong` | `--border-strong` | |
//! | `border_focus` | `--accent` | |
//! | `hover` | `--bg-hover` | |
//! | `pressed` | `--bg-selected` | |
//! | `contrast_hover` | `--fg-strong` | derived: `alpha(0.12)` |
//! | `contrast_pressed` | `--fg-strong` | derived: `alpha(0.2)` |
//! | `scrim` | `--bg-backdrop` | derived: `alpha(0.6)` |
//! | `depth_top` | `--fg-strong` | derived: `alpha(0.08)` |
//! | `depth_bottom` | `--fg-strong` | derived: `alpha(0.0)` |
//! | `white` | — | `Kit::neutral(true)` pure white kept |
//! | `black` | — | `Kit::neutral(true)` pure black kept |
//! | `knob` | `--control-off` | |
//! | `knob_on` | `--accent` | |
//! | `success` | `--success` | `StateColors`: `fg`/`icon` = token, `bg` = `alpha(0.16)`, `border` = `alpha(0.6)` |
//! | `warning` | `--warning` | `StateColors`: `fg`/`icon` = token, `bg` = `alpha(0.16)`, `border` = `alpha(0.6)` |
//! | `danger` | `--danger` | `StateColors`: `fg`/`icon` = token, `bg` = `alpha(0.16)`, `border` = `alpha(0.6)` |
//! | `info` | `--info` | `StateColors`: `fg`/`icon` = token, `bg` = `alpha(0.16)`, `border` = `alpha(0.6)` |
//! | `surface_base` | `--bg-elev` | legacy standard appearance |
//! | `surface_weak` | `--bg-app` | legacy |
//! | `surface_hover` | `--bg-hover` | legacy |
//! | `surface_raised` | `--bg-popup` | legacy |
//! | `surface_raised_base` | `--bg-popup` | legacy |
//! | `surface_raised_hover` | `--bg-hover` | legacy |
//! | `surface_float` | `--bg-floating-toolbar` | legacy |
//! | `surface_disabled` | `--bg-app` | legacy |
//! | `border_weak` | `--border` | legacy |
//! | `border_hover` | `--border-strong` | legacy |
//! | `border_active` | `--accent` | legacy |
//! | `border_disabled` | `--border` | legacy |
//! | `text_strong` | `--fg-strong` | legacy |
//! | `text_weak` | `--fg-secondary` | legacy |
//! | `text_invert_strong` | `--bg-app` | legacy |
//! | `icon_weaker` | `--fg-faint` | legacy |
//! | `std_border` | `--border-strong` | legacy |
//! | `std_icon` | `--fg-icon` | legacy |
//! | `std_icon_invert` | `--bg-app` | legacy |
//! | `std_icon_strong` | `--fg-strong` | legacy |
//! | `std_text` | `--fg` | legacy |
//!
//! Non-colour fields (`elevation`, `glyph`, `ty`, `radius`, `motion`, `metrics`, `roles`) are
//! inherited from `Kit::neutral(true)` via `..base`. `invalid_text` is set to `true` (GitRune is a
//! dark Islands theme). `extensions` ends up holding only the attached [`GitRuneTokens`] override.

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::{Color, hex};
use rune_kit::{Kit, KitEnv, KitExt, KitTheme, Palette, StateColors};

/// The single colour authority, embedded at compile time.
const TOKENS_CSS: &str = include_str!("../../../src/styles/tokens.css");

/// Every colour token of the first `:root` block of `src/styles/tokens.css` (Islands Dark), in
/// snake_case of the CSS custom-property name (`--bg-app` → `bg_app`).
///
/// Values are parsed from the embedded CSS at run time and cached; nothing here is authored in
/// Rust. A token missing from the block falls back to [`Color::TRANSPARENT`] so a missing or
/// renamed CSS variable shows up as a transparent colour in tests and swatches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GitRuneTokens {
    // surfaces
    /// `--bg-app`
    pub bg_app: Color,
    /// `--bg-elev`
    pub bg_elev: Color,
    /// `--bg-popup`
    pub bg_popup: Color,
    /// `--bg-floating-toolbar`
    pub bg_floating_toolbar: Color,
    /// `--bg-hover`
    pub bg_hover: Color,
    /// `--bg-selected`
    pub bg_selected: Color,
    /// `--bg-selected-strong`
    pub bg_selected_strong: Color,
    /// `--bg-current-line`
    pub bg_current_line: Color,
    /// `--bg-debug-line`
    pub bg_debug_line: Color,
    /// `--bg-breakpoint-line`
    pub bg_breakpoint_line: Color,
    /// `--bg-backdrop`
    pub bg_backdrop: Color,
    /// `--bg-input`
    pub bg_input: Color,
    // lines
    /// `--border`
    pub border: Color,
    /// `--border-popup`
    pub border_popup: Color,
    /// `--border-strong`
    pub border_strong: Color,
    /// `--border-window`
    pub border_window: Color,
    /// `--control-off`
    pub control_off: Color,
    // text
    /// `--fg-strong`
    pub fg_strong: Color,
    /// `--fg-emphasis`
    pub fg_emphasis: Color,
    /// `--fg`
    pub fg: Color,
    /// `--fg-secondary`
    pub fg_secondary: Color,
    /// `--fg-muted`
    pub fg_muted: Color,
    /// `--fg-subtle`
    pub fg_subtle: Color,
    /// `--fg-faint`
    pub fg_faint: Color,
    /// `--fg-gutter`
    pub fg_gutter: Color,
    /// `--fg-icon`
    pub fg_icon: Color,
    // accent
    /// `--accent`
    pub accent: Color,
    /// `--link`
    pub link: Color,
    /// `--link-hover`
    pub link_hover: Color,
    /// `--chart-series`
    pub chart_series: Color,
    // status
    /// `--danger`
    pub danger: Color,
    /// `--warning`
    pub warning: Color,
    /// `--success`
    pub success: Color,
    /// `--info`
    pub info: Color,
    // version control
    /// `--vcs-modified`
    pub vcs_modified: Color,
    /// `--vcs-added`
    pub vcs_added: Color,
    /// `--vcs-deleted`
    pub vcs_deleted: Color,
    /// `--vcs-untracked`
    pub vcs_untracked: Color,
    /// `--vcs-ignored`
    pub vcs_ignored: Color,
    /// `--vcs-conflict`
    pub vcs_conflict: Color,
    /// `--gutter-added`
    pub gutter_added: Color,
    /// `--gutter-modified`
    pub gutter_modified: Color,
    /// `--gutter-deleted`
    pub gutter_deleted: Color,
    // diff
    /// `--diff-modified`
    pub diff_modified: Color,
    /// `--diff-inserted`
    pub diff_inserted: Color,
    /// `--diff-deleted`
    pub diff_deleted: Color,
    /// `--diff-modified-stripe`
    pub diff_modified_stripe: Color,
    /// `--diff-inserted-stripe`
    pub diff_inserted_stripe: Color,
    /// `--diff-deleted-stripe`
    pub diff_deleted_stripe: Color,
    /// `--diff-conflict-stripe`
    pub diff_conflict_stripe: Color,
}

impl GitRuneTokens {
    /// Reads the 50 struct fields out of a parsed `--name → Color` map.
    fn from_colors(colors: &HashMap<String, Color>) -> Self {
        let pick = |css: &str| colors.get(css).copied().unwrap_or(Color::TRANSPARENT);
        Self {
            bg_app: pick("bg-app"),
            bg_elev: pick("bg-elev"),
            bg_popup: pick("bg-popup"),
            bg_floating_toolbar: pick("bg-floating-toolbar"),
            bg_hover: pick("bg-hover"),
            bg_selected: pick("bg-selected"),
            bg_selected_strong: pick("bg-selected-strong"),
            bg_current_line: pick("bg-current-line"),
            bg_debug_line: pick("bg-debug-line"),
            bg_breakpoint_line: pick("bg-breakpoint-line"),
            bg_backdrop: pick("bg-backdrop"),
            bg_input: pick("bg-input"),

            border: pick("border"),
            border_popup: pick("border-popup"),
            border_strong: pick("border-strong"),
            border_window: pick("border-window"),
            control_off: pick("control-off"),

            fg_strong: pick("fg-strong"),
            fg_emphasis: pick("fg-emphasis"),
            fg: pick("fg"),
            fg_secondary: pick("fg-secondary"),
            fg_muted: pick("fg-muted"),
            fg_subtle: pick("fg-subtle"),
            fg_faint: pick("fg-faint"),
            fg_gutter: pick("fg-gutter"),
            fg_icon: pick("fg-icon"),

            accent: pick("accent"),
            link: pick("link"),
            link_hover: pick("link-hover"),
            chart_series: pick("chart-series"),

            danger: pick("danger"),
            warning: pick("warning"),
            success: pick("success"),
            info: pick("info"),

            vcs_modified: pick("vcs-modified"),
            vcs_added: pick("vcs-added"),
            vcs_deleted: pick("vcs-deleted"),
            vcs_untracked: pick("vcs-untracked"),
            vcs_ignored: pick("vcs-ignored"),
            vcs_conflict: pick("vcs-conflict"),
            gutter_added: pick("gutter-added"),
            gutter_modified: pick("gutter-modified"),
            gutter_deleted: pick("gutter-deleted"),

            diff_modified: pick("diff-modified"),
            diff_inserted: pick("diff-inserted"),
            diff_deleted: pick("diff-deleted"),
            diff_modified_stripe: pick("diff-modified-stripe"),
            diff_inserted_stripe: pick("diff-inserted-stripe"),
            diff_deleted_stripe: pick("diff-deleted-stripe"),
            diff_conflict_stripe: pick("diff-conflict-stripe"),
        }
    }
}

/// Deriving from a kit without an attached override returns the CSS-parsed tokens, so any
/// `Kit` (including `Kit::neutral(true)`) can produce [`GitRuneTokens`] through `kit.ext()`.
impl KitExt for GitRuneTokens {
    fn derive(_kit: &Kit) -> Self {
        tokens()
    }
}

/// Where a `--name` declaration's value came from.
enum RawValue {
    /// Parsed directly from a `#`-prefixed value via [`rune::hex`].
    Color(Color),
    /// `var(--target)`: resolved against another colour in the same block.
    Ref(String),
}

/// The result of parsing the first `:root` block of `tokens.css`.
struct ParsedCss {
    /// Number of `--name: value` declarations in the block.
    declarations: usize,
    /// Distinct token names that resolved to a colour (`hex` values plus resolved `var()`s).
    colors: HashMap<String, Color>,
}

/// Counts describing what the parser found in `tokens.css`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenStats {
    /// Number of `--name: value` declarations in the first `:root` block.
    pub declarations: usize,
    /// Number of distinct token names that resolved to a [`Color`] (direct colour values plus
    /// `var(--other)` references to colours).
    pub colors: usize,
    /// Declarations that did not produce a distinct colour: non-colour values (lengths, fonts,
    /// `color-mix`, shorthands), unresolved `var(--other)` references, and shadowed duplicates.
    pub skipped: usize,
}

/// Removes `/* … */` comments (CSS block comments; an unterminated one runs to the end).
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

/// The body between `{` and the first `}` of the first `:root` rule (comments already removed).
fn first_root_block(css: &str) -> Option<&str> {
    let start = css.find(":root")?;
    let open = start + css[start..].find('{')?;
    let close = open + 1 + css[open + 1..].find('}')?;
    Some(&css[open + 1..close])
}

/// Parses the first `:root` block of `tokens.css` into colour tokens.
fn parse_css(css: &str) -> ParsedCss {
    let stripped = strip_comments(css);
    let Some(block) = first_root_block(&stripped) else {
        return ParsedCss { declarations: 0, colors: HashMap::new() };
    };

    let mut declarations = 0usize;
    let mut raws: Vec<(String, RawValue)> = Vec::new();
    for stmt in block.split(';') {
        let stmt = stmt.trim();
        if stmt.is_empty() {
            continue;
        }
        let Some((raw_name, raw_value)) = stmt.split_once(':') else {
            continue;
        };
        let Some(name) = raw_name.trim().strip_prefix("--") else {
            continue;
        };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            continue;
        }
        declarations += 1;

        let value = raw_value.trim();
        if value.starts_with('#') {
            if let Some(color) = hex(value) {
                raws.push((name.to_owned(), RawValue::Color(color)));
            }
        } else if let Some(target) = value.strip_prefix("var(--").and_then(|v| v.strip_suffix(')')) {
            let target = target.trim();
            if !target.is_empty()
                && target.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                raws.push((name.to_owned(), RawValue::Ref(target.to_owned())));
            }
        }
        // Any other value (px, fonts, color-mix(), shorthands, shadows, timings) is not a colour.
    }

    // Direct colour values first; a later declaration of the same name wins (the CSS cascade
    // inside the block).
    let mut colors: HashMap<String, Color> = HashMap::new();
    for (name, raw) in &raws {
        if let RawValue::Color(color) = raw {
            colors.insert(name.clone(), *color);
        }
    }

    // `var(--other)` references resolve against the colours above (and against other resolved
    // references) to a fixed point; bounded by the number of references so cycles terminate.
    let refs: Vec<(String, String)> = raws
        .iter()
        .filter_map(|(name, raw)| match raw {
            RawValue::Ref(target) => Some((name.clone(), target.clone())),
            RawValue::Color(_) => None,
        })
        .collect();
    let mut changed = true;
    let mut rounds = 0usize;
    while changed && rounds <= refs.len() {
        changed = false;
        rounds += 1;
        for (name, target) in &refs {
            if !colors.contains_key(name) {
                if let Some(color) = colors.get(target).copied() {
                    colors.insert(name.clone(), color);
                    changed = true;
                }
            }
        }
    }

    ParsedCss { declarations, colors }
}

/// Parses `TOKENS_CSS` once per process.
fn parsed() -> &'static ParsedCss {
    static PARSED: OnceLock<ParsedCss> = OnceLock::new();
    PARSED.get_or_init(|| parse_css(TOKENS_CSS))
}

/// The 50 core GitRune colour tokens, parsed from `src/styles/tokens.css` (cached).
pub fn tokens() -> GitRuneTokens {
    static TOKENS: OnceLock<GitRuneTokens> = OnceLock::new();
    *TOKENS.get_or_init(|| GitRuneTokens::from_colors(&parsed().colors))
}

/// The [`GitRuneTokens`] attached to `kit`: borrowed from the explicit override when present
/// (as on kits built by [`build`] or [`gitrune_theme`]), otherwise derived from the CSS.
pub fn tokens_of(k: &Kit) -> GitRuneTokens {
    k.ext::<GitRuneTokens>().into_owned()
}

/// Counts describing the parsed first `:root` block (for tests and diagnostics).
pub fn stats() -> TokenStats {
    let parsed = parsed();
    let declarations = parsed.declarations;
    let colors = parsed.colors.len();
    TokenStats { declarations, colors, skipped: declarations.saturating_sub(colors) }
}

/// A status role's four colours derived from one token: opaque `fg`/`icon`, `bg` at 16 %, border
/// at 60 %.
fn state_colors(token: Color) -> StateColors {
    StateColors { bg: token.alpha(0.16), fg: token, border: token.alpha(0.6), icon: token }
}

/// Builds the GitRune `Kit` from `tokens.css`.
///
/// `env.dark` is deliberately ignored: GitRune is always the Islands Dark palette (a dark kit),
/// whatever the window appearance. `env` is still accepted so the function fits
/// [`KitTheme::new`]. The full mapping is the table at the top of this module; translucency is
/// derived from the parsed tokens with [`Color::alpha`].
pub fn build(_env: &KitEnv) -> Kit {
    let t = tokens();
    let base = Kit::neutral(true);
    let c = base.c;
    Kit {
        dark: true,
        c: Palette {
            // surfaces
            page: t.bg_app,
            bg_base: t.bg_elev,
            bg_deep: t.bg_app,
            layer_01: t.bg_elev,
            layer_02: t.bg_popup,
            layer_03: t.bg_hover,
            layer_04: t.bg_floating_toolbar,
            bg_inverse: t.fg,
            bg_contrast: t.fg_strong,
            bg_button_neutral: t.bg_elev,
            bg_icon_button_contrast: t.bg_popup,
            bg_accent: t.accent,
            // submit sheen / hover / ink (derived alpha)
            submit_highlight: t.accent.alpha(0.25),
            submit_hover: t.accent.alpha(0.85),
            submit_fg: t.bg_app,
            submit_icon: t.bg_app,
            // text
            text_base: t.fg,
            text_muted: t.fg_muted,
            text_faint: t.fg_faint,
            text_inverse: t.bg_app,
            text_contrast: t.fg_strong,
            text_accent: t.link,
            // icons
            icon_base: t.fg_icon,
            icon_muted: t.fg_muted,
            icon_faint: t.fg_faint,
            icon_inverse: t.bg_app,
            icon_contrast: t.fg_strong,
            icon_accent: t.accent,
            // borders: muted ← --border, base ← --border-popup, strong ← --border-strong
            border_muted: t.border,
            border_base: t.border_popup,
            border_strong: t.border_strong,
            border_focus: t.accent,
            // interaction
            hover: t.bg_hover,
            pressed: t.bg_selected,
            contrast_hover: t.fg_strong.alpha(0.12),
            contrast_pressed: t.fg_strong.alpha(0.2),
            scrim: t.bg_backdrop.alpha(0.6),
            depth_top: t.fg_strong.alpha(0.08),
            depth_bottom: t.fg_strong.alpha(0.0),
            white: c.white,
            black: c.black,
            knob: t.control_off,
            knob_on: t.accent,
            // status
            success: state_colors(t.success),
            warning: state_colors(t.warning),
            danger: state_colors(t.danger),
            info: state_colors(t.info),
            // legacy ("standard appearance") roles
            surface_base: t.bg_elev,
            surface_weak: t.bg_app,
            surface_hover: t.bg_hover,
            surface_raised: t.bg_popup,
            surface_raised_base: t.bg_popup,
            surface_raised_hover: t.bg_hover,
            surface_float: t.bg_floating_toolbar,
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
            std_text: t.fg,
        },
        invalid_text: true,
        ..base
    }
    .with_ext(t)
}

/// GitRune's [`KitTheme`] — the T-007 contract. Wrap a view subtree in
/// `cx.with_kit(&state.theme, |cx| { let k = cx.kit(); … })` to read GitRune colours through the
/// kit.
///
/// Each call to `gitrune_theme()` allocates a fresh theme identity (used for memo invalidation),
/// and a theme caches only the few most recent [`KitEnv`]s. Callers must create it once, store it
/// in their app state, and reuse it — never call this every frame.
pub fn gitrune_theme() -> KitTheme {
    KitTheme::new(build)
}
