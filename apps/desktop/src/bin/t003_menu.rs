//! T-003 probe: GitRune's native menu bar built from `rune::MenuItem` (H6: native, not drawn).
//!
//! The probe installs the eight named top-level menus GitRune keeps after dropping the
//! Code / Refactor / Build / Run menus (`docs/v3-mission.md` §7): File, Edit, View, Navigate,
//! Git, Tools, Window, Help. macOS' GitRune application menu is supplied by AppKit/Rune, so no
//! app-menu (`MenuLocation::App`) items are defined here. Each menu holds a representative 2–4
//! entries with stable ids (`File/OpenProject`, `Git/Commit`, …); picking any of them records the
//! id in [`MenuProbe::last_action`], bumps [`MenuProbe::counter`], and the window shows both.
//!
//! Installation uses the pre-launch builder path: `App::new(spec).menu_item(item)…` folded over
//! [`menu_items`] (the same shape as opencode `menubar::install` and rune's settings example).
//! The other Rune path, `AppHandle::set_menu(items)`, replaces the whole snapshot at runtime
//! (atomic validation, applied on the next event-loop drain) and is not needed for a static
//! probe like this one.
//!
//! Headless verification: `MenuGuard` and `fire` are `pub(crate)` in rune `0519b5b2`, so a bin's
//! unit tests cannot inject a hub dispatch. Unit tests therefore verify the item tree through
//! the public `MenuItem` accessors, run every action through `MenuItem::invoke` /
//! `MenuItemAction::call` and render the view through `Runtime`; the real `{"menu":"Git/Commit"}`
//! id dispatch is proved by `apps/desktop/scripts/t003-menu.sh` through the public `--script`
//! runner.

#![forbid(unsafe_code)]

use rune::tok::type_;
use rune::{AppSpec, Cx, El, MenuItem, Tx, col, text};

/// The probe window's initial logical size (points).
const WINDOW: (f32, f32) = (900.0, 600.0);

/// State of the menu probe: the last menu item id that ran, and how many actions have run.
#[derive(Default)]
pub struct MenuProbe {
    pub last_action: Option<&'static str>,
    pub counter: usize,
}

/// A representative action item: runs its closure with the app state and records `id`.
fn action(id: &'static str, label: &'static str) -> MenuItem<MenuProbe> {
    // Same shape as `MenuItem::with_action(label, move |s, tx| { ... }).id(id)`.
    MenuItem::with_action(label, move |s: &mut MenuProbe, _tx: &mut Tx| {
        s.last_action = Some(id);
        s.counter += 1;
    })
    .id(id)
}

/// Attach a `rune::Shortcut` parsed from a literal like `"mod+o"` (`mod` is ⌘ on macOS).
fn keyed(item: MenuItem<MenuProbe>, keys: &str) -> MenuItem<MenuProbe> {
    let shortcut: rune::Shortcut = keys
        .parse()
        .unwrap_or_else(|e| panic!("invalid menu shortcut {keys:?}: {e}"));
    item.key_equivalent(shortcut)
}

