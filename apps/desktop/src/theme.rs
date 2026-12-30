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
    /// `--bg-search-match-current` (#f2c55c dark / #fcd47e light, tokens.css:379/:708) — the
    /// find step-1 (current) match lane (cm/theme.ts:14 `--editor-search-current`, :31-35
    /// `.cm-openidea-findMatch-current`). HF22 EDDIT #10: the field feeds the shell's
    /// find-match painting; the outline ring is `color-mix(current 60%, fg-strong)` (:34).
    pub bg_search_match_current: Color,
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
    /// `--bg-editor-selection` (#214283 dark / #a6d2ff light, tokens.css:177/:581) — the
    /// CodeMirror selection lane (cm/theme.ts:132/:179-182; global.css:164 `::selection`).
    /// EDSTATE audit: the kit default `k.selection()` (accent @ 30%) stood in for it.
    pub bg_editor_selection: Color,
    /// `--bg-editor-selection-inactive` (#1d3460 dark / #c9e3ff light, tokens.css:178/:582) —
    /// the same lane while the window is inactive (cm/theme.ts:133/:179; the kit's
    /// `SelectionStyle::pick(window_active)` already routes this half — no bookkeeping needed).
    pub bg_editor_selection_inactive: Color,
    /// `--caret` (#ced0d6 dark / #000000 light / #ffffff HC, tokens.css:170/:574/:851) — the
    /// editor insertion caret (cm/theme.ts:40-41 `border-left: 2px solid var(--caret)`;
    /// `.cm-content { caretColor }` :153). EDSTATE audit: the kit default caret inked the
    /// text ink (`text_base`), which only coincides with `--caret` in the light mode.
    pub caret: Color,
    /// `--fg-gutter` (#4b5059 dark / #aeb3c2 light, tokens.css:58/:478) — the diff viewer's
    /// line-number ink (cm.ts:337-339 `.cm-gutters { color: var(--fg-gutter) }`; the editor's
    /// `--fg-line-number` :171/:575 carries the identical pair). EDSTATE audit: the shell's
    /// diff gutter painted `--fg-faint` (#5f6269 / #9fa2a8) instead.
    pub fg_gutter: Color,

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
    // HF23 (EDDIT #1): the FULL `--syn-*` family, every colour token either block declares —
    // dark :111-166 / light :516-570 (55 declarations per palette: 28 parsed here = the four
    // hf13-era lanes + these 24, 27 declared-unmapped in the hotfix doc's table: font-style/
    // language-scoped/`--syn-param` (no kit lane — the reference's custom `parameter` tag
    // (highlight.ts:11) never fires under the kit's capture table, and its
    // `variable.parameter` rides `--syn-variable`) / plugin palettes :1004-1213 stay skipped
    // by design). Consumed by `syntax_theme()` below.
    pub syn_keyword: Color,
    pub syn_function: Color,
    pub syn_function_call: Color,
    pub syn_comment: Color,
    pub syn_doc_comment: Color,
    pub syn_docstring: Color,
    pub syn_decorator: Color,
    pub syn_punct: Color,
    pub syn_variable: Color,
    pub syn_global: Color,
    pub syn_namespace: Color,
    pub syn_param: Color,
    pub syn_property: Color,
    pub syn_constant: Color,
    pub syn_builtin: Color,
    pub syn_self: Color,
    pub syn_escape: Color,
    pub syn_regexp: Color,
    pub syn_tag: Color,
    pub syn_attribute: Color,
    pub syn_link: Color,
    pub syn_markup_heading: Color,
    pub syn_markup_code: Color,
    pub syn_invalid: Color,
    /// `--bg-log-current-branch: color-mix(in srgb, var(--accent) 8%, var(--bg-app))`
    /// (tokens.css:316) — hf17b parses the declaration (color-mix arm): the CSS `in srgb`
    /// byte-space value (#1b212c dark / #eff4fd light), not the old linear-`.mix()` fake.
    pub bg_log_current_branch: Color,
    /// `--accent-hover: color-mix(in srgb, var(--accent) 86%, var(--fg-strong))` (tokens.css:317)
    /// — the Submit hover ramp (hf16 #9); `--bg-button-primary-hover` (:361/:691) resolves here
    /// through the var loop. hf17b parses it byte-space (#4f81e2 dark).
    pub accent_hover: Color,
    /// `--bg-scrim`: `rgba(0, 0, 0, 0.45)` dark / `rgba(0, 0, 0, 0.16)` light (tokens.css:313/
    /// :666) — the modal dim, parsed by the hf17b rgba arm. STATE #11 CLOSED: the pre-parse era
    /// faked the kit scrim as `bg_popup.alpha(0.6)` — a light-family veil that BRIGHTENED
    /// dialogs; the spec says black.
    pub scrim: Color,
}

/// `#rgb` / `#rrggbb` / `#rrggbbaa` → Color — rune's own decoder (S-1 fix, hotfix-17a).
///
/// STATE.md row #1 closed. The old body stored raw `x/255` in the fields, but `rune::Color`
/// carries **linear sRGB with straight alpha** (rune-core color.rs:6-12) — so every token
/// entered the kit through the inverse-gamma "shift" lane and painted lighter than tokens.css.
/// `rune::hex` (color.rs:526-541, facade `rune/src/lib.rs:307`, already used shell-side at
/// app.rs:5686) is exactly the `Color::srgb`/`srgba_u8` entry semantics (color.rs:329-336):
/// RGB gets IEC 61966-2-1 `srgb_decode`, alpha stays the raw authored fraction — the semantics
/// the tokens.css sRGB hexes carry. This RESTORES parity with the reference (tokens.css +
/// rune-svg decodes CSS itself); it is not a deviation and gets no D-declaration. It is also
/// stricter than the old filter-based body: non-hexdigits reject instead of silently dropping.
fn parse_hex(v: &str) -> Option<Color> {
    rune::hex(v)
}

