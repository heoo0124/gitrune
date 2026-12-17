//! GitRune's Settings window (M2 T-203): the T-007 probe page turned into part of the real
//! app. Left: a kit `Sidebar` with six categories (`nav-<id>`); right: the selected category's
//! kit controls bound to `App::settings_*`. `btn-theme-next` swaps `App::theme` between
//! GitRune's tokens theme and rune's neutral kit — both windows share `App`, so the main window
//! follows on its next frame.
//!
//! Opened by the native menu `File/Settings…` (⌘,): `menu.rs` calls `Tx::open_shared_window`
//! with [`settings_view`] as the shared window's view; closing it drops only that window.

use rune::{Cx, El, col, row, text};
use rune_kit::shell::{Sidebar, SidebarRow, SidebarSection};
use rune_kit::{Button, Checkbox, Kit, KitCx, KitTheme, Switch};

use crate::app::App;

/// The six settings categories: `(id, title)`, in nav order.
pub const CATEGORIES: [(&str, &str); 6] = [
    ("appearance", "Appearance"),
    ("editor", "Editor"),
    ("git", "Git"),
    ("version-control", "Version Control"),
    ("terminal", "Terminal"),
    ("tools", "Tools"),
];

/// The shared Settings window's size in points.
pub const SETTINGS_SIZE: (f32, f32) = (980.0, 700.0);

/// Swaps the one `KitTheme` held in `App`: Islands Dark ↔ rune's neutral kit.
pub fn toggle_theme(s: &mut App) {
    if s.settings_dark_theme {
        s.theme = KitTheme::neutral();
        s.settings_dark_theme = false;
    } else {
        s.theme = crate::theme::gitrune_theme();
        s.settings_dark_theme = true;
    }
}

/// Title of the selected category.
fn title(s: &App) -> &'static str {
    CATEGORIES.iter().find(|(id, _)| *id == s.settings_selected).map_or("Appearance", |(_, t)| *t)
}

/// A muted caption above a control.
fn caption(key: &str, label: &str, k: &Kit) -> El {
    text(label).key(key).font(k.ty.small).color(k.c.text_faint)
}

/// One nav row: a kit `SidebarRow` selecting category `id`.
fn nav_row(s: &App, id: &'static str, title: &'static str, k: &Kit) -> El {
    SidebarRow::new(title)
        .selected(s.settings_selected == id)
        .on_select(move |s: &mut App, _| s.settings_selected = id)
        .build(k)
        .key(format!("nav-{id}"))
}

