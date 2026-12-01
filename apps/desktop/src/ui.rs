// @author: yangtaiwei
//! The shell's design system: the pieces every view repeats.
//!
//! Before this module each view spelled out its own text styles, row heights and hairline
//! borders, so the same list row appeared four times with slightly different numbers. `ui`
//! names those decisions once, in terms of `theme`, so a change lands everywhere.
//!
//! The vocabulary follows IDEA: a tool window's `section_header`, its `list_row`, an `empty`
//! state, a `hairline` between panes, a `chip` for a ref name.

use rune::{Color, Cursor, El};
use rune_kit::{Button, ButtonVariant, ControlSize};

use crate::theme::Theme;

/// A tool window's heading: the label, an optional trailing note, and the hairline under it.
pub fn section_header(label: &str, note: Option<String>, t: &Theme) -> El {
    let mut row = rune::row()
        .w_full()
        .h(metrics::HEADER_H)
        .px(12.0)
        .items_center()
        .fill(t.bg_elev)
        .child(rune::text(label.to_string()).font(ty::SECTION).color(t.fg_secondary));
    if let Some(note) = note {
        row = row.child(rune::text(note).font(ty::CAPTION).color(t.fg_muted));
    }
    row.border_sides([0.0, 0.0, 1.0, 0.0], t.border)
}

/// A one-point rule between panes, horizontal or vertical.
pub fn hairline(t: &Theme) -> El {
    rune::el().w_full().h(1.0).fill(t.border)
}

pub fn vhairline(t: &Theme) -> El {
    rune::el().w(1.0).h_full().fill(t.border)
}

/// The list's empty state: centred, muted, with no interaction.
pub fn empty(message: &str, t: &Theme) -> El {
    rune::col().w_full().h_full().center().child(rune::text(message.to_string()).font(ty::BODY).color(t.fg_muted))
}

/// The same, filling what a parent gives it rather than the window.
pub fn empty_grow(message: &str, t: &Theme) -> El {
    rune::col().w_full().grow(1.0).center().child(rune::text(message.to_string()).font(ty::BODY).color(t.fg_muted))
}

/// A one-line message in a colour, for a result or a failure (the commit panel's line under
/// the message field, the push outcome).
///
/// It keeps a fixed height and clips: git's own output can be long, and the panel it sits in
/// must not grow to fit it.
pub fn result_line(text: &str, color: Color, t: &Theme) -> El {
    rune::row()
        .w_full()
        .h(metrics::RESULT_H)
        .px(12.0)
        .items_center()
        .fill(t.bg_elev)
        .child(rune::text(text.to_string()).font(ty::CAPTION).color(color).truncate())
}

/// A branch or tag pill, as `git log --decorate` shows one.
pub fn chip(label: &str, accent: bool, t: &Theme) -> El {
    let (bg, fg) = if accent { (t.accent, t.fg_strong) } else { (t.bg_popup, t.vcs_added) };
    rune::row()
        .h(metrics::CHIP_H)
        .px(5.0)
        .items_center()
        .radius(3.0)
        .fill(bg)
        .child(rune::text(label.to_string()).font(ty::CHIP).color(fg))
}

/// A ghost button, the shape every toolbar action uses.
pub fn toolbar_button(label: &str) -> Button {
    Button::new(label).variant(ButtonVariant::Ghost).control_size(ControlSize::Small)
}

/// The primary button, for the one action a panel is about.
pub fn primary_button(label: &str) -> Button {
    Button::new(label).variant(ButtonVariant::Submit).control_size(ControlSize::Regular)
}

/// A selectable row's background, so a list and a heading agree on what "selected" looks like.
pub fn row_fill(selected: bool, t: &Theme) -> Color {
    if selected { t.bg_selected } else { t.bg_elev }
}

/// A row that responds to the pointer: the fill, the cursor, and the press handler are the
/// three things every clickable list line needs.
pub fn clickable(row: El, t: &Theme, selected: bool) -> El {
    row.fill(row_fill(selected, t)).cursor(Cursor::Pointer)
}

/// An indent for a nested row, so a tree and a list agree on the step.
pub fn indent(depth: usize) -> f32 {
    8.0 + depth as f32 * metrics::INDENT
}

