//! Pure UI model for the Welcome screen (slice W1), ported behaviour-for-behaviour from the
//! Tauri reference so every rule is unit-testable without a window:
//!
//! * `src/ui/match.ts` — `fuzzyMatch` (substring → camel-hump/word-start → plain subsequence)
//!   and the "not scattered" path rule (`recent.ts:187-190`).
//! * `src/features/welcome/recent.ts` — `tildify`, `filterRecent` (name matches first, then
//!   compact path matches, recency order kept), `recentRows` (groups first in stored order,
//!   members under expanded groups, then ungrouped; any non-blank query → flat matches).
//! * `src/workbench/projectColor.ts` — `projectColorIndex` (fold `name.charCodeAt * 31`,
//!   `(|h| % 9) + 1`) and `projectInitials` (IDEA `AvatarUtils.initials`).
//! * `src/ui/List.tsx:65-105` — `listNavigate(pageSize 8)` keyboard steps.
//! * `src/features/vcs/clone.tsx` — `cloneDirName`, `joinPath`, `validateClone`,
//!   `parseCloneDepth`.
//! * `RecentList.tsx:167-177` — `relativeTime` (popup rows only; Welcome rows show none).

/// `src/ui/match.ts:6-13` — returns matched char indices (0-based, chars of the lowercased
/// text) or `None`.
pub fn fuzzy_match(text: &str, query: &str) -> Option<Vec<usize>> {
    if query.is_empty() {
        return Some(Vec::new());
    }
    let t = text.to_lowercase();
    let q = query.to_lowercase();
    if let Some(at) = t.find(&q) {
        return Some((0..q.chars().count()).map(|i| at + i).collect());
    }
    hump_match(text, &q).or_else(|| subsequence(&t, &q))
}

/// `src/ui/match.ts:24-30` — `isWordStart`: at 0, after `[\s_\-./\\:]`, or an uppercase letter
/// following a lowercase one (camel hump).
fn is_word_start(chars: &[char], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = chars[i - 1];
    let c = chars[i];
    if prev.is_whitespace() || matches!(prev, '_' | '-' | '.' | '/' | '\\' | ':') {
        return true;
    }
    c.is_uppercase() && prev.is_lowercase()
}

/// `src/ui/match.ts:32-48` (`q` arrives lowercased, as the reference passes it).
fn hump_match(text: &str, q: &str) -> Option<Vec<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let query: Vec<char> = q.chars().collect();
    let mut out: Vec<usize> = Vec::new();
    let mut qi = 0usize;
    let mut i = 0usize;
    while qi < query.len() && i < lower.len() {
        // Reference: qi === 0 ? (isWordStart(text, i) || i === 0)
        //                      : (out[out.length - 1] === i - 1 || isWordStart(text, i)).
        let ok = lower[i] == query[qi]
            && if qi == 0 {
                is_word_start(&chars, i) || i == 0
            } else {
                out.last().is_some_and(|&last| last + 1 == i) || is_word_start(&chars, i)
            };
        if ok {
            out.push(i);
            qi += 1;
        }
        i += 1;
    }
    (qi == query.len()).then_some(out)
}

/// `src/ui/match.ts:50-60`.
fn subsequence(t: &str, q: &str) -> Option<Vec<usize>> {
    let lower: Vec<char> = t.chars().collect();
    let query: Vec<char> = q.chars().collect();
    let mut out = Vec::new();
    let mut qi = 0usize;
    for (i, c) in lower.iter().enumerate() {
        if qi < query.len() && *c == query[qi] {
            out.push(i);
            qi += 1;
        }
    }
    (qi == query.len()).then_some(out)
}

/// `src/features/welcome/recent.ts:143-148` — home replaced by `~` (whole path becomes `~` when
/// equal). Paths are compared in the reference's POSIX form (`/` separators).
pub fn tildify(path: &str, home: Option<&str>) -> String {
    let Some(home) = home.filter(|h| !h.is_empty() && *h != "/") else { return path.to_string() };
    let h = home.trim_end_matches('/');
    if path == h {
        return "~".into();
    }
    if path.starts_with(&format!("{h}/")) {
        return format!("~{}", &path[h.len()..]);
    }
    path.to_string()
}

/// `src/features/welcome/recent.ts:186-190` — very scattered subsequence matches over long
/// paths are noise.
pub fn is_compact_match(indices: &[usize]) -> bool {
    if indices.len() < 2 {
        return true;
    }
    indices[indices.len() - 1] - indices[0] < indices.len() * 6
}

/// One recent project as the Welcome list sees it (`recent.ts:150-157`).
#[derive(Clone, Debug)]
pub struct RecentMatch {
    pub path: String,
    pub name: String,
    pub opened_at_ms: f64,
    pub branch: Option<String>,
    pub name_match: Option<Vec<usize>>,
    pub path_match: Option<Vec<usize>>,
    pub display_path: String,
}

/// `recent.ts:163-184`: empty query returns everything (no match marks); otherwise name
/// matches first, then compact path matches, each group in recency order.
pub fn filter_recent(
    projects: &[(String, String, f64, Option<String>)],
    query: &str,
    home: Option<&str>,
) -> Vec<RecentMatch> {
    let mut all: Vec<RecentMatch> = projects
        .iter()
        .map(|(path, name, opened, branch)| RecentMatch {
            path: path.clone(),
            name: name.clone(),
            opened_at_ms: *opened,
            branch: branch.clone(),
            name_match: None,
            path_match: None,
            display_path: tildify(path, home),
        })
        .collect();
    let q = query.trim();
    if q.is_empty() {
        return all;
    }
    let mut by_name = Vec::new();
    let mut by_path = Vec::new();
    for m in all.drain(..) {
        if let Some(name) = fuzzy_match(&m.name, q) {
            by_name.push(RecentMatch { name_match: Some(name), ..m });
            continue;
        }
        if let Some(path) = fuzzy_match(&m.display_path, q)
            && is_compact_match(&path)
        {
            by_path.push(RecentMatch { path_match: Some(path), ..m });
        }
    }
    by_name.extend(by_path);
    by_name
}

/// A row of the list (`recent.ts:251-253`).
#[derive(Clone, Debug)]
pub enum RecentRow {
    Group { name: String, count: usize, expanded: bool },
    Project { m: RecentMatch, in_group: bool },
}

/// `recent.ts:259-276`: without a query, groups first in stored order (members directly under
/// expanded ones), then ungrouped; while searching, flat matches only.
pub fn recent_rows(
    projects: &[(String, String, f64, Option<String>)],
    groups: &[(String, Vec<String>, bool)],
    query: &str,
    home: Option<&str>,
) -> Vec<RecentRow> {
    let matches = filter_recent(projects, query, home);
    if !query.trim().is_empty() || groups.is_empty() {
        return matches.into_iter().map(|m| RecentRow::Project { m, in_group: false }).collect();
    }
    let mut rows = Vec::new();
    let mut grouped = std::collections::HashSet::new();
    for (name, paths, expanded) in groups {
        let members: Vec<&RecentMatch> = matches.iter().filter(|m| paths.iter().any(|p| p == &m.path)).collect();
        for m in &members {
            grouped.insert(m.path.clone());
        }
        rows.push(RecentRow::Group { name: name.clone(), count: members.len(), expanded: *expanded });
        if *expanded {
            rows.extend(members.into_iter().cloned().map(|m| RecentRow::Project { m, in_group: true }));
        }
    }
    for m in matches {
        if !grouped.contains(&m.path) {
            rows.push(RecentRow::Project { m, in_group: false });
        }
    }
    rows
}

/// `src/workbench/projectColor.ts:10-14`: JS `charCodeAt * 31` folded i32.
pub fn project_color_index(name: &str) -> usize {
    let mut h: i32 = 0;
    for c in name.chars() {
        // JS charCodeAt is UTF-16 code units; hash them for an identical fold.
        let mut buf = [0u16; 2];
        for u in c.encode_utf16(&mut buf) {
            h = h.wrapping_mul(31).wrapping_add(i32::from(*u));
        }
    }
    (h.abs() % 9) as usize + 1
}

/// `projectColor.ts:21-39` — two camel-case capitals, else first letters of first+last word,
/// else one letter, else `?`.
pub fn project_initials(name: &str) -> String {
    let text = name.trim();
    let camel = camel_initials(text);
    if camel.chars().count() == 2 {
        return camel;
    }
    for separators in [" ", ",", "-", "_", ".", "`'\""] {
        let words: Vec<&str> = text.split(|c| separators.contains(c)).filter(|w| !w.is_empty()).collect();
        if words.len() >= 2 {
            let first = words[0].chars().next().unwrap_or('?');
            let last = words.last().and_then(|w| w.chars().next()).unwrap_or('?');
            return format!("{first}{last}").to_uppercase();
        }
    }
    if !camel.is_empty() { camel } else { "?".into() }
}

/// `projectColor.ts:40-49`: first letter plus the next capital of the leading word.
fn camel_initials(text: &str) -> String {
    let word: String = text.chars().skip_while(|c| !(c.is_alphabetic())).take_while(|c| c.is_alphanumeric()).collect();
    let mut it = word.chars();
    let Some(first) = it.next() else { return String::new() };
    match it.find(|c| !c.is_lowercase()) {
        Some(capital) => format!("{first}{capital}").to_uppercase(),
        None => first.to_uppercase().to_string(),
    }
}

/// `RecentList.tsx:167-177`: the popup row timestamp ("just now" / "Nh ago" / "Nd ago" / date).
///
/// Hotfix 11 split (per-site decision): "Nh ago"/"Nd ago" are ELAPSED-DURATION math on
/// `diff = now - ms` (RecentList.tsx:174-175 `Math.round(diff / hour)`), offset-invariant —
/// left untouched. Only the ≥30-day tail renders an absolute calendar date, and the
/// reference formats it with the LOCAL zone (`new Date(ms).toLocaleDateString()`, :176);
/// the old code floored UTC days (self-declared "approximate"). The tail now buckets via
/// `log::local_day_at(ms, offset)` on the single hf10 lane. NOTE: JS `toLocaleDateString()`
/// is locale-ordered (en-US `M/D/YYYY`; this port's existing shape is kept — switching the
/// SHAPE is out of this family's scope, only the DAY FRAME was wrong and that is fixed).
pub fn relative_time(ms: f64, now_ms: f64) -> Option<String> {
    relative_time_at(ms, now_ms, crate::log::local_offset_secs())
}

/// Offset-injected core (pure; the injection seam for tests — offset 0 = the UTC frame the
/// pre-hotfix fixtures pin).
pub fn relative_time_at(ms: f64, now_ms: f64, offset_secs: i64) -> Option<String> {
    if ms == 0.0 {
        return None;
    }
    let diff = now_ms - ms;
    let min = 60_000.0;
    let hour = 60.0 * min;
    let day = 24.0 * hour;
    if diff < hour {
        return Some("just now".into());
    }
    if diff < day {
        return Some(format!("{}h ago", (diff / hour).round() as i64));
    }
    if diff < 30.0 * day {
        return Some(format!("{}d ago", (diff / day).round() as i64));
    }
    // toLocaleDateString(): the LOCAL civil date of the stamp (hf11 — was the UTC day).
    let (y, m, d) = civil_from_days(crate::log::local_day_at(ms, offset_secs));
    Some(format!("{y}/{m:02}/{d:02}"))
}

/// Howard Hinnant's `civil_from_days` (days since Unix epoch, UTC).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

/// `src/ui/List.tsx:65-105` with `pageSize 8` (ProjectsPage.tsx:245): the index the list key
/// selects, or `None` when the key is not a navigation key.
pub fn list_navigate(key: &str, at: usize, len: usize, page_size: usize) -> Option<usize> {
    if len == 0 {
        return Some(0);
    }
    let last = len - 1;
    Some(match key {
        "ArrowUp" => at.saturating_sub(1),
        "ArrowDown" => (at + 1).min(last),
        "Home" => 0,
        "End" => last,
        "PageUp" => at.saturating_sub(page_size),
        "PageDown" => (at + page_size).min(last),
        _ => return None,
    })
}

/// `clone.tsx:19-31`: the folder name git would pick for `url`.
pub fn clone_dir_name(url: &str) -> String {
    let mut u = url.trim();
    if let Some(i) = u.find(['?', '#']) {
        u = &u[..i];
    }
    let u = u.trim_end_matches(['/', '\\']);
    let u = if u.len() >= 4 && u.to_lowercase().ends_with(".git") { &u[..u.len() - 4] } else { u };
    let u = u.trim_end_matches(['/', '\\']);
    let name = u.rsplit(['/', '\\', ':']).find(|s| !s.is_empty()).unwrap_or("");
    let mut out: String =
        name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).collect();
    while out.starts_with('.') || out.starts_with('-') {
        out.remove(0);
    }
    out
}

/// `clone.tsx:34-37`.
pub fn join_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        return name.to_string();
    }
    if name.is_empty() {
        return parent.to_string();
    }
    format!("{}/{}", parent.trim_end_matches(['/', '\\']), name)
}

