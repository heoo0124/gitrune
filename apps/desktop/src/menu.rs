//! GitRune's native menu bar (H6: `rune::MenuItem`, never drawn): the eight top-level menus
//! kept after dropping the reference app's Code / Refactor / Build / Run menus (mission §7):
//! File, Edit, View, Navigate, Git, Tools, Window, Help — twenty-three actions with stable ids
//! (`View/ToggleSidebar`, `Git/Commit`, …), each a closure over [`App`] and `&mut Tx`.
//!
//! Installed pre-launch in `main.rs`: `App::new(spec).with_state(state)` then
//! `.menu_item(item)` folded over [`menu_items`] (same shape as the T-003 probe
//! `src/bin/t003_menu.rs`). Shortcuts use `"mod+…"` (`mod` is ⌘ on macOS); `.keys_first()`
//! lets the window's own key handling (⌘S etc.) see the chord before the menu.

use rune::{FileDialogOptions, Key, KeyEvent, MenuItem, Mods, Shortcut, Tx};

use crate::app::{App, git_fetch, git_pull, git_push, list_worktrees, nav_back, nav_forward, open_project};

/// Attach a shortcut parsed from a literal like `"mod+o"` (`mod` is ⌘ on macOS).
fn keyed(item: MenuItem<App>, keys: &str) -> MenuItem<App> {
    let shortcut: Shortcut = keys.parse().unwrap_or_else(|e| panic!("invalid menu shortcut {keys:?}: {e}"));
    item.key_equivalent(shortcut)
}

/// One action item: records its id in `App::last_menu_action`, then runs `f`.
fn act(id: &'static str, label: &'static str, menu: &'static str, f: impl Fn(&mut App, &mut Tx) + Send + Sync + 'static) -> MenuItem<App> {
    let item = MenuItem::with_action(label, move |s: &mut App, tx: &mut Tx| {
        s.last_menu_action = id.to_owned();
        f(s, tx);
    })
    .id(id)
    .menu(menu);
    item
}

