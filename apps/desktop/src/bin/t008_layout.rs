//! T-008 probe: the three-pane GitRune shell skeleton built from rune-kit's own containers.
//!
//! Left: a `Sidebar` (a `SidebarSection` of project files) docked in `SplitView`'s sidebar
//! (`PaneState`, 240 pt). Right: `SplitPane::vertical` splits the centre area (its own
//! `TabStrip` + content line) from the bottom panel (its own `TabStrip` + content line).
//! Both strips are live: selecting a tab updates state and the keyed content line below follows
//! the active tab.

#![forbid(unsafe_code)]

use rune::{Cx, El, col, text};
use rune_kit::Kit;
use rune_kit::shell::{
    PaneState, Sidebar, SidebarRow, SidebarSection, SplitPane, SplitView, TabDragState, TabItem, TabOrientation, TabStrip,
};

/// Files shown as `SidebarRow`s in the left "Project" section.
const FILES: [&str; 7] = ["src/", "Cargo.toml", "README.md", "docs/", "crates/", "scripts/", ".gitignore"];

/// Centre tabs: `(id, title)`.
const CENTER_TABS: [(&str, &str); 3] = [("welcome", "Welcome"), ("readme", "README.md"), ("history", "History")];

/// Bottom panel tabs: `(id, title)`.
const BOTTOM_TABS: [(&str, &str); 3] = [("git", "Git"), ("commit", "Commit"), ("log", "Log")];

pub struct State {
    /// The left sidebar's width/open state, owned by the app and bound through `SplitView`.
    pub sidebar: PaneState,
    /// Gesture state behind the centre `TabStrip`.
    pub center_drag: TabDragState,
    /// Gesture state behind the bottom `TabStrip`.
    pub bottom_drag: TabDragState,
    /// Id of the active centre tab.
    pub active_center: String,
    /// Id of the active bottom tab.
    pub active_bottom: String,
    /// Centre/bottom split ratio (first pane's share), bound through `SplitPane::on_change`.
    pub split_ratio: f32,
    /// Selected sidebar row.
    pub picked_file: usize,
    /// Whether the "Project" sidebar section is collapsed.
    pub sidebar_collapsed: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            sidebar: PaneState::new(240.0).range(180.0, 420.0),
            center_drag: TabDragState::default(),
            bottom_drag: TabDragState::default(),
            active_center: "welcome".into(),
            active_bottom: "git".into(),
            split_ratio: 0.72,
            picked_file: 2,
            sidebar_collapsed: false,
        }
    }
}

impl State {
    fn center_title(&self) -> &str {
        CENTER_TABS.iter().find(|(id, _)| *id == self.active_center).map_or(self.active_center.as_str(), |(_, title)| title)
    }

    fn bottom_title(&self) -> &str {
        BOTTOM_TABS.iter().find(|(id, _)| *id == self.active_bottom).map_or(self.active_bottom.as_str(), |(_, title)| title)
    }
}