/// `clone.tsx:40-49`: the validation hint, `None` when the form can be submitted.
pub fn validate_clone(url: &str, dir: &str) -> Option<&'static str> {
    let u = url.trim();
    if u.is_empty() {
        return Some("Enter a repository URL");
    }
    if u.chars().any(char::is_whitespace) {
        return Some("The URL must not contain spaces");
    }
    if u.starts_with('-') {
        return Some("Invalid repository URL");
    }
    if dir.trim().is_empty() {
        return Some("Choose a directory");
    }
    let d = dir.trim();
    let absolute = d.starts_with('/')
        || (d.as_bytes().first().is_some_and(|b| b.is_ascii_alphabetic()) && d.as_bytes().get(1) == Some(&b':'));
    if !absolute {
        return Some("The directory must be an absolute path");
    }
    None
}

/// `clone.tsx:52-57`.
pub fn parse_clone_depth(value: &str) -> Option<u32> {
    let text = value.trim();
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let depth: i64 = text.parse().ok()?;
    (depth > 0 && depth <= 4_294_967_295).then_some(depth as u32)
}

/// `recent.ts:212-216`: why a group name is not usable (trimmed input vs existing names).
pub fn group_name_error(value: &str, existing: &[String], current: Option<&str>) -> Option<String> {
    let name = value.trim();
    if name.is_empty() {
        return Some("Enter a group name".into());
    }
    if Some(name) != current && existing.iter().any(|g| g == name) {
        return Some(format!("A group named '{name}' already exists"));
    }
    None
}

// ---------------------------------------------------------------------------
// W2/W3: window chrome + top bar model (ported from the reference, cites inline)
// ---------------------------------------------------------------------------

/// `src/features/app/title.ts:12-22` — `<project>[ [host]] – <file>` (en dash U+2013); the file
/// part is the basename (or the full path when `appearance.fullPathInTitle`); without a project
/// it is the file name, else `app.title.default` = "GitRune".
pub fn window_title(project: Option<&str>, file: Option<&str>, full_path: bool, host: Option<&str>) -> String {
    let name = file.map(|f| if full_path { f.to_string() } else { basename(f) }).filter(|n| !n.is_empty());
    let Some(project) = project.filter(|p| !p.is_empty()) else {
        return name.unwrap_or_else(|| "GitRune".into());
    };
    let where_ = match host.filter(|h| !h.is_empty()) {
        Some(h) => format!("{project} [{h}]"),
        None => project.to_string(),
    };
    match name {
        Some(n) => format!("{where_} \u{2013} {n}"),
        None => where_,
    }
}

/// `src/platform/project.ts` `basename`: the POSIX last segment (display paths in this shell are
/// `/`-separated; no separator → the whole string, as the reference).
pub fn basename(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path[i + 1..].to_string(),
        None => path.to_string(),
    }
}

/// `src/workbench/mainToolbar.ts:12-16` entry ids.
pub const PROJECT_WIDGET: &str = "project";
pub const VCS_WIDGET: &str = "vcs.branch";
pub const ACTION_PREFIX: &str = "action:";
pub const SEARCH_ENTRY: &str = "action:navigate.searchEverywhere";

/// `mainToolbar.ts:18-22 ToolbarLayout` — the JSON persisted at settings key
/// `appearance.mainToolbar` as `{left,right,hidden}` arrays of entry ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolbarLayout {
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub hidden: Vec<String>,
}

impl ToolbarLayout {
    /// The settings value shape after the reference's IPC hop: `settingsSet("global", key,
    /// JSON.stringify(layout))` sends the string and the backend parses it back to JSON
    /// (commands/app.rs settings_set), so the STORED typed value is the object
    /// `{left,right,hidden}` (ide-core's `MainToolbarSettings`).
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "left": self.left, "right": self.right, "hidden": self.hidden })
    }

    /// Reads either that object form or the raw stringified JSON (tolerant, like the engine's
    /// `MainToolbarSettings` with `#[serde(default)]`).
    pub fn from_json(value: &serde_json::Value) -> Option<ToolbarLayout> {
        let v = match value {
            serde_json::Value::String(text) => serde_json::from_str(text).ok()?,
            other => other.clone(),
        };
        let list = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
                .unwrap_or_default()
        };
        Some(ToolbarLayout { left: list("left"), right: list("right"), hidden: list("hidden") })
    }
}

/// One contributed title-bar widget (`TitleItemContribution`, g02-13): sorted by
/// (priority, id) per side.
#[derive(Clone, Debug)]
pub struct TitleWidget {
    pub id: &'static str,
    pub title: &'static str,
    /// true = align right.
    pub right: bool,
    pub priority: i32,
}

/// The contributed title widgets in GitRune (features/vcs/index.ts:80-105 registers `vcs.branch`
/// only while a repository is open — the caller filters this list when none is).
pub const TITLE_WIDGETS: &[TitleWidget] =
    &[TitleWidget { id: VCS_WIDGET, title: "VCS Widget", right: false, priority: 10 }];

/// `mainToolbar.ts:27-42`: widgets sorted by (priority, id) per side, with "project" first and
/// the `vcs.branch` slot (the fallback) before contributed left items.
pub fn default_widgets(items: &[&'static TitleWidget]) -> (Vec<String>, Vec<String>) {
    let mut left: Vec<&'static TitleWidget> = items.iter().copied().filter(|i| !i.right).collect();
    let mut right: Vec<&'static TitleWidget> = items.iter().copied().filter(|i| i.right).collect();
    let by =
        |a: &&'static TitleWidget, b: &&'static TitleWidget| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(b.id));
    left.sort_by(by);
    right.sort_by(by);
    let left_ids: Vec<String> = left.into_iter().map(|i| i.id.to_string()).collect();
    let right_ids: Vec<String> = right.into_iter().map(|i| i.id.to_string()).collect();
    let mut out_left = vec![PROJECT_WIDGET.to_string()];
    if !left_ids.iter().any(|i| i == VCS_WIDGET) {
        out_left.push(VCS_WIDGET.to_string());
    }
    out_left.extend(left_ids);
    (out_left, right_ids)
}

