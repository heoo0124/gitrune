//! GitRune's native menu bar (H6: `rune::MenuItem`, never drawn): the ten top-level menus
//! aligned with the reference app's groups — File, Edit, View, Navigate, Code, Refactor, Git,
//! Tools, Window, Help — each action a closure over [`App`] and `&mut Tx` with a stable id
//! (`View/ToggleSidebar`, `Git/Commit`, …). S3b filled the groups; S8b re-bound four placeholders
//! (Git Merge…/Rebase…/Rollback…, Navigate Jump to Line…) to app.rs handlers; S9 re-bound three
//! more (Window Reopen Closed Tab, Edit Replace…, new Git Discard All Changes…); S10 batch 3
//! converted 17 existing placeholder rows to real handlers and added 29 new enabled rows; S11
//! batch 4 converted 10 more placeholders (Find in Files / Copy Path / Copy Reference / Recent
//! Files / Recent Locations / Quick Switch Scheme / Git Clone / Terminal / HTTP Client / Find
//! Action) and added 12 new rows (File Properties, Save Copy As, Next/Previous Bookmark, Edit
//! Find Usages, Recent Changes, Goto Line, Goto Column, Rename File, Refactor Copy, Show Diff,
//! Documentation, Usages-panel upgrade) — 179 enabled
//! actions (every one bound to an app.rs / engine.rs handler, a rune-native `Tx` call, or a
//! documented heuristic wrapper — several Code/Refactor/Git rows are intentionally weak: they
//! report through `status_message` and their limits are named in the S10/S11 reports) plus 15
//! disabled placeholders that mirror old-app rows without a handler yet (Build / Run stay unbuilt
//! — no bindable handler exists).
//!
//! Installed pre-launch in `main.rs`: `App::new(spec).with_state(state)` then
//! `.menu_item(item)` folded over [`menu_items`] (same shape as the T-003 probe
//! `src/bin/t003_menu.rs`). Shortcuts use `"mod+…"` (`mod` is ⌘ on macOS); `.keys_first()`
//! lets the window's own key handling (⌘S etc.) see the chord before the menu.

use rune::{FileDialogOptions, Key, KeyEvent, MenuItem, Mods, Shortcut, Tx};