/// The 8 named top-level menus with their 20 actions + 3 separators (23 entries in total).
///
/// Every entry, separators included, calls `.menu(..)`: without it a Rune item falls into the
/// macOS app menu. `.keys_first()` marks the view/edit shortcuts that the window's own key
/// handling should see before the menu (AppKit otherwise gives a key equivalent to the menu
/// first); File/CloseWindow stays menu-first like the reference menubar.
pub fn menu_items() -> Vec<MenuItem<MenuProbe>> {
    vec![
        // File
        keyed(action("File/OpenProject", "Open Project…").menu("File"), "mod+o").keys_first(),
        keyed(action("File/Settings", "Settings…").menu("File"), "mod+,").keys_first(),
        MenuItem::separator().menu("File"),
        keyed(action("File/CloseWindow", "Close Window").menu("File"), "mod+shift+w"),
        // Edit
        keyed(action("Edit/Find", "Find…").menu("Edit"), "mod+f").keys_first(),
        MenuItem::separator().menu("Edit"),
        action("Edit/Delete", "Delete").menu("Edit"),
        // View
        keyed(action("View/ToggleSidebar", "Toggle Sidebar").menu("View"), "mod+b").keys_first(),
        keyed(action("View/ToggleBottomPanel", "Toggle Bottom Panel").menu("View"), "mod+j").keys_first(),
        MenuItem::separator().menu("View"),
        keyed(action("View/ZoomIn", "Zoom In").menu("View"), "mod+=").keys_first(),
        keyed(action("View/ZoomOut", "Zoom Out").menu("View"), "mod+-").keys_first(),
        // Navigate
        keyed(action("Navigate/Back", "Back").menu("Navigate"), "mod+[").keys_first(),
        keyed(action("Navigate/Forward", "Forward").menu("Navigate"), "mod+]").keys_first(),
        // Git
        keyed(action("Git/Commit", "Commit…").menu("Git"), "mod+enter"),
        action("Git/Push", "Push…").menu("Git"),
        action("Git/Pull", "Pull…").menu("Git"),
        action("Git/Fetch", "Fetch").menu("Git"),
        // Tools
        action("Tools/GitLog", "Git Log").menu("Tools"),
        action("Tools/Worktrees", "Worktrees…").menu("Tools"),
        // Window
        action("Window/Minimize", "Minimize").menu("Window"),
        keyed(action("Window/ToggleFullScreen", "Toggle Full Screen").menu("Window"), "ctrl+mod+f").keys_first(),
        // Help
        action("Help/About", "About GitRune").menu("Help"),
    ]
}

/// The probe view: who ran last and how many actions have fired, centred in the window.
pub fn view(state: &MenuProbe, _cx: &mut Cx<MenuProbe>) -> El {
    let t = rune::tok::theme(true);
    let last = match state.last_action {
        Some(id) => format!("Last action: {id}"),
        None => "Last action: (none)".to_owned(),
    };
    col()
        .key("probe-root")
        .w_full()
        .h_full()
        .center()
        .gap(12.0)
        .fill(t.bg)
        .child(text(last).key("last-action").font(type_::TITLE).color(t.text))
        .child(
            text(format!("Actions fired: {}", state.counter))
                .key("action-count")
                .font(type_::BODY)
                .color(t.text_secondary),
        )
}