/// `mainToolbar.ts:44-47 defaultToolbar`: the right side ends with the Search Everywhere entry.
pub fn default_toolbar(items: &[&'static TitleWidget]) -> ToolbarLayout {
    let (left, right) = default_widgets(items);
    let mut right = right;
    right.push(SEARCH_ENTRY.to_string());
    ToolbarLayout { left, right, hidden: Vec::new() }
}

/// `mainToolbar.ts:49-69 resolveToolbar`: saved order, plus widgets registered since (not listed,
/// not hidden) appended at their default side's end.
pub fn resolve_toolbar(saved: Option<&ToolbarLayout>, items: &[&'static TitleWidget]) -> (Vec<String>, Vec<String>) {
    let Some(saved) = saved else {
        let d = default_toolbar(items);
        return (d.left, d.right);
    };
    let mut left = saved.left.clone();
    let mut right = saved.right.clone();
    let known: std::collections::HashSet<String> =
        left.iter().chain(right.iter()).chain(saved.hidden.iter()).cloned().collect();
    let (d_left, d_right) = default_widgets(items);
    for id in d_left {
        if !known.contains(&id) {
            left.push(id);
        }
    }
    for id in d_right {
        if !known.contains(&id) {
            right.push(id);
        }
    }
    (left, right)
}

/// `mainToolbar.ts:88-102 toggleWidget`: show/hide one entry keeping the rest of the layout;
/// widget entries are remembered in `hidden`, `action:` entries are simply dropped.
pub fn toggle_widget(layout: &ToolbarLayout, id: &str, default_side: &str) -> ToolbarLayout {
    let shown = layout.left.iter().any(|x| x == id) || layout.right.iter().any(|x| x == id);
    let hidden_without: Vec<String> = layout.hidden.iter().filter(|x| x.as_str() != id).cloned().collect();
    if shown {
        let mut hidden = hidden_without;
        if !id.starts_with(ACTION_PREFIX) {
            hidden.push(id.to_string());
        }
        return ToolbarLayout {
            left: layout.left.iter().filter(|x| x.as_str() != id).cloned().collect(),
            right: layout.right.iter().filter(|x| x.as_str() != id).cloned().collect(),
            hidden,
        };
    }
    if default_side == "left" {
        let mut left = layout.left.clone();
        left.push(id.to_string());
        return ToolbarLayout { left, right: layout.right.clone(), hidden: hidden_without };
    }
    let mut right = layout.right.clone();
    right.push(id.to_string());
    ToolbarLayout { left: layout.left.clone(), right, hidden: hidden_without }
}

/// `mainToolbar.ts:81-86 widgetTitle`: the label in the Customize Main Toolbar menu.
pub fn widget_title(id: &str, branch_widget_contributed: bool) -> String {
    if id == PROJECT_WIDGET {
        return "Project Widget".into();
    }
    if id == VCS_WIDGET && !branch_widget_contributed {
        return "VCS Widget".into();
    }
    if let Some(action) = id.strip_prefix(ACTION_PREFIX) {
        return action_title(action).map(str::to_string).unwrap_or_else(|| action.to_string());
    }
    TITLE_WIDGETS.iter().find(|w| w.id == id).map(|w| w.title.to_string()).unwrap_or_else(|| id.to_string())
}

/// Titles of actions listed as toolbar entries (the reference reads them from the action
/// registry; only ids that can appear on the toolbar are needed here).
pub fn action_title(id: &str) -> Option<&'static str> {
    Some(match id {
        "navigate.searchEverywhere" => "Search Everywhere",
        "vcs.commit" => "Commit…",
        "vcs.push" => "Push…",
        "vcs.update" => "Update Project…",
        "vcs.branches" => "Branches…",
        "runAnything.show" => "Run Anything…",
        _ => return None,
    })
}

/// `src/platform/keymaps/intellij-windows.ts`: the primary keyboard binding per action id, in the
/// word form the reference's `shortcutLabel` shows on Windows ("Ctrl+Shift+K"). This slice ports
/// the ids the top bar / main menu / branch popup display; W5 completes the table. Ids the
/// keymap leaves unbound (`[]`) return `None`, as the reference does.
pub fn keymap_shortcut(action: &str) -> Option<&'static str> {
    Some(match action {
        // Navigate (intellij-windows.ts:9-56)
        "navigate.searchEverywhere" => "Shift Shift",
        "navigate.findAction" => "Ctrl+Shift+A",
        "navigate.back" => "Ctrl+Alt+Left",
        "navigate.forward" => "Ctrl+Alt+Right",
        "navigate.recentFiles" => "Ctrl+E",
        "navigate.recentLocations" => "Ctrl+Shift+E",
        "navigate.gotoClass" => "Ctrl+N",
        "navigate.gotoFile" => "Ctrl+Shift+N",
        "navigate.gotoSymbol" => "Ctrl+Alt+Shift+N",
        "navigate.gotoLine" => "Ctrl+G",
        "navigate.navigationBar" => "Alt+Home",
        "navigate.lastEditLocation" => "Ctrl+Shift+Backspace",
        "navigate.declaration" => "Ctrl+B",
        "navigate.implementation" => "Ctrl+Alt+B",
        "navigate.typeDeclaration" => "Ctrl+Shift+B",
        "navigate.fileStructure" => "Ctrl+F12",
        "navigate.nextError" => "F2",
        "navigate.prevError" => "Shift+F2",
        "navigate.toggleBookmark" => "F11",
        "navigate.showBookmarks" => "Shift+F11",
        "navigate.selectIn" => "Alt+F1",
        "navigate.gotoTest" => "Ctrl+Shift+T",
        "navigate.superMethod" => "Ctrl+U",
        "navigate.callHierarchy" => "Ctrl+Alt+H",
        "navigate.typeHierarchy" => "Ctrl+H",
        "navigate.showFilePath" => "Ctrl+Alt+F12",
        "navigate.nextMethod" => "Alt+Down",
        "navigate.previousMethod" => "Alt+Up",
        "navigate.switcher" => "Ctrl+Tab",
        "navigate.searchText" => "Ctrl+Alt+Shift+E",
        // File / editor (163-190)
        "file.save" => "Ctrl+S",
        "file.settings" => "Ctrl+Alt+S",
        "file.projectStructure" => "Ctrl+Alt+Shift+S",
        "file.newScratchFile" => "Ctrl+Alt+Shift+Insert",
        "file.reloadFromDisk" => "Ctrl+Alt+Y",
        "editor.closeTab" => "Ctrl+F4",
        "toolwindow.closeContent" => "Ctrl+F4",
        "editor.nextTab" => "Alt+Right",
        "editor.prevTab" => "Alt+Left",
        "editor.nextSplitter" => "Alt+Tab",
        "editor.prevSplitter" => "Alt+Shift+Tab",
        "editor.copyPathReference" => "Ctrl+Shift+C",
        "editor.increaseFontSize" => "Alt+Shift+.",
        "editor.decreaseFontSize" => "Alt+Shift+,",
        "window.nextTab" => "Ctrl+Alt+PageDown",
        "window.previousTab" => "Ctrl+Alt+PageUp",
        "window.next" => "Ctrl+Alt+]",
        "window.previous" => "Ctrl+Alt+[",
        // Tool windows (224-240)
        "toolwindow.project" => "Alt+1",
        "toolwindow.bookmarks" => "Alt+2",
        "toolwindow.find" => "Alt+3",
        "toolwindow.run" => "Alt+4",
        "toolwindow.debug" => "Alt+5",
        "toolwindow.problems" => "Alt+6",
        "toolwindow.structure" => "Alt+7",
        "toolwindow.services" => "Alt+8",
        "toolwindow.git" => "Alt+9",
        "toolwindow.commit" => "Alt+0",
        "toolwindow.terminal" => "Alt+F12",
        "toolwindow.hideAll" => "Ctrl+Shift+F12",
        "toolwindow.maximize" => "Ctrl+Shift+'",
        "layout.restoreDefault" => "Shift+F12",
        "toolwindow.jumpToLast" => "F12",
        "toolwindow.hideActive" => "Shift+Escape",
        "toolwindow.focusEditor" => "Escape",
        "toolwindow.resizeLeft" => "Ctrl+Alt+Shift+Left",
        "toolwindow.resizeRight" => "Ctrl+Alt+Shift+Right",
        "toolwindow.resizeUp" => "Ctrl+Alt+Shift+Up",
        "toolwindow.resizeDown" => "Ctrl+Alt+Shift+Down",
        // VCS (290-317)
        "vcs.operations" => "Alt+`",
        "vcs.commit" => "Ctrl+K",
        "vcs.push" => "Ctrl+Shift+K",
        "vcs.commitAndPush" => "Ctrl+Alt+K",
        "vcs.toggleAmend" => "Alt+M",
        "vcs.showMessageHistory" => "Ctrl+M",
        "vcs.update" => "Ctrl+T",
        "vcs.rollback" => "Ctrl+Alt+Z",
        "vcs.addToVcs" => "Ctrl+Alt+A",
        "vcs.showDiff" => "Ctrl+D",
        // Diff viewer (intellij-windows.ts:325-332; W6): the counter/toolbar hints read these.
        "diff.nextDifference" => "F7",
        "diff.prevDifference" => "Shift+F7",
        "diff.jumpToSource" => "F4",
        "diff.applyLeftSide" => "Ctrl+Alt+R",
        "diff.applyRightSide" => "Ctrl+Alt+A",
        "diff.showSettings" => "Ctrl+Shift+D",
        "vcs.nextChange" => "Ctrl+Alt+Shift+Down",
        "vcs.prevChange" => "Ctrl+Alt+Shift+Up",
        "vcs.branches" => "Ctrl+Shift+`",
        // Git.CreateNewBranch shares Inline's key (intellij-windows.ts:171).
        "vcs.newBranch" => "Ctrl+Alt+N",
        "localHistory.recentChanges" => "Alt+Shift+C",
        "vcs.changelist.move" => "Alt+Shift+M",
        "vcs.changelist.edit" => "F2",
        "vcs.log.copyRevision" => "Ctrl+Alt+Shift+C",
        "vcs.log.goToRef" => "Ctrl+F",
        // Quick switch / view
        "runAnything.show" => "Ctrl Ctrl",
        "view.quickSwitchScheme" => "Ctrl+`",
        "view.zoomIn" => "Alt+Shift+=",
        "view.zoomOut" => "Alt+Shift+-",
        "view.resetZoom" => "Alt+Shift+0",
        // Edit / code (60-160)
        "code.reformat" => "Ctrl+Alt+L",
        "code.optimizeImports" => "Ctrl+Alt+O",
        "code.showIntentions" => "Alt+Enter",
        "code.quickDefinition" => "Ctrl+Shift+I",
        "code.quickDocumentation" => "Ctrl+Q",
        "code.parameterInfo" => "Ctrl+P",
        "code.completion" => "Ctrl+Space",
        "code.expressionTypeInfo" => "Ctrl+Shift+P",
        "code.showErrorDescription" => "Ctrl+F1",
        "editor.contextInfo" => "Alt+Q",
        "code.surroundWith" => "Ctrl+Alt+T",
        "code.insertLiveTemplate" => "Ctrl+J",
        "code.surroundWithLiveTemplate" => "Ctrl+Alt+J",
        "code.unwrap" => "Ctrl+Shift+Delete",
        "code.commentLine" => "Ctrl+/",
        "code.commentBlock" => "Ctrl+Shift+/",
        "code.extendSelection" => "Ctrl+W",
        "code.shrinkSelection" => "Ctrl+Shift+W",
        "code.duplicateLine" => "Ctrl+D",
        "code.deleteLine" => "Ctrl+Y",
        "code.moveLineUp" => "Alt+Shift+Up",
        "code.moveLineDown" => "Alt+Shift+Down",
        "code.moveStatementUp" => "Ctrl+Shift+Up",
        "code.moveStatementDown" => "Ctrl+Shift+Down",
        "code.moveElementLeft" => "Ctrl+Alt+Shift+Left",
        "code.moveElementRight" => "Ctrl+Alt+Shift+Right",
        // W12 fidelity: the reference binds code.fold/code.unfold (intellij-windows.ts:109-
        // 110), NOT the menu's code.foldToggle row — the "Expand/Collapse" item therefore
        // shows no hint column in the reference (menuBridge reports bindings per id).
        "code.unfold" => "Ctrl+=",
        "code.foldAll" => "Ctrl+Shift+-",
        "code.unfoldAll" => "Ctrl+Shift+=",
        "code.collapseBlock" => "Ctrl+Shift+.",
        "code.foldSelection" => "Ctrl+.",
        "code.toggleCase" => "Ctrl+Shift+U",
        "code.joinLines" => "Ctrl+Shift+J",
        "code.pasteFromHistory" => "Ctrl+Shift+V",
        "code.pasteAsPlainText" => "Ctrl+Alt+Shift+V",
        "editor.toggleColumnSelection" => "Alt+Shift+Insert",
        "find.inFile" => "Ctrl+F",
        "find.replaceInFile" => "Ctrl+R",
        "find.inPath" => "Ctrl+Shift+F",
        "find.replaceInPath" => "Ctrl+Shift+R",
        "find.usages" => "Alt+F7",
        "find.showUsages" => "Ctrl+Alt+F7",
        // Refactor (155-172)
        "refactor.thisMenu" => "Ctrl+Alt+Shift+T",
        "refactor.rename" => "Shift+F6",
        "refactor.changeSignature" => "Ctrl+F6",
        "refactor.extractVariable" => "Ctrl+Alt+V",
        "refactor.extractMethod" => "Ctrl+Alt+M",
        "refactor.extractConstant" => "Ctrl+Alt+C",
        "refactor.extractField" => "Ctrl+Alt+F",
        "refactor.extractParameter" => "Ctrl+Alt+P",
        "refactor.inline" => "Ctrl+Alt+N",
        "refactor.move" => "F6",
        "refactor.safeDelete" => "Alt+Delete",
        // Build / run / debug (243-290)
        "build.buildProject" => "Ctrl+F9",
        "build.buildModule" => "Ctrl+Shift+F9",
        "run.run" => "Shift+F10",
        "run.debug" => "Shift+F9",
        "run.runContext" => "Ctrl+Shift+F10",
        "run.stop" => "Ctrl+F2",
        "workbench.stopBackgroundProcesses" => "Ctrl+Shift+F2",
        "run.updateApplication" => "Ctrl+F10",
        "run.chooseConfig" => "Alt+Shift+F10",
        "run.chooseDebugConfig" => "Alt+Shift+F9",
        "debug.toggleBreakpoint" => "Ctrl+F8",
        "debug.viewBreakpoints" => "Ctrl+Shift+F8",
        "debug.resume" => "F9",
        "debug.stepOver" => "F8",
        "debug.stepInto" => "F7",
        "debug.stepOut" => "Shift+F8",
        "debug.runToCursor" => "Alt+F9",
        "debug.forceRunToCursor" => "Ctrl+Alt+F9",
        "debug.forceStepOver" => "Alt+Shift+F8",
        "debug.forceStepInto" => "Alt+Shift+F7",
        "debug.smartStepInto" => "Shift+F7",
        "debug.showExecutionPoint" => "Alt+F10",
        "debug.toggleTemporaryBreakpoint" => "Ctrl+Alt+Shift+F8",
        "debug.attachToProcess" => "Ctrl+Alt+F5",
        "debug.evaluate" => "Alt+F8",
        "debug.quickEvaluate" => "Ctrl+Alt+F8",
        "coverage.manageReports" => "Ctrl+Alt+F6",
        // Project view (project-tree actions)
        "project.newFile" => "Alt+Insert",
        "project.rename" => "Shift+F6",
        "project.move" => "F6",
        "project.delete" => "Delete",
        "project.copy" => "Ctrl+C",
        "project.cut" => "Ctrl+X",
        "project.paste" => "Ctrl+V",
        "project.copyAbsolutePath" => "Ctrl+Shift+C",
        "project.open" => "F4",
        "project.findUsages" => "Alt+F7",
        "project.reformatCode" => "Ctrl+Alt+L",
        // W11 (G15): the GitHub bindings of the intellij-windows preset (intellij-windows.ts:370-374).
        // `github.createPullRequest` shares Alt+Insert with `project.newFile` exactly as the
        // reference does: the keyWhen scope decides (`activeToolWindow == 'pullRequests'`,
        // index.ts:78), so the later table entry wins inside the PR window (see app's chord).
        "github.createPullRequest" => "Alt+Insert",
        "github.refresh" => "Ctrl+F5",
        "github.pullRequest.refresh" => "Ctrl+F5",
        "github.pullRequest.toggleViewed" => "Ctrl+Shift+S",
        "project.optimizeImports" => "Ctrl+Alt+O",

        "navigate.switcherBack" => "Ctrl+Shift+Tab",
        "navigate.toggleBookmarkWithMnemonic" => "Ctrl+F11",
        "navigate.toggleBookmark0" => "Ctrl+Shift+0",
        "navigate.toggleBookmark1" => "Ctrl+Shift+1",
        "navigate.toggleBookmark2" => "Ctrl+Shift+2",
        "navigate.toggleBookmark3" => "Ctrl+Shift+3",
        "navigate.toggleBookmark4" => "Ctrl+Shift+4",
        "navigate.toggleBookmark5" => "Ctrl+Shift+5",
        "navigate.toggleBookmark6" => "Ctrl+Shift+6",
        "navigate.toggleBookmark7" => "Ctrl+Shift+7",
        "navigate.toggleBookmark8" => "Ctrl+Shift+8",
        "navigate.toggleBookmark9" => "Ctrl+Shift+9",
        "navigate.gotoBookmark0" => "Ctrl+0",
        "navigate.gotoBookmark1" => "Ctrl+1",
        "navigate.gotoBookmark2" => "Ctrl+2",
        "navigate.gotoBookmark3" => "Ctrl+3",
        "navigate.gotoBookmark4" => "Ctrl+4",
        "navigate.gotoBookmark5" => "Ctrl+5",
        "navigate.gotoBookmark6" => "Ctrl+6",
        "navigate.gotoBookmark7" => "Ctrl+7",
        "navigate.gotoBookmark8" => "Ctrl+8",
        "navigate.gotoBookmark9" => "Ctrl+9",
        "navigate.nextOccurrence" => "Ctrl+Alt+Down",
        "navigate.prevOccurrence" => "Ctrl+Alt+Up",
        "agents.findInConversation" => "Ctrl+F",
        "find.next" => "F3",
        "find.previous" => "Shift+F3",
        "find.highlightUsages" => "Ctrl+Shift+F7",
        "editor.inlineCompletion.trigger" => "Alt+\\\\",
        "editor.inlineCompletion.accept" => "Tab",
        "editor.inlineCompletion.acceptWord" => "Ctrl+Right",
        "editor.inlineCompletion.dismiss" => "Escape",
        "editor.inlineCompletion.next" => "Alt+]",
        "editor.inlineCompletion.previous" => "Alt+[",
        "code.applyQuickFix" => "Alt+Shift+Enter",
        "code.reformatDialog" => "Ctrl+Alt+Shift+L",
        "code.completeStatement" => "Ctrl+Shift+Enter",
        "code.fold" => "Ctrl+-",
        "code.collapseRecursively" => "Ctrl+Alt+-",
        "code.expandRecursively" => "Ctrl+Alt+=",
        "code.addCaretNextOccurrence" => "Alt+J",
        "code.selectAllOccurrences" => "Ctrl+Alt+Shift+J",
        "code.unselectOccurrence" => "Alt+Shift+J",
        "code.addCaretsToLineEnds" => "Alt+Shift+G",
        "code.startNewLine" => "Shift+Enter",
        "code.startNewLineBefore" => "Ctrl+Alt+Enter",
        "code.splitLine" => "Ctrl+Enter",
        "editor.scrollToCenter" => "Ctrl+M",
        "editor.codeBlockStart" => "Ctrl+[",
        "editor.codeBlockEnd" => "Ctrl+]",
        "editor.codeBlockStartWithSelection" => "Ctrl+Shift+[",
        "editor.codeBlockEndWithSelection" => "Ctrl+Shift+]",
        "navigate.customRegion" => "Ctrl+Alt+.",
        "code.expandToLevel1" => "Ctrl+* 1",
        "code.expandToLevel2" => "Ctrl+* 2",
        "code.expandToLevel3" => "Ctrl+* 3",
        "code.expandToLevel4" => "Ctrl+* 4",
        "code.expandToLevel5" => "Ctrl+* 5",
        "code.expandAllToLevel1" => "Ctrl+Shift+* 1",
        "code.expandAllToLevel2" => "Ctrl+Shift+* 2",
        "code.expandAllToLevel3" => "Ctrl+Shift+* 3",
        "code.expandAllToLevel4" => "Ctrl+Shift+* 4",
        "code.expandAllToLevel5" => "Ctrl+Shift+* 5",
        "code.autoIndentLines" => "Ctrl+Alt+I",
        "analyze.inspectFile" => "Alt+Shift+I",
        "navigate.nextHighlightedUsage" => "Ctrl+Alt+Down",
        "navigate.prevHighlightedUsage" => "Ctrl+Alt+Up",
        "editor.cloneCaretAbove" => "Ctrl, Ctrl+Up",
        "editor.cloneCaretBelow" => "Ctrl, Ctrl+Down",
        "editor.matchBrace" => "Ctrl+Shift+M",
        "editor.toggleInsertState" => "Insert",
        "project.newInThisDirectory" => "Ctrl+Alt+Insert",
        "project.copyElement" => "F5",
        "project.reloadFromDisk" => "Ctrl+Alt+Y",
        "web.openInBrowser" => "Ctrl+Shift+F10",
        "run.rerun" => "Ctrl+F5",
        "debug.rerun" => "Ctrl+F5",
        "find.rerun" => "Ctrl+F5",
        "usages.rerun" => "Ctrl+F5",
        "debug.setValue" => "F2",
        "debug.jumpToSource" => "F4",
        "debug.browseConsoleHistory" => "Ctrl+Alt+E",
        "diff.nextFile" => "Alt+Shift+Right",
        "diff.prevFile" => "Alt+Shift+Left",
        "project.compareWith" => "Ctrl+D",
        "code.cyclicExpandWord" => "Alt+/",
        "code.cyclicExpandWordBackward" => "Alt+Shift+/",
        "editor.copyReference" => "Ctrl+Alt+Shift+C",
        "code.implementMethods" => "Ctrl+I",
        "code.overrideMethods" => "Ctrl+O",
        "image.zoomIn" => "Ctrl+=",
        "image.zoomOut" => "Ctrl+-",
        "image.actualSize" => "Ctrl+/",
        "http.runRequest" => "Ctrl+Enter",
        "graphql.runQuery" => "Ctrl+Enter",
        "db.execute" => "Ctrl+Enter",
        "db.goToColumn" => "Ctrl+F12",
        "db.submitChanges" => "Ctrl+Enter",
        "db.revertChanges" => "Ctrl+Alt+Z",
        "agents.newTask" => "Ctrl+Alt+Shift+I",
        "db.openConsole" => "Ctrl+Shift+Q",
        "db.new" => "Alt+Insert",
        "services.addService" => "Alt+Insert",
        "github.pullRequest.timeline.refresh" => "Ctrl+F5",
        "db.properties" => "Shift+Enter",
        "db.refresh" => "Ctrl+F5",
        "db.disconnect" => "Ctrl+F2",
        "db.jumpToConsole" => "Ctrl+Shift+F10",
        "db.editData" => "F4",
        "db.goToDdl" => "Ctrl+B",
        "db.quickDoc" => "Ctrl+Q",
        "db.rename" => "Shift+F6",
        "db.drop" => "Delete",
        "db.modifyTable" => "Ctrl+F6",
        "db.copyReference" => "Ctrl+Alt+Shift+C",
        "db.duplicateSource" => "Ctrl+D",
        "db.ddlToClipboard" => "Ctrl+Alt+Shift+G",
        "db.ddlToConsole" => "Ctrl+Alt+Shift+B",
        "terminal.new" => "Ctrl+Shift+T",
        "code.generate" => "Alt+Insert",
        "find.popup.nextResult" => "F3",
        "find.popup.previousResult" => "Shift+F3",
        "find.popup.openResult" => "F4",
        "find.popup.recentSearches" => "Alt+Down",
        "find.openInWindow" => "Alt+F7",
        "find.field.newLine" => "Ctrl+Shift+Enter",
        "find.field.recentSearches" => "Alt+Down",
        "editor.pasteHistory.paste" => "Enter",
        "editor.pasteHistory.remove" => "Delete",
        "project.expandAll" => "Ctrl+=",
        "project.collapseAll" => "Ctrl+-",
        // App: app.quit is NOT in the keymap — the reference attaches a native accelerator
        // (menu.rs:256 "Ctrl+Q") and renders no hint column for accel rows.
        _ => return None,
    })
}

