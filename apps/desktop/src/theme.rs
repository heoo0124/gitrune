// @author: yangtaiwei
//! GitRune's colours, taken verbatim from `src/styles/tokens.css` so the Rune shell and the
//! Tauri shell look like the same product.
//!
//! `kit()` recolours `rune-kit`'s controls — buttons, checkboxes, menus — to the same palette,
//! so a popup or a checkbox is GitRune's grey rather than the design system's default.

use rune::Color;
use rune_kit::Kit;

/// The dark appearance, which is what GitRune ships as its default.
pub struct Theme {
    /// `--bg-app`: the window and the diff background.
    pub bg_app: Color,
    /// `--bg-elev`: tool window chrome, the change list, the commit panel.
    pub bg_elev: Color,
    /// `--bg-popup`: menus and popups.
    pub bg_popup: Color,
    /// `--bg-hover`: a row under the pointer.
    pub bg_hover: Color,
    /// `--bg-selected`: the selected row in the change list.
    pub bg_selected: Color,
    /// `--border`: the hairline between panes.
    pub border: Color,
    /// `--border-strong`: a field's own border, and a popup's.
    pub border_strong: Color,
    /// `--fg-strong`: the selected row's text.
    pub fg_strong: Color,
    /// `--fg`: body text.
    pub fg: Color,
    /// `--fg-secondary`: labels and file names.
    pub fg_secondary: Color,
    /// `--fg-muted`: hints and placeholders.
    pub fg_muted: Color,
    /// `--fg-faint`: the least important text, such as a hint on the welcome screen.
    pub fg_faint: Color,
    /// The syntax colours, `--syn-*` in `tokens.css`: IDEA's Islands scheme, which is what the
    /// old editor coloured code with. A token the theme does not name draws in `fg`.
    pub syntax: Vec<(&'static str, Color)>,
    /// `--accent`: the brand blue, used for the primary button.
    pub accent: Color,
    /// `--vcs-*`: the change-list marks.
    pub vcs_modified: Color,
    pub vcs_added: Color,
    pub vcs_untracked: Color,
    /// `--danger`: a failed commit-message check, and a destructive menu item.
    pub danger: Color,
    /// `--link`, `--success` and `--warning`: the commit graph's lane colours.
    pub link: Color,
    pub success: Color,
    pub warning: Color,
}

/// Parses one of `tokens.css`'s hex values; `fallback` stands in for a typo.
fn c(hex: &str, fallback: Color) -> Color {
    rune::color::hex(hex).unwrap_or(fallback)
}

impl Theme {
    pub fn dark() -> Self {
        let white = rune::color::hex("#ffffff").expect("white is a colour");
        let mut t = Theme {
            bg_app: white,
            bg_elev: white,
            bg_popup: white,
            bg_hover: white,
            bg_selected: white,
            border: white,
            border_strong: white,
            fg_strong: white,
            fg: white,
            fg_secondary: white,
            fg_muted: white,
            fg_faint: white,
            syntax: Vec::new(),
            accent: white,
            vcs_modified: white,
            vcs_added: white,
            vcs_untracked: white,
            danger: white,
            link: white,
            success: white,
            warning: white,
        };
        t.bg_app = c("#191a1c", white);
        t.bg_elev = c("#212326", white);
        t.bg_popup = c("#26282c", white);
        t.bg_hover = c("#2e2f30", white);
        t.bg_selected = c("#2a4371", white);
        t.border = c("#26282c", white);
        t.border_strong = c("#40434a", white);
        t.fg_strong = c("#dfe1e5", white);
        t.fg = c("#d1d3d9", white);
        t.fg_secondary = c("#9fa2a8", white);
        t.fg_muted = c("#8c8f95", white);
        t.fg_faint = c("#5f6269", white);
        // Islands Dark, the scheme the old editor used in dark mode.
        t.syntax = vec![
            ("keyword", c("#cf8e6d", white)),
            ("string", c("#6aab73", white)),
            ("comment", c("#7a7e85", white)),
            ("function", c("#56a8f5", white)),
            ("number", c("#2aacb8", white)),
            ("type", c("#bcbec4", white)),
            ("variable", c("#bcbec4", white)),
            ("property", c("#c77dbb", white)),
            ("constant", c("#c77dbb", white)),
            ("operator", c("#bcbec4", white)),
            ("punctuation", c("#bcbec4", white)),
            ("tag", c("#d5b778", white)),
            ("attribute", c("#bcbec4", white)),
            ("escape", c("#cf8e6d", white)),
            ("regexp", c("#42c3d4", white)),
            ("builtin", c("#8888c6", white)),
            ("label", c("#94558d", white)),
        ];
        t.accent = c("#3871e1", white);
        t.vcs_modified = c("#70aeff", white);
        t.vcs_added = c("#73bd79", white);
        t.vcs_untracked = c("#e88f89", white);
        t.danger = c("#f57e84", white);
        t.link = c("#71a1fe", white);
        t.success = c("#6db083", white);
        t.warning = c("#d59637", white);
        t
    }

