// @author: yangtaiwei
//! The window's top bar: which repository is open, how many changes it has, and Refresh.

use rune::El;
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Menu, MenuItem};

use crate::app::App;
use crate::theme::Theme;
use crate::ui::ty;

const BAR_H: f32 = 36.0;

/// The Rollback button, so the scripted tests can press it.
pub const ROLLBACK_KEY: &str = "rollback-button";

/// The View Options button.
pub const VIEW_OPTIONS_KEY: &str = "view-options-button";

/// The branch picker's button.
pub const BRANCH_KEY: &str = "branch-button";

/// The Push button.
pub const PUSH_KEY: &str = "push-button";

/// Update Project (pull) and Fetch.
pub const PULL_KEY: &str = "pull-button";
pub const FETCH_KEY: &str = "fetch-button";

pub fn build(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) -> El {
    let summary = if app.changes.is_empty() {
        String::from("no changes")
    } else {
        format!("{} change{}", app.changes.len(), if app.changes.len() == 1 { "" } else { "s" })
    };

    rune::row()
        .w_full()
        .h(BAR_H)
        .px(12.0)
        .gap(10.0)
        .items_center()
        .fill(t.bg_elev)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(rune::text(app.root_label()).font(ty::BODY_STRONG).color(t.fg_secondary))
        .child(rune::text(format!("· {summary}")).font(ty::BODY).color(t.fg_muted))
        .child(rune::el().w(1.0).h(16.0).fill(t.border))
        // The current branch, and the picker: IDEA puts it in the status bar; a commit window
        // reads better with it beside the repository name.
        .child(branch_picker(app, t, k, layer))
        .child(rune::el().grow(1.0))
        .child(
            Button::new("Refresh")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| {
                    app.notice = None;
                    app.refresh();
                })
                .build(k),
        )
        .child(
            Button::new("Update")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.pull(crate::waker()))
                .build(k)
                .key(PULL_KEY),
        )
        .child(
            Button::new("Fetch")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.fetch(crate::waker()))
                .build(k)
                .key(FETCH_KEY),
        )
        .child(
            Button::new(if app.is_pushing() { "Pushing…" } else { "Push" })
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.push_only(crate::waker()))
                .build(k)
                .key(PUSH_KEY),
        )
        .child(
            Button::new("Rollback…")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.rollback())
                .build(k)
                .key(ROLLBACK_KEY),
        )
        // IDEA's eye: the list's View Options.
        .child(crate::views::menu::view_options(
            app,
            k,
            Button::new("View ▾")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|app: &mut App| app.view_menu_open = !app.view_menu_open)
                .build(k)
                .key(VIEW_OPTIONS_KEY),
            layer,
        ))
}

/// The current branch as a button, with a menu of the others and "New Branch…".
fn branch_picker(app: &App, t: &Theme, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = if app.ops.kind() == Some(crate::ops::Kind::Checkout) {
        String::from("Checking out…")
    } else {
        app.current_branch()
    };

    let mut menu =
        Menu::new("branches").open(app.branch_menu_open).on_close(|app: &mut App| app.branch_menu_open = false);

    menu = menu.item(
        MenuItem::new("New Branch…")
            .key("branch-new")
            .on_select(|app: &mut App| app.open_name_dialog(crate::views::dialog::Purpose::NewBranch)),
    );
    menu = menu.separator();

    for (i, branch) in app.branches.iter().enumerate() {
        let name = branch.name.clone();
        let ahead = if branch.ahead > 0 { format!(" ↑{}", branch.ahead) } else { String::new() };
        let behind = if branch.behind > 0 { format!(" ↓{}", branch.behind) } else { String::new() };
        // Each branch gets a submenu besides its own press: a `MenuItem` carries one select
        // callback, so Delete lives one level down, as IDEA's branch menu does.
        let target = name.clone();
        menu = menu.item(
            MenuItem::new(format!("{name}{ahead}{behind}"))
                .key(format!("branch-item-{i}"))
                .checked(branch.current)
                .on_select(move |app: &mut App| app.switch_branch(name.clone(), crate::waker()))
                .submenu(
                    vec![rune_kit::MenuEntry::item(
                        MenuItem::new("Delete").key(format!("branch-delete-{i}")).danger(true).on_select(
                            move |app: &mut App| {
                                app.delete_branch(target.clone(), true);
                            },
                        ),
                    )],
                    false,
                ),
        );
    }

    menu = menu.separator();
    // A branch that is not checked out can be dropped. IDEA puts Delete on each branch's own
    // submenu; with one callback per item, the shell offers it for the first other branch.
    if let Some(other) = app.branches.iter().find(|b| !b.current).map(|b| b.name.clone()) {
        let target = other.clone();
        menu = menu.item(
            MenuItem::new(format!("Merge “{other}” into {}", app.current_branch()))
                .key("branch-merge")
                .on_select(move |app: &mut App| app.merge_branch(target.clone(), crate::waker())),
        );
        let target = other.clone();
        menu = menu.item(MenuItem::new(format!("Delete “{other}”")).key("branch-delete").danger(true).on_select(
            move |app: &mut App| {
                app.branch_menu_open = false;
                app.delete_branch(target.clone(), true);
            },
        ));
    }
    menu = menu.item(MenuItem::new("Worktrees…").key("branch-worktrees").on_select(|app: &mut App| {
        app.branch_menu_open = false;
        app.toggle_worktrees();
    }));
    menu = menu.item(
        MenuItem::new("Rename Current Branch…")
            .key("branch-rename")
            .on_select(|app: &mut App| app.open_name_dialog(crate::views::dialog::Purpose::RenameBranch)),
    );

    let button = Button::new(label)
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|app: &mut App| app.toggle_branch_menu())
        .build(k)
        .key(BRANCH_KEY);

    // `build` returns the anchor wrapper the open menu is positioned against; returning the bare
    // button instead would leave the menu without an anchor to hang from.
    let _ = t;
    menu.trigger(button).build(k, layer)
}