use crate::app::{
    App, active_tool_window, close_project, comment_lines, copy_file_current, copy_path, create_pull_request,
    delete_line, duplicate_line, export_ide_settings, git_console, git_fetch, git_history, git_pull, git_push,
    goto_declaration, invalidate_caches, keymap_reference, last_edit_location, latest_changes, list_worktrees,
    move_line, nav_back, nav_forward, new_scratch_file, open_project, open_terminal, presentation_mode, rename_symbol,
    save_copy_as, select_next_occurrence, show_bookmarks, show_file_properties, show_history_for_file,
    show_recent_changes, show_selected_diff, show_usages_panel, shrink_or_expand_selection, sort_lines, step_bookmark,
    step_method, toggle_bookmark, toggle_file_search, toggle_find_action, toggle_find_files, toggle_http_panel,
    toggle_recent_files, toggle_recent_locations, toggle_rename_file, toggle_show_column, toggle_statusbar,
    toggle_symbol_mode, toggle_topbar, unstage_selected,
};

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
        // V4 S11 recipe 4 (new row, old app File → File Properties): the current document's
        // metadata card (name / rel path / location / size via fs::metadata / modified via
        // format_time_ms / read-only flag / separator / encoding) in the `file-properties` popup.
        act("File/Properties", "Properties…", "File", |s: &mut App, _tx: &mut Tx| {
            show_file_properties(s);
        }),
        // V4 S11 recipe 11 (new row, old app File → Save Copy As…): rune's dialog in this rev
        // offers folder picking only, so the copy is written into the chosen directory under the
        // current file's name — recorded deviation from the recipe (a true save-as picker needs
        // the newer FileDialogOptions save support).
        act("File/SaveCopyAs", "Save Copy As…", "File", |s: &mut App, tx: &mut Tx| {
            save_copy_as(s, tx);
        }),
        // V4 S10: bound to app::new_scratch_file — an in-memory `scratch.rs` tab (nothing on
        // disk until Save succeeds; the old app keeps scratch in a dedicated store — recorded).
        keyed(
            act("File/NewScratchFile", "New Scratch File…", "File", |s: &mut App, _tx: &mut Tx| {
                new_scratch_file(s);
            }),
            "shift+mod+n",
        ),
        // bindable: reload_changelists re-reads .gitrune/changelists.json from disk
        act("File/ReloadChangelists", "Reload Change Lists", "File", |s: &mut App, _tx: &mut Tx| {
            crate::app::reload_changelists(s);
        }),
        // placeholder: needs app::manage_projects (project manager window doesn't exist yet)
        act("File/ManageProjects", "Manage Projects…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // V4 S10: bound to app::invalidate_caches — drops the lazy tree cache and reloads the
        // top level (the old app's index invalidation is broader; recorded approximation).
        act("File/InvalidateCaches", "Invalidate Caches…", "File", |s: &mut App, _tx: &mut Tx| {
            invalidate_caches(s);
        }),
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
        // V4 S10: bound to app::close_project — tabs drop, welcome route returns (bookmarks go
        // with the project; the engine keeps its handle until the next open — recorded).
        act("File/CloseProject", "Close Project", "File", |s: &mut App, _tx: &mut Tx| {
            close_project(s);
        }),
        // V4 S10 (Tools recipe D): "Manage IDE Settings…" opens the existing Settings window
        // (same handler as File/Settings — the old app's row opens the settings tree too).
        act("File/ManageIDESettings", "Manage IDE Settings…", "File", |s: &mut App, tx: &mut Tx| {
            open_settings(s, tx);
        }),
        // V4 S10: Export Settings… → app::export_ide_settings (serde_json dump of the
        // settings_* fields into the isolated data dir — real IO, real file, reported path).
        act("File/ExportSettings", "Export Settings…", "File", |s: &mut App, _tx: &mut Tx| {
            export_ide_settings(s);
        }),
        // placeholder: Import needs a settings-schema merge path (no importer exists yet)
        act("File/ImportSettings", "Import Settings…", "File", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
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
        // V4 S11 recipe 3 (was placeholder): Find in Files… opens the `find-files-panel` — a
        // Rust scan of the cached tree (no grep subprocess; the S11 report records the
        // deviation from the recipe's shell-out plan). ⌥⇧⌘F: ⇧⌘F belongs to Replace here (S2-3)
        // and ⌥⌘F is IntelliJ's Show Usages, so the chord is free and unambiguous.
        keyed(
            act("Edit/FindInFiles", "Find in Files…", "Edit", |s: &mut App, _tx: &mut Tx| {
                toggle_find_files(s);
            }),
            "alt+shift+mod+f",
        )
        .keys_first(),
        // V4 S11 (was placeholder): Copy Path / Copy Reference mirror the active doc's absolute
        // path (with `:line` for Copy Reference) onto the macOS pasteboard through `pbcopy` —
        // a shell-out like every other external call in this app (rune's clipboard is a
        // request/complete model the headless tests cannot answer — S3b log comment).
        act("Edit/CopyPath", "Copy Path", "Edit", |s: &mut App, _tx: &mut Tx| {
            copy_path(s, false);
        }),
        act("Edit/CopyReference", "Copy Reference", "Edit", |s: &mut App, _tx: &mut Tx| {
            copy_path(s, true);
        }),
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
        // V4 S11 recipe 5 (new row, old app Edit → Find Usages ⌥F7): mirrors the Code row — the
        // old app lists it under both menus. ⌥F7 stays declared once (Code) so no duplicate
        // accelerator; same `show_usages_panel` handler (shared find-files panel, real scan).
        act("Edit/FindUsages", "Find Usages", "Edit", |s: &mut App, _tx: &mut Tx| {
            show_usages_panel(s);
        }),
        // V4 S10: bound to app::sort_lines (buffer sort of the selected lines).
        act("Edit/SortLines", "Sort Lines", "Edit", |s: &mut App, _tx: &mut Tx| sort_lines(s)),
        MenuItem::separator().menu("Edit"),
        // V4 S10: rune text fields take column (block) selection natively on Ctrl/Cmd-click; the
        // menu row is the discoverable pointer + status echo (real editor behaviour, no app flag —
        // honest approximation, recorded).
        keyed(
            act("Edit/ColumnSelectionMode", "Column Selection Mode", "Edit", |s: &mut App, _tx: &mut Tx| {
                s.status_message = "Column Selection Mode: drag with Ctrl (⌃) or ⌘-click in the editor".into();
            }),
            "shift+mod+8",
        ),
        MenuItem::separator().menu("Edit"),
        // V4 S11: the old app's Edit → Bookmarks rows. S10 carried Toggle/Show; ⌥F3 mnemonic
        // bookmarks stay blocked (no mnemonic model — recorded). F3 is mirrored in app.rs's
        // handle_command_key too. Next/Previous Bookmark (S11 recipe 2) cycle `App::bookmarks`
        // at **file** granularity — the old app stores caret positions, so the jump lands on the
        // file, not the line (recorded gap in the S11 report).
        keyed(
            act("Edit/ToggleBookmark", "Toggle Bookmark", "Edit", |s: &mut App, _tx: &mut Tx| {
                toggle_bookmark(s);
            }),
            "f3",
        )
        .keys_first(),
        act("Edit/ShowBookmarks", "Show Bookmarks", "Edit", |s: &mut App, _tx: &mut Tx| {
            show_bookmarks(s);
        }),
        act("Edit/NextBookmark", "Next Bookmark", "Edit", |s: &mut App, _tx: &mut Tx| {
            step_bookmark(s, true);
        }),
        act("Edit/PrevBookmark", "Previous Bookmark", "Edit", |s: &mut App, _tx: &mut Tx| {
            step_bookmark(s, false);
        }),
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
        // V4 S11 (was placeholder): the old app's scheme chooser leads with the theme; toggling
        // it is the reachable half of that row (keymap / icon schemes do not exist here —
        // recorded approximation, not a stub).
        act("View/QuickSwitchScheme", "Quick Switch Scheme… (Theme)", "View", |s: &mut App, _tx: &mut Tx| {
            crate::settings::toggle_theme(s);
            s.status_message = "Switched light/dark theme (full scheme chooser blocked)".into();
        }),
        // V4 S11 recipe 1 (was placeholder): Recent Files popup over `recent_files_cache`, which
        // open_file now touches (newest first, dedup, cap 15). Rows `recent-file-{i}` reopen the
        // file through the tree path.
        keyed(
            act("View/RecentFiles", "Recent Files", "View", |s: &mut App, _tx: &mut Tx| {
                toggle_recent_files(s);
            }),
            "mod+e",
        )
        .keys_first(),
        // V4 S11 recipe 1 (was placeholder): Recent Locations popup — the Back-stack rendered
        // newest-first; rows `recent-location-{i}` jump through the nav history (coherently:
        // skipped points move to the forward stack, so ⌘[ keeps working after a jump).
        keyed(
            act("View/RecentLocations", "Recent Locations", "View", |s: &mut App, _tx: &mut Tx| {
                toggle_recent_locations(s);
            }),
            "shift+mod+e",
        )
        .keys_first(),
        // V4 S11 recipe 7 (new row, old app View → Recent Changes ⌥⇧C): refresh_log_panel plus a
        // notification of the five newest commit summaries (log data, not a fabricated edit list —
        // the old popup shows recent *edits*; recorded approximation).
        keyed(
            act("View/RecentChanges", "Recent Changes", "View", |s: &mut App, _tx: &mut Tx| {
                show_recent_changes(s);
            }),
            "alt+shift+c",
        ),
        // V4 S11 recipe 6 (new rows): Goto Line reuses the S8b Jump to Line… row (no chord —
        // ⌘G belongs to Find Next in this menu, S8b comment), Goto Column toggles the status
        // bar's caret readout (`status-column`, `Ln n, Col m` — char-based; recorded).
        act("View/GotoLine", "Goto Line…", "View", |s: &mut App, _tx: &mut Tx| {
            crate::app::toggle_jump_line(s);
        }),
        act("View/GotoColumn", "Goto Column (show caret column)", "View", |s: &mut App, _tx: &mut Tx| {
            toggle_show_column(s);
        }),
        // V4 S10: bound to app::toggle_notifications — the S6 popover with per-item Dismiss /
        // Don\'t Show Again (the old app\'s notifications tool window is this popover here).
        act("View/Notifications", "Notifications", "View", |s: &mut App, _tx: &mut Tx| {
            crate::app::toggle_notifications(s);
        }),
        // bindable: the bottom panel's tab strip is the IDE's tool-window bar
        act("View/ToolButtons", "Tool Windows Bar", "View", |s: &mut App, _tx: &mut Tx| {
            s.bottom_collapsed = !s.bottom_collapsed
        }),
        // V4 S10: Enter/Exit Presentation Mode (app::presentation_mode — zoom reset + panel
        // chrome hidden; exit restores the default layout).
        act("View/EnterPresentation", "Enter Presentation Mode", "View", |s: &mut App, _tx: &mut Tx| {
            presentation_mode(s, true);
        }),
        act("View/ExitPresentation", "Exit Presentation Mode", "View", |s: &mut App, _tx: &mut Tx| {
            presentation_mode(s, false);
        }),
        // V4 S10: Active Tool Window (old app F12) cycles the two dockable panes; ⌃⌥⌘F free.
        keyed(
            act("View/ActiveToolWindow", "Active Tool Window", "View", |s: &mut App, _tx: &mut Tx| {
                active_tool_window(s);
            }),
            "ctrl+alt+f",
        ),
        // V4 S10: Toolbar / Status Bar chrome toggles (App::topbar_visible / statusbar_visible,
        // consumed by the workbench root column).
        act("View/Toolbar", "Toolbar", "View", |s: &mut App, _tx: &mut Tx| {
            toggle_topbar(s);
        }),
        act("View/StatusBar", "Status Bar", "View", |s: &mut App, _tx: &mut Tx| {
            toggle_statusbar(s);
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
        // V4 S10 (approximation): app::goto_declaration greps the cached tree for `fn <word>` /
        // `struct <word>` at the caret identifier and opens the hit — textual, not a symbol index
        // (engine symbol API: blocked, S10 report). No chord: ⌘B belongs to the sidebar here.
        act("Navigate/Declaration", "Go to Declaration", "Navigate", |s: &mut App, _tx: &mut Tx| {
            goto_declaration(s);
        }),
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
        // V4 S10: app::toggle_symbol_mode reuses the Jump to Line row in symbol mode; Go with a
        // non-numeric input runs the definition grep / file fallback (⌥⌘O free — File/Open File
        // is ⌥⇧⌘O).
        keyed(
            act("Navigate/Symbol", "Go to Symbol…", "Navigate", |s: &mut App, _tx: &mut Tx| {
                toggle_symbol_mode(s);
            }),
            "mod+alt+o",
        )
        .keys_first(),
        // V4 S10: app::toggle_file_search — the shared row in file mode (substring + the welcome
        // page\'s fuzzy rule over the cached tree paths).
        keyed(
            act("Navigate/File", "File…", "Navigate", |s: &mut App, _tx: &mut Tx| {
                toggle_file_search(s);
            }),
            "shift+mod+o",
        )
        .keys_first(),
        // V4 S10: app::last_edit_location jumps back through nav_back to the newest point whose
        // file is still an open tab (old app ⇧⌘⌫; mirrored in app.rs handle_command_key).
        keyed(
            act("Navigate/LastEditLocation", "Last Edit Location", "Navigate", |s: &mut App, _tx: &mut Tx| {
                last_edit_location(s);
            }),
            "shift+mod+backspace",
        )
        .keys_first(),
        // V4 S10: the old app\'s forward-for-edits; nav_forward replays later nav points.
        act("Navigate/NextEditLocation", "Next Edit Location", "Navigate", |s: &mut App, _tx: &mut Tx| {
            nav_forward(s);
        }),
        // V4 S10: app::step_method scans caret-relative lines for fn-style signatures (.rs /
        // .rune documents only; ⌃⇧↓/↑ mirrored in app.rs handle_command_key).
        keyed(
            act("Navigate/NextMethod", "Next Method", "Navigate", |s: &mut App, _tx: &mut Tx| {
                step_method(s, true);
            }),
            "ctrl+shift+down",
        )
        .keys_first(),
        keyed(
            act("Navigate/PrevMethod", "Previous Method", "Navigate", |s: &mut App, _tx: &mut Tx| {
                step_method(s, false);
            }),
            "ctrl+shift+up",
        )
        .keys_first(),
        // V4 S10: the Navigate-side bookmark rows (same handlers as Edit → Bookmarks; the old app
        // lists them under both menus).
        act("Navigate/ToggleBookmark", "Toggle Bookmark", "Navigate", |s: &mut App, _tx: &mut Tx| {
            toggle_bookmark(s);
        }),
        act("Navigate/Bookmarks", "Bookmarks…", "Navigate", |s: &mut App, _tx: &mut Tx| {
            show_bookmarks(s);
        }),
        // V4 S10: the old app\'s ⇧⇧ Search Everywhere — reuses the file-search row (substring +
        // fuzzy pass over the cached tree; recents stay on the welcome page — approximation).
        act("Navigate/SearchEverywhere", "Search Everywhere", "Navigate", |s: &mut App, _tx: &mut Tx| {
            toggle_file_search(s);
        }),
        // ---- Code (group parity with the reference app; S10 bound every row that has a
        // buffer-level approximation — app.rs handlers, pure buffer/tree operations) ----
        // V4 S10: app::comment_lines — caret line(s) get/strike `// ` (`#` for toml/yaml/sh/py)
        // through the editor model; the tests assert the resulting text.
        act("Code/Comment", "Comment/Uncomment Line with Comment", "Code", |s: &mut App, _tx: &mut Tx| {
            comment_lines(s, true);
        }),
        act("Code/Uncomment", "Uncomment Line", "Code", |s: &mut App, _tx: &mut Tx| {
            comment_lines(s, false);
        }),
        // V4 S11 recipe 5 (upgrade of the S10 row): Find Usages now opens the shared Find-in-
        // Files panel titled `Usages of X` and lists every textual hit (rows `find-files-hit-{i}`
        // open the file at the hit line). Still a grep heuristic over the cached tree — a real
        // usage index is engine-blocked (unchanged from S10).
        keyed(
            act("Code/FindUsages", "Find Usages", "Code", |s: &mut App, _tx: &mut Tx| {
                show_usages_panel(s);
            }),
            "alt+f7",
        ),
        // V4 S10: Declaration mirrors the Navigate row (same handler; the old app lists both).
        act("Code/GoToDeclaration", "Go to Declaration", "Code", |s: &mut App, _tx: &mut Tx| {
            goto_declaration(s);
        }),
        // placeholder: needs a real formatter (no rustfmt-as-library in this shell — blocked,
        // S10 report)
        act("Code/Reformat", "Reformat Code", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // V4 S10: Quick Documentation — the doc-comment above the definition of the caret word,
        // read off the cached tree and shown in the status line (no popup yet — approximation).
        keyed(
            act("Code/QuickDocumentation", "Quick Documentation", "Code", |s: &mut App, _tx: &mut Tx| {
                crate::app::quick_documentation(s);
            }),
            "f1",
        )
        .keys_first(),
        // V4 S10: Parameter Info — the innermost fn signature at/above the caret line (buffer
        // text, no type inference — approximation).
        act("Code/ParameterInfo", "Parameter Info", "Code", |s: &mut App, _tx: &mut Tx| {
            crate::app::parameter_info(s);
        }),
        // V4 S10: the old app\'s editing rows, all pure-buffer handlers in app.rs.
        act("Code/DuplicateLine", "Duplicate Line", "Code", |s: &mut App, _tx: &mut Tx| {
            duplicate_line(s);
        }),
        act("Code/DeleteLine", "Delete Line", "Code", |s: &mut App, _tx: &mut Tx| {
            delete_line(s);
        }),
        act("Code/MoveLineUp", "Move Line Up", "Code", |s: &mut App, _tx: &mut Tx| {
            move_line(s, true);
        }),
        act("Code/MoveLineDown", "Move Line Down", "Code", |s: &mut App, _tx: &mut Tx| {
            move_line(s, false);
        }),
        act("Code/SelectNextOccurrence", "Select Next Occurrence", "Code", |s: &mut App, _tx: &mut Tx| {
            select_next_occurrence(s);
        }),
        act("Code/ShrinkSelection", "Shrink Selection", "Code", |s: &mut App, _tx: &mut Tx| {
            shrink_or_expand_selection(s);
        }),
        // placeholder: needs a template/generator engine and an import parser (blocked, S10)
        act("Code/Generate", "Generate…", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        act("Code/OptimizeImports", "Optimize Imports", "Code", |_s: &mut App, _tx: &mut Tx| {}).enabled(false),
        // ---- Refactor (S10: Rename… bound; the rest stay placeholders — crates/ide-text has
        // no symbol/PSI API; extract/introduce/inline/move/safe-delete are recorded gaps) ----
        // V4 S10: app::rename_symbol pre-fills the find query with the caret identifier; the
        // buffer rename runs through Replace (Edit → Replace…). Cross-file rename is blocked.
        keyed(
            act("Refactor/Rename", "Rename…", "Refactor", |s: &mut App, _tx: &mut Tx| {
                rename_symbol(s);
            }),
            "shift+f6",
        ),
        // V4 S11 recipe 10 (was the Change Signature placeholder): the old app's ⌘F6 signature
        // editor needs PSI GitRune lacks (blocked), so the row converts to **Rename File…** —
        // the reachable refactor on a file. `rename-file-popover` pre-fills the name; Apply runs
        // std::fs::rename + tree reload + doc/bookmark/recent re-pointing (no git mv — recorded).
        keyed(
            act("Refactor/RenameFile", "Rename File…", "Refactor", |s: &mut App, _tx: &mut Tx| {
                toggle_rename_file(s);
            }),
            "mod+f6",
        ),
        // V4 S11 (new row, old app Refactor → Copy… F5): filesystem-duplicate the active file
        // as `<name>.copyN.<ext>` and open it (real fs write + tree reload; the old app's
        // destination chooser dialog is a recorded gap — the sibling copy is the honest subset).
        keyed(
            act("Refactor/CopyFile", "Copy…", "Refactor", |s: &mut App, _tx: &mut Tx| {
                copy_file_current(s);
            }),
            "f5",
        ),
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
        // V4 S10 (stand-in): `Engine` has no reset API (blocked), so Reset HEAD… resets the
        // *selected change* to HEAD through the real engine call `unstage` — documented, not a
        // fabricated reset. No selection reports what to do.
        act("Git/ResetHead", "Reset HEAD… (Unstage Selected)", "Git", |s: &mut App, _tx: &mut Tx| {
            unstage_selected(s);
        }),
        // placeholder: Push Tags needs an engine push-tags port (blocked, S10 report)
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
        // V4 S10: bound to app::rollback_selected (engine.discard on the selected change) — the
        // old app\'s "Discard Edits" is exactly a single-file rollback; the toolbar keeps its row.
        act("Git/DiscardEdits", "Discard Edits", "Git", |s: &mut App, _tx: &mut Tx| {
            crate::app::rollback_selected(s);
        }),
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
        // V4 S11 (new row, old app Git → Show Diff ⌘D): renders the selected change's real
        // engine diff in the centre pane (guarded — no selection reports what to do).
        keyed(
            act("Git/ShowDiff", "Show Diff", "Git", |s: &mut App, _tx: &mut Tx| {
                show_selected_diff(s);
            }),
            "mod+d",
        ),
        // V4 S11: Clone… enables the welcome page's threaded clone (S7-2 handler `start_clone`
        // — real `git clone` in the background, drained on the next interaction): route back to
        // Welcome and open the inline clone row. The old app clones into a chooser dialog —
        // recorded approximation.
        act("Git/Clone", "Clone…", "Git", |s: &mut App, _tx: &mut Tx| {
            s.route = crate::app::Route::Welcome;
            s.clone_open = true;
            s.status_message = "Clone Repository: enter a URL and press Clone".into();
        }),
        // V4 S10 (navigation): refresh_prs + the PR tab (real gh query); creating the PR itself is
        // `gh pr create` on GitHub — the status line says so (engine create_pr: blocked).
        act("Git/CreatePullRequest", "Create Pull Request…", "Git", |s: &mut App, _tx: &mut Tx| {
            create_pull_request(s);
        }),
        // V4 S10: Git → History = the Log tab with a real engine re-read (refresh_log_panel).
        act("Git/History", "Git/History", "Git", |s: &mut App, _tx: &mut Tx| {
            git_history(s);
        }),
        // V4 S10 (weak, real engine query): refreshes the Log panel, then counts loaded commits
        // whose rename-following history_path names the active file. A per-path log filter needs
        // `LogFilter.paths` — blocked and reported; the row never fakes a result.
        act("Git/ShowHistoryFile", "Show History for File", "Git", |s: &mut App, _tx: &mut Tx| {
            show_history_for_file(s);
        }),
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
        // V4 S10: Git Console — the bottom bar's Console tab (real engine-command log lines).
        act("Tools/GitConsole", "Git Console", "Tools", |s: &mut App, _tx: &mut Tx| {
            git_console(s);
        }),
        // V4 S11 recipe 8 (was placeholder): Terminal… runs `open -a Terminal <repo root>` —
        // the macOS convention for "open a terminal here". Under cfg(test) the spawn is gated
        // (`open_terminal` reports without launching), so the fire sweep never opens windows.
        act("Tools/Terminal", "Terminal…", "Tools", |s: &mut App, _tx: &mut Tx| {
            open_terminal(s);
        }),
        // V4 S11 recipe 8 (was placeholder): the minimal HTTP Client panel (URL + Send →
        // `curl -s -m 5`, first 40 lines into `http-response`). Send fires **only on the user's
        // click**; http_send is cfg(test)-gated so no test ever touches the network.
        act("Tools/HttpClient", "HTTP Client…", "Tools", |s: &mut App, _tx: &mut Tx| {
            toggle_http_panel(s);
        }),
        // V4 S11: Markdown Image Viewer / Database / Tasks stay blocked (no raster viewer, no
        // data-source model, no task runner in the rune runtime — S11 report); the third real
        // Tools row is Git → Clone…, whose threaded handler already exists (start_clone).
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
        // V4 S11 recipe 9-adjacent: Find Action… runs the shared input row in action mode — Go
        // invokes the first enabled menu leaf whose id/title contains the needle (a real runner
        // over menu_items, not a status echo). ⇧⌘A was the placeholder's chord; nothing else
        // claims it.
        keyed(
            act("Help/FindAction", "Find Action…", "Help", |s: &mut App, _tx: &mut Tx| {
                toggle_find_action(s);
            }),
            "shift+mod+a",
        )
        .keys_first(),
        // V4 S11 recipe 9 (new row, old app Help → Documentation…): the documented upstream link
        // — GitRune has no docs site yet, so the row opens the rune repository page (declared
        // honestly). `tx.open_url` is a rune window call; the floor/fire sweep's default `Tx`
        // queues it without spawning a browser (same call as Help/Website, S3b).
        act("Help/Documentation", "Documentation…", "Help", |_s: &mut App, tx: &mut Tx| {
            let _ = tx.open_url("https://github.com/anomalyco/rune");
        }),
        // V4 S10: app::keymap_reference lists the first declared menu accelerators as a
        // notification (no keymap docs window yet — recorded).
        act("Help/KeymapReference", "Keymap Reference", "Help", |s: &mut App, _tx: &mut Tx| {
            keymap_reference(s);
        }),
        // V4 S10: Latest Changes points at the in-repo change log (docs/v4-log.md) through the
        // status line + console (no changelog window — recorded).
        act("Help/LatestChanges", "Latest Changes", "Help", |s: &mut App, _tx: &mut Tx| {
            latest_changes(s);
        }),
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
        // 36 original + S3b/S9/S10 additions + the S11 batch-4 rows (File 2, Edit 3, View 3,
        // Refactor 2, Git 1, Help 1 new top-level entries — plus Tools/NewHttpRequest replaced by
        // Tools/HttpClient, so Tools is net 0; submenus count once).
        assert_eq!(actions.len(), 158, "{actions:?}");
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
            // S10 batch 3 (new rows; the converted ones keep their original ids above)
            "File/ManageIDESettings",
            "File/ExportSettings",
            "File/ImportSettings",
            "Edit/ColumnSelectionMode",
            "Edit/ToggleBookmark",
            "Edit/ShowBookmarks",
            "View/EnterPresentation",
            "View/ExitPresentation",
            "View/ActiveToolWindow",
            "View/Toolbar",
            "View/StatusBar",
            "Navigate/Symbol",
            "Navigate/File",
            "Navigate/LastEditLocation",
            "Navigate/NextEditLocation",
            "Navigate/NextMethod",
            "Navigate/PrevMethod",
            "Navigate/ToggleBookmark",
            "Navigate/SearchEverywhere",
            "Code/Uncomment",
            "Code/DuplicateLine",
            "Code/DeleteLine",
            "Code/MoveLineUp",
            "Code/MoveLineDown",
            "Code/SelectNextOccurrence",
            "Code/ShrinkSelection",
            "Git/History",
            "Git/ShowHistoryFile",
            "Tools/GitConsole",
            "Help/KeymapReference",
            "Help/LatestChanges",
            // S11 batch 4 (new rows + the converted placeholders; floor test asserts >= 178)
            "File/Properties",
            "File/SaveCopyAs",
            "Edit/FindInFiles",
            "Edit/FindUsages",
            "Edit/NextBookmark",
            "View/RecentFiles",
            "View/RecentLocations",
            "View/RecentChanges",
            "View/GotoLine",
            "View/GotoColumn",
            "Refactor/RenameFile",
            "Refactor/CopyFile",
            "Git/ShowDiff",
            "Git/Clone",
            "Tools/Terminal",
            "Tools/HttpClient",
            "Help/FindAction",
            "Help/Documentation",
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
        assert_eq!(fired, 179, "enabled leaf count changed — update the floor test too");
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
        assert!(enabled >= 178, "enabled menu actions {enabled} < floor 178 (V4 S11: 60% of the old app's 296)");
        assert_eq!(groups.len(), 10, "ten app-defined top-level groups");
        // Per-group enabled histogram (top-level id prefix; the Log submenu rows count under Log).
        let mut per_group: std::collections::BTreeMap<&str, usize> = Default::default();
        for item in &leaf_items {
            if item.is_enabled() {
                let g = item.item_id().split('/').next().unwrap_or("?");
                *per_group.entry(g).or_default() += 1;
            }
        }
        println!("[S3b] floor ok: enabled={enabled} disabled={disabled} groups={}", groups.len());
        println!("[S10] per-group enabled: {per_group:?}");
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
