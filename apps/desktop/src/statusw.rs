//! W8: the status bar widget registry (gap G18).
//!
//! Spec = `src/workbench/StatusBar.tsx` (order rules :15-24, layout :46-60, the built-in
//! items :63-148) + `src/editor/core/index.ts:75-121` (the six editor contributions) +
//! `src/editor/core/view/StatusItems.tsx` (each widget's text/click/menu rules) +
//! `src/workbench/statusBarWidgets.ts` (visibility + the right-click menu) +
//! `src/workbench/StatusBar.module.css` / `src/ui/BarButton.module.css` (metrics).
//!
//! The reference registers exactly NINE items: `workbench.tasks` + `workbench.info`
//! (activate.ts:70-71) and the six `editor.*` items (index.ts:75-121), plus
//! `app.lightEdit` (features/app/index.ts:41-47) in LightEdit windows only. There is NO
//! clock, memory indicator, branch chip or problem-count widget in the reference's bar —
//! the shell keeps its V4-lineage clock as a declared addition (deviation D-1) and models
//! the nine real ones here, order- and title-exact.

use crate::notify;

/// One `StatusItemContribution` (contributions.ts, consumed by StatusBar.tsx:15-24).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Widget {
    pub id: &'static str,
    pub align: Align,
    pub priority: i32,
    /// The context-menu name; `None` means the item is NEVER listed there and can never be
    /// hidden (statusBarWidgets.ts:13 `if (!item.title) return true`, :24 `.filter(i => i.title)`).
    pub title: Option<&'static str>,
    pub light_edit: bool,
    pub default_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
}

/// `orderStatusItems` (StatusBar.tsx:15-24): LEFT sorts priority DESCENDING (higher priority
/// sits closer to the window edge), RIGHT sorts ASCENDING; tiebreak `id.localeCompare`.
pub fn order(items: &[Widget]) -> (Vec<Widget>, Vec<Widget>) {
    let mut left: Vec<Widget> = items.iter().filter(|i| i.align == Align::Left).cloned().collect();
    let mut right: Vec<Widget> = items.iter().filter(|i| i.align == Align::Right).cloned().collect();
    left.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| cmp_id(a.id, b.id)));
    right.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| cmp_id(a.id, b.id)));
    (left, right)
}

/// `String.localeCompare` for these ids (ASCII; `-` and `.` ordering matches for the real
/// ids, which never tie on priority anyway).
fn cmp_id(a: &str, b: &str) -> std::cmp::Ordering {
    a.cmp(b)
}

/// The nine registered contributions, verbatim from the sources above.
pub fn registry() -> Vec<Widget> {
    vec![
        // activate.ts:70 — right, priority 0, NO title, lightEdit.
        Widget {
            id: "workbench.tasks",
            align: Align::Right,
            priority: 0,
            title: None,
            light_edit: true,
            default_visible: true,
        },
        // activate.ts:71 — left, priority 5, NO title, lightEdit.
        Widget {
            id: "workbench.info",
            align: Align::Left,
            priority: 5,
            title: None,
            light_edit: true,
            default_visible: true,
        },
        // index.ts:75-81 — left, priority 0, title "Navigation Bar", NOT lightEdit.
        Widget {
            id: "editor.breadcrumbs",
            align: Align::Left,
            priority: 0,
            title: Some("Navigation Bar"),
            light_edit: false,
            default_visible: true,
        },
        // index.ts:82-89 — right 20, "Line:Column Number".
        Widget {
            id: "editor.caret",
            align: Align::Right,
            priority: 20,
            title: Some("Line:Column Number"),
            light_edit: true,
            default_visible: true,
        },
        // index.ts:90-97 — right 30, "Line Separator".
        Widget {
            id: "editor.lineEnding",
            align: Align::Right,
            priority: 30,
            title: Some("Line Separator"),
            light_edit: true,
            default_visible: true,
        },
        // index.ts:98-105 — right 40, "File Encoding".
        Widget {
            id: "editor.encoding",
            align: Align::Right,
            priority: 40,
            title: Some("File Encoding"),
            light_edit: true,
            default_visible: true,
        },
        // index.ts:106-113 — right 50, "Indentation".
        Widget {
            id: "editor.indent",
            align: Align::Right,
            priority: 50,
            title: Some("Indentation"),
            light_edit: true,
            default_visible: true,
        },
        // index.ts:114-121 — right 55 (the RIGHTMOST), "Read-only Attribute".
        Widget {
            id: "editor.readOnly",
            align: Align::Right,
            priority: 55,
            title: Some("Read-only Attribute"),
            light_edit: true,
            default_visible: true,
        },
        // features/app/index.ts:41-47 — left 20, NO title, lightEdit only (the component
        // itself returns null outside LightEdit, LightEditStatus.tsx:15).
        Widget {
            id: "app.lightEdit",
            align: Align::Left,
            priority: 20,
            title: None,
            light_edit: true,
            default_visible: true,
        },
    ]
}

