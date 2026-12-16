//! T-007 probe: a settings page made of kit parts — a left `Sidebar` of six categories and a
//! right column whose controls follow the selected category — with a live theme switch.
//!
//! The window is wrapped once in `cx.with_kit(&state.theme, …)`. `State::theme` holds either
//! GitRune's Islands Dark theme ([`theme::gitrune_theme`], built from `src/styles/tokens.css`) or
//! rune's own [`KitTheme::neutral`]. Appearance → "Theme: …" replaces that one `KitTheme` in state,
//! so the next frame's kit — and every fill derived from `k.c.*`, including `t007-root`'s page —
//! changes. Rust tests assert structure, state and the rendered page colour (no colour literals).

#![forbid(unsafe_code)]

use gitrune_desktop::theme;
use rune::{AppSpec, Cx, El, col, row, text};
use rune_kit::shell::{Sidebar, SidebarRow, SidebarSection};
use rune_kit::{Button, Checkbox, Kit, KitCx, KitTheme, Switch};

/// The probe window's logical size (points).
const WINDOW: (f32, f32) = (1100.0, 720.0);

/// The six settings categories: `(id, title)`, in nav order.
const CATEGORIES: [(&str, &str); 6] = [
    ("appearance", "Appearance"),
    ("editor", "Editor"),
    ("git", "Git"),
    ("version-control", "Version Control"),
    ("terminal", "Terminal"),
    ("tools", "Tools"),
];

pub struct State {
    /// The window's theme. Created once in [`State::default`] and only *replaced* when the user
    /// switches themes — never rebuilt per frame.
    pub theme: KitTheme,
    /// Which side of the theme toggle is active: `true` = Islands Dark (GitRune tokens).
    pub dark_theme: bool,
    /// The selected settings category id.
    pub selected: &'static str,
    /// Editor font size in points.
    pub font_size: f32,
    /// Editor tab size.
    pub tab_size: usize,
    /// Whether the editor shows line numbers.
    pub line_numbers: bool,
    /// Whether Appearance uses the system accent.
    pub use_accent: bool,
    /// Whether Appearance asks for reduced motion.
    pub reduce_motion: bool,
    /// Whether Git settings auto-fetch remotes.
    pub auto_fetch: bool,
    /// Whether the Git status bar is compact.
    pub compact: bool,
    /// Whether commits are signed.
    pub signed_commits: bool,
    /// Whether Version Control lists untracked files.
    pub show_untracked: bool,
    /// Whether Version Control asks before a force push.
    pub confirm_force_push: bool,
    /// The terminal shell name.
    pub shell: String,
    /// Whether Terminal copies the selection.
    pub copy_on_select: bool,
    /// How often Tools rebuilt the index.
    pub index_rebuilds: u32,
    /// Whether Tools uses an external merge tool.
    pub merge_tool: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            theme: theme::gitrune_theme(),
            dark_theme: true,
            selected: "appearance",
            font_size: 13.0,
            tab_size: 4,
            line_numbers: true,
            use_accent: true,
            reduce_motion: false,
            auto_fetch: true,
            compact: false,
            signed_commits: false,
            show_untracked: true,
            confirm_force_push: true,
            shell: "zsh".to_owned(),
            copy_on_select: true,
            index_rebuilds: 0,
            merge_tool: false,
        }
    }
}

impl State {
    fn title(&self) -> &'static str {
        CATEGORIES.iter().find(|(id, _)| *id == self.selected).map_or("Appearance", |(_, title)| *title)
    }

    /// Swaps the one `KitTheme` held in state: Islands Dark ↔ rune's neutral kit.
    fn toggle_theme(&mut self) {
        if self.dark_theme {
            self.theme = KitTheme::neutral();
            self.dark_theme = false;
        } else {
            self.theme = theme::gitrune_theme();
            self.dark_theme = true;
        }
    }
}

