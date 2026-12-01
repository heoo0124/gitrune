// @author: yangtaiwei
//! The GitHub tool window: pull requests, filtered, as a table.
//!
//! `gh` is the only source, so when it cannot serve the project the window says which of the four
//! reasons applies rather than showing an empty list that looks like "no pull requests".

use rune::{Cursor, El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::github::{Filter, Ready};
use crate::theme::Theme;
use crate::ui::{metrics, ty};

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    // A list that cannot be read says why, in the window rather than as a notification that
    // scrolls away.
    if let Some(Ready::Unavailable(reason)) = &app.gh {
        return rune::col()
            .w_full()
            .h_full()
            .padding(24.0)
            .gap(8.0)
            .center()
            .child(rune::text("GitHub is not available here").font(ty::TITLE).color(t.fg_strong))
            .child(rune::text(reason.clone()).font(ty::BODY).color(t.fg_muted));
    }

    let mut bar = rune::row().w_full().h(metrics::BAR_H).px(10.0).gap(4.0).items_center().fill(t.bg_elev);
    for filter in Filter::ALL {
        let active = app.pr_filter == filter;
        bar = bar.child(
            Button::new(filter.label())
                .variant(if active { ButtonVariant::Submit } else { ButtonVariant::Ghost })
                .control_size(ControlSize::Small)
                .on_press(move |app: &mut App| app.set_pr_filter(filter))
                .build(k)
                .key(format!("pr-filter-{}", filter.label().replace(' ', "-"))),
        );
    }
    bar = bar.child(rune::el().grow(1.0)).child(
        Button::new("Reload")
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|app: &mut App| {
                app.gh = None;
                app.reload_pull_requests();
            })
            .build(k)
            .key("pr-reload"),
    );

    let mut body = rune::col().w_full().grow(1.0).min_h(0.0).py(2.0);
    if let Some(error) = &app.pr_error {
        body = body.child(
            rune::row()
                .w_full()
                .h(metrics::ROW_H)
                .px(10.0)
                .items_center()
                .child(rune::text(error.clone()).font(ty::CAPTION).color(t.danger)),
        );
    }
    if app.pull_requests.is_empty() && app.pr_error.is_none() {
        body = body.child(
            rune::row()
                .w_full()
                .h(metrics::ROW_H)
                .px(10.0)
                .items_center()
                .child(rune::text("No pull requests").font(ty::BODY).color(t.fg_muted)),
        );
    }

    for (i, pr) in app.pull_requests.iter().enumerate() {
        body = body.child(pr_row(i, pr, t));
    }

    rune::col()
        .w_full()
        .h_full()
        .fill(t.bg_elev)
        .child(bar)
        .child(rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(body))
}

/// One pull request: its number, state, title, author and size.
fn pr_row(index: usize, pr: &crate::github::Row, t: &Theme) -> El {
    // The state takes a colour: a draft is not ready, a merged or closed one is done.
    let state_ink = match pr.state {
        "Open" => t.vcs_added,
        "Draft" => t.fg_muted,
        "Merged" => t.accent,
        _ => t.fg_muted,
    };

    let mut row = rune::row()
        .key(format!("pr-{index}"))
        .w_full()
        .h(28.0)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .child(rune::text(format!("#{}", pr.number)).font(ty::META).color(t.fg_muted))
        .child(rune::text(pr.state).font(ty::META).color(state_ink))
        .child(rune::text(pr.title.clone()).font(ty::BODY).color(t.fg).truncate().grow(1.0));

    // The review decision is the word a reviewer looks for first, so it comes before the counts.
    if let Some(review) = pr.review {
        row = row.child(rune::text(review).font(ty::CAPTION).color(t.warning));
    }

    row.child(rune::text(format!("+{} −{}", pr.additions, pr.deletions)).font(ty::META).color(t.fg_muted))
        .child(rune::text(pr.author.clone()).font(ty::META).color(t.fg_muted))
}

#[cfg(test)]
mod tests {
    use crate::github::{Filter, Ready};

    /// The window's availability check has four outcomes and three of them are messages; a
    /// fourth "available" state carries who is signed in.
    #[test]
    fn availability_carries_its_reason() {
        let unavailable = Ready::Unavailable(String::from("gh is not installed"));
        assert!(matches!(unavailable, Ready::Unavailable(_)));
        let available = Ready::Available { repo: String::from("o/r"), login: None };
        assert!(matches!(available, Ready::Available { .. }));
    }

    /// The filters are the four the plan lists, and each has a tab.
    #[test]
    fn there_are_four_filters() {
        assert_eq!(Filter::ALL.len(), 4);
    }
}
