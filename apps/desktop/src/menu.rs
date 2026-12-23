//! GitRune's native menu bar (H6: `rune::MenuItem`, never drawn): the ten top-level menus
//! aligned with the reference app's groups — File, Edit, View, Navigate, Code, Refactor, Git,
//! Tools, Window, Help — each action a closure over [`App`] and `&mut Tx` with a stable id
//! (`View/ToggleSidebar`, `Git/Commit`, …). S3b filled the groups; S8b re-bound four placeholders
//! (Git Merge…/Rebase…/Rollback…, Navigate Jump to Line…) to app.rs handlers; S9 re-bound three
//! more (Window Reopen Closed Tab, Edit Replace…, new Git Discard All Changes…) — 111 enabled
//! actions (every one bound to an existing app.rs / engine.rs handler or a rune-native `Tx`
//! call) plus 41 disabled placeholders that mirror old-app rows without a handler yet (Code /
//! Refactor are placeholders only; Build / Run stay unbuilt — no bindable handler exists).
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

/// One action item placed inside a submenu: records its id in `App::last_menu_action`, then runs
/// `f`. Children of a submenu must not carry a `.menu(...)` location, so [`act`] is this helper
/// plus the top-level menu placement.
fn sub(id: &'static str, label: &'static str, f: impl Fn(&mut App, &mut Tx) + Send + Sync + 'static) -> MenuItem<App> {
    MenuItem::with_action(label, move |s: &mut App, tx: &mut Tx| {
        s.last_menu_action = id.to_owned();
        f(s, tx);
    })
    .id(id)
}

/// One action item: records its id in `App::last_menu_action`, then runs `f`.
fn act(
    id: &'static str,
    label: &'static str,
    menu: &'static str,
    f: impl Fn(&mut App, &mut Tx) + Send + Sync + 'static,
) -> MenuItem<App> {
    sub(id, label, f).menu(menu)
}

/// The Settings… action, shared by `File/Settings` and `View/Appearance/Settings` (T-203 window).
fn open_settings(s: &mut App, tx: &mut Tx) {
    if s.settings_open {
        return;
    }
    s.settings_open = true;
    tx.open_shared_window(
        rune::SharedWindowSpec::new(
            "settings",
            "Settings",
            crate::settings::SETTINGS_SIZE,
            crate::settings::settings_view,
        )
        .min_size((760.0, 520.0))
        .on_close(|s: &mut App, _tx| s.settings_open = false),
    );
}