    /// The light appearance, `Islands Light`, read from the same `tokens.css` block.
    pub fn light() -> Self {
        let black = rune::color::hex("#000000").expect("black is a colour");
        let mut t = Theme {
            bg_app: black,
            bg_elev: black,
            bg_popup: black,
            bg_hover: black,
            bg_selected: black,
            border: black,
            border_strong: black,
            fg_strong: black,
            fg: black,
            fg_secondary: black,
            fg_muted: black,
            fg_faint: black,
            syntax: Vec::new(),
            accent: black,
            vcs_modified: black,
            vcs_added: black,
            vcs_untracked: black,
            danger: black,
            link: black,
            success: black,
            warning: black,
        };
        t.bg_app = c("#ffffff", black);
        t.bg_elev = c("#f7f8f9", black);
        t.bg_popup = c("#ffffff", black);
        t.bg_hover = c("#ededed", black);
        t.bg_selected = c("#d0dffe", black);
        t.border = c("#e9eaee", black);
        t.border_strong = c("#d1d3d9", black);
        t.fg_strong = c("#000000", black);
        t.fg = c("#000000", black);
        t.fg_secondary = c("#5f6269", black);
        t.fg_muted = c("#818594", black);
        t.fg_faint = c("#73767c", black);
        // Islands Light.
        t.syntax = vec![
            ("keyword", c("#0033b3", black)),
            ("string", c("#067d17", black)),
            ("comment", c("#8c8c8c", black)),
            ("function", c("#00627a", black)),
            ("number", c("#1750eb", black)),
            ("type", c("#000000", black)),
            ("variable", c("#000000", black)),
            ("property", c("#871094", black)),
            ("constant", c("#871094", black)),
            ("operator", c("#000000", black)),
            ("punctuation", c("#000000", black)),
            ("tag", c("#0033b3", black)),
            ("attribute", c("#000000", black)),
            ("escape", c("#0033b3", black)),
            ("regexp", c("#0d5c5c", black)),
            ("builtin", c("#3300bb", black)),
            ("label", c("#871094", black)),
        ];
        t.accent = c("#3871e1", black);
        t.link = c("#2f5eb9", black);
        t.success = c("#338555", black);
        t.warning = c("#a56906", black);
        t.danger = c("#c54e58", black);
        t.vcs_modified = c("#0033b3", black);
        t.vcs_added = c("#067d17", black);
        t.vcs_untracked = c("#c54e58", black);
        t
    }

    /// The appearance a settings value names: `Light` picks the light one, anything else the
    /// dark one, which is GitRune's default.
    pub fn for_setting(theme: Option<&str>) -> Self {
        match theme {
            Some(name) if name.eq_ignore_ascii_case("light") => Self::light(),
            _ => Self::dark(),
        }
    }