/// A muted caption above a control.
fn caption(key: &str, label: &str, k: &Kit) -> El {
    text(label).key(key).font(k.ty.small).color(k.c.text_faint)
}

/// One nav row: a kit `SidebarRow` (role `listitem`) selecting category `id`.
fn nav_row(s: &State, id: &'static str, title: &'static str, k: &Kit) -> El {
    SidebarRow::new(title)
        .selected(s.selected == id)
        .on_select(move |s: &mut State, _| s.selected = id)
        .build(k)
        .key(format!("nav-{id}"))
}

/// The right column's controls for the selected category. Every category carries 2–4 kit controls.
fn category_body(s: &State, k: &Kit) -> El {
    let body = col().key("category-body").gap(12.0).items_start().child(
        text(s.title()).key("category-title").font(k.ty.ui_medium).color(k.c.text_base),
    );
    match s.selected {
        "editor" => body
            .child(caption("lbl-font-size", "Font size", k))
            .child(
                row()
                    .key("row-font-size")
                    .gap(8.0)
                    .items_center()
                    .child(
                        Button::new("-")
                            .on_press(|s: &mut State| s.font_size = (s.font_size - 1.0).max(10.0))
                            .build(k)
                            .key("btn-font-smaller"),
                    )
                    .child(text(format!("{:.0} pt", s.font_size)).key("val-font-size").color(k.c.text_base))
                    .child(
                        Button::new("+")
                            .on_press(|s: &mut State| s.font_size = (s.font_size + 1.0).min(20.0))
                            .build(k)
                            .key("btn-font-larger"),
                    ),
            )
            .child(caption("lbl-tab-size", "Tab size", k))
            .child(
                Button::new(format!("Tab size: {}", s.tab_size))
                    .on_press(|s: &mut State| {
                        s.tab_size = match s.tab_size {
                            2 => 4,
                            4 => 8,
                            _ => 2,
                        }
                    })
                    .build(k)
                    .key("btn-tab-size"),
            )
            .child(
                Checkbox::new(s.line_numbers)
                    .label("Show line numbers")
                    .on_toggle(|s: &mut State| s.line_numbers = !s.line_numbers)
                    .build(k)
                    .key("chk-line-numbers"),
            ),
        "git" => body
            .child(
                Switch::new(s.auto_fetch)
                    .label("Auto-fetch remotes")
                    .on_toggle(|s: &mut State| s.auto_fetch = !s.auto_fetch)
                    .build(k)
                    .key("sw-auto-fetch"),
            )
            .child(
                Checkbox::new(s.compact)
                    .label("Compact status bar")
                    .on_toggle(|s: &mut State| s.compact = !s.compact)
                    .build(k)
                    .key("chk-compact"),
            )
            .child(
                Button::new("Sign commits")
                    .on_press(|s: &mut State| s.signed_commits = !s.signed_commits)
                    .build(k)
                    .key("btn-sign-commits"),
            )
            .child(text(format!("Signed commits: {}", if s.signed_commits { "on" } else { "off" })).key("val-sign-commits").color(k.c.text_faint)),
        "version-control" => body
            .child(
                Checkbox::new(s.show_untracked)
                    .label("Show untracked files")
                    .on_toggle(|s: &mut State| s.show_untracked = !s.show_untracked)
                    .build(k)
                    .key("chk-untracked"),
            )
            .child(
                Switch::new(s.confirm_force_push)
                    .label("Confirm force push")
                    .on_toggle(|s: &mut State| s.confirm_force_push = !s.confirm_force_push)
                    .build(k)
                    .key("sw-force-push"),
            ),
        "terminal" => body
            .child(caption("lbl-shell", "Shell", k))
            .child(
                Button::new(format!("Shell: {}", s.shell))
                    .on_press(|s: &mut State| {
                        s.shell = if s.shell == "zsh" { "bash".to_owned() } else { "zsh".to_owned() };
                    })
                    .build(k)
                    .key("btn-shell"),
            )
            .child(
                Switch::new(s.copy_on_select)
                    .label("Copy on select")
                    .on_toggle(|s: &mut State| s.copy_on_select = !s.copy_on_select)
                    .build(k)
                    .key("sw-copy-on-select"),
            ),
        "tools" => body
            .child(
                Button::new("Rebuild index")
                    .on_press(|s: &mut State| s.index_rebuilds += 1)
                    .build(k)
                    .key("btn-reindex"),
            )
            .child(text(format!("Index rebuilds: {}", s.index_rebuilds)).key("val-reindex").color(k.c.text_faint))
            .child(
                Checkbox::new(s.merge_tool)
                    .label("Use external merge tool")
                    .on_toggle(|s: &mut State| s.merge_tool = !s.merge_tool)
                    .build(k)
                    .key("chk-merge-tool"),
            ),
        // "appearance" (the default) and anything unknown.
        _ => body
            .child(caption("lbl-theme", "Theme", k))
            .child(
                Button::new(format!("Theme: {}", if s.dark_theme { "Islands Dark" } else { "Neutral" }))
                    .on_press(|s: &mut State| s.toggle_theme())
                    .build(k)
                    .key("btn-theme-next"),
            )
            .child(
                Checkbox::new(s.use_accent)
                    .label("Use system accent colour")
                    .on_toggle(|s: &mut State| s.use_accent = !s.use_accent)
                    .build(k)
                    .key("chk-use-accent"),
            )
            .child(
                Switch::new(s.reduce_motion)
                    .label("Reduce motion")
                    .on_toggle(|s: &mut State| s.reduce_motion = !s.reduce_motion)
                    .build(k)
                    .key("sw-reduce-motion"),
            ),
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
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
                            .rows(CATEGORIES.iter().map(|(id, title)| nav_row(s, id, title, k))),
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

        row().key("t007-root").w_full().h_full().fill(k.c.page).children([nav, content])
    })
}

