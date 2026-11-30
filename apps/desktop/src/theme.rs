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
