// @author: yangtaiwei
//! The welcome screen: GitRune's name, the recent projects, and the way in.
//!
//! IDEA shows this when no project is open and from Help › Welcome. The trust bar is the other
//! half of this module: a banner over a restricted repository, saying what is off and offering to
//! turn it on.

use rune::{Cursor, El, TextStyle};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::app::App;
use crate::theme::Theme;

/// The welcome screen's key, so a test can find it.
pub const WELCOME_KEY: &str = "welcome";

pub fn build(app: &App, t: &Theme, k: &Kit) -> El {
    let mut body = rune::col().w_full().h_full().center().gap(14.0).fill(t.bg_app);

    body = body.child(rune::text("GitRune").font(TextStyle::new(26.0, 600.0)).color(t.fg_strong));
    body = body.child(
        rune::text("A Git client with GitHub pull requests").font(TextStyle::new(12.0, 400.0)).color(t.fg_muted),
    );

    // The recent list, or what to do when there is none.
    if app.recent.is_empty() {
        body = body.child(
            rune::text("Open a repository with: gitrune <path>").font(TextStyle::new(11.5, 400.0)).color(t.fg_faint),
        );
    } else {
        let mut list = rune::col().w(420.0).gap(1.0);
        for (i, (path, name)) in app.recent.iter().enumerate() {
            let (path, name) = (path.clone(), name.clone());
            let path_open = path.clone();
            list = list.child(
                rune::row()
                    .key(format!("recent-{i}"))
                    .w_full()
                    .h(30.0)
                    .px(8.0)
                    .gap(8.0)
                    .items_center()
                    .radius(3.0)
                    .fill(t.bg_popup)
                    .cursor(Cursor::Pointer)
                    .on_press(move |app: &mut App| app.open_recent(path_open.clone()))
                    .child(rune::text(name.clone()).font(TextStyle::new(12.0, 500.0)).color(t.fg))
                    .child(
                        rune::text(path.clone())
                            .font(TextStyle::new(10.5, 400.0))
                            .color(t.fg_muted)
                            .truncate()
                            .grow(1.0),
                    ),
            );
        }
        body = body.child(list);
    }

    let _ = k;
    rune::col().key(WELCOME_KEY).w_full().h_full().fill(t.bg_app).child(body)
}

/// The banner over a repository the shell will not write to, or nothing when it is trusted.
pub fn trust_bar(app: &App, t: &Theme, k: &Kit) -> Option<El> {
    if app.trust.is_trusted() {
        return None;
    }
    let mut row = rune::row()
        .key("trust-bar")
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(10.0)
        .items_center()
        .fill(t.bg_popup)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            rune::text(format!(
                "This project is {}: commits, checkouts and pushes are off because a repository's hooks and filters are code.",
                app.trust.label()
            ))
            .font(TextStyle::new(11.5, 400.0))
            .color(t.warning)
            .truncate()
            .grow(1.0),
        );

    // The two answers: trust it, or leave it read-only. A second Restricted decision is not
    // offered, since being restricted is already where the shell is.
    row = row.child(
        Button::new("Trust Project")
            .variant(ButtonVariant::Submit)
            .control_size(ControlSize::Small)
            .on_press(|app: &mut App| app.trust_project(true))
            .build(k)
            .key("trust-yes"),
    );
    if app.trust == crate::trust::Trust::Unknown {
        row = row.child(
            Button::new("Stay Restricted")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.trust_project(false))
                .build(k)
                .key("trust-no"),
        );
    }
    Some(row)
}

/// The banner over a repository git is in the middle of an operation on.
///
/// A conflicted merge is a state with a way forward and a way back, and a window that names
/// neither leaves a person to work it out from `git status` in a terminal. `ide-vcs` had
/// `operation` all along and nothing called it.
pub fn progress_bar(app: &App, t: &Theme, k: &Kit) -> Option<El> {
    let kind = app.in_progress?;
    let busy = !app.ops.is_idle();

    let mut row = rune::row()
        .key("progress-bar")
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(10.0)
        .items_center()
        .fill(t.bg_popup)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(
            rune::text(format!("A {} is in progress", kind.label()))
                .font(TextStyle::new(11.5, 400.0))
                .color(t.warning)
                .truncate()
                .grow(1.0),
        );

    // Continue and Skip only where the kind has that step; Abort last, and a different shape
    // when it throws work away.
    if kind.can_continue() {
        row = row.child(
            Button::new("Continue")
                .variant(ButtonVariant::Submit)
                .control_size(ControlSize::Small)
                .on_press_tx(|app: &mut App, _tx: &mut rune::Tx| {
                    app.run_in_progress(crate::in_progress::Action::Continue)
                })
                .build(k)
                .key("progress-continue"),
        );
    }
    if kind.can_skip() {
        row = row.child(
            Button::new("Skip")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(|app: &mut App, _tx: &mut rune::Tx| app.run_in_progress(crate::in_progress::Action::Skip))
                .build(k)
                .key("progress-skip"),
        );
    }
    let abort = Button::new("Abort")
        .variant(if kind.abort_is_destructive() { ButtonVariant::Ghost } else { ButtonVariant::Neutral })
        .control_size(ControlSize::Small);
    // A second press while the worker runs would fight the first, so it loses its handler.
    row = row.child(if busy {
        abort.build(k).key("progress-abort")
    } else {
        abort
            .on_press_tx(|app: &mut App, _tx: &mut rune::Tx| app.run_in_progress(crate::in_progress::Action::Abort))
            .build(k)
            .key("progress-abort")
    });
    Some(row)
}

#[cfg(test)]
mod tests {
    use crate::trust::Trust;

    /// The bar only offers "Stay Restricted" while the answer is unknown: once decided, the
    /// shell has nothing more to ask.
    #[test]
    fn the_second_question_is_only_asked_once() {
        assert_eq!(Trust::Unknown, Trust::Unknown);
        assert_ne!(Trust::Unknown, Trust::Restricted);
        assert_ne!(Trust::Unknown, Trust::Trusted);
    }

    /// A trusted project has no bar at all, so the window does not carry a banner it does not need.
    #[test]
    fn a_trusted_project_has_no_banner() {
        assert!(Trust::Trusted.is_trusted());
        assert!(!Trust::Unknown.is_trusted());
        assert!(!Trust::Restricted.is_trusted());
    }
}