/// `rgb(r, g, b)` / `rgba(r, g, b, a)` — hand-parsed in the `declarations()` style (S1-PLAN
/// §4.2: no regex, no deps). This finally parses the ONE real rgba colour token of the counted
/// blocks — `--bg-scrim` (tokens.css:313/:666); the shadow shorthands (:287/:289/:319/:320 —
/// `0 6px 20px rgba(…)`) never reach here because a value must START with the function name,
/// same silent-skip as before (they are not colours). CSS Color 4 §5.4 channel semantics: RGB
/// takes 0-255 numbers or percentages, alpha a 0-1 number or percentage, both clamped; RGB
/// enters through the same `srgb_decode` lane as `Color::srgba_u8` (rune-core color.rs:328-335)
/// — linear fields, straight authored alpha (STATE #1 semantics from hf17a).
fn parse_rgba(v: &str) -> Option<Color> {
    let three = v.starts_with("rgb(");
    let body = if three {
        v[4..].strip_suffix(')')?
    } else if let Some(b) = v.strip_prefix("rgba(") {
        b.strip_suffix(')')?
    } else {
        return None;
    };
    let parts: Vec<&str> = body.split(',').collect();
    if parts.len() != if three { 3 } else { 4 } {
        return None;
    }
    let rgb_ch = |p: &str| -> Option<f32> {
        let x = p.trim();
        if let Some(pc) = x.strip_suffix('%') {
            return Some(pc.trim().parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0);
        }
        Some(x.parse::<f32>().ok()?.clamp(0.0, 255.0) / 255.0)
    };
    let dec = rune::color::srgb_decode;
    let a = if three {
        1.0
    } else {
        let x = parts[3].trim();
        if let Some(pc) = x.strip_suffix('%') {
            pc.trim().parse::<f32>().ok()?.clamp(0.0, 100.0) / 100.0
        } else {
            x.parse::<f32>().ok()?.clamp(0.0, 1.0)
        }
    };
    Some(Color { r: dec(rgb_ch(parts[0])?), g: dec(rgb_ch(parts[1])?), b: dec(rgb_ch(parts[2])?), a })
}

/// CSS `in srgb` mixing in BYTE space (the lane CSS declares): encode the linear fields back to
/// sRGB octets (float, unrounded), lerp PREMULTIPLIED, un-premultiply, decode. A fully
/// transparent side contributes nothing, so `color-mix(in srgb, X p%, transparent)` reduces to
/// `{ rgb: X_rgb, a: w1 }` — exactly the `X.alpha(p)` shape the §4.3 fakes used (the equivalence
/// the h17b tests pin). `Color::mix` (rune-core color.rs:341-345) lerps the LINEAR fields —
/// post-17a every token operand is linear, so that lane is NOT the CSS declaration's intent
/// (S1-PLAN R-3: measured dE8 11-47). This is the mix repair lane (hf17b).
pub fn mix_srgb(a: Color, b: Color, t: f32) -> Color {
    mix_srgb_weighted(a, b, 1.0 - t, t)
}

fn mix_srgb_weighted(a: Color, b: Color, w1: f32, w2: f32) -> Color {
    let al = w1 * a.a + w2 * b.a;
    if al <= 0.0 {
        return Color::TRANSPARENT;
    }
    let m = |x: f32, y: f32| {
        let enc = |c: f32| rune::color::srgb_encode(c) * 255.0;
        let e = (enc(x) * a.a * w1 + enc(y) * b.a * w2) / al;
        rune::color::srgb_decode(e.clamp(0.0, 255.0) / 255.0)
    };
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: al }
}

/// `color-mix(in srgb, A p%, B [q%])` — the ONLY form present in the counted blocks
/// (tokens.css:103-107/315-317/354; the `data-color-theme` plugin block :1096+ never counts).
/// Hand-parse in the `declarations()` style: top-level args split on commas with a paren-depth
/// walk; a missing percentage is the complement of the other side (§4.2); operands resolve
/// through the token table (`var(--x)` — the fixed-point rounds feed it from round one).
/// Unparseable (other colour spaces, bad arity, unknown var) → skipped, the current behaviour.
fn parse_color_mix(v: &str, table: &[(String, Color)]) -> Option<Color> {
    let body = v.strip_prefix("color-mix(")?.strip_suffix(')')?;
    let mut args: Vec<&str> = Vec::new();
    let mut depth = 0i32;
    let mut last = 0usize;
    for (i, ch) in body.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(body[last..i].trim());
                last = i + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    args.push(body[last..].trim());
    if args.len() != 3 {
        return None;
    }
    let space: Vec<&str> = args[0].split_whitespace().collect();
    if space.len() != 2 || space[0] != "in" || space[1] != "srgb" {
        return None;
    }
    let a = mix_side(args[1], table)?;
    let b = mix_side(args[2], table)?;
    let (w1, w2) = match (a.1, b.1) {
        (Some(p1), Some(p2)) => (p1, p2),
        (Some(p1), None) => (p1, 100.0 - p1),
        (None, Some(p2)) => (100.0 - p2, p2),
        (None, None) => (50.0, 50.0),
    };
    Some(mix_srgb_weighted(a.0, b.0, w1 / 100.0, w2 / 100.0))
}