/// The menu hint text for an action (`shortcutLabel` in the reference): already word-style here.
pub fn shortcut_label(action: &str) -> Option<&'static str> {
    keymap_shortcut(action)
}

/// `BranchWidget.tsx:47-51 headLabel`: HEAD branch name, else the 8-char commit id, else
/// "No commits".
pub fn head_label(head: Option<&str>, head_commit: Option<&str>) -> String {
    if let Some(h) = head {
        return h.to_string();
    }
    match head_commit {
        Some(c) => c.chars().take(8).collect(),
        None => "No commits".into(),
    }
}

/// A row of the Branches popup list (g03-13/14): top actions, then Local / Remote sections and
/// the branch rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchRowKind {
    Section,
    Branch,
    Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchRow {
    pub kind: BranchRowKind,
    pub label: String,
    /// The branch name for Branch rows.
    pub branch: Option<String>,
    pub current: bool,
    pub remote: bool,
}

/// Groups branches Local first then Remote keeping the engine's order inside each group, with the
/// current branch on top of Local (`branches.ts buildBranchRows` reduces to this here).
/// Hotfix-3b NOTE: superseded for the popup by `branches::build_popup_rows` (the reference-shape
/// model); kept as the flat grouping unit + for any future simple list host.
pub fn branch_rows(branches: &[(String, bool, bool)]) -> Vec<BranchRow> {
    let mut local: Vec<BranchRow> = Vec::new();
    let mut remote: Vec<BranchRow> = Vec::new();
    for (name, remote_flag, current) in branches {
        let row = BranchRow {
            kind: BranchRowKind::Branch,
            label: name.clone(),
            branch: Some(name.clone()),
            current: *current,
            remote: *remote_flag,
        };
        if *remote_flag {
            remote.push(row);
        } else if *current {
            local.insert(0, row);
        } else {
            local.push(row);
        }
    }
    let mut out = Vec::new();
    if !local.is_empty() {
        out.push(section("Local", false));
        out.extend(local);
    }
    if !remote.is_empty() {
        out.push(section("Remote", true));
        out.extend(remote);
    }
    out
}

fn section(label: &str, remote: bool) -> BranchRow {
    BranchRow { kind: BranchRowKind::Section, label: label.into(), branch: None, current: false, remote }
}

/// The tool-window layout store (g02-63..68): six slots in fixed order
/// (left, left-split, bottom, bottom-split, right, right-split), one window per slot, per-anchor
/// sizes / splits / maximized, stripe buttons, the Hide-All stash. Persisted per project root like
/// the reference's localStorage key `openidea.layout.v1:<root>` (here a JSON file under
/// GITRUNE_RECENTS_DIR; the reference also keeps the stripe widths in `openidea.stripes.v1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Left,
    Bottom,
    Right,
}

impl Anchor {
    pub fn key(self) -> &'static str {
        match self {
            Anchor::Left => "left",
            Anchor::Bottom => "bottom",
            Anchor::Right => "right",
        }
    }
    pub fn default_size(self) -> f32 {
        match self {
            Anchor::Left => toolwindows::DEFAULT_LEFT,
            Anchor::Bottom => toolwindows::DEFAULT_BOTTOM,
            Anchor::Right => toolwindows::DEFAULT_RIGHT,
        }
    }
    pub fn min_size(self) -> f32 {
        match self {
            Anchor::Left => toolwindows::MIN_LEFT,
            Anchor::Bottom => toolwindows::MIN_BOTTOM,
            Anchor::Right => toolwindows::MIN_RIGHT,
        }
    }
    /// Hotfix-4: the read-back inverse of `key` — an unknown name is not a side.
    pub fn from_key(k: &str) -> Option<Anchor> {
        match k {
            "left" => Some(Anchor::Left),
            "bottom" => Some(Anchor::Bottom),
            "right" => Some(Anchor::Right),
            _ => None,
        }
    }
    pub fn maximized(self) -> f32 {
        match self {
            Anchor::Left => toolwindows::MAXIMIZED_LEFT,
            Anchor::Bottom => toolwindows::MAXIMIZED_BOTTOM,
            Anchor::Right => toolwindows::MAXIMIZED_RIGHT,
        }
    }
}

/// A registered tool window (g02-62, this branch): project left/0, commit left/1, pullRequests
/// left/2 (stripe onUse), git bottom/5, notifications right/0.
#[derive(Clone, Copy, Debug)]
pub struct ToolWindowSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub anchor: Anchor,
    pub order: i32,
    /// Anchor's secondary (split) area slot.
    pub secondary: bool,
    /// Contributes a stripe button by default.
    pub stripe: bool,
    /// The intellij-windows toolwindow.<id> chord, for aria-keyshortcuts + menu hints.
    pub shortcut: Option<&'static str>,
}

pub const TOOL_WINDOWS: &[ToolWindowSpec] = &[
    ToolWindowSpec {
        id: "project",
        title: "Project",
        anchor: Anchor::Left,
        order: 0,
        secondary: false,
        stripe: true,
        shortcut: Some("Alt+1"),
    },
    ToolWindowSpec {
        id: "commit",
        title: "Commit",
        anchor: Anchor::Left,
        order: 1,
        secondary: false,
        stripe: true,
        shortcut: Some("Alt+0"),
    },
    ToolWindowSpec {
        id: "pullRequests",
        title: "Pull Requests",
        anchor: Anchor::Left,
        order: 2,
        secondary: false,
        stripe: false, // stripe: "onUse" — the button appears when the window is first shown
        shortcut: None,
    },
    ToolWindowSpec {
        id: "git",
        title: "Git",
        anchor: Anchor::Bottom,
        order: 5,
        secondary: false,
        stripe: true,
        shortcut: Some("Alt+9"),
    },
    ToolWindowSpec {
        id: "notifications",
        title: "Notifications",
        anchor: Anchor::Right,
        order: 0,
        secondary: false,
        stripe: true,
        shortcut: None, // unbound in every keymap (g03-34)
    },
];

pub fn tool_window(id: &str) -> Option<&'static ToolWindowSpec> {
    TOOL_WINDOWS.iter().find(|t| t.id == id)
}

/// slotOf = anchor + "-split" when the contribution is secondary (store.ts:60-62).
pub fn slot_key(id: &str) -> Option<String> {
    let tw = tool_window(id)?;
    Some(if tw.secondary { format!("{}-split", tw.anchor.key()) } else { tw.anchor.key().to_string() })
}