/// `isStatusItemVisible` (statusBarWidgets.ts:9-15): untitled items are always visible;
/// otherwise the override map wins, else `defaultVisible !== false`.
pub fn is_visible(w: &Widget, overrides: &std::collections::BTreeMap<String, bool>) -> bool {
    let Some(_title) = w.title else { return true };
    overrides.get(w.id).copied().unwrap_or(w.default_visible)
}

/// `statusBarMenu(items, overrides)` (statusBarWidgets.ts:18-36): every TITLED widget with a
/// checkmark of its CURRENT visibility, in bar order (left list then right list,
/// StatusBar.tsx:53's `[...left, ...right]`).
pub fn widgets_menu(
    left: &[Widget],
    right: &[Widget],
    overrides: &std::collections::BTreeMap<String, bool>,
) -> Vec<MenuItem> {
    left.iter()
        .chain(right.iter())
        .filter(|i| i.title.is_some())
        .map(|i| MenuItem {
            id: i.id.to_string(),
            label: i.title.unwrap_or("").to_string(),
            verbatim: i.id.starts_with("plugin."),
            checked: is_visible(i, overrides),
        })
        .collect()
}

pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub verbatim: bool,
    pub checked: bool,
}

/// `setStatusWidgetVisible` (statusBarWidgets.ts:39-44): the whole map is written to the
/// global settings key `appearance.statusBarWidgets` (widget ids contain dots).
pub fn with_override(
    mut map: std::collections::BTreeMap<String, bool>,
    id: &str,
    visible: bool,
) -> std::collections::BTreeMap<String, bool> {
    map.insert(id.to_string(), visible);
    map
}

/// The widget texts (the exact composed strings the reference renders):
///
/// * caret: `editor.caret` — `${line+1}:${col+1}`, `${carets} carets`, and a selection adds
///   ` (N chars[, M line breaks])` (StatusItems.tsx:198-201). → `crate::editor::caret_label`.
/// * line ending: `EOL_LABEL[meta.lineEnding]` = LF / CRLF / CR (:213) → `editor::eol_label`.
/// * encoding: the DISPLAY name of ENCODING_CHOICES whose id equals `meta.encoding`, else the
///   raw string (:301) → `editor::encoding_label`.
/// * indentation: `insertSpaces ? \`${tabSize} spaces\` : \`Tab (${tabSize})\`` (:331).
/// * read-only: NO text — an icon button whose aria-label/tooltip is the ACTION it performs
///   ("Make file writable" / "Make file read-only", :378).
/// * tasks: title + progress bar + `+N` overflow (StatusBar.tsx:109-117).
/// * info: the transient message text, hidden when empty (:64-71).
///
/// `LineEndingStatus`'s disabled rule: `disabled={meta.readOnly}` (:242).
pub fn eol_disabled(read_only: bool) -> bool {
    read_only
}

/// `ReadOnlyStatus`'s hidden rule: no meta, a virtual doc, or a binary/tooLarge banner
/// (:377). The shell has no virtual uris (NOTE), so meta + banner decide.
pub fn read_only_shown(has_meta: bool, banner: Option<editor_banner>) -> bool {
    has_meta && !matches!(banner, Some(editor_banner::Binary) | Some(editor_banner::TooLarge))
}

/// Mirror of `crate::editor::Banner` for this signature (kept as a param so the model test
/// needs no editor import).
pub use crate::editor::Banner as editor_banner;

/// `TaskStatus`'s aria-label (StatusBar.tsx:104) and tooltip (:105: message ?? title).
pub fn task_button(item: Option<&notify::Task>) -> Option<TaskButton> {
    let t = item?;
    Some(TaskButton {
        aria: notify::tasks_aria_label(&t.title),
        tooltip: t.message.clone().unwrap_or_else(|| t.title.clone()),
        title: t.title.clone(),
        fraction: if t.done { Some(1.0) } else { t.fraction },
        more: None,
    })
}