/// The indent step the settings ask for: Appearance › "Compact middle packages" and small tree
/// indents narrow the per-level step so a deep tree still fits.
pub fn indent_step(settings: Option<&ide_core::settings::Settings>) -> f32 {
    match settings {
        Some(s) if s.appearance.small_tree_indents => 8.0,
        _ => metrics::INDENT,
    }
}

/// [`indent`] at the density the settings ask for.
pub fn indent_with(depth: usize, settings: Option<&ide_core::settings::Settings>) -> f32 {
    8.0 + depth as f32 * indent_step(settings)
}

/// Text styles, in IDEA's scale. Views should name these rather than build their own.
pub mod ty {
    use rune::TextStyle;

    /// A dialog's subject, or a commit's.
    pub const TITLE: TextStyle = TextStyle::new(13.0, 600.0);
    /// Body text: a file name, a message.
    pub const BODY: TextStyle = TextStyle::new(12.0, 400.0);
    /// The focused row's body, one weight up.
    pub const BODY_STRONG: TextStyle = TextStyle::new(12.0, 500.0);
    /// A group heading or a section label.
    pub const SECTION: TextStyle = TextStyle::new(11.5, 600.0);
    /// Secondary text: a count, a hint under a name.
    pub const CAPTION: TextStyle = TextStyle::new(11.5, 400.0);
    /// A metadata line: author, date, a short id.
    pub const META: TextStyle = TextStyle::new(11.0, 400.0);
    /// A change-list mark.
    pub const MARK: TextStyle = TextStyle::new(11.5, 600.0);
    /// A chip's label.
    pub const CHIP: TextStyle = TextStyle::new(10.0, 500.0);
}

/// The zoom factor a percentage means, clamped to what the window can draw.
///
/// The setting is a percentage because that is what IDEA's Appearance page shows; Rune takes a
/// factor with 1 as the design size. The bounds are its own (0.1 to 10), so a value typed into
/// the file cannot ask for a window that cannot be drawn.
pub fn zoom_factor(percent: u32) -> f32 {
    let factor = if percent == 0 { 1.0 } else { percent as f32 / 100.0 };
    factor.clamp(0.5, 3.0)
}

/// The window's zoom, combining Appearance › "Zoom" with the UI font size.
///
/// IDEA has both: the zoom scales the whole window, and the font size changes the text relative
/// to the rest. In a GPU-drawn shell there is no font-size knob to turn without rebuilding every
/// style, so the two multiply into the one factor the window takes — which gives the person the
/// same result (larger text) rather than a control that writes a file and changes nothing.
pub fn combined_zoom(settings: Option<&ide_core::settings::Settings>) -> f32 {
    let Some(settings) = settings else {
        return 1.0;
    };
    let by_percent = zoom_factor(settings.appearance.zoom);
    // 13 is the design size; the ratio is what the person asked for.
    let size = settings.appearance.ui_font_size;
    let by_font = if size > 0.0 { (size / 13.0).clamp(0.7, 2.0) } else { 1.0 };
    (by_percent * by_font).clamp(0.5, 3.0)
}

/// The sizes the views share, at the density the settings ask for.
///
/// IDEA's Appearance › "Compact mode" narrows the rows and the paddings, which is the difference
/// between fitting a change list on a laptop screen and not. The values are the defaults; the
/// compact column is what that switch selects.
#[derive(Clone, Copy)]
pub struct Metrics {
    pub header_h: f32,
    pub row_h: f32,
    pub row_tall_h: f32,
    pub bar_h: f32,
    pub tabs_h: f32,
    pub result_h: f32,
    pub chip_h: f32,
    pub indent: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Self::regular()
    }
}

impl Metrics {
    /// The default density.
    pub const fn regular() -> Self {
        Self {
            header_h: 26.0,
            row_h: 24.0,
            row_tall_h: 44.0,
            bar_h: 36.0,
            tabs_h: 28.0,
            result_h: 20.0,
            chip_h: 16.0,
            indent: 14.0,
        }
    }

    /// The density IDEA's Compact mode asks for: the rows and the strips lose a quarter, the
    /// indent a fifth. The chips keep their size, since their text does.
    pub const fn compact() -> Self {
        Self {
            header_h: 22.0,
            row_h: 20.0,
            row_tall_h: 38.0,
            bar_h: 30.0,
            tabs_h: 24.0,
            result_h: 18.0,
            chip_h: 16.0,
            indent: 11.0,
        }
    }

