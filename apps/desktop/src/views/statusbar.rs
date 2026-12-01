// @author: yangtaiwei
//! The status bar: the branch, what the shell last did, and any failure that needs attention.
//!
//! IDEA puts these along the window's bottom edge. Reading them from `notifications::Centre`
//! rather than from the panel's own `notice` slot means a failure is still visible after a later
//! success has replaced it.

use rune::{El, TextStyle};
use rune_kit::Kit;

use crate::app::App;
use crate::notifications::Level;
use crate::theme::Theme;

const BAR_H: f32 = 22.0;

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let _ = k;
    let mut bar = rune::row()
        .key("status-bar")
        .w_full()
        .h(BAR_H)
        .px(10.0)
        .gap(10.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(rune::text(app.current_branch()).font(TextStyle::new(11.0, 500.0)).color(t.vcs_added));

    // What the shell last did: the newest notice in muted text, or a failure in the danger
    // colour, which stays until something replaces it.
    if let Some(error) = app.centre.latest_error() {
        bar = bar.child(rune::text(error.text.clone()).font(TextStyle::new(11.0, 400.0)).color(t.danger).truncate());
        if app.centre.error_count() > 1 {
            bar = bar.child(
                rune::text(format!("(+{})", app.centre.error_count() - 1))
                    .font(TextStyle::new(11.0, 400.0))
                    .color(t.danger),
            );
        }
    } else if let Some(latest) = app.centre.latest().filter(|n| n.level == Level::Info) {
        bar = bar.child(rune::text(latest.text.clone()).font(TextStyle::new(11.0, 400.0)).color(t.fg_muted).truncate());
    }

    bar.child(rune::el().grow(1.0)).child(
        rune::text(format!("{} change{}", app.changes.len(), if app.changes.len() == 1 { "" } else { "s" }))
            .font(TextStyle::new(11.0, 400.0))
            .color(t.fg_muted),
    )
}

#[cfg(test)]
mod tests {
    use crate::notifications::{Centre, Level};

    /// The bar prefers a failure over a later success: the failure is still what the user has to
    /// deal with, and the centre keeps it findable.
    #[test]
    fn a_failure_wins_over_a_later_success() {
        let mut c = Centre::default();
        c.error("push failed");
        c.info("refresh done");
        assert_eq!(c.latest_error().map(|n| n.text.as_str()), Some("push failed"));
    }

    /// With no failure, the newest info is what the bar shows.
    #[test]
    fn the_newest_info_shows_when_nothing_failed() {
        let mut c = Centre::default();
        c.info("first");
        c.info("second");
        assert_eq!(c.latest().filter(|n| n.level == Level::Info).map(|n| n.text.as_str()), Some("second"));
        assert!(c.latest_error().is_none());
    }
}