/// The right column's controls for the selected category (2–4 kit controls each).
fn category_body(s: &App, k: &Kit) -> El {
    let body = col().key("category-body").gap(12.0).items_start().child(
        text(title(s)).key("category-title").font(k.ty.ui_medium).color(k.c.text_base),
    );
    match s.settings_selected {
        "editor" => body
            .child(caption("lbl-font-size", "Font size", k))
            .child(
                row()
                    .key("row-font-size")
                    .gap(8.0)
                    .items_center()
                    .child(
                        Button::new("-")
                            .on_press(|s: &mut App| s.settings_font_size = (s.settings_font_size - 1.0).max(10.0))
                            .build(k)
                            .key("btn-font-smaller"),
                    )
                    .child(text(format!("{:.0} pt", s.settings_font_size)).key("val-font-size").color(k.c.text_base))
                    .child(
                        Button::new("+")
                            .on_press(|s: &mut App| s.settings_font_size = (s.settings_font_size + 1.0).min(20.0))
                            .build(k)
                            .key("btn-font-larger"),
                    ),
            )
            .child(caption("lbl-tab-size", "Tab size", k))
            .child(
                Button::new(format!("Tab size: {}", s.settings_tab_size))
                    .on_press(|s: &mut App| {
                        s.settings_tab_size = match s.settings_tab_size {
                            2 => 4,
                            4 => 8,
                            _ => 2,
                        }
                    })
                    .build(k)
                    .key("btn-tab-size"),
            )
            .child(
                Checkbox::new(s.settings_line_numbers)
                    .label("Show line numbers")
                    .on_toggle(|s: &mut App| s.settings_line_numbers = !s.settings_line_numbers)
                    .build(k)
                    .key("chk-line-numbers"),
            ),
        "git" => body
            .child(
                Switch::new(s.settings_auto_fetch)
                    .label("Auto-fetch remotes")
                    .on_toggle(|s: &mut App| s.settings_auto_fetch = !s.settings_auto_fetch)
                    .build(k)
                    .key("sw-auto-fetch"),
            )
            .child(
                Checkbox::new(s.settings_compact)
                    .label("Compact status bar")
                    .on_toggle(|s: &mut App| s.settings_compact = !s.settings_compact)
                    .build(k)
                    .key("chk-compact"),
            )
            .child(
                Button::new("Sign commits")
                    .on_press(|s: &mut App| s.settings_signed_commits = !s.settings_signed_commits)
                    .build(k)
                    .key("btn-sign-commits"),
            )
            .child(
                text(format!("Signed commits: {}", if s.settings_signed_commits { "on" } else { "off" }))
                    .key("val-sign-commits")
                    .color(k.c.text_faint),
            ),
        "version-control" => body
            .child(
                Checkbox::new(s.settings_show_untracked)
                    .label("Show untracked files")
                    .on_toggle(|s: &mut App| s.settings_show_untracked = !s.settings_show_untracked)
                    .build(k)
                    .key("chk-untracked"),
            )
            .child(
                Switch::new(s.settings_confirm_force_push)
                    .label("Confirm force push")
                    .on_toggle(|s: &mut App| s.settings_confirm_force_push = !s.settings_confirm_force_push)
                    .build(k)
                    .key("sw-force-push"),
            ),
        "terminal" => body
            .child(caption("lbl-shell", "Shell", k))
            .child(
                Button::new(format!("Shell: {}", s.settings_shell))
                    .on_press(|s: &mut App| {
                        s.settings_shell = if s.settings_shell == "zsh" { "bash".to_owned() } else { "zsh".to_owned() };
                    })
                    .build(k)
                    .key("btn-shell"),
            )
            .child(
                Switch::new(s.settings_copy_on_select)
                    .label("Copy on select")
                    .on_toggle(|s: &mut App| s.settings_copy_on_select = !s.settings_copy_on_select)
                    .build(k)
                    .key("sw-copy-on-select"),
            ),
        "tools" => body
            .child(
                Button::new("Rebuild index")
                    .on_press(|s: &mut App| s.settings_index_rebuilds += 1)
                    .build(k)
                    .key("btn-reindex"),
            )
            .child(text(format!("Index rebuilds: {}", s.settings_index_rebuilds)).key("val-reindex").color(k.c.text_faint))
            .child(
                Checkbox::new(s.settings_merge_tool)
                    .label("Use external merge tool")
                    .on_toggle(|s: &mut App| s.settings_merge_tool = !s.settings_merge_tool)
                    .build(k)
                    .key("chk-merge-tool"),
            ),
        // "appearance" (the default) and anything unknown.
        _ => body
            .child(caption("lbl-theme", "Theme", k))
            .child(
                Button::new(format!("Theme: {}", if s.settings_dark_theme { "Islands Dark" } else { "Neutral" }))
                    .on_press(|s: &mut App| toggle_theme(s))
                    .build(k)
                    .key("btn-theme-next"),
            )
            .child(
                Checkbox::new(s.settings_use_accent)
                    .label("Use system accent colour")
                    .on_toggle(|s: &mut App| s.settings_use_accent = !s.settings_use_accent)
                    .build(k)
                    .key("chk-use-accent"),
            )
            .child(
                Switch::new(s.settings_reduce_motion)
                    .label("Reduce motion")
                    .on_toggle(|s: &mut App| s.settings_reduce_motion = !s.settings_reduce_motion)
                    .build(k)
                    .key("sw-reduce-motion"),
            ),
    }
}