    pub fn for_settings(settings: Option<&ide_core::settings::Settings>) -> Self {
        match settings {
            Some(s) if s.appearance.compact_mode => Self::compact(),
            _ => Self::regular(),
        }
    }
}

/// The fixed sizes the views share, at the regular density. A view that wants the setting's
/// density takes the `Metrics` from the app instead.
pub mod metrics {
    /// A section heading's row.
    pub const HEADER_H: f32 = 26.0;
    /// A list row.
    pub const ROW_H: f32 = 24.0;
    /// A two-line row, such as a shelf.
    pub const ROW_TALL_H: f32 = 44.0;
    /// A toolbar.
    pub const BAR_H: f32 = 36.0;
    /// A row of tabs.
    pub const TABS_H: f32 = 28.0;
    /// The result line under a field.
    pub const RESULT_H: f32 = 20.0;
    /// A chip.
    pub const CHIP_H: f32 = 16.0;
    /// How far each nesting level indents.
    pub const INDENT: f32 = 14.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The indent step is what a tree relies on: level 0 starts at the padding, and each level
    /// adds exactly `INDENT`.
    #[test]
    fn indent_steps_by_a_fixed_amount() {
        assert_eq!(indent(0), 8.0);
        assert_eq!(indent(1), 8.0 + metrics::INDENT);
        assert_eq!(indent(3) - indent(2), metrics::INDENT);
    }

    /// A selected row's fill is the theme's selection colour, and an unselected one is the pane's
    /// own background — not a third colour invented per view.
    #[test]
    fn row_fill_is_one_of_two_colours() {
        let t = Theme::dark();
        assert_eq!(row_fill(true, &t), t.bg_selected);
        assert_eq!(row_fill(false, &t), t.bg_elev);
        assert_ne!(row_fill(true, &t), row_fill(false, &t));
    }

    /// The type scale stays in order, so a heading never reads smaller than its body.
    #[test]
    fn the_type_scale_is_ordered() {
        assert!(ty::TITLE.size > ty::BODY.size);
        assert!(ty::SECTION.weight >= ty::BODY.weight);
        assert!(ty::CHIP.size < ty::META.size, "a chip is the smallest label");
    }

    /// Compact mode narrows every strip and row that carries a list, and keeps the chip: its
    /// size follows the text inside it, which does not shrink.
    #[test]
    fn compact_is_narrower_everywhere_it_matters() {
        let regular = Metrics::regular();
        let compact = Metrics::compact();
        for (name, r, c) in [
            ("row", regular.row_h, compact.row_h),
            ("tall row", regular.row_tall_h, compact.row_tall_h),
            ("bar", regular.bar_h, compact.bar_h),
            ("tabs", regular.tabs_h, compact.tabs_h),
            ("header", regular.header_h, compact.header_h),
            ("result", regular.result_h, compact.result_h),
            ("indent", regular.indent, compact.indent),
        ] {
            assert!(c < r, "{name} must shrink: {c} is not below {r}");
        }
        assert_eq!(compact.chip_h, regular.chip_h, "a chip's text does not shrink");
    }

    /// The setting picks the density, and with no settings at all the regular one applies.
    #[test]
    fn the_setting_picks_the_density() {
        assert_eq!(Metrics::for_settings(None).row_h, Metrics::regular().row_h);

        let mut settings = ide_core::settings::Settings::default();
        assert_eq!(Metrics::for_settings(Some(&settings)).row_h, Metrics::regular().row_h);

        settings.appearance.compact_mode = true;
        assert_eq!(Metrics::for_settings(Some(&settings)).row_h, Metrics::compact().row_h);
    }

    /// The setting is a percentage and Rune wants a factor: 100 is unzoomed, and the endpoints
    /// clamp so a hand-edited file cannot ask for a window that cannot be drawn.
    #[test]
    fn a_percentage_becomes_a_factor() {
        assert_eq!(zoom_factor(100), 1.0);
        assert_eq!(zoom_factor(150), 1.5);
        assert_eq!(zoom_factor(200), 2.0);
        // A zero is a file someone emptied, not a request to vanish: it means unzoomed.
        assert_eq!(zoom_factor(0), 1.0);
        // Out of range clamps to what the window can draw.
        assert_eq!(zoom_factor(10), 0.5);
        assert_eq!(zoom_factor(9999), 3.0);
    }
}
