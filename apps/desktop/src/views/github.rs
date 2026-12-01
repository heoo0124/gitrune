// @author: yangtaiwei
//! The GitHub tool window: pull requests, filtered, as a table.
//!
//! `gh` is the only source, so when it cannot serve the project the window says which of the four
//! reasons applies rather than showing an empty list that looks like "no pull requests".

use rune::{Cursor, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::github::{Filter, Ready};
use crate::theme::Theme;
use crate::ui::{Metrics, ty};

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

    let mut bar = rune::row()
        .w_full()
        .h(Metrics::for_settings(app.settings.as_ref()).bar_h)
        .px(10.0)
        .gap(4.0)
        .items_center()
        .fill(t.bg_elev);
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
    bar = bar
        .child(rune::el().grow(1.0))
        .child(
            Button::new("New Pull Request…")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.open_new_pr())
                .build(k)
                .key("pr-new"),
        )
        .child(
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
                .h(Metrics::for_settings(app.settings.as_ref()).row_h)
                .px(10.0)
                .items_center()
                .child(rune::text(error.clone()).font(ty::CAPTION).color(t.danger)),
        );
    }
    if app.pull_requests.is_empty() && app.pr_error.is_none() {
        body = body.child(
            rune::row()
                .w_full()
                .h(Metrics::for_settings(app.settings.as_ref()).row_h)
                .px(10.0)
                .items_center()
                .child(rune::text("No pull requests").font(ty::BODY).color(t.fg_muted)),
        );
    }

    for (i, pr) in app.pull_requests.iter().enumerate() {
        let number = pr.number;
        let selected = app.pr_selected == Some(number);
        body = body.child(
            pr_row(i, pr, t)
                .fill(crate::ui::row_fill(selected, t))
                .on_press(move |app: &mut App| app.select_pr(number)),
        );
    }

    let list =
        rune::col().w(560.0).h_full().fill(t.bg_elev).child(bar).child(
            rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(body),
        );

    let detail = details_pane(app, t, k);

    // With View Diff pressed the pull request's diff takes the pane beside the list, the way the
    // change list shows a working-tree file.
    let detail = if app.pr_diff_open {
        rune::col()
            .w_full()
            .h_full()
            .child(
                rune::row()
                    .w_full()
                    .h(28.0)
                    .px(10.0)
                    .items_center()
                    .fill(t.bg_elev)
                    .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
                    .child(rune::text("Files changed").font(ty::SECTION).color(t.fg_secondary).grow(1.0))
                    .child(
                        Button::new("Back")
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .on_press(|app: &mut App| app.close_pr_diff())
                            .build(k)
                            .key("pr-diff-back"),
                    ),
            )
            .child(pr_diff_pane(app, t))
    } else {
        detail
    };

    // The focused pull request beside the list, as the Log tab has its commit.
    rune::row().w_full().h_full().child(list).child(crate::ui::vhairline(t)).child(detail)
}

/// The comment box, over the diff while a line is being commented on.
pub fn comment_box(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let Some((path, line, side)) = &app.comment_target else {
        return;
    };
    let body = rune::col()
        .w_full()
        .gap(8.0)
        .child(rune::text(format!("Comment on {path}:{line} ({side})")).font(ty::CAPTION).color(t.fg_muted))
        .child(
            rune_kit::TextArea::new(&app.comment_text)
                .placeholder("What should change here?")
                .rows(3)
                .on_edit(|app: &mut App| &mut app.comment_text)
                .build(k)
                .key("comment-body"),
        )
        .child(
            rune::row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(
                    Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(|app: &mut App| app.cancel_comment())
                        .build(k)
                        .key("comment-cancel"),
                )
                .child(
                    Button::new("Comment")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .on_press(|app: &mut App| app.post_comment())
                        .build(k)
                        .key("comment-post"),
                ),
        );

    rune_kit::Dialog::new("pr-comment", "Add a line comment")
        .open(true)
        .width(560.0)
        .fit()
        .on_close(|app: &mut App| app.cancel_comment())
        .child(body)
        .build(k, layer);
}

/// One entry in the conversation: who, whether it was a review, the day, and the words.
fn comment_row(index: usize, c: &crate::github::Comment, t: &Theme) -> El {
    let mut col = rune::col()
        .key(format!("timeline-{index}"))
        .w_full()
        .py(4.0)
        .gap(2.0)
        .border_sides([0.0, 0.0, 0.0, 2.0], t.border)
        .pl(8.0)
        .child(
            rune::row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(rune::text(c.author.clone()).font(ty::META).color(t.fg_strong))
                // A review's word is the point of it, so it is coloured like the decision it is.
                .child(rune::text(c.review.unwrap_or("").to_string()).font(ty::CAPTION).color(match c.review {
                    Some("Approved") => t.vcs_added,
                    Some("Changes requested") => t.danger,
                    _ => t.fg_muted,
                }))
                .child(rune::el().grow(1.0))
                .child(rune::text(c.day.clone()).font(ty::META).color(t.fg_muted)),
        );
    // A review with no words (an approval) has nothing to draw under its header.
    if !c.body.trim().is_empty() {
        col = col.child(rune::text(c.body.clone()).font(ty::CAPTION).color(t.fg).wrap());
    }
    col
}