/// The 11 top-level menus with their actions, separators and submenus, in menu-bar order.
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
                    rune::SharedWindowSpec::new(
                        "settings",
                        "Settings",
                        crate::settings::SETTINGS_SIZE,
                        crate::settings::settings_view,
                    )
                    .min_size((760.0, 520.0))
                    .on_close(|s: &mut App, _tx| s.settings_open = false),
                );
            }),
            "mod+,",
        )
        .keys_first(),
        // placeholder: needs app::new_project (no create-from-template handler exists yet)
        act("File/NewProject", "New Project…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        MenuItem::separator().menu("File"),
        // bindable: save_current is the ⌘S path in app.rs (handle_command_key)
        keyed(
            act("File/Save", "Save", "File", |s: &mut App, _tx: &mut Tx| {
                crate::app::save_current(s);
            }),
            "mod+s",
        )
        .keys_first(),
        keyed(
            act("File/SaveAll", "Save All", "File", |s: &mut App, _tx: &mut Tx| {
                crate::app::save_all(s);
            }),
            "shift+mod+s",
        )
        .keys_first(),
        // bindable: Reload All from Disk == re-read the tree (reload_tree also drops cached text)
        act("File/ReloadAllFromDisk", "Reload All from Disk", "File", |s: &mut App, _tx: &mut Tx| {
            crate::app::reload_tree(s);
        }),
        // bindable: the FileOpen dialog feeds app::open_file, the same path the tree uses
        keyed(
            act("File/OpenFile", "Open File…", "File", |_s: &mut App, tx: &mut Tx| {
                tx.open_file(
                    FileDialogOptions { title: "Open File".into(), ..Default::default() },
                    |s: &mut App, result, _tx| {
                        if let Ok(Some(path)) = result {
                            crate::app::open_file(s, &path);
                        }
                    },
                );
            }),
            "alt+shift+mod+o",
        ),
        // placeholder: needs app::new_scratch_file (no scratch buffer yet)
        keyed(
            act("File/NewScratchFile", "New Scratch File…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
            "shift+mod+n",
        ),
        // bindable: reload_changelists re-reads .gitrune/changelists.json from disk
        act("File/ReloadChangelists", "Reload Change Lists", "File", |s: &mut App, _tx: &mut Tx| {
            crate::app::reload_changelists(s);
        }),
        // placeholder: needs app::manage_projects / app::rename_project / app::invalidate_caches
        act("File/ManageProjects", "Manage Projects…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("File/InvalidateCaches", "Invalidate Caches…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // Open Recent submenu: open_recent(i) is guarded (index outside s.recents is a no-op),
        // bindable. Labels are positional because menu_items() runs before the state exists.
        MenuItem::submenu(
            "Open Recent",
            (0..10).map(|i| {
                sub(
                    Box::leak(format!("File/OpenRecent/{i}").into_boxed_str()),
                    Box::leak(format!("Recent Project {}", i + 1).into_boxed_str()),
                    move |s: &mut App, _tx: &mut Tx| crate::app::open_recent(s, i),
                )
            }),
        )
        .menu("File"),
        // placeholder: needs app::close_project (Close Project distinct from Close Window)
        act("File/CloseProject", "Close Project", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // placeholder: needs app::project_structure (no project-settings window yet)
        keyed(
            act("File/ProjectStructure", "Project Structure…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
            "mod+;",
        ),
        MenuItem::separator().menu("File"),
        keyed(
            act("File/CloseWindow", "Close Window", "File", |_s: &mut App, tx: &mut Tx| tx.close_window()),
            "mod+shift+w",
        ),
        // ---- Edit ----
        // bindable: the focused CodeEditor owns the undo stack; forwarding ⌘Z/⇧⌘Z routes there
        // (same `send_key` pattern as Cut/Copy/Paste below — no app.rs handler exists).
        keyed(
            act("Edit/Undo", "Undo", "Edit", |_s: &mut App, tx: &mut Tx| {
                tx.send_key(KeyEvent { key: Key::Command('z'), mods: Mods { cmd: true, ..Mods::default() } });
            }),
            "mod+z",
        ),
        keyed(
            act("Edit/Redo", "Redo", "Edit", |_s: &mut App, tx: &mut Tx| {
                tx.send_key(KeyEvent {
                    key: Key::Command('z'),
                    mods: Mods { cmd: true, shift: true, ..Mods::default() },
                });
            }),
            "shift+mod+z",
        ),
        MenuItem::separator().menu("Edit"),
        keyed(
            act("Edit/Find", "Find…", "Edit", |s: &mut App, tx: &mut Tx| {
                crate::app::open_find(s);
                // The kit's `FindBar::autofocus` alone does not move focus off the editor in the
                // headless runtime; focus the find query explicitly so typing lands in it (T-205).
                if s.find_open && s.current().is_some() {
                    tx.focus("query", false);
                }
            }),
            "mod+f",
        )
        .keys_first(),
        // bindable: Find → next/previous match (step_match is the ⌘G path in app.rs)
        keyed(
            act("Edit/FindNext", "Find Next", "Edit", |s: &mut App, _tx: &mut Tx| crate::app::step_match(s, true)),
            "mod+g",
        )
        .keys_first(),
        keyed(
            act("Edit/FindPrevious", "Find Previous", "Edit", |s: &mut App, _tx: &mut Tx| {
                crate::app::step_match(s, false)
            }),
            "shift+mod+g",
        )
        .keys_first(),
        // placeholder: needs app::open_find_in_files (no workspace search UI yet)
        keyed(
            act("Edit/FindInFiles", "Find in Files…", "Edit", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
            "shift+mod+f",
        ),
        // V4 S9-2: bound to the factored-out replace path (app::open_replace + the same
        // replace-field focus the ⌘⇧F branch of on_key performs). The key stays mod+alt+r;
        // ⌘⇧F keeps working through the window key handler.
        keyed(
            act("Edit/Replace", "Replace…", "Edit", |s: &mut App, tx: &mut Tx| {
                crate::app::open_replace(s);
                if s.find_open && s.current().is_some() {
                    tx.focus("replace-field", false);
                }
            }),
            "mod+alt+r",
        )
        .keys_first(),
        // placeholder: needs app::find_usages / app::copy_reference / app::sort_lines
        act("Edit/CopyPath", "Copy Path", "Edit", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Edit/CopyReference", "Copy Reference", "Edit", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Edit/SortLines", "Sort Lines", "Edit", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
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
        // bindable: Select All / Delete forward to the focused editor through `send_key` (same
        // rune-native pattern as Cut/Copy/Paste).
        act("Edit/SelectAll", "Select All", "Edit", |_s: &mut App, tx: &mut Tx| {
            tx.send_key(KeyEvent { key: Key::Command('a'), mods: Mods { cmd: true, ..Mods::default() } });
        }),
        act("Edit/Delete", "Delete", "Edit", |_s: &mut App, tx: &mut Tx| {
            tx.send_key(KeyEvent { key: Key::Delete, mods: Mods::default() });
        }),
        keyed(
            act("Edit/CloseTab", "Close Tab", "Edit", |s: &mut App, _tx: &mut Tx| {
                let index = s.active_doc;
                crate::app::close_doc(s, index);
            }),
            "mod+w",
        )
        .keys_first(),
        act("Edit/CloseOtherTabs", "Close Other Tabs", "Edit", |s: &mut App, _tx: &mut Tx| {
            crate::app::close_other_docs(s);
        }),
        // ---- View ----
        keyed(
            act("View/ToggleSidebar", "Toggle Sidebar", "View", |s: &mut App, _tx: &mut Tx| s.sidebar.toggle()),
            "mod+b",
        )
        .keys_first(),
        keyed(
            act("View/ToggleBottomPanel", "Toggle Bottom Panel", "View", |s: &mut App, _tx: &mut Tx| {
                s.bottom_collapsed = !s.bottom_collapsed
            }),
            "mod+j",
        )
        .keys_first(),
        // Tool Windows: the bottom panel's tabs are real app state (`active_bottom` selects one,
        // `bottom_collapsed` hides the strip), so every row here is bindable.
        MenuItem::submenu(
            "Tool Windows",
            [
                // bindable
                keyed(
                    sub("View/ToolWindows/Project", "Project", |s: &mut App, _tx: &mut Tx| s.sidebar.set_open(true)),
                    "mod+1",
                ),
                // bindable: the Git tab is the Changes list
                keyed(
                    sub("View/ToolWindows/Git", "Git", |s: &mut App, _tx: &mut Tx| {
                        s.active_bottom = "git".into();
                        s.bottom_collapsed = false;
                    }),
                    "mod+9",
                ),
                // bindable
                sub("View/ToolWindows/Commit", "Commit", |s: &mut App, _tx: &mut Tx| {
                    s.active_bottom = "commit".into();
                    s.bottom_collapsed = false;
                }),
                // bindable
                sub("View/ToolWindows/Log", "Log", |s: &mut App, _tx: &mut Tx| {
                    s.active_bottom = "log".into();
                    s.bottom_collapsed = false;
                    crate::app::refresh_log_panel(s);
                }),
                // bindable
                sub("View/ToolWindows/Stash", "Stash", |s: &mut App, _tx: &mut Tx| {
                    s.active_bottom = "stash".into();
                    s.bottom_collapsed = false;
                    crate::app::refresh_stash(s);
                }),
                // bindable
                sub("View/ToolWindows/PullRequests", "Pull Requests", |s: &mut App, _tx: &mut Tx| {
                    s.active_bottom = "pr".into();
                    s.bottom_collapsed = false;
                    crate::app::refresh_prs(s);
                }),
                MenuItem::separator(),
                // bindable: the sidebar is the only left-hand tool window
                keyed(
                    sub("View/HideAllToolWindows", "Hide All Tool Windows", |s: &mut App, _tx: &mut Tx| {
                        s.sidebar.set_open(false);
                        s.bottom_collapsed = true;
                    }),
                    "shift+mod+f12",
                ),
            ],
        )
        .menu("View"),
        // Appearance: theme + zoom + panel chrome live on App, so Zoom In/Out/Reset are bindable.
        MenuItem::submenu(
            "Appearance",
            [
                // bindable: settings_open + the shared window mirror the reference app's toggle
                sub("View/Appearance/Settings", "Settings…", |s: &mut App, tx: &mut Tx| open_settings(s, tx)),
                // bindable: reuses settings.rs's toggle_theme (the one KitTheme swap)
                sub("View/Appearance/ToggleTheme", "Toggle Light/Dark Theme", |s: &mut App, _tx: &mut Tx| {
                    crate::settings::toggle_theme(s);
                }),
                MenuItem::separator(),
                // bindable
                keyed(
                    sub("View/Appearance/ZoomIn", "Zoom In", |s: &mut App, _tx: &mut Tx| {
                        s.zoom = (s.zoom + 0.1).min(2.0)
                    }),
                    "ctrl+alt+shift+=",
                ),
                // bindable
                keyed(
                    sub("View/Appearance/ZoomOut", "Zoom Out", |s: &mut App, _tx: &mut Tx| {
                        s.zoom = (s.zoom - 0.1).max(0.5)
                    }),
                    "ctrl+alt+shift+-",
                ),
                // bindable: ⌘0 resets zoom in app.rs handle_command_key
                sub("View/Appearance/ResetZoom", "Reset IDE Zoom", |s: &mut App, _tx: &mut Tx| s.zoom = 1.0),
                MenuItem::separator(),
                // bindable
                sub("View/Appearance/ToggleSidebar", "Show Sidebar", |s: &mut App, _tx: &mut Tx| s.sidebar.toggle()),
                // bindable
                sub("View/Appearance/ToggleBottomPanel", "Show Bottom Panel", |s: &mut App, _tx: &mut Tx| {
                    s.bottom_collapsed = !s.bottom_collapsed
                }),
                // placeholder: needs App::compact_mode (no field yet)
                sub("View/Appearance/CompactMode", "Compact Mode", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
            ],
        )
        .menu("View"),
        MenuItem::separator().menu("View"),
        // bindable: tx.toggle_full_screen is the rune-native window call (same as Window menu)
        keyed(
            act("View/EnterFullScreen", "Enter Full Screen", "View", |_s: &mut App, tx: &mut Tx| {
                tx.toggle_full_screen()
            }),
            "ctrl+mod+f",
        )
        .keys_first(),
        // bindable: maximize is a rune window call
        act("View/ZoomWindow", "Zoom Window", "View", |_s: &mut App, tx: &mut Tx| tx.toggle_maximized()),
        // placeholder: needs app::quick_switch_scheme (no scheme switcher)
        act("View/QuickSwitchScheme", "Quick Switch Scheme…", "View", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // placeholder: needs app::recent_files (no recent-file popup)
        keyed(act("View/RecentFiles", "Recent Files", "View", |_s: &mut App, _tx: &mut Tx| {}).enabled(false), "mod+e"),
        // placeholder: needs app::recent_locations (no location popup)
        keyed(
            act("View/RecentLocations", "Recent Locations", "View", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
            "shift+mod+e",
        ),
        // placeholder: needs app::notifications (notification list lives in the workbench, not a window)
        act("View/Notifications", "Notifications", "View", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // bindable: the bottom panel's tab strip is the IDE's tool-window bar
        act("View/ToolButtons", "Tool Windows Bar", "View", |s: &mut App, _tx: &mut Tx| {
            s.bottom_collapsed = !s.bottom_collapsed
        }),
        MenuItem::separator().menu("View"),
        keyed(
            act("View/ZoomIn", "Zoom In", "View", |s: &mut App, _tx: &mut Tx| s.zoom = (s.zoom + 0.1).min(2.0)),
            "mod+=",
        )
        .keys_first(),
        keyed(
            act("View/ZoomOut", "Zoom Out", "View", |s: &mut App, _tx: &mut Tx| s.zoom = (s.zoom - 0.1).max(0.5)),
            "mod+-",
        )
        .keys_first(),
        // ---- Navigate ----
        keyed(act("Navigate/Back", "Back", "Navigate", |s: &mut App, _tx: &mut Tx| nav_back(s)), "mod+[").keys_first(),
        keyed(act("Navigate/Forward", "Forward", "Navigate", |s: &mut App, _tx: &mut Tx| nav_forward(s)), "mod+]")
            .keys_first(),
        // placeholder: needs app::goto_declaration (no symbol API in the crates — recorded gap)
        act("Navigate/Declaration", "Declaration or Usages", "Navigate", |_s: &mut App, _tx: &mut Tx| {})
            .enabled(false),
        // V4 S8b: bindable — toggle_jump_line opens the editor's inline line-number row. The
        // old app's ⌘G is Find Next here (Edit/FindNext), so the row carries ⌥⌘G (app.rs
        // handle_command_key mirrors this chord); the old ⌘⇧L placeholder key is retired.
        keyed(
            act("Navigate/JumpToLine", "Jump to Line…", "Navigate", |s: &mut App, _tx: &mut Tx| {
                crate::app::toggle_jump_line(s)
            }),
            "mod+alt+g",
        )
        .keys_first(),
        act("Navigate/Bookmarks", "Bookmarks", "Navigate", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // ---- Code (group parity with the reference app; every row is a placeholder because no
        // code intent handler exists in app.rs — none counts toward the enabled target) ----
        // placeholder: needs app::comment_line / app::reformat_code / app::optimize_imports /
        // app::generate / app::surround_with — engine.rs exposes no code intent API yet
        act("Code/Comment", "Comment/Uncomment Line with Comment", "Code", |_s: &mut App, _tx: &mut Tx| {})
            .enabled(false),
        act("Code/FindUsages", "Find Usages", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/GoToDeclaration", "Go to Declaration", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/Reformat", "Reformat Code", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/QuickDocumentation", "Quick Documentation", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/ParameterInfo", "Parameter Info", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/Generate", "Generate…", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/OptimizeImports", "Optimize Imports", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // ---- Refactor (group parity; placeholders — app.rs has no rename/extract handlers) ----
        // placeholder: needs app::rename_symbol / app::extract_method (crates/ide-text has no
        // symbol API; S5/S6 slices own these)
        act("Refactor/Rename", "Rename…", "Refactor", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Refactor/ExtractMethod", "Extract Method…", "Refactor", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Refactor/IntroduceVariable", "Introduce Variable…", "Refactor", |_s: &mut App, _tx: &mut Tx| {})
            .enabled(false),
        act("Refactor/Inline", "Inline…", "Refactor", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Refactor/Move", "Move…", "Refactor", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Refactor/SafeDelete", "Safe Delete…", "Refactor", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // ---- Git ----
        // bindable: Commit… selects the Commit tab (same as before) but the toolbar action is
        // commit_all (⌘Enter on the tab), matching the reference app's Commit semantics.
        keyed(
            act("Git/Commit", "Commit…", "Git", |s: &mut App, _tx: &mut Tx| {
                s.active_bottom = "commit".into();
                s.bottom_collapsed = false;
            }),
            "mod+k",
        )
        .keys_first(),
        // bindable: stage_all + commit_all, i.e. commit whatever is pending
        act("Git/CommitAndPush", "Commit and Push", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::commit_all(s);
            git_push(s);
        }),
        act("Git/Push", "Push…", "Git", |s: &mut App, _tx: &mut Tx| git_push(s)),
        // bindable: git_pull(s) runs `git pull` (the reference app's "Update Project" = pull)
        keyed(act("Git/UpdateProject", "Update Project…", "Git", |s: &mut App, _tx: &mut Tx| git_pull(s)), "mod+t")
            .keys_first(),
        act("Git/Pull", "Pull…", "Git", |s: &mut App, _tx: &mut Tx| git_pull(s)),
        act("Git/Fetch", "Fetch", "Git", |s: &mut App, _tx: &mut Tx| git_fetch(s)),
        // bindable: log_fetch is the Log toolbar Fetch (fetch + panel refresh, S1b)
        act("Git/FetchAll", "Fetch All Remotes", "Git", |s: &mut App, _tx: &mut Tx| crate::app::log_fetch(s)),
        // V4 S8b: bindable — merge/rebase the Log tree's selected branch (log_select_branch
        // records `App::log_selected_branch`; no selection reports "Select a branch in the Log
        // tree first" — the old app opens a branch chooser, which stays a recorded gap).
        act("Git/Merge", "Merge…", "Git", |s: &mut App, _tx: &mut Tx| crate::app::git_merge_selected(s)),
        act("Git/Rebase", "Rebase…", "Git", |s: &mut App, _tx: &mut Tx| crate::app::git_rebase_selected(s)),
        // bindable: New Branch… opens the Log panel's inline new-branch row (S1b handler).
        act("Git/NewBranch", "New Branch…", "Git", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "log".into();
            s.bottom_collapsed = false;
            crate::app::log_open_new_branch(s);
        }),
        // bindable: delete the branch the Log is filtered to (guarded: empty filter reports it)
        act("Git/DeleteBranch", "Delete Branch…", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::log_delete_branch(s)
        }),
        // placeholder: needs app::git_reset_head / app::push_tags / app::create_patch
        act("Git/ResetHead", "Reset HEAD…", "Git", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Git/PushTags", "Push Tags", "Git", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        MenuItem::separator().menu("Git"),
        // bindable: Branches… = show the Log panel whose branch tree is the branch browser
        act("Git/Branches", "Branches…", "Git", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "log".into();
            s.bottom_collapsed = false;
            crate::app::refresh_log_panel(s);
        }),
        // bindable: Show Git Log selects (and refreshes) the Log tab
        act("Git/ShowLog", "Show Git Log", "Git", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "log".into();
            s.bottom_collapsed = false;
            crate::app::refresh_log(s);
        }),
        // bindable: resolve the shown conflict with ours/theirs (guarded: empty conflict_rel
        // reports "No conflict selected")
        act("Git/ResolveOurs", "Resolve Conflict: Take Ours", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::resolve_conflict(s, true)
        }),
        act("Git/ResolveTheirs", "Resolve Conflict: Take Theirs", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::resolve_conflict(s, false)
        }),
        MenuItem::separator().menu("Git"),
        act("Git/StashChanges", "Stash Changes", "Git", |s: &mut App, _tx: &mut Tx| crate::app::stash_push_action(s)),
        // bindable: stash_pop_action pops the newest stash (Unstash Last in the reference app)
        act("Git/UnstashLast", "Unstash Last", "Git", |s: &mut App, _tx: &mut Tx| crate::app::stash_pop_action(s)),
        act("Git/StashPop", "Stash Pop", "Git", |s: &mut App, _tx: &mut Tx| crate::app::stash_pop_action(s)),
        // bindable (approximation): stash_push_action always attaches a message; a truly
        // messageless stash needs app::stash_push_messageless (engine.stash_push(None, …) exists)
        act("Git/StashWithoutMessage", "Stash Without Message", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::stash_push_action(s)
        }),
        keyed(
            act("Git/StashList", "Stash List", "Git", |s: &mut App, _tx: &mut Tx| {
                s.active_bottom = "stash".into();
                crate::app::refresh_stash(s);
            }),
            "mod+alt+s",
        )
        .keys_first(),
        act("Git/NewChangelist", "New Changelist", "Git", |s: &mut App, _tx: &mut Tx| crate::app::new_changelist(s)),
        act("Git/MoveToChangelist", "Move Change to Changelist", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::move_selected_to_changelist(s)
        }),
        // bindable: stage_all / refresh_changes are the Changes-tab refresh + Stage All actions
        act("Git/RefreshChanges", "Refresh Changes", "Git", |s: &mut App, _tx: &mut Tx| crate::app::refresh_changes(s)),
        act("Git/StageAll", "Stage All", "Git", |s: &mut App, _tx: &mut Tx| crate::app::stage_all(s)),
        // placeholder: needs app::unstage_selected (engine.unstage exists; no app.rs wrapper —
        // the single-file "Discard Edits" still wants an unstage + checkout path)
        act("Git/DiscardEdits", "Discard Edits", "Git", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // V4 S9-3: bound to the new app::discard_all_changes (old app "Discard All Changes…":
        // engine.discard over every App::changes rel path + refresh + console/notify).
        act("Git/DiscardAllChanges", "Discard All Changes…", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::discard_all_changes(s);
        }),
        // V4 S8b: bindable — same handler as the Local Changes toolbar's Rollback… button
        // (rollback_selected discards `selected_change` through the new Engine::discard).
        act("Git/Rollback", "Rollback…", "Git", |s: &mut App, _tx: &mut Tx| crate::app::rollback_selected(s)),
        MenuItem::separator().menu("Git"),
        act("Git/Continue", "Continue Operation", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::continue_operation_action(s)
        }),
        act("Git/Abort", "Abort Operation", "Git", |s: &mut App, _tx: &mut Tx| crate::app::abort_operation_action(s)),
        act("Git/Skip", "Skip Commit", "Git", |s: &mut App, _tx: &mut Tx| crate::app::skip_operation_action(s)),
        // bindable: Annotate with Git Blame = Tools/Blame's handler, mirrored per the reference app
        act("Git/Blame", "Annotate with Git Blame", "Git", |s: &mut App, _tx: &mut Tx| crate::app::show_blame(s)),
        // placeholder: needs app::git_clone / app::git_create_pr (no dialog handlers in app.rs)
        act("Git/Clone", "Clone…", "Git", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Git/CreatePullRequest", "Create Pull Request…", "Git", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // ---- Log (S1b panel actions; submenu mirrors the reference app's Log group) ----
        MenuItem::submenu(
            "Log",
            [
                // bindable
                sub("Log/Refresh", "Refresh Log", |s: &mut App, _tx: &mut Tx| crate::app::refresh_log(s)),
                // bindable: refresh_log_panel re-reads branches/tags/users + filtered log
                sub("Log/RefreshPanel", "Refresh Log Panel", |s: &mut App, _tx: &mut Tx| {
                    crate::app::refresh_log_panel(s)
                }),
                // bindable
                sub("Log/NewBranch", "New Branch…", |s: &mut App, _tx: &mut Tx| crate::app::log_open_new_branch(s)),
                // bindable: log_create_branch commits the inline row's name (guarded: empty name
                // reports "Branch name is empty")
                sub("Log/CreateBranch", "Create Branch from Name Field", |s: &mut App, _tx: &mut Tx| {
                    crate::app::log_create_branch(s)
                }),
                // bindable
                sub("Log/DeleteBranch", "Delete Current Branch", |s: &mut App, _tx: &mut Tx| {
                    crate::app::log_delete_branch(s)
                }),
                // bindable
                sub("Log/Fetch", "Fetch", |s: &mut App, _tx: &mut Tx| crate::app::log_fetch(s)),
                // bindable: re-runs the current filter (refresh_log_panel's filtered read)
                sub("Log/ApplyFilters", "Apply Filters", |s: &mut App, _tx: &mut Tx| {
                    crate::app::log_refresh_filters(s)
                }),
                // bindable: the filter toggles are plain App state flips in app.rs (S1b)
                sub("Log/ToggleRegex", "Regex Filter", |s: &mut App, _tx: &mut Tx| crate::app::log_toggle_regex(s)),
                sub("Log/ToggleMatchCase", "Match Case Filter", |s: &mut App, _tx: &mut Tx| {
                    crate::app::log_toggle_match_case(s)
                }),
                sub("Log/CycleBranchFilter", "Cycle Branch Filter", |s: &mut App, _tx: &mut Tx| {
                    crate::app::log_cycle_branch_filter(s)
                }),
                sub("Log/CycleUserFilter", "Cycle User Filter", |s: &mut App, _tx: &mut Tx| {
                    crate::app::log_cycle_user_filter(s)
                }),
                MenuItem::separator(),
                // bindable: stash entries from the Log side (app.rs stash actions)
                sub("Log/StashChanges", "Stash Changes…", |s: &mut App, _tx: &mut Tx| {
                    crate::app::stash_push_action(s)
                }),
                sub("Log/UnstashLast", "Unstash Last", |s: &mut App, _tx: &mut Tx| crate::app::stash_pop_action(s)),
                MenuItem::separator(),
                // bindable: Go to Hash/Branch/Tag seek over the loaded log (guarded: empty needle
                // is a no-op)
                sub("Log/GoToRevision", "Go to Revision…", |s: &mut App, _tx: &mut Tx| crate::app::log_goto_seek(s)),
                // bindable
                sub("Log/ShowBlame", "Show Blame", |s: &mut App, _tx: &mut Tx| crate::app::show_blame(s)),
            ],
        )
        .menu("Git"),
        // ---- Tools ----
        act("Tools/GitLog", "Git Log", "Tools", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "log".into();
        }),
        keyed(
            act("Tools/Blame", "Annotate with Git Blame", "Tools", |s: &mut App, _tx: &mut Tx| {
                crate::app::show_blame(s)
            }),
            "mod+alt+b",
        )
        .keys_first(),
        act("Tools/Worktrees", "Worktrees…", "Tools", |s: &mut App, _tx: &mut Tx| list_worktrees(s)),
        act("Tools/PullRequests", "Pull Requests…", "Tools", |s: &mut App, _tx: &mut Tx| {
            s.active_bottom = "pr".into();
            crate::app::refresh_prs(s);
        }),
        // placeholder: needs app::open_terminal / app::http_client / app::database (the reference
        // app's Tools rows have no handler in app.rs)
        act("Tools/Terminal", "Terminal", "Tools", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Tools/NewHttpRequest", "New HTTP Request", "Tools", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Tools/Database", "Database", "Tools", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // ---- Window ----
        act("Window/Minimize", "Minimize", "Window", |_s: &mut App, tx: &mut Tx| tx.minimize()),
        // bindable: tx.toggle_maximized is the rune-native Zoom call
        act("Window/Zoom", "Zoom", "Window", |_s: &mut App, tx: &mut Tx| tx.toggle_maximized()),
        act("Window/ToggleFullScreen", "Toggle Full Screen", "Window", |_s: &mut App, tx: &mut Tx| {
            tx.toggle_full_screen()
        }),
        // bindable: close_doc in a loop closes every tab (guarded: empty doc list is a no-op)
        act("Window/CloseAllTabs", "Close All Tabs", "Window", |s: &mut App, _tx: &mut Tx| {
            while !s.open_docs.is_empty() {
                let index = s.open_docs.len() - 1;
                crate::app::close_doc(s, index);
            }
        }),
        // V4 S9-1: bound to app::reopen_closed_tab (S2-2's closure stack; the Tab Actions popup
        // carries the same handler under key `tab-reopen`). ⇧⌘T is free — menu.rs only has mod+t
        // (Git/UpdateProject) and no other 't' chord, and app.rs handle_command_key does not
        // consume it.
        keyed(
            act("Window/ReopenClosedTab", "Reopen Closed Tab", "Window", |s: &mut App, _tx: &mut Tx| {
                crate::app::reopen_closed_tab(s);
            }),
            "shift+mod+t",
        )
        .keys_first(),
        // ---- Help ----
        act("Help/About", "About GitRune", "Help", |_s: &mut App, _tx: &mut Tx| {
            let _ = rune::AboutPanel::new().name("GitRune").version(crate::version()).show();
        }),
        // bindable: the About panel's site link is a rune open_url call
        act("Help/Website", "GitRune on GitHub", "Help", |_s: &mut App, tx: &mut Tx| {
            let _ = tx.open_url("https://github.com/anomalyco/rune");
        }),
        // placeholder: needs app::find_action (no action finder popup)
        keyed(
            act("Help/FindAction", "Find Action…", "Help", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
            "shift+mod+a",
        ),
        // placeholder: needs app::keymap_reference (no keymap docs window)
        act("Help/KeymapReference", "Keymap Reference", "Help", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(std::env::temp_dir().join("gitrune-t201-recents"))
    }

    /// Pre-order leaves of the menu tree: action items only (separators skipped, submenus
    /// recursed into instead of counted).
    fn leaves<'a>(items: &'a [MenuItem<App>], out: &mut Vec<&'a MenuItem<App>>) {
        for item in items {
            if item.is_separator() {
                continue;
            }
            match item.children() {
                Some(children) => leaves(children, out),
                None => out.push(item),
            }
        }
    }

    #[test]
    fn t201_0_ten_top_level_menus_with_submenu_leaves() {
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
                assert!(
                    item.action().is_some() || item.is_submenu(),
                    "{} must be an action or a submenu",
                    item.item_id()
                );
                actions.push((item.item_id().to_owned(), item.title().to_owned()));
            }
        }
        let tops_ref: Vec<&str> = tops.iter().map(String::as_str).collect();
        assert_eq!(
            tops_ref,
            ["File", "Edit", "View", "Navigate", "Code", "Refactor", "Git", "Tools", "Window", "Help"]
        );
        // 36 original actions + the S3b additions + Git/DiscardAllChanges (S9), all top-level
        // entries (submenus count once).
        assert_eq!(actions.len(), 116, "{actions:?}");
        let mut leaf_ids: Vec<&str> = Vec::new();
        let mut leaf_items: Vec<&MenuItem<App>> = Vec::new();
        leaves(&items, &mut leaf_items);
        for item in &leaf_items {
            assert!(item.action().is_some(), "leaf {} must be an action", item.item_id());
            leaf_ids.push(item.item_id());
        }
        let unique: std::collections::HashSet<&str> = leaf_ids.iter().copied().collect();
        assert_eq!(unique.len(), leaf_ids.len(), "every leaf id is unique");
        for want in [
            "File/OpenProject",
            "File/Settings",
            "File/SaveAll",
            "File/CloseWindow",
            "Edit/Find",
            "Edit/Cut",
            "Edit/Copy",
            "Edit/Paste",
            "Edit/Delete",
            "Edit/CloseTab",
            "Edit/CloseOtherTabs",
            "View/ToggleSidebar",
            "View/ToggleBottomPanel",
            "View/ZoomIn",
            "View/ZoomOut",
            "Navigate/Back",
            "Navigate/Forward",
            "Git/Commit",
            "Git/Push",
            "Git/Pull",
            "Git/Fetch",
            "Git/StashChanges",
            "Git/StashPop",
            "Git/StashList",
            "Git/NewChangelist",
            "Git/MoveToChangelist",
            "Git/Continue",
            "Git/Abort",
            "Git/Skip",
            "Tools/GitLog",
            "Tools/Blame",
            "Tools/Worktrees",
            "Tools/PullRequests",
            "Window/Minimize",
            "Window/ToggleFullScreen",
            "Help/About",
            // S3b additions (bindable core + the Open Recent template row)
            "File/Save",
            "File/OpenFile",
            "File/ReloadAllFromDisk",
            "File/OpenRecent/0",
            "Edit/Undo",
            "Edit/Redo",
            "Edit/SelectAll",
            "Edit/FindNext",
            "View/ToolWindows/Log",
            "View/Appearance/ToggleTheme",
            "View/EnterFullScreen",
            "Git/CommitAndPush",
            "Git/Branches",
            "Git/NewBranch",
            "Git/ResolveOurs",
            "Log/Refresh",
            "Code/Comment",
            "Refactor/Rename",
            "Help/Website",
            // S9 re-binds + the new Git row
            "Window/ReopenClosedTab",
            "Edit/Replace",
            "Git/DiscardAllChanges",
        ] {
            assert!(leaf_ids.contains(&want), "missing {want}: {leaf_ids:?}");
        }
        println!("[T-201] top-level menus={tops_ref:?} top entries={} leaf actions={}", actions.len(), leaf_ids.len());
    }

    #[test]
    fn t201_1_every_enabled_action_invokes_and_records_its_id() {
        let items = menu_items();
        let mut s = app();
        let mut leaf_items: Vec<&MenuItem<App>> = Vec::new();
        leaves(&items, &mut leaf_items);
        let mut fired = 0usize;
        for item in &leaf_items {
            let ran = item.invoke(&mut s, &mut Tx::default());
            if !item.is_enabled() {
                assert!(!ran, "disabled {} never fires", item.item_id());
                continue;
            }
            assert!(ran, "{} must be invokable", item.item_id());
            assert_eq!(s.last_menu_action, item.item_id(), "action records its own id");
            fired += 1;
        }
        assert_eq!(fired, 111, "enabled leaf count changed — update the floor test too");
        println!("[T-201] fired {fired} enabled actions of {} leaves, last={}", leaf_items.len(), s.last_menu_action);
    }

    fn fire(id: &str, s: &mut App) -> bool {
        let items = menu_items();
        let item = items.iter().find(|i| i.item_id() == id).unwrap_or_else(|| panic!("no menu item {id}"));
        item.invoke(s, &mut Tx::default())
    }

    /// S3b floor: the native menu bar reaches >= 100 **enabled** actions (the old app has 296;
    /// the 60 % line 178 comes with later slices as app.rs grows handlers — the ~74-item gap is
    /// itemised in the S3b report). Disabled placeholders align groups but never count here.
    #[test]
    fn menu_app_menu_floor() {
        let items = menu_items();
        let mut leaf_items: Vec<&MenuItem<App>> = Vec::new();
        leaves(&items, &mut leaf_items);
        let enabled = leaf_items.iter().filter(|i| i.is_enabled()).count();
        let disabled = leaf_items.len() - enabled;
        let groups: std::collections::BTreeSet<String> = items
            .iter()
            .filter_map(|i| match i.location() {
                rune::MenuLocation::Named(n) => Some(n.clone()),
                _ => None,
            })
            .collect();
        assert!(enabled >= 111, "enabled menu actions {enabled} < floor 111 (V4 S9)");
        assert_eq!(groups.len(), 10, "ten app-defined top-level groups");
        println!("[S3b] floor ok: enabled={enabled} disabled={disabled} groups={}", groups.len());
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
        for _ in 0..40 {
            fire("View/ZoomOut", &mut s);
        }
        assert_eq!(s.zoom, 0.5, "zoom clamps at 0.5");
        for _ in 0..40 {
            fire("View/ZoomIn", &mut s);
        }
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