fn main() {
    rune::run(AppSpec::new("GitRune", WINDOW, State::default, view));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Env;
    use rune::Runtime;
    use rune::runtime::ElementInfo;

    const W: f32 = 1100.0;
    const H: f32 = 720.0;

    fn runtime() -> Runtime<State> {
        let mut rt = Runtime::new(State::default(), view, WINDOW, Env::new(true, 1.0));
        rt.enable_key_warnings();
        rt.frame(0.0);
        rt.frame(0.0);
        rt
    }

    fn info<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap_or_else(|| panic!("missing element keyed {key:?}"))
    }

    /// Elements whose tree path sits under `key`'s element.
    fn under<S: 'static>(rt: &Runtime<S>, key: &str) -> Vec<ElementInfo> {
        let root = info(rt, key);
        let prefix = format!("{}/", root.path);
        rt.elements().into_iter().filter(|e| e.path.starts_with(&prefix) && !e.exiting).collect()
    }

    fn texts_under<S: 'static>(rt: &Runtime<S>, key: &str) -> Vec<String> {
        under(rt, key).into_iter().filter_map(|e| e.text).collect()
    }

    fn page_hex(rt: &Runtime<State>) -> String {
        info(rt, "t007-root").fill.hex()
    }

    #[test]
    fn nav_lists_six_categories_with_appearance_selected() {
        let rt = runtime();
        let nav = info(&rt, "settings-nav");
        let rows: Vec<ElementInfo> = under(&rt, "settings-nav")
            .into_iter()
            .filter(|e| e.role == "listitem")
            .collect();
        let labels: Vec<String> = rows.iter().filter_map(|r| r.label.clone()).collect();
        let selected: Vec<&str> = rows.iter().filter(|r| r.item_selected).filter_map(|r| r.label.as_deref()).collect();
        println!(
            "[T-007] nav={} labels={labels:?} selected={selected:?} state.selected={:?}",
            rows.len(),
            rt.state.selected
        );

        let expected: Vec<&str> = CATEGORIES.iter().map(|(_, title)| *title).collect();
        assert_eq!(labels, expected, "the kit Sidebar must list all six categories: {labels:?}");
        for row in &rows {
            assert!(row.rect[2] > 0.0 && row.rect[3] > 0.0, "nav row {:?} must be laid out: {:?}", row.label, row.rect);
            assert!(
                row.rect[0] >= nav.rect[0] - 0.5 && row.rect[0] + row.rect[2] <= nav.rect[0] + nav.rect[2] + 0.5,
                "nav row {:?} must sit inside settings-nav: row={:?} nav={:?}",
                row.label,
                row.rect,
                nav.rect
            );
        }
        assert_eq!(rt.state.selected, "appearance", "Appearance is selected by default");
        assert_eq!(selected, ["Appearance"], "exactly the Appearance row carries the selection");
        assert_eq!(info(&rt, "category-title").text.as_deref(), Some("Appearance"), "right column shows Appearance");

        // The sidebar is the kit's own list (role=list) inside settings-nav.
        let list = under(&rt, "settings-nav")
            .into_iter()
            .find(|e| e.role == "list" && e.label.as_deref() == Some("Settings"))
            .expect("kit Sidebar list (role=list, label=Settings)");
        println!("[T-007] nav.role={} sidebar-list.role={} sidebar-list.label={:?}", nav.role, list.role, list.label);

        assert_eq!(rt.duplicate_keys(), &[]);
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn clicking_editor_switches_the_right_column() {
        let mut rt = runtime();
        let before = texts_under(&rt, "settings-content");
        println!("[T-007] content before: {before:?}");

        rt.try_click("nav-editor").expect("clicking nav-editor");
        rt.frame(0.0);
        let after = texts_under(&rt, "settings-content");
        println!(
            "[T-007] click nav-editor -> state.selected={:?} content after: {after:?}",
            rt.state.selected
        );

        assert_eq!(rt.state.selected, "editor", "clicking the Editor row updates State::selected");
        assert_eq!(info(&rt, "category-title").text.as_deref(), Some("Editor"), "right column title follows");
        assert!(after.iter().any(|t| t == "Font size"), "Editor column shows a Font size label: {after:?}");
        assert!(after.iter().any(|t| t == "Tab size"), "Editor column shows a Tab size label: {after:?}");
        assert!(!before.iter().any(|t| t == "Font size"), "Appearance did not show the editor controls: {before:?}");
        assert!(info(&rt, "nav-editor").item_selected && !info(&rt, "nav-appearance").item_selected);

        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn right_hand_controls_change_state() {
        let mut rt = runtime();

        // Appearance: the use-accent checkbox.
        assert!(rt.state.use_accent);
        rt.try_click("chk-use-accent").expect("clicking chk-use-accent");
        rt.frame(0.0);
        println!("[T-007] chk-use-accent -> use_accent={}", rt.state.use_accent);
        assert!(!rt.state.use_accent, "clicking the checkbox flips State::use_accent");

        // Editor: line numbers checkbox + a font-size button.
        rt.try_click("nav-editor").expect("clicking nav-editor");
        rt.frame(0.0);
        assert!(rt.state.line_numbers);
        rt.try_click("chk-line-numbers").expect("clicking chk-line-numbers");
        rt.frame(0.0);
        println!("[T-007] chk-line-numbers -> line_numbers={}", rt.state.line_numbers);
        assert!(!rt.state.line_numbers, "clicking the checkbox flips State::line_numbers");
        let size_before = rt.state.font_size;
        rt.try_click("btn-font-larger").expect("clicking btn-font-larger");
        rt.frame(0.0);
        println!("[T-007] btn-font-larger -> font_size {} -> {}", size_before, rt.state.font_size);
        assert_eq!(rt.state.font_size, size_before + 1.0, "the + button bumps the font size");

        // Git: the auto-fetch switch and the sign-commits button.
        rt.try_click("nav-git").expect("clicking nav-git");
        rt.frame(0.0);
        assert_eq!(rt.state.selected, "git");
        assert!(rt.state.auto_fetch);
        rt.try_click("sw-auto-fetch").expect("clicking sw-auto-fetch");
        rt.frame(0.0);
        println!("[T-007] sw-auto-fetch -> auto_fetch={}", rt.state.auto_fetch);
        assert!(!rt.state.auto_fetch, "clicking the switch flips State::auto_fetch");
        rt.try_click("btn-sign-commits").expect("clicking btn-sign-commits");
        rt.frame(0.0);
        println!("[T-007] btn-sign-commits -> signed_commits={}", rt.state.signed_commits);
        assert!(rt.state.signed_commits, "pressing the button flips State::signed_commits");

        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
    }

    #[test]
    fn theme_switch_repaints_the_page() {
        let mut rt = runtime();
        let page_before = page_hex(&rt);
        let id_before = rt.state.theme.id();
        let gitrune_page = theme::tokens().bg_app.hex();
        let neutral_page = Kit::neutral(true).c.page.hex();
        println!(
            "[T-007] before: page={page_before} expected_islands_dark={gitrune_page} neutral={neutral_page} dark_theme={}",
            rt.state.dark_theme
        );
        assert!(rt.state.dark_theme, "Islands Dark is the default");
        assert_eq!(page_before, gitrune_page, "the page starts on tokens.css --bg-app");
        assert_ne!(page_before, neutral_page, "the two themes must differ");

        rt.try_click("btn-theme-next").expect("clicking btn-theme-next");
        // The kit eases token colours with a short motion; finish it before reading the settled fill.
        rt.settle_all();
        rt.frame(0.0);
        let page_after = page_hex(&rt);
        println!(
            "[T-007] after switch: page_before={page_before} page_after={page_after} dark_theme={} theme_id_changed={}",
            rt.state.dark_theme,
            rt.state.theme.id() != id_before
        );
        assert!(!rt.state.dark_theme, "the toggle flips State::dark_theme");
        assert_ne!(rt.state.theme.id(), id_before, "State::theme was replaced with a different KitTheme");
        assert_ne!(page_after, page_before, "the rendered page fill must change with the theme");
        assert_eq!(page_after, neutral_page, "Neutral renders Kit::neutral(true).c.page");
        let content_after = texts_under(&rt, "settings-content");
        println!("[T-007] content after theme switch: {content_after:?}");
        assert!(content_after.iter().any(|t| t == "Theme: Neutral"), "button label follows the theme: {content_after:?}");

        // And back again: the original theme is rebuilt by gitrune_theme().
        rt.try_click("btn-theme-next").expect("clicking btn-theme-next again");
        rt.settle_all();
        rt.frame(0.0);
        let page_again = page_hex(&rt);
        println!(
            "[T-007] switched back: page_again={page_again} dark_theme={}",
            rt.state.dark_theme
        );
        assert!(rt.state.dark_theme, "the second click returns to Islands Dark");
        assert_eq!(page_again, page_before, "the page returns to the GitRune page colour");
        let content_again = texts_under(&rt, "settings-content");
        println!("[T-007] content after switching back: {content_again:?}");
        assert!(content_again.iter().any(|t| t == "Theme: Islands Dark"), "button label returns: {content_again:?}");

        assert_eq!(rt.duplicate_keys(), &[], "duplicate sibling keys: {:?}", rt.duplicate_keys());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());

        // The page fill really spans the window.
        let root = info(&rt, "t007-root").rect;
        assert!(root[0].abs() < 0.01 && root[1].abs() < 0.01, "t007-root starts at (0,0): {root:?}");
        assert!((root[2] - W).abs() < 0.5 && (root[3] - H).abs() < 0.5, "t007-root fills {W}x{H}: {root:?}");
    }
}