/// One `color-mix` side: `<color> [p%]` — a trailing percentage is the last blank-separated
/// token (no operand form present here ends in a `%` as part of the colour itself).
fn mix_side(spec: &str, table: &[(String, Color)]) -> Option<(Color, Option<f32>)> {
    let (c, p) = match spec.rsplit_once(' ') {
        Some((c, p)) if p.trim_end().ends_with('%') => (c, Some(p.trim())),
        _ => (spec, None),
    };
    let color = match c.trim() {
        "transparent" => Color::TRANSPARENT,
        v if v.starts_with("var(--") => get(table, v.strip_prefix("var(--")?.strip_suffix(')')?.trim())?,
        v if v.starts_with('#') => parse_hex(v)?,
        v if v.starts_with("rgba(") || v.starts_with("rgb(") => parse_rgba(v)?,
        _ => return None,
    };
    let pct = match p {
        Some(raw) => {
            let q = raw.trim_end_matches('%').trim().parse::<f32>().ok()?;
            if !(0.0..=100.0).contains(&q) {
                return None;
            }
            Some(q)
        }
        None => None,
    };
    Some((color, pct))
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

/// Hotfix-18 (button ruling Option B): the compact mirror. `s.compact` (app.rs) owns the state;
/// this global only mirrors it for kit-lane helpers that build buttons outside `App` reach, the
/// same process-global precedent as `DARK` above (one window per process). Writers: `App::new`
/// seed, the `ToggleCompact` handler and `settings::apply` (the three sites that set `compact`).
static COMPACT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether compact chrome is in effect (`appearance.compactMode`, tokens.css:1461 `[data-compact]`).
pub fn is_compact() -> bool {
    COMPACT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Mirrors `App::compact` for the kit-lane helpers; tests that flip it must hold `THEME_LOCK`
/// (same discipline as `set_mode`).
pub fn set_compact(on: bool) {
    COMPACT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Hotfix-18 (button ruling Option B): a kit push Button on the reference's DEFAULT `--h-button`
/// lane. `Button.module.css:9` sizes plain dialog/primary buttons at `var(--h-button)` = **28**
/// (tokens.css:266; Dialog.tsx:81 footers, CommitView.tsx:1091 commit buttons, ReviewActions
/// gate buttons), and `[data-compact]` collapses that token to 24 (tokens.css:1461). The kit
/// table already carries both numbers: `ButtonMetrics::kit().large = 28` / `regular = 24`
/// (rune-kit-core tokens/metrics.rs:82-83 at fe9b5cf), and `control_size` is the public
/// per-button API (controls/actions.rs:185) — so this helper taps the kit's own Large lane,
/// no `metrics.button` global override (Option A, vetoed) and no `.h()` primitive fork (Option C).
/// Non-compact → Large (28); compact → Regular (24), mirroring the reference's collapse.
pub fn dialog_button(label: impl Into<String>) -> rune_kit::Button {
    let size = if is_compact() { rune_kit::ControlSize::Regular } else { rune_kit::ControlSize::Large };
    rune_kit::Button::new(label).control_size(size)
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

/// Every colour token for one mode: `#hex` values plus `rgb()/rgba()` (hf17b — `--bg-scrim`),
/// with `var(--other)` and `color-mix(in srgb, …)` (hf17b) resolved to a fixed point.
/// The LAST declaration of a name wins (the CSS cascade across blocks).
fn build_colors(dark: bool) -> Vec<(String, Color)> {
    let decls = declarations(dark);
    let mut colors: Vec<(String, Color)> = Vec::new();
    for (name, value) in &decls {
        if value.starts_with('#')
            && let Some(c) = parse_hex(value)
        {
            push(&mut colors, name.clone(), c);
        } else if (value.starts_with("rgba(") || value.starts_with("rgb("))
            && let Some(c) = parse_rgba(value)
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
            if value.starts_with("color-mix(")
                && get(&colors, name).is_none()
                && let Some(c) = parse_color_mix(value, &colors)
            {
                push(&mut colors, name.clone(), c);
                changed = true;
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
    tokens_for(is_dark())
}

/// HF23: the token bundle for a PINNED `dark`, never re-reading the global `is_dark()`. `tokens()`
/// is the current-mode view; tests that assert both palettes call this directly so a palette
/// flip by an unguarded concurrent reader (the `gear-theme-*` menu closure / `toggle_theme`,
/// reached from live runtime tests) can't corrupt the slot they read — the parallel-suite h23
/// flake (a dark bundle cached into / served from the light slot). Each mode still builds its
/// `OnceLock` exactly once.
pub fn tokens_for(dark: bool) -> Tokens {
    static DARK_TOKENS: OnceLock<Tokens> = OnceLock::new();
    static LIGHT_TOKENS: OnceLock<Tokens> = OnceLock::new();
    let slot = if dark { &DARK_TOKENS } else { &LIGHT_TOKENS };
    *slot.get_or_init(|| build_tokens(dark))
}

/// The token bundle for a pinned `dark`, resolving every field against that mode's table (not the
/// live global). A helper so the fields stay at the crate's usual 8-space indent (extracting it
/// keeps `tokens_for` a two-line wrapper — no churn vs HEAD).
fn build_tokens(dark: bool) -> Tokens {
    let lookup = |name: &str| get(colors(dark), name).unwrap_or(Color::TRANSPARENT);
    Tokens {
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
        bg_search_match_current: lookup("bg-search-match-current"),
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
        // hf17b parses the declaration (S1-PLAN §4.3): a premultiplied srgb mix against a
        // transparent side reduces to the accent at 16% alpha — the same bytes the old
        // `.alpha(0.16)` fake produced (equivalence pinned in the h17b tests), so pixels move 0.
        accent_soft: lookup("accent-soft"),
        bg_control: lookup("bg-control"),
        vcs_modified: lookup("vcs-modified"),
        vcs_added: lookup("vcs-added"),
        vcs_deleted: lookup("vcs-deleted"),
        vcs_untracked: lookup("vcs-untracked"),
        vcs_ignored: lookup("vcs-ignored"),
        vcs_conflict: lookup("vcs-conflict"),
        // cm.ts:344-399 paints the changed LINE with these bases and the WORD fragments as
        // `diffTint(kind, 85)` = the same base at 85% (cm.ts:374-376; EDSTATE F-B moved the
        // pills off the stripe family). The `--diff-*-stripe` trio is the scrollbar/overview
        // lane (cm.ts:229 `stripeColor` -> marks) — the shell additionally rides it on the
        // 3px current-chunk gutter bar (app.rs `diff_stripe`); the reference paints that bar
        // as the FULL `--diff-*` (fine: 40% over bg-app) on EVERY changed row
        // (`.cm-diffGutter-*`, cm.ts:351-353/:365-366) — a lane+gating defect row, see EDDIT.
        diff_modified: lookup("diff-modified"),
        diff_inserted: lookup("diff-inserted"),
        diff_deleted: lookup("diff-deleted"),
        diff_modified_stripe: lookup("diff-modified-stripe"),
        diff_inserted_stripe: lookup("diff-inserted-stripe"),
        diff_deleted_stripe: lookup("diff-deleted-stripe"),
        bg_editor_selection: lookup("bg-editor-selection"),
        bg_editor_selection_inactive: lookup("bg-editor-selection-inactive"),
        caret: lookup("caret"),
        fg_gutter: lookup("fg-gutter"),
        bg_toolbar_selected: lookup("bg-toolbar-selected"),
        fg_stripe_label: lookup("fg-stripe-label"),
        syn_annotation: lookup("syn-annotation"),
        syn_number: lookup("syn-number"),
        syn_string: lookup("syn-string"),
        syn_type: lookup("syn-type"),
        syn_keyword: lookup("syn-keyword"),
        syn_function: lookup("syn-function"),
        syn_function_call: lookup("syn-function-call"),
        syn_comment: lookup("syn-comment"),
        syn_doc_comment: lookup("syn-doc-comment"),
        syn_docstring: lookup("syn-docstring"),
        syn_decorator: lookup("syn-decorator"),
        syn_punct: lookup("syn-punct"),
        syn_variable: lookup("syn-variable"),
        syn_global: lookup("syn-global"),
        syn_namespace: lookup("syn-namespace"),
        syn_param: lookup("syn-param"),
        syn_property: lookup("syn-property"),
        syn_constant: lookup("syn-constant"),
        syn_builtin: lookup("syn-builtin"),
        syn_self: lookup("syn-self"),
        syn_escape: lookup("syn-escape"),
        syn_regexp: lookup("syn-regexp"),
        syn_tag: lookup("syn-tag"),
        syn_attribute: lookup("syn-attribute"),
        syn_link: lookup("syn-link"),
        syn_markup_heading: lookup("syn-markup-heading"),
        syn_markup_code: lookup("syn-markup-code"),
        syn_invalid: lookup("syn-invalid"),
        // tokens.css:316 — parsed by the hf17b color-mix arm: 8% accent over bg-app in CSS
        // `in srgb` BYTE space (#1b212c dark), replacing the linear-`.mix()` fake (#1d2a4b
        // post-17a: parse_hex decodes, so Color::mix no longer matches the declaration —
        // S1-PLAN §4.3/R-3).
        bg_log_current_branch: lookup("bg-log-current-branch"),
        // tokens.css:317 — 86% accent + 14% fg-strong in srgb byte-space (#4f81e2 dark), the
        // --bg-button-primary-hover source (:361/:691 resolve here through the var loop).
        accent_hover: lookup("accent-hover"),
        // tokens.css:313/:666 — rgba(0, 0, 0, .45/.16): STATE #11 polarity, the modal dim is a
        // BLACK scrim. Parsed by the hf17b rgba arm; feeds Palette::scrim below.
        scrim: lookup("bg-scrim"),
    }
}

/// A token as `#rrggbb` (for the settings' accent string comparison).
///
/// S-1 companion (hotfix-17a): read-side twin of the decode-on-entry `parse_hex` — this is
/// rune's own encoder (`Color::hex()`: srgb_encode + round, color.rs:506-522), the exact lane
/// the `--tree` dumps use, so `hex_of` and dump `fill` fields are now the SAME measurement.
/// Keeps `hex_of("accent") == "#3871e1"`, which the settings accent radio matches
/// (app.rs:603-604 seeds `pending_accent`, app.rs:5685/`eq_ignore_ascii_case`, settings.rs:1483
/// ACCENTS) — raw-quantizing the linear fields would print `#0a2ac0` and show nothing selected.
pub fn hex_of(name: &str) -> String {
    lookup(name).hex()[..7].to_string()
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

/// HF23 (EDDIT #1): the kit [`rune_kit::syntax::SyntaxTheme`] the CodeEditor paints its token
/// lanes with — every one of the kit's 17 [`Syntax`](rune_kit::syntax::Syntax) kinds pinned to
/// the reference token that feeds it (cm/highlight.ts:32-98 is the tag→`--syn-*` map; the kit's
/// own capture table `rune-kit-core/src/syntax.rs:239-287` folds the Lezer tags onto its kinds).
/// `SyntaxTheme::from_kit`'s oklch-derived hues (kit syntax/theme.rs:43-71 — light keyword
/// #522d74 vs spec #0033b3) are replaced kind-by-kind through the kit's public `with`/
/// `with_weight` builders; the struct fields are `pub(super)`, so no kit edit was needed.
///
/// Merges the kit's coarser table forces (declared in the hotfix doc): its `Number` lane also
/// carries the reference's atom/constant/boolean/label/namespace/escape tokens, `Keyword` also
/// carries `t:tag` and `meta`/decorator, `Comment` also carries doc-comments/docstrings
/// (lossless in light: `--syn-doc-comment` == `--syn-comment`), `Function` also carries call
/// sites (`--syn-function-call` == `--syn-variable` text), `String` carries markup-code/
/// docstring shades; the reference's `parameter` tag (highlight.ts:11) has NO kit lane (its
/// `variable.parameter` rides `--syn-variable`), `--syn-keyword-arg` has none either, and the
/// rainbow brackets, `--syn-invalid`/`--syn-todo`/`--syn-self`/`--syn-predefined` lanes plus the
/// `--syn-comment-style` italic / link underline text-effects have NO kit kind to hang on.
pub fn syntax_theme(t: &Tokens, k: &Kit) -> rune_kit::syntax::SyntaxTheme {
    use rune_kit::syntax::Syntax as S;
    rune_kit::syntax::SyntaxTheme::from_kit(k)
        .with(S::Keyword, t.syn_keyword)
        .with(S::String, t.syn_string)
        .with(S::Number, t.syn_number)
        .with(S::Comment, t.syn_comment)
        .with(S::Type, t.syn_type)
        .with(S::Function, t.syn_function)
        .with(S::Property, t.syn_property)
        .with(S::Punctuation, t.syn_punct)
        .with(S::Inserted, t.vcs_added)
        .with(S::Deleted, t.danger)
        .with(S::Parameter, t.syn_variable)
        .with(S::Heading, t.syn_markup_heading)
        .with(S::Link, t.syn_link)
        .with(S::Operator, t.syn_punct)
        .with(S::Regex, t.syn_regexp)
        .with(S::Attribute, t.syn_attribute)
        .with(S::Variable, t.syn_variable)
        // Headings bold: highlight.ts:85 `bold: var(--fw-code-bold, 700)` (tokens.css:15 = 700;
        // the kit's mono weight keeps advances, so nothing reflows — kit theme.rs doc 25-27).
        .with_weight(S::Heading, 700.0)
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
                // TRANSPARENT kills the wash. submit_hover feeds the hover overlay — spec
                // --bg-button-primary-hover = --accent-hover = color-mix(accent 86%, fg-strong)
                // (tokens.css:317/:361). hf16 fed Color::mix (STATE.md:101 killed the alpha-0.85
                // approximation); post-17a that lane lerps LINEAR operands, so it no longer
                // matches the CSS byte-space declaration (S1-PLAN §4.3/R-3, dE8 ≈32 dark). hf17b
                // feeds the PARSED token: t.accent_hover = the color-mix arm output in srgb
                // byte space (#4f81e2 dark / #3061c2 light), byte-pinned in theme::tests.
                bg_icon_button_contrast: t.accent,
                bg_accent: t.accent,
                submit_highlight: Color::TRANSPARENT,
                submit_hover: t.accent_hover,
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
                // Hotfix-19 #8 (STATE row #8): the press lane splits — kit `Palette::pressed` is
                // now --bg-toolbar-pressed (#ffffff29 / #00000020, Button.module.css:69/:95,
                // BarButton:18; token parsed hf14, zero paint consumers before). Consequence
                // lanes repriced with cites: menu armed/selected keeps selection blue via
                // `Menu::selected_fill` pins (app.rs h19 arm helpers); IconButton toggle-active
                // keeps --bg-toolbar-selected via `k.metrics.icon_button_look.active_fill`
                // (Button.module.css:101-102 aria-pressed) — see the look line below the kit.
                pressed: t.bg_toolbar_pressed,
                contrast_hover: t.fg_strong.alpha(0.12),
                contrast_pressed: t.fg_strong.alpha(0.2),
                // STATE #11 CLOSED (hf17b): the modal dim is the parsed --bg-scrim BLACK veil —
                // rgba(0,0,0,.45) dark / rgba(0,0,0,.16) light (tokens.css:313/:666). The old
                // bg_popup.alpha(0.6) stood in for the token the pre-17b parser skipped and
                // painted a #26282c-family LIGHT wash that BRIGHTENED dialogs (polarity inverted).
                scrim: t.scrim,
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
        // Hotfix-19 #8 compensation: with `pressed` now the translucent toolbar token, an active
        // IconButton toggle (`pressed(true)`) would ride it — but the spec pins aria-pressed
        // toolbars to --bg-toolbar-selected (Button.module.css:101-102, #2e4d89; the shell's
        // only toggle consumer is filter_toggle, logview.rs:388-401). The public metrics field
        // is the theme-wide setter (icon_button.rs:206 reads look.active_fill); no per-widget
        // setter exists on IconButton itself, so the compensation lands here.
        kit.metrics.icon_button_look = Some(rune_kit::IconButtonLook {
            active_fill: Some(t.bg_toolbar_selected),
            active_hover: None,
            active_ink: None,
        });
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
        // S-1 (hotfix-17a): the quantizer encodes first — the fields are LINEAR since parse_hex
        // went through rune::hex, so raw *255 here reproduced the read-side bug inside the test.
        // With srgb_encode the 9 octet pins survive verbatim and honestly say "token == authored
        // sRGB". Alpha compares unchanged: authored straight a/255, never decoded.
        let eq = |c: Color, r: u32, g: u32, b: u32, a: f32| {
            let q = |x: f32| (rune::color::srgb_encode(x) * 255.0).round() as u32;
            assert_eq!((q(c.r), q(c.g), q(c.b), c.a), (r, g, b, a), "colour mismatch");
        };
        eq(t.bg_app, 0x19, 0x1a, 0x1c, 1.0);
        eq(t.bg_elev, 0x21, 0x23, 0x26, 1.0);
        eq(t.accent, 0x38, 0x71, 0xe1, 1.0);
        eq(t.fg_strong, 0xdf, 0xe1, 0xe5, 1.0);
        eq(t.fg_muted, 0x8c, 0x8f, 0x95, 1.0);
        eq(t.bg_selected, 0x2a, 0x43, 0x71, 1.0);
        eq(t.bg_search_match, 0xba, 0x97, 0x52, 1.0);
        eq(t.bg_search_match_current, 0xf2, 0xc5, 0x5c, 1.0);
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

    // ===== S-1 (hotfix-17a): decode-on-entry parity guards, S1-PLAN §5.1 =====

    /// (a) Roundtrip property: for every token whose winning declaration is a CSS hex literal,
    /// `parse_hex`→`Color::hex` reads back EXACTLY the authored `#rrggbbaa` — RGB through
    /// decode/encode and alpha through the straight authored fraction. This is the f32-exhaustive
    /// claim of S1-PLAN §2(b) (489 values, 0 failures) as a test, and it is the "no hex literal
    /// needs repinning" proof: a drift anywhere would surface HERE, not in the pins.
    #[test]
    fn s1_hex_of_reads_back_every_authored_hex() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for dark in [true, false] {
            set_mode(dark);
            // The WINNING declaration per name (later blocks override earlier ones — the same
            // "last wins" `push` applies), so a token redefined from 6- to 8-digit form is judged
            // against its final value, exactly as painted.
            let mut last: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            for (name, value) in declarations(dark) {
                last.insert(name, value.to_ascii_lowercase());
            }
            let table = colors(dark);
            let mut checked = 0;
            for (name, literal) in &last {
                let want = match literal.len() {
                    7 => format!("{literal}ff"),
                    9 => literal.clone(),
                    _ => continue,
                };
                if !literal.starts_with('#') {
                    continue;
                }
                // Judge only what the parser accepts; unparseable declarations keep the previous
                // winning value (unchanged behaviour from before the fix).
                if rune::hex(literal).is_none() {
                    continue;
                }
                if let Some(c) = get(table, name) {
                    assert_eq!(c.hex(), want, "token {name} roundtrip (dark={dark})");
                    checked += 1;
                }
            }
            // tokens-scan.json counts 273 dark / 275 light hex-parsed tokens; a collapse here
            // would mean the parser stopped feeding the table.
            assert!(checked > 200, "only {checked} roundtrips checked (dark={dark})");
        }
        set_mode(true);
    }

    /// (b) Known pairs (STATE.md row #1): the headline lanes hold the SPEC colors, decoded to
    /// linear like every `Color::srgb` entry (rune-core color.rs:6-12, :329-336) — not the old
    /// raw/255 "shift" values (#e3725d close-red, #0a2ac0 accent) the pre-fix parser produced.
    #[test]
    fn s1_known_pairs_are_the_spec_colors() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        let t = tokens();
        assert_eq!(t.caption_close_hover, rune::hex("#c42b1c").unwrap(), "g02-3 caption red is exact");
        assert_eq!(t.caption_close_pressed, rune::hex("#b3271a").unwrap());
        assert_eq!(t.accent, Color::srgb_u8(0x38, 0x71, 0xe1), "the one cool accent enters via srgb decode");
        assert_eq!(t.bg_tree_selected, rune::hex("#2a4371").unwrap(), "focused selection blue (dark)");
        let raw = Color { r: 56.0 / 255.0, g: 113.0 / 255.0, b: 225.0 / 255.0, a: 1.0 };
        assert_ne!(t.accent, raw, "the old raw/255 storage is gone");
        // The settings-radio string lane (app.rs:5685 vs settings.rs:1483).
        assert_eq!(hex_of("accent"), "#3871e1");
    }

    /// (c) Overlay invariance: every translucent pure-white/pure-black control lane
    /// (`#ffffff10/17/29/33/59` dark, `#00000008/12/20/80/b3` light) parses to the SAME bytes
    /// pre- and post-fix — 0 and 1 are `srgb_decode` fixed points and alpha is the straight
    /// authored fraction, so hover/press/stripe/scrollbar overlays never move (S1-PLAN §1.3).
    #[test]
    fn s1_overlay_lanes_are_gamma_invariant() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let eq_raw = |c: Color, rgb: f32, a: u32| {
            assert_eq!((c.r, c.g, c.b), (rgb, rgb, rgb), "pure channel stays raw-fixed");
            assert_eq!((c.a * 255.0).round() as u32, a, "alpha is the authored straight fraction");
        };
        set_mode(true);
        let table = colors(true);
        for (name, a) in [
            ("bg-tree-hover", 16u32),
            ("bg-tab-hover", 23),
            ("bg-toolbar-hover", 23),
            ("bg-stripe-hover", 23),
            ("bg-toolbar-pressed", 41),
            ("bg-stripe-selected", 41),
            ("scrollbar-thumb", 51),
            ("scrollbar-thumb-hover", 89),
        ] {
            eq_raw(get(table, name).unwrap_or_else(|| panic!("{name} parsed")), 1.0, a);
        }
        set_mode(false);
        let table = colors(false);
        for (name, a) in [
            ("bg-tree-hover", 8u32),
            ("bg-inlay", 18),
            ("bg-tab-hover", 18),
            ("bg-toolbar-hover", 18),
            ("bg-stripe-hover", 18),
            ("bg-toolbar-pressed", 32),
            ("bg-stripe-selected", 32),
            ("scrollbar-thumb", 128),
            ("scrollbar-thumb-hover", 179),
        ] {
            eq_raw(get(table, name).unwrap_or_else(|| panic!("{name} parsed")), 0.0, a);
        }
        set_mode(true);
    }

    /// (d) Strictness upside: the old body silently FILTERED non-hex digits ("#12 3456" parsed);
    /// rune's decoder rejects garbage and keeps the short forms (dead weight per the tokens.css
    /// census — zero 3/4-digit hexes) exactly as CSS does.
    #[test]
    fn s1_parse_hex_rejects_garbage_rune_style() {
        assert_eq!(parse_hex("#12 3456"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#zzzzzz"), None);
        assert_eq!(parse_hex("#f0a"), rune::hex("#f0a"));
        assert_eq!(parse_hex("#f0a8"), rune::hex("#f0a8"));
    }

    // ===== hf17b (S-1 wave part 2): rgba()/color-mix arms, mix_srgb, scrim polarity =====

    /// §4.2 known pairs: the rgba arm reads CSS Color 4 forms — the scrim token round-trips to
    /// `#00000073` (a=.45) dark / `#00000029` (a=.16) light; percentages, 3-arg `rgb()`, clamps
    /// (300→255, −5→0, a=2→1) and rejections (arity/garbage) behave. rgb channels enter through
    /// the same `srgb_decode` lane as `Color::srgba_u8` — STATE #1 semantics, straight alpha.
    #[test]
    fn h17b_parse_rgba_known_pairs() {
        let q = |v: &str| parse_rgba(v).map(|c| c.hex());
        assert_eq!(q("rgba(0, 0, 0, 0.45)").as_deref(), Some("#00000073"));
        assert_eq!(q("rgba(0, 0, 0, .45)").as_deref(), Some("#00000073"));
        assert_eq!(q("rgba(0,0,0,0.16)").as_deref(), Some("#00000029"));
        assert_eq!(q("rgb(56, 113, 225)").as_deref(), Some("#3871e1ff"));
        assert_eq!(q("rgba(100%, 50%, 0%, 50%)").as_deref(), Some("#ff800080"));
        assert_eq!(q("rgba(300, -5, 0, 2)").as_deref(), Some("#ff0000ff"));
        assert_eq!(q("rgb(1, 2)"), None, "bad arity");
        assert_eq!(q("rgba(1, 2, 3, 4, 5)"), None, "bad arity");
        assert_eq!(q("rgba(x, 2, 3, 4)"), None, "garbage channel");
        assert_eq!(q("#3871e1"), None, "not this arm");
        assert_eq!(q("0 6px 20px rgba(0, 0, 0, 0.45)"), None, "shadow shorthand never a colour");
        let c = parse_rgba("rgba(56, 113, 225, 0.5)").unwrap();
        let dec = rune::color::srgb_decode;
        assert_eq!(
            c,
            Color { r: dec(56.0 / 255.0), g: dec(113.0 / 255.0), b: dec(225.0 / 255.0), a: 0.5 },
            "srgba_u8-generalized semantics"
        );
    }

    /// The color-mix arm byte-pins the consumed declarations in CSS byte space (hand-computed
    /// from the tokens.css pair): dark `--bg-log-current-branch` = mix(accent 8%, bg-app) =
    /// #1b212c, `--accent-hover` = mix(accent 86%, fg-strong) = #4f81e2; light flips fg-strong
    /// to #000000 → (48, 97, 193.5) — the b lane is an exact ½ byte boundary so it gets an
    /// honest ±1 tolerance there; the var-resolved `--bg-button-primary-hover` rides onto the
    /// same value. Non-srgb spaces / hsl operands stay skipped (counted blocks have neither).
    #[test]
    fn h17b_color_mix_tokens_are_css_byte_space() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        let t = tokens();
        assert_eq!(hex_of("bg-log-current-branch"), "#1b212c");
        // (hex-string pin, not Color equality: CSS color-mix keeps UNROUNDED float bytes — the
        // painted 8-bit value is the byte, dec(float) ≠ dec(byte) as f32 fields.)
        assert_eq!(t.bg_log_current_branch.hex(), "#1b212cff", "8% accent over bg-app");
        assert_eq!(hex_of("accent-hover"), "#4f81e2");
        assert_eq!(hex_of("bg-button-primary-hover"), "#4f81e2", "var(--accent-hover) resolves");
        assert_eq!(hex_of("bg-button-primary"), "#3871e1", "the rest token still var(--accent)");
        // Generality of the arm over the remaining counted mixes (no shell consumer yet —
        // flame-1 = warning 45% over bg-elev; tokens.css:103):
        assert_eq!(hex_of("flame-1"), "#72572e");
        // The helper == the parsed token on the byte lane (weights differ by 1 ulp in f32, so
        // this compares the 8-bit painted value, not raw fields):
        let m = mix_srgb(t.accent, t.fg_strong, 0.14);
        assert_eq!(m.hex(), format!("{}ff", hex_of("accent-hover")), "mix_srgb == --accent-hover byte-space");
        set_mode(false);
        assert_eq!(hex_of("bg-log-current-branch"), "#eff4fd", "8% accent over white bg-app");
        let q = |x: f32| (rune::color::srgb_encode(x) * 255.0).round() as i32;
        let hv = lookup("accent-hover");
        let got = [q(hv.r), q(hv.g), q(hv.b)];
        assert!(
            (got[0] - 48).abs() <= 1 && (got[1] - 97).abs() <= 1 && (got[2] - 194).abs() <= 1,
            "light accent-hover byte-lane {got:?} vs (48, 97, 194)"
        );
        assert_eq!(hex_of("bg-button-primary-hover"), hex_of("accent-hover"), "var loop lands on the mix");
        // parser-level arms (fixed tables, no mode dependency):
        let empty: Vec<(String, Color)> = Vec::new();
        assert_eq!(
            parse_color_mix("color-mix(in oklab, #ff0000 50%, #0000ff)", &empty),
            None,
            "only in srgb present/counted"
        );
        assert_eq!(
            parse_color_mix("color-mix(in srgb, hsl(230, 8%, 24%) 5%, #ffffff)", &empty),
            None,
            "no hsl operand support (never counted)"
        );
        assert_eq!(
            parse_color_mix("color-mix(in srgb, #3871e1 86%, #dfe1e5)", &empty).map(|c| c.hex()).as_deref(),
            Some("#4f81e2ff")
        );
        assert_eq!(
            parse_color_mix("color-mix(in srgb, #000000, #ffffff 25%)", &empty).map(|c| c.hex()).as_deref(),
            Some("#404040ff"),
            "one-sided pct = complement"
        );
        set_mode(true);
    }

    /// §4.3 reduction, proven: `color-mix(in srgb, X p%, transparent)` == `X.alpha(p)` — the
    /// parsed accent-soft equals the old fake on the byte lane (pixels move 0) and the helper
    /// keeps the source RGB with alpha = the mix weight when the far side is transparent.
    #[test]
    fn h17b_transparent_side_reduces_to_the_old_alpha_fake() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        let t = tokens();
        let old = t.accent.alpha(0.16);
        let q = |x: f32| (rune::color::srgb_encode(x) * 255.0).round() as u32;
        assert_eq!(
            (q(t.accent_soft.r), q(t.accent_soft.g), q(t.accent_soft.b), t.accent_soft.a),
            (q(old.r), q(old.g), q(old.b), old.a),
            "accent-soft == the old .alpha(0.16) fake (byte lane)"
        );
        assert_eq!(hex_of("accent-soft"), hex_of("accent"), "same RGB; alpha is the mix weight");
        // 0.75 is an exact binary fraction: w1*255 = 191.25 -> 191 = 0xbf, no float-boundary risk.
        let m = mix_srgb(Color::srgb_u8(0x80, 0x40, 0x20), Color::TRANSPARENT, 0.25);
        assert_eq!(m.a, 0.75, "transparent side contributes nothing to alpha");
        assert_eq!(m.hex(), "#804020bf", "premultiplied mix over a zero side keeps X verbatim");
        assert_eq!(
            mix_srgb(Color::TRANSPARENT, Color::TRANSPARENT, 0.5),
            Color::TRANSPARENT,
            "zero alpha never divides"
        );
        set_mode(true);
    }

    /// R-3 drift proof (the reason the repair is load-bearing): the OLD `Color::mix` lane lerps
    /// LINEAR fields, so its hover is NOT the CSS byte-space token — 24 sRGB units apart on red
    /// (79.38 vs ~103). A collapse here would mean 17a-style gamma regression came back.
    #[test]
    fn h17b_linear_mix_lane_drifts_from_the_token() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        let t = tokens();
        let q = |x: f32| (rune::color::srgb_encode(x) * 255.0).round() as i32;
        let old_lane = t.accent.mix(t.fg_strong, 0.14);
        let spec = t.accent_hover;
        let d = (q(old_lane.r) - q(spec.r)).abs();
        assert!(d >= 8, "linear-lane red byte {d} from the spec mix — drift not corrected");
        assert_ne!(old_lane.hex()[..7].to_string(), hex_of("accent-hover"), "the two lanes are visibly distinct");
        set_mode(true);
    }

    /// STATE #11 CLOSED: the scrim is the parsed BLACK rgba veil in BOTH palettes
    /// (tokens.css:313 dark .45 / :666 light .16 — the dumps read #00000073/#00000029) and the
    /// kit wiring feeds exactly that into `Palette::scrim`, the lane ~25 `.fill(k.c.scrim)`
    /// modal sites paint. The pre-fix fake (`bg_popup.alpha(0.6)`, a light-family wash that
    /// BRIGHTENED dialogs) is gone — polarity verified live via PNG in the A/B (results.json).
    #[test]
    fn h17b_scrim_is_the_black_veil() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_mode(true);
        assert_eq!(
            (lookup("bg-scrim").r, lookup("bg-scrim").g, lookup("bg-scrim").b),
            (0.0, 0.0, 0.0),
            "black family (0 is an srgb_decode fixed point)"
        );
        assert_eq!(lookup("bg-scrim").hex(), "#00000073", "dark a=.45");
        assert_eq!(tokens().scrim, lookup("bg-scrim"));
        set_mode(false);
        assert_eq!(lookup("bg-scrim").hex(), "#00000029", "light a=.16");
        assert_eq!(hex_of("bg-scrim"), "#000000", "hex_of lane sees the black RGB");
        set_mode(true);
        let kit = gitrune_theme().kit(&rune_kit::KitEnv::new(true));
        assert_eq!(kit.c.scrim, tokens().scrim, "Palette::scrim = --bg-scrim");
        assert_ne!(kit.c.scrim, tokens().bg_popup.alpha(0.6), "the inverted light wash is retired");
        set_mode(true);
    }

    /// HF23 (EDDIT #1): every parsed `--syn-*` lane is the block's literal, BOTH palettes — the
    /// four hf13-era graph lanes plus the 24 tokens `syntax_theme` maps (incl. `--syn-param`,
    /// parsed-but-unmapped). Read through the PINNED per-mode tables (`colors(dark)` +
    /// `tokens_for`), so no live `is_dark()` read is involved: an unguarded palette flip by a
    /// concurrent test can no longer poison a bundle or a lookup (the parallel-suite flake).
    /// A token a rename dropped would be absent/TRANSPARENT and fail the equality.
    #[test]
    fn h23_syn_family_parses_in_both_palettes() {
        let _g = THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // (token, dark tokens.css:111-166, light :516-570)
        let family = [
            ("syn-keyword", "#cf8e6d", "#0033b3"),
            ("syn-string", "#6aab73", "#067d17"),
            ("syn-type", "#bcbec4", "#000000"),
            ("syn-function", "#56a8f5", "#00627a"),
            ("syn-function-call", "#bcbec4", "#080808"),
            ("syn-comment", "#7a7e85", "#8c8c8c"),
            ("syn-doc-comment", "#5f826b", "#8c8c8c"),
            ("syn-docstring", "#5f826b", "#067d17"),
            ("syn-annotation", "#b3ae60", "#9e880d"),
            ("syn-decorator", "#b3ae60", "#9e880d"),
            ("syn-number", "#2aacb8", "#1750eb"),
            ("syn-punct", "#bcbec4", "#080808"),
            ("syn-variable", "#bcbec4", "#080808"),
            ("syn-global", "#bcbec4", "#080808"),
            ("syn-namespace", "#bcbec4", "#080808"),
            ("syn-param", "#bcbec4", "#080808"),
            ("syn-property", "#c77dbb", "#871094"),
            ("syn-constant", "#c77dbb", "#871094"),
            ("syn-builtin", "#8888c6", "#000080"),
            ("syn-self", "#94558d", "#94558d"),
            ("syn-escape", "#cf8e6d", "#0037a6"),
            ("syn-regexp", "#42c3d4", "#264eff"),
            ("syn-tag", "#d5b778", "#0033b3"),
            ("syn-attribute", "#bcbec4", "#174ad4"),
            ("syn-link", "#548af7", "#006dcc"),
            ("syn-markup-heading", "#cf8e6d", "#871094"),
            ("syn-markup-code", "#6aab73", "#067d17"),
            ("syn-invalid", "#f75464", "#f50000"),
        ];
        assert_eq!(family.len(), 28, "4 hf13-era lanes + 24 parsed this wave");
        // Pinned lookups: the per-mode tables, never the global is_dark().
        let dark_tab = colors(true);
        let light_tab = colors(false);
        for (name, d, l) in family {
            assert_eq!(
                get(dark_tab, name).unwrap_or(Color::TRANSPARENT),
                rune::hex(d).expect("dark literal"),
                "dark {name} = {d}"
            );
            assert_eq!(
                get(light_tab, name).unwrap_or(Color::TRANSPARENT),
                rune::hex(l).expect("light literal"),
                "light {name} = {l}"
            );
        }
        // The Tokens mirror of the same lanes (what syntax_theme() consumes), both palettes,
        // via the pinned bundles + the same tables they were built from:
        let t = tokens_for(true);
        assert_eq!(t.syn_keyword, get(dark_tab, "syn-keyword").unwrap());
        assert_eq!(t.syn_invalid, get(dark_tab, "syn-invalid").unwrap());
        assert_eq!(t.syn_markup_code, get(dark_tab, "syn-markup-code").unwrap());
        let lt = tokens_for(false);
        assert_eq!(lt.syn_keyword, get(light_tab, "syn-keyword").unwrap());
        assert_eq!(lt.syn_invalid, get(light_tab, "syn-invalid").unwrap());
        assert_eq!(lt.syn_markup_code, get(light_tab, "syn-markup-code").unwrap());
    }
}