/// The pull request's diff, drawn by the same viewer the change list uses.
fn pr_diff_pane(app: &App, t: &Theme) -> El {
    if app.pr_diff.files().is_empty() {
        return crate::ui::empty("Reading the diff…", t);
    }
    let p = opencode_ui::palette::pal(true);
    opencode_code_view::diff::DiffViewer::new("pr-diff", |app: &App| &app.pr_diff, |app: &mut App| &mut app.pr_diff)
        // The comments already on the pull request draw under their lines, and the gutter's `+`
        // opens a box on the line it was pressed on.
        .notes(crate::pr_notes::notes())
        .sticky_headers(true)
        .whole(true)
        .build(app, p)
}

/// The focused pull request: its body, the merge box, its checks, its files and its diff button.
fn details_pane(app: &App, t: &Theme, k: &Kit) -> El {
    if app.pr_selected.is_none() {
        return crate::ui::empty("Select a pull request", t);
    }
    if let Some(error) = &app.pr_details_error {
        return crate::ui::empty(error, t);
    }
    let Some(d) = &app.pr_details else {
        return crate::ui::empty("Reading the pull request…", t);
    };

    let mut col = rune::col().w_full().grow(1.0).min_h(0.0).py(10.0).px(14.0).gap(6.0);
    // The diff is what a review starts from, so its button sits beside the title.
    col = col.child(
        rune::row()
            .w_full()
            .items_center()
            .gap(8.0)
            .child(
                rune::text(format!("#{} {}", d.number, d.title))
                    .font(ty::TITLE)
                    .color(t.fg_strong)
                    .grow(1.0)
                    .truncate(),
            )
            .child(
                Button::new("Checkout")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(|app: &mut App| app.checkout_pull_request())
                    .build(k)
                    .key("pr-checkout"),
            )
            .child(
                Button::new("Review…")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .on_press(|app: &mut App| app.open_review())
                    .build(k)
                    .key("pr-review"),
            )
            .child(
                Button::new("View Diff")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(|app: &mut App| app.open_pr_diff())
                    .build(k)
                    .key("pr-view-diff"),
            ),
    );
    col = col.child(rune::text(format!("{}  ·  {}", d.author, d.merge_state)).font(ty::META).color(t.fg_muted));

    if !d.body.trim().is_empty() {
        col = col.child(
            rune::text(d.body.lines().take(6).collect::<Vec<_>>().join("\n"))
                .font(ty::BODY)
                .color(t.fg_secondary)
                .truncate(),
        );
    }

    if !d.checks.is_empty() {
        let passed = d.checks.iter().filter(|(_, ok)| *ok).count();
        col = col.child(
            rune::text(format!("Checks {passed}/{} passing", d.checks.len()))
                .font(ty::SECTION)
                .color(if passed == d.checks.len() { t.vcs_added } else { t.warning }),
        );
        for (name, ok) in d.checks.iter().take(6) {
            col = col.child(
                rune::text(format!("{} {name}", if *ok { "✓" } else { "✗" })).font(ty::CAPTION).color(if *ok {
                    t.vcs_added
                } else {
                    t.danger
                }),
            );
        }
    }

    if !d.files.is_empty() {
        col = col.child(
            rune::text(format!("{} file{}", d.files.len(), if d.files.len() == 1 { "" } else { "s" }))
                .font(ty::SECTION)
                .color(t.fg_secondary),
        );
        for (path, add, del) in d.files.iter().take(10) {
            col = col.child(
                rune::row()
                    .w_full()
                    .gap(8.0)
                    .child(rune::text(path.clone()).font(ty::CAPTION).color(t.fg).truncate().grow(1.0))
                    .child(rune::text(format!("+{add} −{del}")).font(ty::META).color(t.fg_muted)),
            );
        }
    }

    // The conversation, oldest first: a pull request's argument is often the part a reviewer
    // needs most, and it is the one thing a diff cannot show.
    if !d.timeline.is_empty() {
        col = col.child(
            rune::text(format!(
                "Conversation ({} entr{})",
                d.timeline.len(),
                if d.timeline.len() == 1 { "y" } else { "ies" }
            ))
            .font(ty::SECTION)
            .color(t.fg_secondary),
        );
        for (i, c) in d.timeline.iter().enumerate() {
            col = col.child(comment_row(i, c, t));
        }
    }

    rune::el().w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec { stick_bottom: false }).child(col)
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
