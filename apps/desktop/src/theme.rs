// @author: yangtaiwei
//! GitRune's colours, taken verbatim from `src/styles/tokens.css` so the Rune shell and the
//! Tauri shell look like the same product.

use rune::Color;

/// The dark appearance, which is what GitRune ships as its default.
pub struct Theme {
    /// `--bg-app`: the window and the diff background.
    pub bg_app: Color,
    /// `--bg-elev`: tool window chrome, the change list, the commit panel.
    pub bg_elev: Color,
    /// `--bg-hover`: a row under the pointer.
    pub bg_hover: Color,
    /// `--bg-selected`: the selected row in the change list.
    pub bg_selected: Color,
    /// `--border`: the hairline between panes.
    pub border: Color,
    /// `--border-strong`: a field's own border.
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
    /// `--danger`: a failed commit-message check.
    pub danger: Color,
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
        };
        t.bg_app = c("#191a1c", white);
        t.bg_elev = c("#212326", white);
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
}