/// The Settings window's view (`SharedWindowSpec::new("settings", "Settings", SETTINGS_SIZE, settings_view)`).
pub fn settings_view(s: &App, cx: &mut Cx<App>) -> El {
    cx.with_kit(&s.theme, |cx| {
        let kit = cx.kit();
        let k: &Kit = &kit;

        // Left: the kit `Sidebar` with one "Settings" section of six selectable rows.
        let nav = col()
            .key("settings-nav")
            .w(220.0)
            .h_full()
            .min_h(0.0)
            .fill(k.c.bg_deep)
            .child(
                Sidebar::new()
                    .label("Settings")
                    .section(
                        SidebarSection::new("Settings")
                            .count(CATEGORIES.len())
                            .rows(CATEGORIES.iter().map(|(id, t)| nav_row(s, id, t, k))),
                    )
                    .build(k)
                    .key("settings-sidebar"),
            );

        // Right: the selected category's kit controls.
        let content = col()
            .key("settings-content")
            .grow(1.0)
            .h_full()
            .min_h(0.0)
            .padding(24.0)
            .gap(14.0)
            .items_start()
            .child(text("Settings").key("settings-title").font(k.ty.ui_medium).color(k.c.text_base))
            .child(category_body(s, k));

        row().key("settings-root").w_full().h_full().fill(k.c.page).children([nav, content])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::runtime::ElementInfo;
    use rune::{Env, Runtime};

    fn settings_runtime() -> Runtime<App> {
        let app = App::new(std::env::temp_dir().join("gitrune-t203-recents"));
        let mut rt = Runtime::new(app, settings_view, SETTINGS_SIZE, Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    fn info(rt: &Runtime<App>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap_or_else(|| panic!("missing element keyed {key:?}"))
    }

    #[test]
    fn settings_view_renders_six_categories_and_appearance_controls() {
        let rt = settings_runtime();
        for key in ["settings-root", "settings-nav", "settings-sidebar", "settings-content", "settings-title", "category-title", "btn-theme-next", "chk-use-accent", "sw-reduce-motion"] {
            let _ = info(&rt, key);
        }
        for (id, _) in CATEGORIES {
            let _ = info(&rt, &format!("nav-{id}"));
        }
        let title = info(&rt, "category-title").text.unwrap_or_default();
        println!("[T-203] category-title={title:?} root={:?}", info(&rt, "settings-root").rect);
        assert_eq!(title, "Appearance");
        let root = info(&rt, "settings-root").rect;
        assert!((root[2] - SETTINGS_SIZE.0).abs() < 0.5 && (root[3] - SETTINGS_SIZE.1).abs() < 0.5, "settings-root fills the window: {root:?}");
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.overflow_warnings().is_empty(), "overflow: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn clicking_a_category_shows_its_controls_and_they_edit_app_state() {
        let mut rt = settings_runtime();
        rt.try_click("nav-editor").expect("clicking nav-editor");
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(rt.state.settings_selected, "editor");
        assert_eq!(info(&rt, "category-title").text.as_deref(), Some("Editor"));
        let ks: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        for k in ["btn-font-smaller", "btn-font-larger", "btn-tab-size", "chk-line-numbers"] {
            assert!(ks.iter().any(|x| x == k), "missing {k}: {ks:?}");
        }
        rt.try_click("btn-font-larger").unwrap();
        rt.frame(0.0);
        assert_eq!(rt.state.settings_font_size, 14.0, "font size +1");
        rt.try_click("btn-font-smaller").unwrap();
        rt.frame(0.0);
        assert_eq!(rt.state.settings_font_size, 13.0);
        rt.try_click("btn-tab-size").unwrap();
        rt.frame(0.0);
        assert_eq!(rt.state.settings_tab_size, 8, "tab size cycles 4 -> 8");
        rt.try_click("chk-line-numbers").unwrap();
        rt.frame(0.0);
        assert!(!rt.state.settings_line_numbers);
        // and back to a different category
        rt.try_click("nav-git").unwrap();
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(info(&rt, "category-title").text.as_deref(), Some("Git"));
        let ks: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(ks.iter().any(|x| x == "sw-auto-fetch") && ks.iter().any(|x| x == "btn-sign-commits"), "{ks:?}");
        println!("[T-203] editor controls + git category work; font={} tab={}", rt.state.settings_font_size, rt.state.settings_tab_size);
    }

    #[test]
    fn theme_button_swaps_the_app_theme_and_back() {
        let mut rt = settings_runtime();
        let before = info(&rt, "settings-root").fill.hex();
        assert!(rt.state.settings_dark_theme);
        rt.try_click("btn-theme-next").expect("theme button");
        rt.settle_all();
        rt.frame(0.0);
        let after = info(&rt, "settings-root").fill.hex();
        println!("[T-203] theme fill {before} -> {after}");
        assert_ne!(before, after, "the page fill must change with the theme");
        assert!(!rt.state.settings_dark_theme);
        rt.try_click("btn-theme-next").unwrap();
        rt.settle_all();
        rt.frame(0.0);
        let back = info(&rt, "settings-root").fill.hex();
        assert_eq!(back, before, "toggling back restores the GitRune theme page fill");
        assert!(rt.state.settings_dark_theme);
    }

    #[test]
    fn every_category_renders_without_overflow() {
        let mut rt = settings_runtime();
        for (id, t) in CATEGORIES {
            rt.update(|s, _| s.settings_selected = id);
            rt.frame(0.0);
            rt.frame(0.0);
            assert_eq!(info(&rt, "category-title").text.as_deref(), Some(t), "category {id}");
            assert!(rt.overflow_warnings().is_empty(), "overflow in {id}: {:?}", rt.overflow_warnings());
            assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings in {id}: {:?}", rt.key_warnings());
        }
        println!("[T-203] all {} categories render clean", CATEGORIES.len());
    }
}