/// Tool-window stashed state for hideAll (visible map + maximized).
type Stash = (std::collections::HashMap<String, String>, Option<(&'static str, String)>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolWindowStore {
    /// slot key -> window id occupying it (store.ts DEFAULT_VISIBLE seeds left=project).
    pub visible: std::collections::HashMap<String, String>,
    /// window id -> stripe button present (auto-added on show, store.ts:398-415).
    pub stripe_buttons: std::collections::HashMap<String, bool>,
    /// anchor -> sanitized size.
    pub sizes: std::collections::HashMap<&'static str, f32>,
    /// anchor -> split ratio.
    pub splits: std::collections::HashMap<&'static str, f32>,
    /// anchor -> maximized window id (maximizing is per anchor, g02 behaviors).
    pub maximized: Option<(&'static str, String)>,
    /// The last window that had focus (toolwindow.focusEditor / lastActive).
    pub last_active: Option<String>,
    /// `toolwindow.hideAll` stash: (visible map, maximized) saved when everything was hidden.
    stashed: Option<Stash>,
    /// Hotfix-3a Task A: named-mode button width per side (our `openidea.stripes.v1` mapping;
    /// persisted under `stripes` in the layout JSON, same write-only lane as `sizes` — NOTE).
    pub stripes: StripeSizes,
    /// Hotfix-3a Task B (D-76): sides collapsed by a gap-handle double-click:
    /// anchor -> [(slot, window id)] in slot order, so the restore re-places the pair.
    pub collapsed: std::collections::HashMap<&'static str, Vec<(String, String)>>,
    /// The anchor's side size at collapse time (px, rounded) — the "previous size" a second
    /// double-click restores (IDEA splitter double-click semantics).
    pub collapsed_sizes: std::collections::HashMap<&'static str, f32>,
}

impl ToolWindowStore {
    /// A fresh store: DEFAULT_VISIBLE {left:"project"} + the default stripe buttons (project,
    /// commit, git, notifications), sizes/splits at defaults (g02-63/67).
    pub fn new_default() -> Self {
        let mut s = Self::default();
        s.visible.insert("left".into(), "project".into());
        for tw in TOOL_WINDOWS {
            if tw.stripe {
                s.stripe_buttons.insert(tw.id.into(), true);
            }
        }
        for a in [Anchor::Left, Anchor::Bottom, Anchor::Right] {
            s.sizes.insert(a.key(), a.default_size());
            s.splits.insert(a.key(), toolwindows::DEFAULT_SPLIT);
        }
        s
    }

    pub fn visible_id(&self, slot: &str) -> Option<&str> {
        self.visible.get(slot).map(String::as_str)
    }

    pub fn is_visible(&self, id: &str) -> bool {
        slot_key(id).is_some_and(|slot| self.visible_id(&slot) == Some(id))
    }

    /// The window shown at `slot`'s anchor for a side's primary/split display.
    pub fn side_windows(&self, anchor: Anchor) -> Vec<&'static ToolWindowSpec> {
        let primary = anchor.key().to_string();
        let split = format!("{}-split", anchor.key());
        let mut out: Vec<&'static ToolWindowSpec> = Vec::new();
        for slot in [primary.as_str(), split.as_str()] {
            if let Some(id) = self.visible_id(slot)
                && let Some(tw) = tool_window(id)
            {
                out.push(tw);
            }
        }
        out
    }

    /// `showToolWindow` (store.ts:398-415): place the window in its slot (replacing what was
    /// there), add the stripe button, clear the stash, keep maximize only when it is this
    /// window's anchor, mark lastActive.
    pub fn show(&mut self, id: &str) -> bool {
        let Some(tw) = tool_window(id) else { return false };
        let slot = slot_key(id).unwrap_or_else(|| tw.anchor.key().to_string());
        self.visible.insert(slot, id.to_string());
        self.stripe_buttons.insert(id.to_string(), true);
        self.stashed = None;
        // Hotfix-3a Task B: an explicit show retires that side's collapse stash — otherwise a
        // later double-click would restore the stashed pair ON TOP of the fresh show.
        self.collapsed.remove(tw.anchor.key());
        self.collapsed_sizes.remove(tw.anchor.key());
        self.last_active = Some(id.to_string());
        if self.maximized.as_ref().is_some_and(|(a, _)| *a != tw.anchor.key()) {
            self.maximized = None;
        }
        true
    }

    /// `hideToolWindow` (store.ts:417-430): remove it from its slot; hiding the last window of a
    /// side clears that side's maximize.
    pub fn hide(&mut self, id: &str) {
        if let Some(slot) = slot_key(id)
            && self.visible_id(&slot) == Some(id)
        {
            self.visible.remove(&slot);
        }
        let anchor = tool_window(id).map(|t| t.anchor.key()).unwrap_or("");
        let side_empty = !self.visible.contains_key(anchor) && !self.visible.contains_key(&format!("{anchor}-split"));
        if side_empty && self.maximized.as_ref().is_some_and(|(a, _)| *a == anchor) {
            self.maximized = None;
        }
        if self.last_active.as_deref() == Some(id) {
            self.last_active = None;
        }
    }

    /// Stripe-button click: plain toggle (visible -> hide, hidden -> show+focus).
    pub fn toggle(&mut self, id: &str) {
        if self.is_visible(id) {
            self.hide(id);
        } else {
            self.show(id);
        }
    }

    /// `toolwindow.<id>` action tri-state (store.ts:444-462): hidden -> show+focus;
    /// visible-unfocused -> focus only; visible+focused -> hide.
    pub fn activate(&mut self, id: &str) {
        if !self.is_visible(id) {
            self.show(id);
        } else if self.last_active.as_deref() == Some(id) {
            self.hide(id);
        } else {
            self.last_active = Some(id.to_string());
        }
    }

    /// `toolwindow.hideAll` stash toggle (store.ts:464-475).
    pub fn hide_all(&mut self) {
        if !self.visible.is_empty() {
            self.stashed = Some((self.visible.clone(), self.maximized.clone()));
            self.visible.clear();
            self.maximized = None;
        } else if let Some((visible, maximized)) = self.stashed.take() {
            self.visible = visible;
            self.maximized = maximized;
        }
    }

    /// Whether hideAll currently stashes everything (W6: the Maximize/Restore toolbar label
    /// follows it — stashed = the editor owns the frame).
    pub fn is_stashed(&self) -> bool {
        self.stashed.is_some()
    }

    /// `setToolWindowSize` (store.ts:511-540): ignore <80, clamp to 80..4000, rounded.
    pub fn set_size(&mut self, anchor: Anchor, size: f32) {
        if size < toolwindows::SIZE_MIN {
            return;
        }
        self.sizes.insert(anchor.key(), toolwindows::sanitize_size(size));
    }

    /// Hotfix-3a Task B (D-76): the anchor's window currently shown, primary slot first
    /// (that is the window the side's gap handle borders on the editor/canvas side).
    pub fn anchor_window(&self, anchor: Anchor) -> Option<&'static ToolWindowSpec> {
        let a = anchor.key();
        self.visible_id(a).or_else(|| self.visible_id(&format!("{a}-split"))).and_then(tool_window)
    }

    /// Hotfix-3a Task B (D-76): double-click on a side's gap handle = collapse the side /
    /// restore it at its PREVIOUS size. IDEA's splitter double-click semantics (user-sourced;
    /// the reference's GapHandle has no double-press lane - ToolWindows.tsx:980-1080 - hence
    /// the deviation declaration).
    /// Returns `Some((touched window id, restored size when this was a RESTORE))`.
    pub fn toggle_anchor_side(&mut self, anchor: Anchor, current: f32) -> Option<(&'static str, Option<f32>)> {
        let a = anchor.key();
        if let Some(stash) = self.collapsed.remove(a) {
            for (slot, id) in &stash {
                self.visible.insert(slot.clone(), id.clone());
                self.stripe_buttons.insert(id.clone(), true);
            }
            let first = stash.first().map(|(_, id)| id.clone());
            self.last_active = first.clone();
            self.stashed = None;
            let size = self.collapsed_sizes.remove(a);
            let id = first?;
            return Some((tool_window(&id)?.id, size));
        }
        let primary = a.to_string();
        let split = format!("{a}-split");
        let mut stash: Vec<(String, String)> = Vec::new();
        for slot in [primary.as_str(), split.as_str()] {
            if let Some(id) = self.visible.remove(slot) {
                stash.push((slot.to_string(), id));
            }
        }
        if stash.is_empty() {
            return None;
        }
        // Collapse: keep slot+id order and the size the side had; hide clears maximize/focus.
        self.collapsed.insert(a, stash.clone());
        self.collapsed_sizes.insert(a, current.round());
        if self.maximized.as_ref().is_some_and(|(m, _)| *m == a) {
            self.maximized = None;
        }
        if let Some(id) = self.last_active.clone()
            && tool_window(&id).is_some_and(|t| t.anchor == anchor)
        {
            self.last_active = None;
        }
        Some((tool_window(&stash[0].1)?.id, None))
    }

    /// `setSplit` (store.ts:248-249).
    pub fn set_split(&mut self, anchor: Anchor, ratio: f32) {
        self.splits.insert(anchor.key(), toolwindows::sanitize_split(ratio));
    }

    /// Hotfix-3a Task B: true while a side sits collapsed behind a gap-handle double-click.
    /// The side's gap handle stays mounted in that state (frame_islands) so a second
    /// double-click can reach the restore - otherwise collapsing would unmount its own
    /// restore target (audit find: the landed lane left the side un-restorable live).
    pub fn collapsed_side(&self, anchor: &str) -> bool {
        self.collapsed.contains_key(anchor)
    }

    /// `toggleMaximize` for an anchor: records the anchor's window id (ToolWindows.tsx:979-987).
    pub fn toggle_maximized(&mut self, anchor: Anchor) {
        match self.maximized.clone() {
            Some((a, _)) if a == anchor.key() => self.maximized = None,
            _ => {
                let slot = anchor.key().to_string();
                if let Some(id) = self.visible_id(&slot).map(str::to_string) {
                    self.maximized = Some((anchor.key(), id));
                }
            }
        }
    }

    /// The persisted layout, mirroring {v:2, visible, sizes, splits, placements, stripeButtons}
    /// (store.ts:215-235); placements/maximized are kept here too (harmless extras).
    /// Hotfix-3a adds `stripes` = the named-mode button width per side: our mapping of the
    /// reference's separate localStorage key `openidea.stripes.v1` (ToolWindows.tsx:150) onto
    /// the shell's per-project layout file (the `openidea.layout.v1:<root>` channel).
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "v": 2,
            "visible": self.visible,
            "sizes": self.sizes,
            "splits": self.splits,
            "stripeButtons": self.stripe_buttons,
            "stripes": self.stripes,
            "maximized": self.maximized.as_ref().map(|(a, id)| serde_json::json!({"anchor": a, "id": id})),
            "collapsed": &self.collapsed,
            "collapsedSizes": &self.collapsed_sizes,
        })
    }

    /// Hotfix-4: the read-back of `to_json` — the shell's equivalent of the reference's
    /// `loadToolWindowLayout(root)` (store.ts:329-347), which every field of the stored blob
    /// runs through a sanitizer so a missing / corrupt / foreign-shaped file can only ever
    /// yield defaults for that field (store.ts:205-213 `readStorage` try/catch → null,
    /// :237-246 `sanitizeSizes`, :251-260 `sanitizeSplits`, :291-296 `sanitizeStripeButtons`,
    /// :298-306 `sanitizeVisible`).
    ///
    /// Restored: `visible` (slot→id, string entries only), `sizes` (80..4000 rounded),
    /// `splits`, `stripeButtons` (bool entries only), `stripes` (44..96 per side — the named
    /// button widths; the ON/OFF mode itself is NOT part of this file, it lives in the
    /// settings key, exactly as the reference splits `openidea.stripes.v1` from
    /// `appearance.showToolWindowNames`, ToolWindows.tsx:159-172 vs :1088), `maximized`
    /// ({anchor,id}) and — our mapping of store.ts:226's "persist the stash instead of
    /// visible" rule — the hotfix-3a collapse stash `collapsed`/`collapsedSizes`, so a side
    /// left collapsed by a gap double-click comes back collapsed with its previous size.
    ///
    /// Declared gaps: `placements` (the reference stores it, store.ts:230) — the shell's
    /// "Move To" rewrites `visible` in place (app.rs `move_tool_window`, no placement table),
    /// so there is nothing to read; the `hideAll` stash (store.ts:226 `distractionFreeStash`)
    /// — the shell persists the stashed-away state as an empty `visible` and never restores it
    /// across a restart (the reference equally does not save the transient DFM stash; our
    /// hideAll stash is session-only, NOTE); `focused`/`lastActive`/`mounted` are runtime, not
    /// persisted, in the reference too (store.ts:83-86).
    ///
    /// `None` for anything that is not a readable layout object (absent file, bad UTF-8, bad
    /// JSON, non-object root) — the caller then keeps `new_default()` and the next
    /// `save_tw_layout` overwrites the garbage, mirroring store.ts:205-213's catch → defaults.
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        let obj = v.as_object()?;
        // store.ts:332: version is read but only shapes the placements lane (v1 had no split
        // areas); our slots are already the v2 six-slot shape, so any object parses onward.
        let _version = obj.get("v").and_then(|x| x.as_f64()).unwrap_or(1.0);
        let mut s = Self::default();

        // visible: sanitizeVisible (store.ts:298-306) — the six slots, string-or-null. An
        // absent/invalid `visible` falls back to DEFAULT_VISIBLE {left:"project"} (:299).
        if let Some(vis) = obj.get("visible").and_then(|x| x.as_object()) {
            for slot in toolwindows::SLOTS {
                if let Some(id) = vis.get(*slot).and_then(|x| x.as_str()) {
                    // One window per slot; an id the shell does not contribute is dropped
                    // (the reference's `reconcile` :313-327 keeps only registered windows).
                    if tool_window(id).is_some() {
                        s.visible.insert((*slot).to_string(), id.to_string());
                    }
                }
            }
        } else {
            s.visible.insert("left".to_string(), "project".to_string());
        }

        // sizes: sanitizeSizes (store.ts:237-246) — finite, 80..4000, rounded, per anchor.
        if let Some(sizes) = obj.get("sizes").and_then(|x| x.as_object()) {
            for anchor in [Anchor::Left, Anchor::Bottom, Anchor::Right] {
                if let Some(x) = sizes.get(anchor.key()).and_then(|x| x.as_f64())
                    && x.is_finite()
                    && x >= toolwindows::SIZE_MIN as f64
                    && x <= toolwindows::SIZE_MAX as f64
                {
                    s.sizes.insert(anchor.key(), (x as f32).round());
                }
            }
        }
        for anchor in [Anchor::Left, Anchor::Bottom, Anchor::Right] {
            s.sizes.entry(anchor.key()).or_insert_with(|| anchor.default_size());
        }

        // splits: sanitizeSplits (store.ts:251-260) — 0.1..0.9.
        if let Some(splits) = obj.get("splits").and_then(|x| x.as_object()) {
            for anchor in [Anchor::Left, Anchor::Bottom, Anchor::Right] {
                if let Some(x) = splits.get(anchor.key()).and_then(|x| x.as_f64())
                    && x >= toolwindows::MIN_SPLIT as f64
                    && x <= toolwindows::MAX_SPLIT as f64
                {
                    s.splits.insert(anchor.key(), toolwindows::sanitize_split(x as f32));
                }
            }
        }
        for anchor in [Anchor::Left, Anchor::Bottom, Anchor::Right] {
            s.splits.entry(anchor.key()).or_insert(toolwindows::DEFAULT_SPLIT);
        }

        // stripeButtons: sanitizeStripeButtons (store.ts:291-296) — boolean entries only,
        // seeded from the contribution defaults the way `hasStripeButton` resolves a missing
        // key (store.ts:433-435: `stripeButtons[id] ?? tw.stripe !== "onUse"`), so a blob
        // written before a window existed still shows that window's button.
        for tw in TOOL_WINDOWS {
            if tw.stripe {
                s.stripe_buttons.insert(tw.id.to_string(), true);
            }
        }
        if let Some(sb) = obj.get("stripeButtons").and_then(|x| x.as_object()) {
            for (id, x) in sb {
                if let Some(b) = x.as_bool() {
                    s.stripe_buttons.insert(id.clone(), b);
                }
            }
        }

        // stripes: our `openidea.stripes.v1` mapping (ToolWindows.tsx:159-172 readStripes) —
        // each side's width runs through the 44..96 clamp + NaN fallback of `sanitize`.
        if let Some(st) = obj.get("stripes").and_then(|x| x.as_object()) {
            if let Some(x) = st.get("left").and_then(|x| x.as_f64()) {
                s.stripes.left = StripeSizes::sanitize(x as f32);
            }
            if let Some(x) = st.get("right").and_then(|x| x.as_f64()) {
                s.stripes.right = StripeSizes::sanitize(x as f32);
            }
        }

        // maximized: the {anchor,id} shape to_json writes; anything else = not maximized.
        // The anchor is re-resolved through `Anchor::from_key` so the map key stays 'static.
        if let Some(m) = obj.get("maximized").and_then(|x| x.as_object())
            && let (Some(a), Some(id)) = (m.get("anchor").and_then(|x| x.as_str()), m.get("id").and_then(|x| x.as_str()))
            && let Some(anchor) = Anchor::from_key(a)
            && tool_window(id).is_some()
        {
            s.maximized = Some((anchor.key(), id.to_string()));
        }

        // collapse stash (hotfix-3a semantics, restored by hotfix-4): anchor -> [(slot,id)] +
        // the size the side had. Slot keys and ids must both be known or the entry drops.
        if let Some(col) = obj.get("collapsed").and_then(|x| x.as_object()) {
            for (name, v) in col {
                let Some(anchor) = Anchor::from_key(name) else { continue };
                let Some(list) = v.as_array() else { continue };
                let mut pairs: Vec<(String, String)> = Vec::new();
                for e in list {
                    match e.as_array() {
                        Some(pair) if pair.len() == 2 => {
                            let (Some(slot), Some(id)) = (pair[0].as_str(), pair[1].as_str()) else { continue };
                            if toolwindows::SLOTS.contains(&slot) && tool_window(id).is_some() {
                                pairs.push((slot.to_string(), id.to_string()));
                            }
                        }
                        _ => {}
                    }
                }
                if !pairs.is_empty() {
                    s.collapsed.insert(anchor.key(), pairs);
                }
            }
        }
        if let Some(cs) = obj.get("collapsedSizes").and_then(|x| x.as_object()) {
            for (name, x) in cs {
                let Some(anchor) = Anchor::from_key(name) else { continue };
                if let Some(px) = x.as_f64().filter(|v| v.is_finite())
                    // A stashed size below the side's splitter floor would restore a
                    // narrower-than-possible side; clamp up like toggle_gap_side does live.
                {
                    let px = (px as f32).round().max(anchor.min_size());
                    if s.collapsed.contains_key(anchor.key()) {
                        s.collapsed_sizes.insert(anchor.key(), px);
                    }
                }
            }
        }
        // A collapse stash without its remembered size still collapses/restores — at the
        // side's current width (the live lane reads `collapsed_sizes.remove` as optional).
        Some(s)
    }
}