/// The 8 top-level menus with their 23 actions and 4 separators, in menu-bar order.
pub fn menu_items() -> Vec<MenuItem<App>> {
    vec![
        // ---- File ----
        keyed(
            act("File/OpenProject", "Open Project…", "File", |_s: &mut App, tx: &mut Tx| {
                tx.open_folder(
                    FileDialogOptions { title: "Open Project".into(), ..Default::default() },
                    |s: &mut App, result, _tx| {
                        if let Ok(Some(path)) = result {
                            open_project(s, &path);
                        }
                    },
                );
            }),
            "mod+o",
        )
        .keys_first(),
        keyed(
            act("File/Settings", "Settings…", "File", |s: &mut App, tx: &mut Tx| {
                if s.settings_open {
                    return;
                }
                s.settings_open = true;
                tx.open_shared_window(
                    rune::SharedWindowSpec::new("settings", "Settings", crate::settings::SETTINGS_SIZE, crate::settings::settings_view)
                        .min_size((760.0, 520.0))
                        .on_close(|s: &mut App, _tx| s.settings_open = false),
                );
            }),
            "mod+,",
        )
        .keys_first(),
        MenuItem::separator().menu("File"),
        keyed(act("File/SaveAll", "Save All", "File", |s: &mut App, _tx: &mut Tx| {
            crate::app::save_all(s);
        }), "shift+mod+s").keys_first(),
        keyed(
            act("File/CloseWindow", "Close Window", "File", |_s: &mut App, tx: &mut Tx| tx.close_window()),
            "mod+shift+w",
        ),
        // ---- Edit ----
        keyed(act("Edit/Find", "Find…", "Edit", |s: &mut App, tx: &mut Tx| {
            crate::app::open_find(s);
            // The kit's `FindBar::autofocus` alone does not move focus off the editor in the
            // headless runtime; focus the find query explicitly so typing lands in it (T-205).
            if s.find_open && s.current().is_some() {
                tx.focus("query", false);
            }
        }), "mod+f")
        .keys_first(),
        MenuItem::separator().menu("Edit"),
        act("Edit/Cut", "Cut", "Edit", |_s: &mut App, tx: &mut Tx| {
            tx.send_key(KeyEvent { key: Key::Command('x'), mods: Mods { cmd: true, ..Mods::default() } });
        }),
        act("Edit/Copy", "Copy", "Edit", |_s: &mut App, tx: &mut Tx| {
            tx.send_key(KeyEvent { key: Key::Command('c'), mods: Mods { cmd: true, ..Mods::default() } });
        }),
        act("Edit/Paste", "Paste", "Edit", |_s: &mut App, tx: &mut Tx| {
            tx.send_key(KeyEvent { key: Key::Command('v'), mods: Mods { cmd: true, ..Mods::default() } });
        }),
        MenuItem::separator().menu("Edit"),
        act("Edit/Delete", "Delete", "Edit", |_s: &mut App, tx: &mut Tx| {
            tx.send_key(KeyEvent { key: Key::Delete, mods: Mods::default() });
        }),
        keyed(act("Edit/CloseTab", "Close Tab", "Edit", |s: &mut App, _tx: &mut Tx| {
            let index = s.active_doc;
            crate::app::close_doc(s, index);
        }), "mod+w").keys_first(),
        act("Edit/CloseOtherTabs", "Close Other Tabs", "Edit", |s: &mut App, _tx: &mut Tx| {
            crate::app::close_other_docs(s);
        }),
        // ---- View ----
        keyed(act("View/ToggleSidebar", "Toggle Sidebar", "View", |s: &mut App, _tx: &mut Tx| s.sidebar.toggle()), "mod+b").keys_first(),
        keyed(act("View/ToggleBottomPanel", "Toggle Bottom Panel", "View", |s: &mut App, _tx: &mut Tx| s.bottom_collapsed = !s.bottom_collapsed), "mod+j").keys_first(),
        MenuItem::separator().menu("View"),
        keyed(act("View/ZoomIn", "Zoom In", "View", |s: &mut App, _tx: &mut Tx| s.zoom = (s.zoom + 0.1).min(2.0)), "mod+=").keys_first(),
        keyed(act("View/ZoomOut", "Zoom Out", "View", |s: &mut App, _tx: &mut Tx| s.zoom = (s.zoom - 0.1).max(0.5)), "mod+-").keys_first(),
        // ---- Navigate ----
        keyed(act("Navigate/Back", "Back", "Navigate", |s: &mut App, _tx: &mut Tx| nav_back(s)), "mod+[").keys_first(),
        keyed(act("Navigate/Forward", "Forward", "Navigate", |s: &mut App, _tx: &mut Tx| nav_forward(s)), "mod+]").keys_first(),
        // ---- Git ----
        keyed(act("Git/Commit", "Commit…", "Git", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "commit".into();
        }), "mod+enter"),
        act("Git/Push", "Push…", "Git", |s: &mut App, _tx: &mut Tx| git_push(s)),
        act("Git/Pull", "Pull…", "Git", |s: &mut App, _tx: &mut Tx| git_pull(s)),
        act("Git/Fetch", "Fetch", "Git", |s: &mut App, _tx: &mut Tx| git_fetch(s)),
        MenuItem::separator().menu("Git"),
        act("Git/StashChanges", "Stash Changes", "Git", |s: &mut App, _tx: &mut Tx| crate::app::stash_push_action(s)),
        act("Git/StashPop", "Stash Pop", "Git", |s: &mut App, _tx: &mut Tx| crate::app::stash_pop_action(s)),
        keyed(act("Git/StashList", "Stash List", "Git", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "stash".into();
            crate::app::refresh_stash(s);
        }), "mod+alt+s").keys_first(),
        act("Git/NewChangelist", "New Changelist", "Git", |s: &mut App, _tx: &mut Tx| crate::app::new_changelist(s)),
        act("Git/MoveToChangelist", "Move Change to Changelist", "Git", |s: &mut App, _tx: &mut Tx| crate::app::move_selected_to_changelist(s)),
        MenuItem::separator().menu("Git"),
        act("Git/Continue", "Continue Operation", "Git", |s: &mut App, _tx: &mut Tx| crate::app::continue_operation_action(s)),
        act("Git/Abort", "Abort Operation", "Git", |s: &mut App, _tx: &mut Tx| crate::app::abort_operation_action(s)),
        act("Git/Skip", "Skip Commit", "Git", |s: &mut App, _tx: &mut Tx| crate::app::skip_operation_action(s)),
        // ---- Tools ----
        act("Tools/GitLog", "Git Log", "Tools", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "log".into();
        }),
        keyed(act("Tools/Blame", "Blame", "Tools", |s: &mut App, _tx: &mut Tx| crate::app::show_blame(s)), "mod+alt+b").keys_first(),
        act("Tools/Worktrees", "Worktrees…", "Tools", |s: &mut App, _tx: &mut Tx| list_worktrees(s)),
        act("Tools/PullRequests", "Pull Requests…", "Tools", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "pr".into();
            crate::app::refresh_prs(s);
        }),
        // ---- Window ----
        act("Window/Minimize", "Minimize", "Window", |_s: &mut App, tx: &mut Tx| tx.minimize()),
        keyed(act("Window/ToggleFullScreen", "Toggle Full Screen", "Window", |_s: &mut App, tx: &mut Tx| tx.toggle_full_screen()), "ctrl+mod+f").keys_first(),
        // ---- Help ----
        act("Help/About", "About GitRune", "Help", |_s: &mut App, _tx: &mut Tx| {
            let _ = rune::AboutPanel::new().name("GitRune").version(env!("CARGO_PKG_VERSION")).show();
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(std::env::temp_dir().join("gitrune-t201-recents"))
    }

    #[test]
    fn t201_0_eight_top_level_menus_and_twenty_actions() {
        let items = menu_items();
        let mut tops: Vec<String> = Vec::new();
        let mut current: Option<String> = None;
        let mut actions: Vec<(String, String)> = Vec::new();
        for item in &items {
            let menu = match item.location() {
                rune::MenuLocation::Named(name) => name.clone(),
                other => panic!("{} must be in a named menu, got {other:?}", item.item_id()),
            };
            if current.as_deref() != Some(menu.as_str()) {
                assert!(!tops.contains(&menu), "menu {menu:?} must be contiguous");
                tops.push(menu.clone());
                current = Some(menu.clone());
            }
            if !item.is_separator() {
                assert!(item.action().is_some(), "{} must be an action", item.item_id());
                actions.push((item.item_id().to_owned(), item.title().to_owned()));
            }
        }
        let tops_ref: Vec<&str> = tops.iter().map(String::as_str).collect();
        assert_eq!(tops_ref, ["File", "Edit", "View", "Navigate", "Git", "Tools", "Window", "Help"]);
        assert_eq!(actions.len(), 36, "{actions:?}");
        let ids: Vec<&str> = actions.iter().map(|(id, _)| id.as_str()).collect();
        for want in [
            "File/OpenProject", "File/Settings", "File/SaveAll", "File/CloseWindow", "Edit/Find", "Edit/Cut", "Edit/Copy", "Edit/Paste", "Edit/Delete", "Edit/CloseTab", "Edit/CloseOtherTabs",
            "View/ToggleSidebar", "View/ToggleBottomPanel", "View/ZoomIn", "View/ZoomOut",
            "Navigate/Back", "Navigate/Forward", "Git/Commit", "Git/Push", "Git/Pull", "Git/Fetch", "Git/StashChanges", "Git/StashPop", "Git/StashList", "Git/NewChangelist", "Git/MoveToChangelist",
            "Git/Continue", "Git/Abort", "Git/Skip",
            "Tools/GitLog", "Tools/Blame", "Tools/Worktrees", "Tools/PullRequests", "Window/Minimize", "Window/ToggleFullScreen", "Help/About",
        ] {
            assert!(ids.contains(&want), "missing {want}: {ids:?}");
        }
        println!("[T-201] top-level menus={tops_ref:?} actions={}", actions.len());
    }

    #[test]
    fn t201_1_every_action_invokes_and_records_its_id() {
        let items = menu_items();
        let mut s = app();
        let mut fired = 0usize;
        for item in &items {
            let ran = item.invoke(&mut s, &mut Tx::default());
            if item.is_separator() {
                assert!(!ran, "separators never fire");
                continue;
            }
            assert!(ran, "{} must be invokable", item.item_id());
            assert_eq!(s.last_menu_action, item.item_id(), "action records its own id");
            fired += 1;
        }
        assert_eq!(fired, 36);
        println!("[T-201] fired {fired} actions, last={}", s.last_menu_action);
    }

    fn fire(id: &str, s: &mut App) -> bool {
        let items = menu_items();
        let item = items.iter().find(|i| i.item_id() == id).unwrap_or_else(|| panic!("no menu item {id}"));
        item.invoke(s, &mut Tx::default())
    }

    #[test]
    fn t201_2_sidebar_toggle_flips_pane_state() {
        let mut s = app();
        assert!(s.sidebar.is_open(), "sidebar starts open");
        assert!(fire("View/ToggleSidebar", &mut s));
        assert!(!s.sidebar.is_open(), "Toggle Sidebar closes the PaneState");
        assert!(fire("View/ToggleSidebar", &mut s));
        assert!(s.sidebar.is_open(), "second toggle reopens it");
        println!("[T-201] sidebar toggle ok: open -> closed -> open");
    }

    #[test]
    fn t201_3_zoom_in_out_changes_zoom() {
        let mut s = app();
        assert_eq!(s.zoom, 1.0);
        fire("View/ZoomIn", &mut s);
        assert!((s.zoom - 1.1).abs() < 1e-4, "zoom after Zoom In: {}", s.zoom);
        fire("View/ZoomOut", &mut s);
        fire("View/ZoomOut", &mut s);
        assert!((s.zoom - 0.9).abs() < 1e-4, "zoom after Zoom Out x2: {}", s.zoom);
        for _ in 0..40 { fire("View/ZoomOut", &mut s); }
        assert_eq!(s.zoom, 0.5, "zoom clamps at 0.5");
        for _ in 0..40 { fire("View/ZoomIn", &mut s); }
        assert_eq!(s.zoom, 2.0, "zoom clamps at 2.0");
        println!("[T-201] zoom ok: 1.0 -> 1.1 -> 0.9 -> clamp 0.5..2.0");
    }

    #[test]
    fn t201_4_git_and_tools_menu_switch_the_bottom_tab() {
        let mut s = app();
        assert_eq!(s.active_bottom, "git");
        fire("Git/Commit", &mut s);
        assert_eq!(s.active_bottom, "commit", "Git → Commit… selects the Commit tab");
        fire("Tools/GitLog", &mut s);
        assert_eq!(s.active_bottom, "log", "Tools → GitLog selects the Log tab");
        println!("[T-201] Git/Commit -> commit tab, Tools/GitLog -> log tab");
    }

    #[test]
    fn t201_5_toggle_bottom_panel_and_settings_flags() {
        let mut s = app();
        assert!(!s.bottom_collapsed);
        fire("View/ToggleBottomPanel", &mut s);
        assert!(s.bottom_collapsed);
        fire("View/ToggleBottomPanel", &mut s);
        assert!(!s.bottom_collapsed);
        assert!(!s.settings_open);
        fire("File/Settings", &mut s);
        assert!(s.settings_open, "File → Settings… sets settings_open");
        println!("[T-201] bottom_collapsed toggles; File/Settings sets settings_open");
    }
}