fn file_row(s: &State, i: usize, k: &Kit) -> El {
    SidebarRow::new(FILES[i])
        .selected(s.picked_file == i)
        .on_select(move |s: &mut State, _| s.picked_file = i)
        .build(k)
        .key(format!("file-{i}"))
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let k = Kit::neutral(true);

    // Left column: kit `Sidebar` with one collapsible section of file rows.
    let left = Sidebar::new()
        .label("Files")
        .section(
            SidebarSection::new("Project")
                .count(FILES.len())
                .collapsed(s.sidebar_collapsed)
                .on_toggle(|s: &mut State, _| s.sidebar_collapsed = !s.sidebar_collapsed)
                .rows((0..FILES.len()).map(|i| file_row(s, i, &k))),
        )
        .build(&k)
        .fill(k.c.bg_deep)
        .key("pane-left");

    // Centre top: kit `TabStrip` + the active tab's title.
    let center = col()
        .key("pane-center")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(k.c.bg_base)
        .child(
            TabStrip::new("center-tabs", TabOrientation::Horizontal)
                .label("Open editors")
                .tabs(CENTER_TABS.iter().map(|(id, title)| TabItem::new(*id, *title)))
                .active(Some(s.active_center.as_str()))
                .drag_state(&s.center_drag, |s: &mut State| &mut s.center_drag)
                .on_select(|s: &mut State, id, _| s.active_center = id.to_owned())
                .build(&k),
        )
        .child(
            col()
                .key("center-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(16.0)
                .pt(14.0)
                .child(text(s.center_title().to_owned()).key("center-content").font(k.ty.ui_medium).color(k.c.text_base)),
        );

    // Centre bottom: the bottom panel's own kit `TabStrip` + the active tab's title.
    let bottom = col()
        .key("pane-bottom")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(k.c.bg_deep)
        .child(
            TabStrip::new("bottom-tabs", TabOrientation::Horizontal)
                .label("Bottom panel")
                .tabs(BOTTOM_TABS.iter().map(|(id, title)| TabItem::new(*id, *title)))
                .active(Some(s.active_bottom.as_str()))
                .drag_state(&s.bottom_drag, |s: &mut State| &mut s.bottom_drag)
                .on_select(|s: &mut State, id, _| s.active_bottom = id.to_owned())
                .build(&k),
        )
        .child(
            col()
                .key("bottom-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(16.0)
                .pt(10.0)
                .child(text(s.bottom_title().to_owned()).key("bottom-content").font(k.ty.ui_medium).color(k.c.text_base)),
        );

    // Right column: kit `SplitPane`, centre over bottom.
    let right = SplitPane::vertical(s.split_ratio, center, bottom)
        .key("split-center-bottom")
        .min_sizes(160.0, 120.0)
        .label("Resize centre and bottom panes")
        .on_change(|s: &mut State, ratio| s.split_ratio = ratio)
        .build(&k);

    // Window: kit `SplitView` owns the resizable left sidebar next to the right column.
    col()
        .key("layout-root")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .child(
            SplitView::new(right)
                .key("layout-split")
                .sidebar(&s.sidebar, |s: &mut State| &mut s.sidebar, left)
                .titlebar(false)
                .flat_main(true)
                .frame_inset(0.0)
                .build(&k),
        )
}

fn main() {
    rune::run(rune::AppSpec::new("GitRune", (1200.0, 800.0), State::default, view));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Env;
    use rune::Runtime;
    use rune::runtime::ElementInfo;

    const WINDOW: (f32, f32) = (1200.0, 800.0);
    const W: f32 = 1200.0;
    const H: f32 = 800.0;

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
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element keyed {key:?}"))
    }

    fn rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
        info(rt, key).rect
    }

    fn text_of<S: 'static>(rt: &Runtime<S>, key: &str) -> String {
        info(rt, key).text.unwrap_or_else(|| panic!("element {key:?} has no text"))
    }

    /// The tab slot keyed `t-{id}` and the plain title text drawn inside it for tab `id`.
    ///
    /// The kit's tab heading isolates its label for bidi (`El::isolate`), so the rendered text is
    /// wrapped in U+2068 (FSI) .. U+2069 (PDI); those two direction marks are stripped here.
    fn tab_title<S: 'static>(rt: &Runtime<S>, id: &str) -> (ElementInfo, String) {
        let slot = info(rt, &format!("t-{id}"));
        let needle = format!("/t-{id}/");
        let title = rt
            .elements()
            .into_iter()
            .find(|e| e.path.contains(&needle) && e.key.as_deref() == Some("label") && e.text.is_some())
            .unwrap_or_else(|| panic!("no title text under tab t-{id}"));
        let raw = title.text.unwrap();
        let plain: String = raw.chars().filter(|c| !matches!(c, '\u{2068}' | '\u{2069}')).collect();
        (slot, plain)
    }

    /// Positive area where two rects overlap (0 when they are disjoint or only touch).
    fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 {
        let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
        let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
        w.max(0.0) * h.max(0.0)
    }

    #[test]
    fn three_panes_fill_the_window_without_overlap() {
        let rt = runtime();
        let root = rect(&rt, "layout-root");
        let left = rect(&rt, "pane-left");
        let center = rect(&rt, "pane-center");
        let bottom = rect(&rt, "pane-bottom");
        let split = rect(&rt, "split-center-bottom");
        let center_tabs = rect(&rt, "center-tabs");
        let bottom_tabs = rect(&rt, "bottom-tabs");
        println!(
            "[T-008 layout] layout-root={root:?} pane-left={left:?} pane-center={center:?} \
             pane-bottom={bottom:?} split={split:?} center-tabs={center_tabs:?} bottom-tabs={bottom_tabs:?}"
        );

        // The whole window is the keyed root and fills 1200x800.
        assert!((root[0]).abs() < 0.01 && (root[1]).abs() < 0.01, "layout-root must start at (0,0): {root:?}");
        assert!((root[2] - W).abs() < 0.5 && (root[3] - H).abs() < 0.5, "layout-root must fill the window: {root:?}");

        // Every pane is inside the window and has a non-zero area.
        for (name, r) in [("pane-left", left), ("pane-center", center), ("pane-bottom", bottom)] {
            assert!(
                r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= W + 0.5 && r[1] + r[3] <= H + 0.5,
                "{name} must be inside the 1200x800 window: {r:?}"
            );
            assert!(r[2] > 0.0 && r[3] > 0.0, "{name} must have a non-zero size: {r:?}");
        }

        // Left sidebar: flush against the window's leading edge and a sane width.
        assert!(left[0].abs() < 0.01, "pane-left must start at x=0: {left:?}");
        assert!(left[1].abs() < 0.5 && (left[3] - H).abs() < 0.5, "pane-left must span the full window height: {left:?}");
        assert!((150.0..=420.0).contains(&left[2]), "pane-left width must be in 150..=420: {}", left[2]);
        assert!(left[2] <= W * 0.4, "pane-left must take at most 40% of the window: {}", left[2]);

        // Right column: centre over bottom, both starting at (or right of) the sidebar's edge.
        assert!(center[0] >= left[0] + left[2] - 1.0, "pane-center must start at/after the sidebar edge: left={left:?} center={center:?}");
        assert!(center[2] > 500.0, "pane-center must be wider than 500pt: {center:?}");
        assert!(bottom[0] >= left[0] + left[2] - 1.0, "pane-bottom must sit in the right region: left={left:?} bottom={bottom:?}");
        assert!(bottom[1] >= center[1] + center[3] - 1.0, "pane-bottom must start at/below centre's bottom: center={center:?} bottom={bottom:?}");
        assert!(
            (bottom[1] + bottom[3] - H).abs() <= 1.0,
            "pane-bottom must reach the window bottom (~800): {bottom:?}"
        );
        // Centre and bottom share the same right-hand column.
        assert!((bottom[0] - center[0]).abs() <= 0.5, "centre and bottom must share x: center={center:?} bottom={bottom:?}");
        assert!((bottom[2] - center[2]).abs() <= 0.5, "centre and bottom must share width: center={center:?} bottom={bottom:?}");
        // The split pane itself spans the right column top to bottom.
        assert!((split[0] - center[0]).abs() <= 0.5 && (split[2] - center[2]).abs() <= 0.5, "split must span the right column: {split:?}");
        assert!(split[1].abs() < 0.5 && (split[3] - H).abs() < 0.5, "split must fill the right column height: {split:?}");

        // Pairwise disjoint: no pane overlaps another by any positive area.
        for (a, an, b, bn) in [
            (left, "pane-left", center, "pane-center"),
            (left, "pane-left", bottom, "pane-bottom"),
            (center, "pane-center", bottom, "pane-bottom"),
        ] {
            let area = overlap(a, b);
            assert!(area <= 0.01, "{an} and {bn} overlap by {area}pt²: {a:?} vs {b:?}");
        }

        // Both kit TabStrips are mounted inside their panes.
        for (name, pane, strip) in [("center-tabs", center, center_tabs), ("bottom-tabs", bottom, bottom_tabs)] {
            assert!(strip[2] > 0.0 && strip[3] > 0.0, "{name} must be laid out: {strip:?}");
            assert!(
                strip[0] >= pane[0] - 0.5 && strip[0] + strip[2] <= pane[0] + pane[2] + 0.5,
                "{name} must sit inside its pane: strip={strip:?} pane={pane:?}"
            );
            assert!(
                strip[1] >= pane[1] - 0.5 && strip[1] + strip[3] <= pane[1] + pane[3] + 0.5,
                "{name} must sit inside its pane: strip={strip:?} pane={pane:?}"
            );
        }

        // The left pane really holds kit Sidebar rows (role=listitem), not custom boxes.
        let rows: Vec<ElementInfo> =
            rt.elements().into_iter().filter(|e| e.path.contains("/pane-left/") && e.role == "listitem").collect();
        let labels: Vec<String> = rows.iter().filter_map(|r| r.label.clone()).collect();
        println!("[T-008 sidebar] rows={} labels={labels:?}", rows.len());
        assert_eq!(rows.len(), FILES.len(), "sidebar must show all {} Project rows: {labels:?}", FILES.len());
        for (row, name) in rows.iter().zip(FILES) {
            assert_eq!(row.label.as_deref(), Some(name));
            assert!(row.rect[2] > 0.0 && row.rect[3] > 0.0, "sidebar row {name:?} must be laid out: {:?}", row.rect);
        }
        let selected: Vec<&str> = rows.iter().filter(|r| r.item_selected).filter_map(|r| r.label.as_deref()).collect();
        assert_eq!(selected, [FILES[2]], "only the picked row is selected");

        // The left pane is kit `Sidebar` (`role="list"`, labelled by `.label("Files")`) inside
        // `SplitView`'s sidebar region.
        let pane_left = info(&rt, "pane-left");
        let sidebar_list = rt
            .elements()
            .into_iter()
            .find(|e| e.role == "list" && e.label.as_deref() == Some("Files"))
            .expect("kit Sidebar list (role=list, label=Files)");
        let section = rt
            .elements()
            .into_iter()
            .find(|e| e.role == "group" && e.label.as_deref() == Some("Project"))
            .expect("kit SidebarSection (role=group, label=Project)");
        let region = info(&rt, "sidebar-pane");
        assert!(sidebar_list.path.contains("/pane-left/"), "the Sidebar list must live under pane-left: {}", sidebar_list.path);
        assert!(pane_left.path.contains("/sidebar-pane/"), "pane-left must be SplitView's sidebar slot: {}", pane_left.path);
        assert_eq!(region.role, "region");
        assert_eq!(region.label.as_deref(), Some("Sidebar"));
        assert!((pane_left.rect[0] - 0.0).abs() < 0.01 && pane_left.rect[2] == 240.0, "pane-left is the 240pt sidebar: {:?}", pane_left.rect);
        println!(
            "[T-008 sidebar] pane-left.role={} sidebar-list.role={} sidebar-list.label={:?} section.role={} section.expanded={:?}",
            pane_left.role, sidebar_list.role, sidebar_list.label, section.role, section.expanded
        );

        // Both panes carry a kit `TabStrip` (`role="tablist"`) whose tabs are `role="tab"` slots.
        for (strip_key, pane_key, pane_rect, list_label) in [
            ("center-tabs", "pane-center", center, "Open editors"),
            ("bottom-tabs", "pane-bottom", bottom, "Bottom panel"),
        ] {
            let strip = info(&rt, strip_key);
            let list = rt
                .elements()
                .into_iter()
                .find(|e| e.role == "tablist" && e.label.as_deref() == Some(list_label))
                .unwrap_or_else(|| panic!("kit TabStrip tablist labelled {list_label:?}"));
            assert!(list.path.contains(&format!("/{pane_key}/")), "{strip_key} tablist must live under {pane_key}: {}", list.path);
            assert!(strip.rect[2] > 0.0 && strip.rect[3] > 0.0, "{strip_key} must be laid out: {:?}", strip.rect);
            assert!(strip.rect[0] >= pane_rect[0] - 0.5 && strip.rect[1] >= pane_rect[1] - 0.5, "{strip_key} inside its pane");
            let tabs: Vec<String> = rt
                .elements()
                .into_iter()
                .filter(|e| e.role == "tab" && e.path.contains(&format!("/{strip_key}/")))
                .filter_map(|e| e.label)
                .collect();
            println!("[T-008 tabs] {strip_key}: tablist.label={:?} tabs={tabs:?}", list.label);
            assert_eq!(tabs.len(), 3, "{strip_key} must hold 3 tabs: {tabs:?}");
        }
        assert!(rt.find("center-tabs").is_some() && rt.find("bottom-tabs").is_some(), "both TabStrips must be findable");

        // No layout overflow and no key warnings (same list `--tree` reports as `warnings`).
        assert_eq!(rt.duplicate_keys(), &[], "duplicate sibling keys: {:?}", rt.duplicate_keys());
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings: {:?}", rt.key_warnings());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings: {:?}", rt.overflow_warnings());
    }

    #[test]
    fn tab_strips_are_live_and_clicking_a_tab_switches_the_content() {
        let mut rt = runtime();

        // Initial: centre shows "Welcome", bottom shows "Git"; each is the selected tab of its strip.
        let (welcome, welcome_text) = tab_title(&rt, "welcome");
        assert_eq!(welcome.role, "tab", "t-welcome must be a tab");
        assert!(welcome.item_selected, "t-welcome starts selected");
        assert_eq!(welcome.label.as_deref(), Some("Welcome"));
        assert_eq!(welcome_text, "Welcome", "active centre tab's title text");
        let (git, git_text) = tab_title(&rt, "git");
        assert_eq!(git.role, "tab", "t-git must be a tab");
        assert!(git.item_selected, "t-git starts selected");
        assert_eq!(git.label.as_deref(), Some("Git"));
        assert_eq!(git_text, "Git", "active bottom tab's title text");
        let center_before = text_of(&rt, "center-content");
        let bottom_before = text_of(&rt, "bottom-content");
        println!(
            "[T-008 tabs] before: center-content={center_before:?} active_center={:?} t-welcome.selected={} \
             bottom-content={bottom_before:?} active_bottom={:?} t-git.selected={}",
            rt.state.active_center, welcome.item_selected, rt.state.active_bottom, git.item_selected
        );
        assert_eq!(center_before, "Welcome");
        assert_eq!(bottom_before, "Git");
        for (id, title) in CENTER_TABS.iter().chain(BOTTOM_TABS.iter()) {
            let (slot, text) = tab_title(&rt, id);
            assert_eq!(slot.role, "tab", "t-{id} must be a tab");
            assert_eq!(slot.label.as_deref(), Some(*title), "t-{id} accessible label");
            assert_eq!(text, *title, "t-{id} title text");
        }

        // Click the second centre tab: the strip's on_select updates state and the content follows.
        let readme_rect = info(&rt, "t-readme").rect;
        rt.try_click("t-readme").expect("clicking t-readme");
        rt.frame(0.0);
        let center_after = text_of(&rt, "center-content");
        let (readme, readme_text) = tab_title(&rt, "readme");
        let welcome_after = info(&rt, "t-welcome");
        println!(
            "[T-008 tabs] click t-readme at ({:.1},{:.1}) -> active_center={:?} center-content={center_after:?} \
             t-readme.selected={} t-welcome.selected={} readme_title={readme_text:?}",
            readme_rect[0] + readme_rect[2] / 2.0,
            readme_rect[1] + readme_rect[3] / 2.0,
            rt.state.active_center,
            readme.item_selected,
            welcome_after.item_selected
        );
        assert_eq!(rt.state.active_center, "readme", "clicking t-readme must update State::active_center");
        assert_eq!(center_after, "README.md", "center-content must follow the selected tab");
        assert_eq!(readme_text, "README.md");
        assert!(readme.item_selected, "t-readme is now the selected tab");
        assert!(!welcome_after.item_selected, "t-welcome lost the selection");
        assert_eq!(text_of(&rt, "bottom-content"), "Git", "centre click must not touch the bottom strip");

        // Click a bottom tab: its own strip updates independently.
        rt.try_click("t-commit").expect("clicking t-commit");
        rt.frame(0.0);
        let bottom_after = text_of(&rt, "bottom-content");
        let (commit, commit_text) = tab_title(&rt, "commit");
        let git_after = info(&rt, "t-git");
        println!(
            "[T-008 tabs] click t-commit -> active_bottom={:?} bottom-content={bottom_after:?} \
             t-commit.selected={} t-git.selected={} commit_title={commit_text:?} center-content={:?}",
            rt.state.active_bottom,
            commit.item_selected,
            git_after.item_selected,
            text_of(&rt, "center-content")
        );
        assert_eq!(rt.state.active_bottom, "commit", "clicking t-commit must update State::active_bottom");
        assert_eq!(bottom_after, "Commit", "bottom-content must follow the selected bottom tab");
        assert_eq!(commit_text, "Commit");
        assert!(commit.item_selected, "t-commit is now the selected bottom tab");
        assert!(!git_after.item_selected, "t-git lost the selection");
        assert_eq!(text_of(&rt, "center-content"), "README.md", "bottom click must not touch the centre strip");
        assert_eq!(rt.state.active_center, "readme");

        // A third switch on the centre strip, to prove it is not a one-way first click.
        rt.try_click("t-history").expect("clicking t-history");
        rt.frame(0.0);
        assert_eq!(rt.state.active_center, "history");
        assert_eq!(text_of(&rt, "center-content"), "History");
        assert!(info(&rt, "t-history").item_selected && !info(&rt, "t-readme").item_selected);
        assert_eq!(text_of(&rt, "bottom-content"), "Commit");

        // Re-rendering after state changes stays clean.
        assert_eq!(rt.duplicate_keys(), &[]);
        assert!(rt.key_warnings().is_some_and(<[String]>::is_empty), "key warnings after clicks: {:?}", rt.key_warnings());
        assert!(rt.overflow_warnings().is_empty(), "overflow warnings after clicks: {:?}", rt.overflow_warnings());
    }
}