/// The width band for the stripe in named-button mode (g02-45/54): clamp 44..96.
///
/// Hotfix-3a: this was a dead constant-only helper. `StripeSizes::set` is the live
/// path now (it carries the icons-only floor too, which this clamp cannot express).
pub fn stripe_width(raw: f32) -> f32 {
    raw.clamp(toolwindows::STRIPE_MIN, toolwindows::STRIPE_MAX)
}

/// Per-side named stripe button width (g02-45/54). The reference keeps this in
/// localStorage `openidea.stripes.v1` as `{left:{width,names},right:{width,names}}`
/// (ToolWindows.tsx:147-183); our mapping is ONE key in the shell's per-project layout
/// file (`layout.<flattened-root>.json`, same channel as `openidea.layout.v1:<root>`,
/// app.rs `tw_layout_path`): `stripes: {left: <px>, right: <px>}`. The `names` override
/// the reference stores per side is NOT mirrored - the reference itself resets it to
/// undefined whenever the setting changes (ToolWindows.tsx:186-191 `resetStripeNames`,
/// :1110-1114) or a menu toggle runs (:134), so the setting is the surviving truth, and
/// our drag lane has no read-back channel (write-only layout JSON, Hotfix-2 b2 NOTE).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct StripeSizes {
    pub left: f32,
    pub right: f32,
}

impl Default for StripeSizes {
    fn default() -> Self {
        Self { left: toolwindows::STRIPE_DEFAULT, right: toolwindows::STRIPE_DEFAULT }
    }
}

impl StripeSizes {
    /// `readStripes` clamp (ToolWindows.tsx:165): `min(MAX, min(MIN, v))` = 44..96.
    pub fn sanitize(v: f32) -> f32 {
        if !v.is_finite() {
            return toolwindows::STRIPE_DEFAULT;
        }
        v.clamp(toolwindows::STRIPE_MIN, toolwindows::STRIPE_MAX).round()
    }

    /// The side's named button width.
    pub fn width(&self, side: &str) -> f32 {
        if side == "right" { self.right } else { self.left }
    }

    /// Records a drag/keyboard width for one side and returns the stored (clamped) value.
    pub fn set(&mut self, side: &str, raw: f32) -> f32 {
        let v = Self::sanitize(raw);
        if side == "right" { self.right = v } else { self.left = v }
        v
    }

    /// `StripeHandle.resolve` (ToolWindows.tsx:214-217): the pointer track runs from the
    /// icons-only floor up to STRIPE_MAX; BELOW STRIPE_MIN the stripe is icons-only (the mode
    /// follows the dragged px, not the previous state - :216 `names: false`) and the stored
    /// named width is KEPT; AT/ABOVE STRIPE_MIN the names show and the width becomes the drag.
    /// Returns `(names_now, tracked_px, stored_named_width)`.
    pub fn resolve(named: f32, raw: f32, icons: f32) -> (bool, f32, f32) {
        let lo = icons.min(toolwindows::STRIPE_MIN);
        let px = raw.clamp(lo, toolwindows::STRIPE_MAX).round();
        if px < toolwindows::STRIPE_MIN {
            (false, px, Self::sanitize(named))
        } else {
            (true, px, Self::sanitize(px))
        }
    }
}

/// `src/editor/core/model/navHistory.ts`: the navigation stack — MAX_ENTRIES 100, the cursor
/// marks the current place, a new place truncates the forward list.
#[derive(Clone, Debug, Default)]
pub struct NavHistory {
    pub entries: Vec<String>,
    pub index: Option<usize>,
}

/// navHistory.ts:5 `MAX_ENTRIES`.
pub const NAV_MAX_ENTRIES: usize = 100;

impl NavHistory {
    /// Records a place; `false` when it equals the current one (navHistory.ts:40-46 merge rule —
    /// the 4-line merge needs the editor and lands in W4).
    pub fn push(&mut self, place: &str) -> bool {
        if self.index.is_some_and(|i| self.entries[i] == place) {
            return false;
        }
        match self.index {
            Some(i) => self.entries.truncate(i + 1),
            None => self.entries.clear(),
        }
        self.entries.push(place.to_string());
        if self.entries.len() > NAV_MAX_ENTRIES {
            let cut = self.entries.len() - NAV_MAX_ENTRIES;
            self.entries.drain(..cut);
        }
        self.index = Some(self.entries.len() - 1);
        true
    }

    /// Back / Forward availability (g02-77: the buttons are always visible, disabled at the ends).
    pub fn can_back(&self) -> bool {
        self.index.is_some_and(|i| i > 0)
    }

    pub fn can_forward(&self) -> bool {
        self.index.is_some_and(|i| i + 1 < self.entries.len())
    }

    pub fn back(&mut self) -> Option<&str> {
        if !self.can_back() {
            return None;
        }
        let i = self.index? - 1;
        self.index = Some(i);
        Some(&self.entries[i])
    }

    pub fn forward(&mut self) -> Option<&str> {
        if !self.can_forward() {
            return None;
        }
        let i = self.index? + 1;
        self.index = Some(i);
        Some(&self.entries[i])
    }
}

/// Tool-window geometry constants (g02-38/39/40/41/45: store.ts:31/33-38 and
/// toolwindows/ToolWindows.tsx:839-845, 147-172).
pub mod toolwindows {
    /// Default side sizes (px): left 240, right 300, bottom 280.
    pub const DEFAULT_LEFT: f32 = 240.0;
    pub const DEFAULT_RIGHT: f32 = 300.0;
    pub const DEFAULT_BOTTOM: f32 = 280.0;
    /// Stored sizes are clamped to 80..4000 and rounded (store.ts:237-246).
    pub const SIZE_MIN: f32 = 80.0;
    pub const SIZE_MAX: f32 = 4000.0;
    /// Splitter minimums per anchor (ToolWindows.tsx:839-845).
    pub const MIN_LEFT: f32 = 140.0;
    pub const MIN_RIGHT: f32 = 160.0;
    pub const MIN_BOTTOM: f32 = 90.0;
    /// The editor island keeps 200×60.
    pub const EDITOR_MIN_W: f32 = 200.0;
    pub const EDITOR_MIN_H: f32 = 60.0;
    /// Split ratio (store.ts:33-38).
    pub const DEFAULT_SPLIT: f32 = 0.5;
    pub const MIN_SPLIT: f32 = 0.1;
    pub const MAX_SPLIT: f32 = 0.9;
    /// Maximized side widths as a share of the grid track (979-987).
    pub const MAXIMIZED_LEFT: f32 = 0.82;
    pub const MAXIMIZED_RIGHT: f32 = 0.82;
    pub const MAXIMIZED_BOTTOM: f32 = 0.88;
    /// Keyboard resize step (store.ts:511-540 RESIZE_STEP) and splitter KEY_STEP.
    pub const RESIZE_STEP: f32 = 24.0;
    pub const KEY_STEP: f32 = 10.0;
    /// The six dock areas in persisted order (store.ts:21-28 `SLOTS`).
    pub const SLOTS: &[&str] = &["left", "left-split", "bottom", "bottom-split", "right", "right-split"];
    /// Stripe geometry (g02-45).
    pub const STRIPE_ICON_BUTTON: f32 = 30.0;
    pub const STRIPE_ICON_BUTTON_COMPACT: f32 = 24.0;
    pub const STRIPE_MIN: f32 = 44.0;
    pub const STRIPE_DEFAULT: f32 = 56.0;
    pub const STRIPE_MAX: f32 = 96.0;
    pub const STRIPE_OUTER_PADDING: f32 = 4.0;
    /// Hotfix-3a named mode: `.stripeNamed` min-height 44 (ToolWindows.module.css:257) and the
    /// 4px button gap of `.stripeWithNames` (:186, replacing the icons-only `--stripe-gap`).
    pub const STRIPE_NAMED_MIN_H: f32 = 44.0;
    pub const STRIPE_NAMED_GAP: f32 = 4.0;
    pub const ISLAND_GAP: f32 = 6.0;
    pub const ISLAND_RADIUS: f32 = 10.0;

    /// store.ts:237-246 `sanitizeSize`.
    pub fn sanitize_size(v: f32) -> f32 {
        v.clamp(SIZE_MIN, SIZE_MAX).round()
    }