pub struct TaskButton {
    pub aria: String,
    pub tooltip: String,
    pub title: String,
    pub fraction: Option<f64>,
    pub more: Option<usize>,
}

/// `.task { max-width: 320px }` + `.taskBar { width: 96px }` (StatusBar.module.css:48-60);
/// `.bar` is `calc(--h-statusbar + 4px)` = 34px default, 28px compact (:1458 override) and
/// `.spacer { flex: 1; min-width: 8px }` (:44-47). BarButton variant=status: height 22px,
/// padding 0 6px, margin 0 -2px, gap 4, radius --radius-small, hover --bg-toolbar-hover
/// (BarButton.module.css:24-31,12-16).
pub const BAR_H: f32 = 34.0;
pub const BAR_H_COMPACT: f32 = 28.0;
pub const BAR_PAD_L: f32 = 12.0;
pub const BAR_PAD_R: f32 = 10.0;
pub const BAR_GAP: f32 = 4.0;
pub const SPACER_MIN_W: f32 = 8.0;
pub const ITEM_PAD_X: f32 = 4.0;
pub const BUTTON_H: f32 = 22.0;
pub const BUTTON_PAD_X: f32 = 6.0;
pub const BUTTON_ICON: f32 = 14.0;
pub const TASK_MAX_W: f32 = 320.0;
pub const TASK_BAR_W: f32 = 96.0;
pub const TASK_LIST_W: f32 = 320.0;
pub const TOOLTIP_DELAY_MS: f64 = 600.0;
/// TOOLTIP_DELAY (Tooltip.tsx, g18-21 row).
pub const STATUS_INFO_MS: f64 = 8000.0;