fn main() {
    let spec = AppSpec::new("GitRune", WINDOW, MenuProbe::default, view);
    // Pre-launch install: fold `menu_item` over the startup snapshot (opencode menubar::install).
    let app = menu_items().into_iter().fold(rune::App::new(spec), rune::App::menu_item);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    /// (id, label, top-level menu) for all 20 action items, in installation order.
    const EXPECTED_ACTIONS: [(&str, &str, &str); 20] = [
        ("File/OpenProject", "Open Project…", "File"),
        ("File/Settings", "Settings…", "File"),
        ("File/CloseWindow", "Close Window", "File"),
        ("Edit/Find", "Find…", "Edit"),
        ("Edit/Delete", "Delete", "Edit"),
        ("View/ToggleSidebar", "Toggle Sidebar", "View"),
        ("View/ToggleBottomPanel", "Toggle Bottom Panel", "View"),
        ("View/ZoomIn", "Zoom In", "View"),
        ("View/ZoomOut", "Zoom Out", "View"),
        ("Navigate/Back", "Back", "Navigate"),
        ("Navigate/Forward", "Forward", "Navigate"),
        ("Git/Commit", "Commit…", "Git"),
        ("Git/Push", "Push…", "Git"),
        ("Git/Pull", "Pull…", "Git"),
        ("Git/Fetch", "Fetch", "Git"),
        ("Tools/GitLog", "Git Log", "Tools"),
        ("Tools/Worktrees", "Worktrees…", "Tools"),
        ("Window/Minimize", "Minimize", "Window"),
        ("Window/ToggleFullScreen", "Toggle Full Screen", "Window"),
        ("Help/About", "About GitRune", "Help"),
    ];

    /// The 8 named top-level menus, in menu-bar order.
    const EXPECTED_TOP_LEVEL: [&str; 8] =
        ["File", "Edit", "View", "Navigate", "Git", "Tools", "Window", "Help"];

    fn text_of<S: 'static>(rt: &Runtime<S>, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
            .unwrap_or_else(|| panic!("no text on element {key:?}"))
    }

    #[test]
    fn t003_0_eight_top_level_menus_and_item_tree() {
        let items = menu_items();
        let mut tops: Vec<String> = Vec::new();
        let mut current: Option<String> = None;
        let mut actions: Vec<(String, String, String)> = Vec::new();
        let mut separators = 0usize;
        for item in &items {
            let menu = match item.location() {
                rune::MenuLocation::Named(name) => name.clone(),
                other => panic!(
                    "{} ({:?}) must be in a named top-level menu, got {other:?}",
                    item.item_id(),
                    item.title()
                ),
            };
            if current.as_deref() != Some(menu.as_str()) {
                assert!(
                    !tops.contains(&menu),
                    "entries of top-level menu {menu:?} must be contiguous"
                );
                tops.push(menu.clone());
                current = Some(menu.clone());
            }
            if item.is_separator() {
                separators += 1;
            } else {
                assert!(item.action().is_some(), "{} must be an action item", item.item_id());
                actions.push((item.item_id().to_owned(), item.title().to_owned(), menu));
            }
        }
        let tops_as_str: Vec<&str> = tops.iter().map(String::as_str).collect();
        println!(
            "[T-003 tree] top_level={tops_as_str:?} entries={} actions={} separators={separators}",
            items.len(),
            actions.len()
        );
        for (id, title, menu) in &actions {
            let shortcut = items
                .iter()
                .find(|i| i.item_id() == id)
                .and_then(|i| i.key_equivalent_shortcut())
                .map(|s| s.to_string());
            println!("[T-003 tree]   {menu} -> {id} \"{title}\" shortcut={shortcut:?}");
        }
        assert_eq!(tops_as_str, EXPECTED_TOP_LEVEL, "the 8 named top-level menus, in menu-bar order");
        assert_eq!(items.len(), 23, "installed top-level menu entries (20 actions + 3 separators)");
        assert_eq!(actions.len(), 20, "action items");
        assert_eq!(separators, 3, "separator items");
        let expected: Vec<(String, String, String)> = EXPECTED_ACTIONS
            .iter()
            .map(|(id, title, menu)| (id.to_string(), title.to_string(), menu.to_string()))
            .collect();
        assert_eq!(actions, expected, "id -> label -> menu list");
        let mut ids: Vec<&str> = actions.iter().map(|(id, _, _)| id.as_str()).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "menu item ids must be unique");
    }

    #[test]
    fn t003_1_key_equivalents_and_keys_first() {
        let items = menu_items();
        let by_id = |id: &str| {
            items
                .iter()
                .find(|i| i.item_id() == id)
                .unwrap_or_else(|| panic!("missing menu item {id:?}"))
        };

        // Required check: one item carries `mod+o` and keys_first is set on it.
        let open = by_id("File/OpenProject");
        let mod_o: rune::Shortcut = "mod+o".parse().unwrap();
        assert_eq!(open.key_equivalent_shortcut(), Some(&mod_o), "Open Project… must carry mod+o");
        assert!(open.is_keys_first(), "Open Project… must opt into keys_first");
        // Reference-style shortcuts from the task list.
        assert_eq!(
            by_id("File/Settings").key_equivalent_shortcut(),
            Some(&"mod+,".parse::<rune::Shortcut>().unwrap())
        );
        assert_eq!(
            by_id("File/CloseWindow").key_equivalent_shortcut(),
            Some(&"mod+shift+w".parse::<rune::Shortcut>().unwrap())
        );
        assert!(!by_id("File/CloseWindow").is_keys_first(), "Close Window stays menu-first");

        let mut shortcuts = 0usize;
        for item in &items {
            if let Some(sc) = item.key_equivalent_shortcut() {
                shortcuts += 1;
                println!(
                    "[T-003 shortcut] {} -> {} (keys_first={})",
                    item.item_id(),
                    sc,
                    item.is_keys_first()
                );
            }
        }
        println!(
            "[T-003 shortcut] mod+o={} parsed; {shortcuts} of {} actions carry a key equivalent",
            mod_o,
            EXPECTED_ACTIONS.len()
        );
        assert!(shortcuts >= 1, "at least one key equivalent");
        assert!(items.iter().any(|i| i.is_keys_first()), "at least one keys_first item");
        assert!(
            items.iter().filter(|i| i.is_separator()).all(|i| i.key_equivalent_shortcut().is_none()),
            "separators cannot carry shortcuts"
        );
    }

    #[test]
    fn t003_2_every_action_records_last_action_and_bumps_counter() {
        let items = menu_items();
        let mut state = MenuProbe::default();
        let mut fired = 0usize;
        for item in &items {
            let ran = item.invoke(&mut state, &mut Tx::default());
            if item.is_separator() {
                assert!(!ran, "separators never fire");
                continue;
            }
            assert!(ran, "{} must be invokable", item.item_id());
            assert_eq!(state.last_action, Some(item.item_id()), "action records its own id");
            fired += 1;
            assert_eq!(state.counter, fired, "each action bumps counter exactly once");
        }
        assert_eq!(fired, EXPECTED_ACTIONS.len());
        assert_eq!(state.last_action, Some("Help/About"));

        // Dispatch the probe's headline item by its stable id, as the menu hub does.
        let commit = items
            .iter()
            .find(|i| i.item_id() == "Git/Commit")
            .expect("Git/Commit id must exist");
        assert_eq!(commit.title(), "Commit…");
        assert_eq!(commit.location(), &rune::MenuLocation::Named("Git".into()));
        let mut s = MenuProbe::default();
        assert!(commit.invoke(&mut s, &mut Tx::default()));
        println!(
            "[T-003 dispatch] id=Git/Commit -> last_action={:?} counter={} (hub id dispatch proved by the --script run)",
            s.last_action, s.counter
        );
        assert_eq!(s.last_action, Some("Git/Commit"));
        assert_eq!(s.counter, 1);
    }

    #[test]
    fn t003_3_view_shows_last_action_and_counter() {
        let mut rt = Runtime::new(MenuProbe::default(), view, WINDOW, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(text_of(&rt, "last-action"), "Last action: (none)");
        assert_eq!(text_of(&rt, "action-count"), "Actions fired: 0");

        // Fire Git/Commit through the item's own callback, then let the view re-render.
        let items = menu_items();
        let commit = items
            .iter()
            .find(|i| i.item_id() == "Git/Commit")
            .expect("Git/Commit id must exist");
        let action = commit.action().expect("Git/Commit is an action item");
        rt.update(|s, tx| action.call(s, tx));
        rt.frame(0.0);
        rt.frame(0.0);

        let last = text_of(&rt, "last-action");
        let count = text_of(&rt, "action-count");
        let label = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("last-action"))
            .expect("last-action element");
        println!(
            "[T-003 view] last-action={last:?} action-count={count:?} rect={:?} warnings={:?}",
            label.rect,
            rt.overflow_warnings()
        );
        assert_eq!(last, "Last action: Git/Commit");
        assert_eq!(count, "Actions fired: 1");
        assert_eq!(rt.state.last_action, Some("Git/Commit"));
        assert_eq!(rt.state.counter, 1);
        assert!(
            label.rect[0] >= 0.0
                && label.rect[1] >= 0.0
                && label.rect[0] + label.rect[2] <= WINDOW.0
                && label.rect[1] + label.rect[3] <= WINDOW.1,
            "the status label must sit inside the {WINDOW:?} window: {:?}",
            label.rect
        );
    }
}