    /// store.ts:248-249 split ratio clamp + round to 3 decimals.
    pub fn sanitize_split(v: f32) -> f32 {
        (v.clamp(MIN_SPLIT, MAX_SPLIT) * 1000.0).round() / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_prefers_substring_then_hump_then_subsequence() {
        assert_eq!(fuzzy_match("acme-api", "cme"), Some(vec![1, 2, 3]));
        // word starts: 'a' of acme and 'p' of py
        assert_eq!(fuzzy_match("acme-py", "ap"), Some(vec![0, 5]));
        // loose subsequence still matches
        assert!(fuzzy_match("acme", "ae").is_some());
        assert_eq!(fuzzy_match("acme", "zz"), None);
        // camel hump
        assert_eq!(fuzzy_match("MyProject", "mp"), Some(vec![0, 2]));
    }

    #[test]
    fn compact_match_rejects_scattered() {
        assert!(is_compact_match(&[0, 3]));
        assert!(!is_compact_match(&[0, 100]));
        assert!(is_compact_match(&[7]));
    }

    #[test]
    fn tildify_shortens_home() {
        assert_eq!(tildify("C:/Users/dev/dev/acme", Some("C:/Users/dev")), "~/dev/acme");
        assert_eq!(tildify("C:/Users/dev", Some("C:/Users/dev/")), "~");
        assert_eq!(tildify("D:/other", Some("C:/Users/dev")), "D:/other");
        assert_eq!(tildify("/a/b", None), "/a/b");
    }

    #[test]
    fn filter_orders_name_matches_before_path_matches() {
        let projects = vec![
            ("/home/dev/alpha".to_string(), "alpha".to_string(), 3.0, None),
            ("/home/dev/tools/alpha-cli".to_string(), "alpha-cli".to_string(), 2.0, None),
            ("/home/dev/misc".to_string(), "misc".to_string(), 1.0, None),
        ];
        let m = filter_recent(&projects, "alpha", None);
        assert_eq!(m.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["alpha", "alpha-cli"]);
        assert!(m[0].name_match.is_some());
        // empty query: everything, recency order kept, no marks
        let all = filter_recent(&projects, "   ", None);
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|x| x.name_match.is_none() && x.path_match.is_none()));
    }

    #[test]
    fn rows_groups_first_then_ungrouped_collapsed_hides_members() {
        let projects = vec![
            ("/p/a".to_string(), "a".to_string(), 3.0, None),
            ("/p/b".to_string(), "b".to_string(), 2.0, None),
            ("/p/c".to_string(), "c".to_string(), 1.0, None),
        ];
        let groups = vec![("Work".to_string(), vec!["/p/b".to_string()], false)];
        let rows = recent_rows(&projects, &groups, "", None);
        match &rows[0] {
            RecentRow::Group { name, count, expanded } => {
                assert_eq!(name, "Work");
                assert_eq!(*count, 1);
                assert!(!expanded);
            }
            _ => panic!("group row first"),
        }
        // collapsed group: only a, c below, in order.
        assert_eq!(rows.len(), 3);
        let open = vec![("Work".to_string(), vec!["/p/b".to_string()], true)];
        let rows = recent_rows(&projects, &open, "", None);
        assert_eq!(rows.len(), 4);
        assert!(matches!(&rows[1], RecentRow::Project { m, in_group: true } if m.name == "b"));
        // a query flattens the groups.
        let rows = recent_rows(&projects, &open, "b", None);
        assert_eq!(rows.len(), 1);
        assert!(matches!(&rows[0], RecentRow::Project { m, in_group: false } if m.name == "b"));
    }

    #[test]
    fn project_color_is_deterministic_and_in_range() {
        for name in ["gitrune", "OpenIDEA", "py-demo", "a", "", "ünïcödé"] {
            let i = project_color_index(name);
            assert!((1..=9).contains(&i), "{name} -> {i}");
        }
        assert_eq!(project_color_index("gitrune"), project_color_index("gitrune"));
    }

    #[test]
    fn initials_follow_avatar_utils() {
        assert_eq!(project_initials("py-demo"), "PD");
        assert_eq!(project_initials("MyProject"), "MP");
        assert_eq!(project_initials("idea"), "I");
        assert_eq!(project_initials(""), "?");
    }

    #[test]
    fn relative_time_buckets() {
        // Hotfix 11: seam-injected. The "Nh/Nd ago" arms are elapsed-duration math (tz-
        // invariant, left alone); the ≥30-day absolute date now buckets on LOCAL days, so
        // the UTC-frame fixtures pin offset 0 verbatim (lessons §4-16).
        let now = 1_700_000_000_000.0;
        assert_eq!(relative_time_at(now - 30_000.0, now, 0).as_deref(), Some("just now"));
        assert_eq!(relative_time_at(now - 3_600_000.0 * 2.0, now, 0).as_deref(), Some("2h ago"));
        assert_eq!(relative_time_at(now - 86_400_000.0 * 5.0, now, 0).as_deref(), Some("5d ago"));
        assert_eq!(relative_time_at(0.0, now, 0), None);
        assert_eq!(relative_time(now, now).as_deref(), relative_time_at(now, now, crate::log::local_offset_secs()).as_deref());
    }

    /// hf11: the absolute-date tail follows the injected zone (RecentList.tsx:176
    /// `toLocaleDateString()` is LOCAL). 2023-06-15T20:00:00Z = 1686859200000: UTC day 15,
    /// +08:00 local day 16; and the duration arms move NOT at all between frames.
    #[test]
    fn h11_relative_time_local_day_tail() {
        let now = 1_767_225_600_000.0; // 2026-01-01T00:00:00Z
        let ms = 1_686_859_200_000.0; // 2023-06-15T20:00:00Z (older than 30 days)
        assert_eq!(relative_time_at(ms, now, 0).as_deref(), Some("2023/06/15"), "UTC frame");
        assert_eq!(relative_time_at(ms, now, 28_800).as_deref(), Some("2023/06/16"), "local +08:00");
        assert_eq!(relative_time_at(ms, now, -5 * 3600).as_deref(), Some("2023/06/15"), "west of UTC");
        // Duration arms are offset-invariant (the fix must not touch them).
        for off in [0i64, 28_800, -18_000] {
            assert_eq!(relative_time_at(now - 5.0 * 86_400_000.0, now, off).as_deref(), Some("5d ago"));
            assert_eq!(relative_time_at(now - 2.0 * 3_600_000.0, now, off).as_deref(), Some("2h ago"));
        }
    }

    #[test]
    fn list_navigate_clamps_at_ends() {
        assert_eq!(list_navigate("ArrowUp", 0, 5, 8), Some(0));
        assert_eq!(list_navigate("ArrowDown", 4, 5, 8), Some(4));
        assert_eq!(list_navigate("PageDown", 1, 20, 8), Some(9));
        assert_eq!(list_navigate("End", 1, 20, 8), Some(19));
        assert_eq!(list_navigate("x", 1, 20, 8), None);
    }

    #[test]
    fn clone_dir_name_rules() {
        assert_eq!(clone_dir_name("https://github.com/user/repository.git"), "repository");
        assert_eq!(clone_dir_name("git@github.com:openidea/app"), "app");
        assert_eq!(clone_dir_name("https://h/o/repo?x=1"), "repo");
        assert_eq!(clone_dir_name("https://h/o/weird~name/"), "weird-name");
        assert_eq!(clone_dir_name("  "), "");
    }

    #[test]
    fn validate_clone_messages() {
        assert_eq!(validate_clone("", "/tmp/x"), Some("Enter a repository URL"));
        assert_eq!(validate_clone("a b", "/tmp/x"), Some("The URL must not contain spaces"));
        assert_eq!(validate_clone("-x", "/tmp/x"), Some("Invalid repository URL"));
        assert_eq!(validate_clone("https://a/b", "  "), Some("Choose a directory"));
        assert_eq!(validate_clone("https://a/b", "relative/path"), Some("The directory must be an absolute path"));
        assert_eq!(validate_clone("https://a/b", "/tmp/b"), None);
        assert_eq!(validate_clone("https://a/b", "C:/tmp/b"), None);
    }

    #[test]
    fn parse_depth_rules() {
        assert_eq!(parse_clone_depth("1"), Some(1));
        assert_eq!(parse_clone_depth("0"), None);
        assert_eq!(parse_clone_depth("x"), None);
        assert_eq!(parse_clone_depth(""), None);
    }

    #[test]
    fn group_name_validation() {
        let existing = vec!["Work".to_string()];
        assert!(group_name_error("", &existing, None).is_some());
        assert!(group_name_error(" Work ", &existing, None).is_some());
        assert!(group_name_error("Work", &existing, Some("Work")).is_none());
        assert!(group_name_error("Oss", &existing, None).is_none());
    }

    #[test]
    fn window_title_format_matches_title_ts() {
        // app/title.ts:12-22 — en dash U+2013 with spaces, file part only with an active file.
        assert_eq!(window_title(Some("gitrune"), Some("C:/x/app.rs"), false, None), "gitrune \u{2013} app.rs");
        assert_eq!(window_title(Some("gitrune"), None, false, None), "gitrune");
        assert_eq!(window_title(Some("gitrune"), Some("C:/x/app.rs"), true, None), "gitrune \u{2013} C:/x/app.rs");
        // remote host variant (hook kept for a later slice).
        assert_eq!(
            window_title(Some("gitrune"), Some("app.rs"), false, Some("dev@host")),
            "gitrune [dev@host] \u{2013} app.rs"
        );
        // no project -> file basename, else the app title (en.json app.title.default).
        assert_eq!(window_title(None, Some("C:/x/y/app.rs"), false, None), "app.rs");
        assert_eq!(window_title(None, None, false, None), "GitRune");
        assert_eq!(window_title(Some(""), Some("a.txt"), false, None), "a.txt");
    }

    #[test]
    fn toolbar_default_order_per_main_toolbar_ts() {
        // g02-13: project first, then the vcs.branch slot, then contributed left items; the
        // right side ends with the Search Everywhere action entry.
        let items: Vec<&'static TitleWidget> = vec![&TITLE_WIDGETS[0]];
        let d = default_toolbar(&items);
        assert_eq!(d.left, vec!["project".to_string(), "vcs.branch".to_string()]);
        assert_eq!(d.right, vec![SEARCH_ENTRY.to_string()]);
        // With no repository the vcs.branch widget is not contributed: the fallback slot stays.
        let d2 = default_toolbar(&[]);
        assert_eq!(d2.left, vec!["project".to_string(), "vcs.branch".to_string()]);
    }

    #[test]
    fn toolbar_resolve_appends_new_widgets_and_keeps_saved_order() {
        // mainToolbar.ts:53-69: saved order wins; unlisted, unhidden widgets append at their
        // default side's end.
        let items: Vec<&'static TitleWidget> = vec![&TITLE_WIDGETS[0]];
        let saved = ToolbarLayout { left: vec!["project".into()], right: vec![SEARCH_ENTRY.into()], hidden: vec![] };
        let (left, right) = resolve_toolbar(Some(&saved), &items);
        assert_eq!(left, vec!["project".to_string(), "vcs.branch".to_string()]);
        assert_eq!(right, vec![SEARCH_ENTRY.to_string()]);
        // A hidden widget is "known" and therefore NOT re-appended.
        let hidden = ToolbarLayout { left: vec!["project".into()], right: vec![], hidden: vec![VCS_WIDGET.into()] };
        let (left, _) = resolve_toolbar(Some(&hidden), &items);
        assert_eq!(left, vec!["project".to_string()]);
        assert_eq!(resolve_toolbar(None, &items).0, default_toolbar(&items).left);
    }

    #[test]
    fn toolbar_toggle_and_json_roundtrip() {
        let items: Vec<&'static TitleWidget> = vec![&TITLE_WIDGETS[0]];
        let d = default_toolbar(&items);
        // Hiding the VCS widget puts it in `hidden`; re-showing takes it out and appends.
        let off = toggle_widget(&d, VCS_WIDGET, "left");
        assert!(!off.left.iter().any(|x| x == VCS_WIDGET));
        assert_eq!(off.hidden, vec![VCS_WIDGET.to_string()]);
        let on = toggle_widget(&off, VCS_WIDGET, "left");
        assert_eq!(on.left.last().map(String::as_str), Some(VCS_WIDGET));
        assert!(on.hidden.is_empty());
        // Action entries are dropped rather than hidden (mainToolbar.ts:95).
        let off = toggle_widget(&d, SEARCH_ENTRY, "right");
        assert!(off.right.is_empty());
        assert!(off.hidden.is_empty());
        // Persistence shape: the object the backend parses from the reference's stringified JSON;
        // the raw string form still reads (settings written by the Tauri app).
        let json = d.to_json();
        assert!(json.get("left").is_some());
        let back = ToolbarLayout::from_json(&json).unwrap();
        assert_eq!(back, d);
        let as_string = serde_json::Value::String(json.to_string());
        assert_eq!(ToolbarLayout::from_json(&as_string).unwrap(), d);
    }

    #[test]
    fn widget_titles_follow_main_toolbar_ts() {
        assert_eq!(widget_title(PROJECT_WIDGET, false), "Project Widget");
        assert_eq!(widget_title(VCS_WIDGET, false), "VCS Widget");
        assert_eq!(widget_title(VCS_WIDGET, true), "VCS Widget"); // contributed: its title
        assert_eq!(widget_title(SEARCH_ENTRY, false), "Search Everywhere");
    }

    #[test]
    fn keymap_hints_match_intellij_windows() {
        // The chords the branch popup + gear menu + menu bar display (g03-13, g02-70).
        assert_eq!(keymap_shortcut("vcs.update"), Some("Ctrl+T"));
        assert_eq!(keymap_shortcut("vcs.commit"), Some("Ctrl+K"));
        assert_eq!(keymap_shortcut("vcs.push"), Some("Ctrl+Shift+K"));
        assert_eq!(keymap_shortcut("vcs.newBranch"), Some("Ctrl+Alt+N"));
        assert_eq!(keymap_shortcut("file.settings"), Some("Ctrl+Alt+S"));
        assert_eq!(keymap_shortcut("runAnything.show"), Some("Ctrl Ctrl"));
        assert_eq!(keymap_shortcut("navigate.back"), Some("Ctrl+Alt+Left"));
        assert_eq!(keymap_shortcut("toolwindow.project"), Some("Alt+1"));
        assert_eq!(keymap_shortcut("toolwindow.git"), Some("Alt+9"));
        assert_eq!(keymap_shortcut("toolwindow.commit"), Some("Alt+0"));
        assert_eq!(keymap_shortcut("toolwindow.hideAll"), Some("Ctrl+Shift+F12"));
        assert_eq!(keymap_shortcut("window.next"), Some("Ctrl+Alt+]"));
        // Unbound in the preset -> no hint (vcs.checkoutRevision, editor.toggleZen, ...).
        assert_eq!(keymap_shortcut("vcs.checkoutRevision"), None);
        assert_eq!(keymap_shortcut("editor.toggleZen"), None);
        assert_eq!(keymap_shortcut("file.openProject"), None);
        assert_eq!(keymap_shortcut("view.toggleTheme"), None);
    }

    #[test]
    fn head_label_rule() {
        assert_eq!(head_label(Some("main"), Some("abc123456789")), "main");
        assert_eq!(head_label(None, Some("abc123456789")), "abc12345");
        assert_eq!(head_label(None, None), "No commits");
    }

    #[test]
    fn branch_rows_group_local_then_remote_current_first() {
        let rows = branch_rows(&[
            ("feature".into(), false, false),
            ("main".into(), false, true),
            ("origin/main".into(), true, false),
        ]);
        let kinds: Vec<(&str, BranchRowKind)> = rows.iter().map(|r| (r.label.as_str(), r.kind)).collect();
        assert_eq!(
            kinds,
            vec![
                ("Local", BranchRowKind::Section),
                ("main", BranchRowKind::Branch),
                ("feature", BranchRowKind::Branch),
                ("Remote", BranchRowKind::Section),
                ("origin/main", BranchRowKind::Branch),
            ]
        );
        assert!(rows[1].current);
        // Only locals: no Remote section at all.
        let rows = branch_rows(&[("main".into(), false, true)]);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.label != "Remote"));
    }

    #[test]
    fn nav_history_truncates_forward_and_caps_at_100() {
        let mut h = NavHistory::default();
        // Fresh: nothing to go back or forward to.
        assert!(!h.can_back() && !h.can_forward());
        assert!(h.push("a.txt"));
        assert!(!h.push("a.txt"), "the same place repeats nothing");
        h.push("b.txt");
        h.push("c.txt");
        assert!(h.can_back() && !h.can_forward());
        assert_eq!(h.back(), Some("b.txt"));
        assert!(h.can_forward());
        // A new place after going back drops the forward entries.
        h.push("d.txt");
        assert!(!h.can_forward());
        assert_eq!(h.entries, vec!["a.txt", "b.txt", "d.txt"]);
        assert_eq!(h.back(), Some("b.txt"));
        assert_eq!(h.back(), Some("a.txt"));
        assert!(!h.can_back());
        // MAX_ENTRIES 100 keeps the newest places.
        for i in 0..150 {
            h.push(&format!("f{i}.txt"));
        }
        assert_eq!(h.entries.len(), NAV_MAX_ENTRIES);
        assert_eq!(h.entries.last().unwrap(), "f149.txt");
        assert_eq!(h.entries.first().unwrap(), "f50.txt");
    }

    #[test]
    fn hide_all_stashes_and_restores_windows() {
        // store.ts:464-475: first press hides everything into the stash, second restores it;
        // showing any window clears the stash (66).
        let mut s = ToolWindowStore::new_default();
        s.show("git");
        let before = s.visible.clone();
        s.hide_all();
        assert!(s.visible.is_empty(), "everything hidden");
        s.hide_all();
        assert_eq!(s.visible, before, "stash restored");
        // showToolWindow clears the stash: hideAll afterwards saves only the NEW state.
        s.show("commit"); // left slot now holds commit (replacing project); git stays bottom
        s.hide_all();
        assert!(s.visible.is_empty());
        s.hide_all();
        // The restored layout is {left: commit, bottom: git} — the project window was replaced
        // (one window per slot, g02-64) and the pre-clear stash is gone (store.ts:413).
        assert_eq!(s.visible.len(), 2);
        assert!(s.is_visible("commit"));
        assert!(s.is_visible("git"));
        assert!(!s.is_visible("project"));
    }

    // --- Hotfix-4: the layout read-back lane (ToolWindowStore::from_json) -------------------

    #[test]
    fn hf4_layout_json_roundtrip_is_exact() {
        // to_json -> from_json restores every persisted field of a mutated store: sizes,
        // splits, visible, stripeButtons, stripes, maximized and the collapse stash.
        let mut s = ToolWindowStore::new_default();
        s.show("git");
        s.show("notifications");
        s.hide("project");
        s.sizes.insert("left", 360.0);
        s.sizes.insert("right", 412.0);
        s.set_split(Anchor::Bottom, 0.37);
        s.stripes.set("left", 70.0);
        s.stripes.set("right", 48.0);
        s.stripe_buttons.insert("pullRequests".into(), false);
        // A collapsed side (hotfix-3a lane): stash + size, with the left windows folded away.
        s.toggle_anchor_side(Anchor::Bottom, 320.0);
        let json = s.to_json();
        let back = ToolWindowStore::from_json(&json).expect("own blob reads back");
        assert_eq!(back.visible, s.visible, "slot set exact");
        assert_eq!(back.sizes, s.sizes, "sizes exact");
        assert_eq!(back.splits, s.splits, "splits exact");
        assert_eq!(back.stripe_buttons, s.stripe_buttons, "stripe buttons exact");
        assert_eq!(back.stripes, s.stripes, "stripe widths exact");
        assert_eq!(back.collapsed, s.collapsed, "collapse stash exact");
        assert_eq!(back.collapsed_sizes, s.collapsed_sizes, "collapsed size exact");
        assert_eq!(back.maximized, s.maximized, "maximized exact (here: cleared by collapse)");
        // A maximized state round-trips too.
        let mut m = ToolWindowStore::new_default();
        m.toggle_maximized(Anchor::Left);
        assert_eq!(m.maximized, Some(("left", "project".to_string())), "default left holds project");
        let mb = ToolWindowStore::from_json(&m.to_json()).unwrap();
        assert_eq!(mb.maximized, m.maximized, "maximize persists");
    }

    #[test]
    fn hf4_layout_json_read_sanitizes_like_the_reference() {
        // store.ts:237-246 sizes 80..4000 rounded; :251-260 splits 0.1..0.9; :291-296 only
        // booleans; ToolWindows.tsx:165 stripe clamp 44..96 — and unknown window ids drop.
        let junk = serde_json::json!({
            "v": 2,
            "visible": { "left": "ghost", "bottom": "git", "right-split": 7 },
            "sizes": { "left": 12.0, "right": 99999.0, "bottom": 280.4 },
            "splits": { "left": 0.01, "bottom": 2.0 },
            "stripeButtons": { "project": "yes", "git": false, "commit": true },
            "stripes": { "left": 10.0, "right": 500.0 },
            "maximized": { "anchor": "sideways", "id": "project" },
            "collapsed": { "left": [["left", "ghost"]], "top": [["left", "project"]] },
            "collapsedSizes": { "left": 5.0, "top": 100.0 }
        });
        let s = ToolWindowStore::from_json(&junk).expect("a JSON object always yields a store");
        assert!(s.visible.values().all(|id| tool_window(id).is_some()), "unknown ids dropped: {:?}", s.visible);
        assert_eq!(s.visible.get("bottom").map(String::as_str), Some("git"), "valid slot survives");
        assert!(!s.visible.contains_key("left"), "the ghost window is gone");
        // Reference parity: sanitizeSizes keeps the DEFAULT when a stored number is out of the
        // 80..4000 band or non-finite (store.ts:240-243 only assigns inside the guard) — it
        // does NOT clamp.
        assert_eq!(s.sizes["left"], toolwindows::DEFAULT_LEFT, "12.0 is out of band -> default 240");
        assert_eq!(s.sizes["right"], toolwindows::DEFAULT_RIGHT, "99999 out of band -> default 300");
        assert_eq!(s.sizes["bottom"], 280.0, "280.4 is in band, rounded");
        // sanitizeSplits (store.ts:251-260) likewise keeps the default outside 0.1..0.9.
        assert_eq!(s.splits["left"], toolwindows::DEFAULT_SPLIT, "0.01 out of band -> 0.5");
        assert_eq!(s.splits["bottom"], toolwindows::DEFAULT_SPLIT, "2.0 out of band -> 0.5");
        assert_eq!(s.splits["right"], toolwindows::DEFAULT_SPLIT, "absent -> 0.5");
        assert_eq!(s.stripe_buttons.get("git"), Some(&false), "booleans survive");
        assert_eq!(s.stripe_buttons.get("project"), Some(&true), "non-bool falls to the contribution default");
        assert_eq!(s.stripes.left, 44.0, "stripe floor (readStripes :165)");
        assert_eq!(s.stripes.right, 96.0, "stripe cap");
        assert_eq!(s.maximized, None, "unknown anchor = not maximized");
        assert!(s.collapsed.is_empty() && s.collapsed_sizes.is_empty(), "invalid collapse entries drop");
    }

    #[test]
    fn hf4_layout_json_rejects_non_objects() {
        // store.ts:205-213 readStorage: a parse failure or non-object yields null → the caller
        // uses defaults. None (not a panic / not a half-store) for garbage roots.
        for bad in [
            serde_json::json!(null),
            serde_json::json!("not json at all"),
            serde_json::json!(42),
            serde_json::json!([1, 2, 3]),
        ] {
            assert_eq!(ToolWindowStore::from_json(&bad), None, "root {bad} is not a layout");
        }
        // An EMPTY object is a layout with no fields: everything defaults.
        let s = ToolWindowStore::from_json(&serde_json::json!({})).unwrap();
        assert_eq!(s.visible.get("left").map(String::as_str), Some("project"), "DEFAULT_VISIBLE");
        assert_eq!(s.sizes["left"], toolwindows::DEFAULT_LEFT);
        assert_eq!(s.stripes, StripeSizes::default(), "stripe default 56 (g02-45)");
    }

    #[test]
    fn tool_window_geometry_constants_match_the_reference() {
        assert_eq!(
            (toolwindows::DEFAULT_LEFT, toolwindows::DEFAULT_RIGHT, toolwindows::DEFAULT_BOTTOM),
            (240.0, 300.0, 280.0)
        );
        assert_eq!((toolwindows::MIN_LEFT, toolwindows::MIN_RIGHT, toolwindows::MIN_BOTTOM), (140.0, 160.0, 90.0));
        assert_eq!((toolwindows::EDITOR_MIN_W, toolwindows::EDITOR_MIN_H), (200.0, 60.0));
        assert_eq!(toolwindows::RESIZE_STEP, 24.0);
        assert_eq!(toolwindows::KEY_STEP, 10.0);
        assert_eq!((toolwindows::STRIPE_MIN, toolwindows::STRIPE_DEFAULT, toolwindows::STRIPE_MAX), (44.0, 56.0, 96.0));
        // sanitize: 80..4000 rounded; split 0.1..0.9 rounded to 3 decimals.
        assert_eq!(toolwindows::sanitize_size(12.4), 80.0);
        assert_eq!(toolwindows::sanitize_size(99999.0), 4000.0);
        assert_eq!(toolwindows::sanitize_size(240.6), 241.0);
        assert_eq!(toolwindows::sanitize_split(0.05), 0.1);
        assert_eq!(toolwindows::sanitize_split(0.98765), 0.9);
        assert_eq!(toolwindows::sanitize_split(0.333333), 0.333);
    }
}