/// `ReadOnlyStatus`'s label/tooltip (StatusItems.tsx:378): the label names the ACTION the
/// click performs, and doubles as the aria-label.
pub fn read_only_label(read_only: bool) -> &'static str {
    if read_only { "Make file writable" } else { "Make file read-only" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w18_registry_is_the_nine_items() {
        let r = registry();
        assert_eq!(r.len(), 9);
        let ids: Vec<&str> = r.iter().map(|w| w.id).collect();
        // g18 behaviors: workbench.tasks + workbench.info + six editor.* + app.lightEdit.
        assert_eq!(
            ids,
            vec![
                "workbench.tasks",
                "workbench.info",
                "editor.breadcrumbs",
                "editor.caret",
                "editor.lineEnding",
                "editor.encoding",
                "editor.indent",
                "editor.readOnly",
                "app.lightEdit"
            ]
        );
        // Only these carry a menu title (the untitled ones are never hideable).
        let titled: Vec<&str> = r.iter().filter(|w| w.title.is_some()).map(|w| w.id).collect();
        assert_eq!(
            titled,
            vec![
                "editor.breadcrumbs",
                "editor.caret",
                "editor.lineEnding",
                "editor.encoding",
                "editor.indent",
                "editor.readOnly"
            ]
        );
        // breadcrumbs is the only item NOT available in LightEdit (index.ts:75-81).
        assert_eq!(r.iter().filter(|w| !w.light_edit).map(|w| w.id).collect::<Vec<_>>(), vec!["editor.breadcrumbs"]);
        assert!(r.iter().all(|w| w.default_visible));
    }

    #[test]
    fn w18_project_window_order() {
        // behaviors: [left edge] app.lightEdit(hidden in project windows) → workbench.info
        // → editor.breadcrumbs — spacer — caret(20) → lineEnding(30) → encoding(40) →
        // indent(50) → readOnly(55) → tasks(0)? No: right sorts ASCENDING so priority 0
        // (workbench.tasks) sits closest to the CENTRE, i.e. first after the spacer.
        let (left, right) = order(&registry());
        let left_ids: Vec<&str> = left.iter().map(|w| w.id).collect();
        assert_eq!(left_ids, vec!["app.lightEdit", "workbench.info", "editor.breadcrumbs"]);
        let right_ids: Vec<&str> = right.iter().map(|w| w.id).collect();
        assert_eq!(
            right_ids,
            vec![
                "workbench.tasks",
                "editor.caret",
                "editor.lineEnding",
                "editor.encoding",
                "editor.indent",
                "editor.readOnly"
            ]
        );
        // LightEdit filters to lightEdit:true (StatusBar.tsx:31) → breadcrumbs gone.
        let items: Vec<Widget> = registry().into_iter().filter(|w| w.light_edit).collect();
        let (l2, r2) = order(&items);
        assert_eq!(l2.iter().map(|w| w.id).collect::<Vec<_>>(), vec!["app.lightEdit", "workbench.info"]);
        assert_eq!(
            r2.iter().map(|w| w.id).collect::<Vec<_>>(),
            vec![
                "workbench.tasks",
                "editor.caret",
                "editor.lineEnding",
                "editor.encoding",
                "editor.indent",
                "editor.readOnly"
            ]
        );
    }

    #[test]
    fn w18_priority_sorting_toward_the_edges() {
        // Higher priority = FURTHER from centre (StatusBar.tsx:12-14).
        let mk = |id: &'static str, align: Align, p: i32, title: Option<&'static str>| Widget {
            id,
            align,
            priority: p,
            title,
            light_edit: true,
            default_visible: true,
        };
        let items = vec![
            mk("r.low", Align::Right, 1, None),
            mk("r.high", Align::Right, 99, None),
            mk("r.mid", Align::Right, 50, None),
            mk("l.low", Align::Left, 1, None),
            mk("l.high", Align::Left, 99, None),
        ];
        let (l, r) = order(&items);
        assert_eq!(l.iter().map(|w| w.id).collect::<Vec<_>>(), vec!["l.high", "l.low"]);
        assert_eq!(r.iter().map(|w| w.id).collect::<Vec<_>>(), vec!["r.low", "r.mid", "r.high"]);
        // The tiebreak is id.localeCompare on BOTH sides.
        let tie = vec![
            mk("b", Align::Left, 5, None),
            mk("a", Align::Left, 5, None),
            mk("d", Align::Right, 7, None),
            mk("c", Align::Right, 7, None),
        ];
        let (l, r) = order(&tie);
        assert_eq!(l.iter().map(|w| w.id).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(r.iter().map(|w| w.id).collect::<Vec<_>>(), vec!["c", "d"]);
    }

    #[test]
    fn w18_visibility_and_menu_rules() {
        use std::collections::BTreeMap;
        let r = registry();
        let caret = r.iter().find(|w| w.id == "editor.caret").unwrap();
        let tasks = r.iter().find(|w| w.id == "workbench.tasks").unwrap();
        let empty: BTreeMap<String, bool> = BTreeMap::new();
        assert!(is_visible(caret, &empty));
        // An override hides a titled widget.
        let mut off = BTreeMap::new();
        off.insert("editor.caret".to_string(), false);
        assert!(!is_visible(caret, &off));
        off.insert("editor.caret".to_string(), true);
        assert!(is_visible(caret, &off));
        // UNTITLED items ignore overrides entirely (:13).
        off.insert("workbench.tasks".to_string(), false);
        assert!(is_visible(tasks, &off));
        // defaultVisible:false hides unless overridden on (the perf.memory case in the
        // reference's own test file; no shell item ships hidden, so exercise the rule).
        let hidden = Widget {
            id: "perf.memory",
            align: Align::Right,
            priority: 60,
            title: Some("Memory Indicator"),
            light_edit: false,
            default_visible: false,
        };
        assert!(!is_visible(&hidden, &empty));
        let mut on = BTreeMap::new();
        on.insert("perf.memory".to_string(), true);
        assert!(is_visible(&hidden, &on));
        // The context menu lists titled items in bar order and skips the untitled ones.
        let (l, rr) = order(&r);
        let menu = widgets_menu(&l, &rr, &empty);
        assert_eq!(
            menu.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(),
            vec![
                "Navigation Bar",
                "Line:Column Number",
                "Line Separator",
                "File Encoding",
                "Indentation",
                "Read-only Attribute"
            ]
        );
        assert!(menu.iter().all(|m| m.checked), "every item ships defaultVisible");
        assert!(menu.iter().all(|m| !m.verbatim), "no plugin widgets registered");
        // A hidden widget still lists, unchecked (:26-33).
        let mut off = BTreeMap::new();
        off.insert("editor.caret".to_string(), false);
        let menu = widgets_menu(&l, &rr, &off);
        assert!(!menu.iter().find(|m| m.id == "editor.caret").unwrap().checked);
        assert!(menu.iter().find(|m| m.id == "editor.indent").unwrap().checked);
        // Plugin widgets stay verbatim (statusBarWidgets.ts:31).
        let plugin = Widget {
            id: "plugin.x",
            align: Align::Right,
            priority: 10,
            title: Some("X Widget"),
            light_edit: false,
            default_visible: true,
        };
        let m2 = widgets_menu(&[], &[plugin], &empty);
        assert!(m2[0].verbatim);
    }

    #[test]
    fn w18_settings_key_shape() {
        // setStatusWidgetVisible writes the WHOLE map under the dotted key (:39-44).
        let map = with_override(std::collections::BTreeMap::new(), "editor.encoding", false);
        let v = serde_json::to_string(&map).unwrap();
        assert_eq!(v, "{\"editor.encoding\":false}");
        let map = with_override(map, "editor.caret", false);
        let v = serde_json::to_string(&serde_json::to_value(&map).unwrap()).unwrap();
        assert!(v.contains("editor.caret") && v.contains("editor.encoding"), "{v}");
    }

    #[test]
    fn w18_task_button_texts() {
        // StatusBar.tsx:104-117 aria-label/tooltip/+N; the message wins the tooltip.
        let t = notify::Task {
            id: "vcs:1".into(),
            title: "Fetching".into(),
            message: Some("Receiving objects: 45%".into()),
            fraction: Some(0.45),
            done: false,
            started_at: 0,
            uncancellable: None,
            cancelling: false,
        };
        let b = task_button(Some(&t)).unwrap();
        assert_eq!(b.aria, "Background tasks: Fetching");
        assert_eq!(b.tooltip, "Receiving objects: 45%");
        assert_eq!(b.fraction, Some(0.45));
        // No message → the title is the tooltip (:105).
        let t2 = notify::Task { message: None, ..t.clone() };
        assert_eq!(task_button(Some(&t2)).unwrap().tooltip, "Fetching");
        // done → the bar is full (:113 `current.done ? 1 : current.fraction`).
        let t3 = notify::Task { done: true, fraction: Some(0.2), ..t };
        assert_eq!(task_button(Some(&t3)).unwrap().fraction, Some(1.0));
        // No task at all → the item renders nothing (:97 `if (!current) return null`).
        assert!(task_button(None).is_none());
        let mut tasks = notify::Tasks::default();
        tasks.upsert("a", "Fetching", None, None, false, 0.0);
        tasks.upsert("b", "Indexing", None, None, false, 0.0);
        assert_eq!(tasks.more(), 1, "running minus the shown one");
        // "A task that is working wins over the queued ones behind it" (:96): the shell's
        // queued arm has no queue (NOTE), so the last running one is current.
        assert_eq!(tasks.current().unwrap().id, "b");
        // Done tasks leave the list at once when the producer ends them (:54 is a 600ms
        // linger, handled in app::notify_poll); with nothing running the LAST task (the
        // finished one, still lingering) is what the bar shows (:96 `tasks[last]`).
        tasks.upsert("b", "Indexing", None, Some(1.0), true, 0.0);
        assert_eq!(tasks.current().unwrap().id, "a", "the working task wins");
        assert_eq!(tasks.more(), 0);
        tasks.upsert("a", "Fetching", None, Some(1.0), true, 0.0);
        // Nothing runs anymore: StatusBar.tsx:96 falls back to tasks[tasks.length - 1] — the
        // ARRAY's last entry (the store's insertion order), i.e. "b".
        assert_eq!(tasks.current().unwrap().id, "b");
    }

    #[test]
    fn w18_widget_state_matrix() {
        // HIDDEN-by-state rules (behaviors row) + the EOL disabled rule.
        assert!(!read_only_shown(false, None));
        assert!(!read_only_shown(true, Some(crate::editor::Banner::Binary)));
        assert!(!read_only_shown(true, Some(crate::editor::Banner::TooLarge)));
        assert!(read_only_shown(true, Some(crate::editor::Banner::ReadOnly)));
        assert!(read_only_shown(true, None));
        // LineEndingStatus: disabled={meta.readOnly} (:242).
        assert!(eol_disabled(true));
        assert!(!eol_disabled(false));
        // The read-only widget's label is the action it performs (:378).
        assert_eq!(read_only_label(true), "Make file writable");
        assert_eq!(read_only_label(false), "Make file read-only");
    }
}