    /// Whether this is the light appearance, for the controls that have to know.
    pub fn is_light(&self) -> bool {
        // `bg_app` is white in one and near-black in the other, so its green channel decides.
        self.bg_app.g > 0.5
    }

    /// The colour of a change-list mark: IDEA tints the letter by the change kind.
    pub fn mark_color(&self, mark: char) -> Color {
        match mark {
            'A' => self.vcs_added,
            '?' => self.vcs_untracked,
            'D' => self.fg_muted,
            _ => self.vcs_modified,
        }
    }

    /// `rune-kit`'s controls in GitRune's colours.
    ///
    /// The starting point is the design system's own dark kit, so every field the theme does not
    /// name keeps a sane value; the surfaces, text and borders the shell actually sees are then
    /// replaced. Building it per frame is cheap (a `Clone` of a token struct) and keeps the kit
    /// from outliving a theme change.
    pub fn kit(&self) -> Kit {
        let mut k = rune_kit::Kit::neutral(true);
        let c = &mut k.c;
        // Surfaces: the window, the tool windows and popups.
        c.page = self.bg_app;
        c.bg_base = self.bg_elev;
        c.bg_deep = self.bg_app;
        // `Menu` paints its surface with `layer_01` (menu/mod.rs:423), so that is the popup
        // colour, and the deeper layers are the popup's own raised steps.
        c.layer_01 = self.bg_popup;
        c.layer_02 = self.bg_popup;
        c.layer_03 = self.bg_popup;
        c.layer_04 = self.bg_popup;
        // Text: the three greys `tokens.css` names, plus the accent.
        c.text_base = self.fg;
        c.text_muted = self.fg_secondary;
        c.text_faint = self.fg_muted;
        c.text_accent = self.accent;
        // Borders: the hairline and the stronger field edge.
        c.border_base = self.border;
        c.border_muted = self.border_strong;
        c.border_strong = self.border_strong;
        // The pointer's overlays.
        c.hover = self.bg_hover;
        c.pressed = self.bg_hover;
        // Buttons: the primary is GitRune's brand blue.
        c.bg_accent = self.accent;
        c.bg_contrast = self.accent;
        c.bg_button_neutral = self.bg_popup;
        // A popup's edge and the menu's own surface.
        c.scrim = rune::color::hex("#00000055").unwrap_or(self.bg_app);
        k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two appearances differ where it matters: a light window's background is light and a
    /// dark one's is not, which is what `is_light` and every control's contrast depend on.
    #[test]
    fn the_two_appearances_are_distinct() {
        let dark = Theme::dark();
        let light = Theme::light();
        assert!(!dark.is_light());
        assert!(light.is_light());
        assert_ne!(dark.bg_app, light.bg_app);
        assert_ne!(dark.fg, light.fg);
    }

    /// A settings value names the appearance; anything unrecognised is the default, which is
    /// dark, so a typo in the file does not leave the window invisible.
    #[test]
    fn for_setting_falls_back_to_dark() {
        assert!(Theme::for_setting(Some("Light")).is_light());
        assert!(Theme::for_setting(Some("light")).is_light(), "case does not matter");
        assert!(!Theme::for_setting(Some("Dark")).is_light());
        assert!(!Theme::for_setting(Some("nonsense")).is_light());
        assert!(!Theme::for_setting(None).is_light());
    }

    /// A mark's colour distinguishes the change kinds, which is what the letter alone cannot do
    /// at a glance.
    #[test]
    fn marks_are_coloured_by_kind() {
        let t = Theme::dark();
        assert_ne!(t.mark_color('M'), t.mark_color('A'));
        assert_ne!(t.mark_color('A'), t.mark_color('?'));
        // Every appearance still tells modified from added.
        let light = Theme::light();
        assert_ne!(light.mark_color('M'), light.mark_color('A'));
    }
}
