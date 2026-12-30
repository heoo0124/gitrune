//! W13 (G20): the Settings dialog — an in-app modal card over the SAME layered settings stores
//! the earlier slices persist (engine `settings_set`/`settings_get_global` = the global layer of
//! `ide-workspace::SettingsStore`; project scope writes `<repo>/.gitrune/settings.toml` through
//! `settings_set_project`). The reference opens a native child window
//! (`src-tauri/src/windows.rs:31-32`, 980×720 min 640×420; SettingsDialog.tsx:211 width 980,
//! sidebar 240 — module.css:13); rune has no portable child window ⇒ deviation **D-58**: the
//! dialog renders as an in-app card at the reference's dimensions.
//!
//! Model port: `src/features/settings/model/pages.ts` (tree + search), `model/staging.ts`
//! (per-(scope,key) staged edits, apply order = global before project, stop-at-first-error),
//! `dialog/SettingsDialog.tsx` (OK/Cancel/Apply + Reset + Back/Forward + scope switch + search
//! auto-navigation). Pages whose subsystems exist bind REAL controls to those stores; pages
//! without backing render the NOTE arm (each three-questioned in coverage.md).
//!
//! Deviations: **D-58** in-app card instead of a native window; **D-59** the kit has no
//! `<select>` — option groups render as inline radio rows with the reference's verbatim labels
//! (W6 D-1 family); **D-60** search indexes English texts only (identity — the reference's own
//! en behaviour; locale runtime = W15); **D-62** `appearance.syncWithOs` persists but the shell
//! has no OS matchMedia channel; **D-63** HTTP Proxy "Check connection…" has no engine command
//! (the reference's proxy check is absent from `src/bindings.ts` too) — the row is a NOTE arm;
//! **D-64** the GitHub page's option lives in `github.json` (the reference: localStorage
//! openidea.github.reviewDiff.v1), applied at once exactly like the reference (staging.ts:219).

use std::collections::{BTreeMap, HashMap};

use serde_json::Value as Json;

use rune::{El, PillStyle, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextInput};

use crate::app::App;
use crate::{icons, notify, theme};

/// The dialog store, exported under the name app.rs binds (`settings::Dialog`).
pub type Dialog = SettingsDialog;

/// clamp + integer round; non-finite falls back (the reference's NumberInput discipline).
pub fn clamp_number(v: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if !v.is_finite() {
        return fallback;
    }
    v.clamp(min, max).round()
}

// ---------------------------------------------------------------------------
// Page model (pages.ts port)

/// One settings page (SettingsPageContribution, contributions.ts:888-901).
#[derive(Clone, Debug)]
pub struct Page {
    pub id: &'static str,
    pub title: &'static str,
    pub group: Option<&'static str>,
    pub order: i32,
    pub keywords: &'static [&'static str],
    /// Offers the Global / This project switch (SettingsDialog.tsx:134 `projectScope`).
    pub project_scope: bool,
    /// Search haystack beyond title/keywords: option labels + section titles (specLabels).
    pub labels: &'static [&'static str],
    /// True when this build ships real controls (false = the NOTE arm body).
    pub wired: bool,
}

pub const APPEARANCE_GROUP: &str = "Appearance & Behavior";
pub const EDITOR_GROUP: &str = "Editor";
pub const SECURITY_GROUP: &str = "Security";

macro_rules! page {
    ($id:literal, $title:literal, $group:expr, $order:literal, $kw:expr, $labels:expr, $wired:expr) => {
        Page {
            id: $id,
            title: $title,
            group: $group,
            order: $order,
            keywords: $kw,
            project_scope: false,
            labels: $labels,
            wired: $wired,
        }
    };
}

/// projectScope pages (vcs.commit/confirmation/mappings/issueNavigation/log/shelf/git per g20).
macro_rules! pagep {
    ($id:literal, $title:literal, $order:literal, $kw:expr, $labels:expr) => {
        Page {
            id: $id,
            title: $title,
            group: None,
            order: $order,
            keywords: $kw,
            project_scope: true,
            labels: $labels,
            wired: true,
        }
    };
}

/// The contributed tree (the g20 [page] rows, reference orders).
pub fn pages() -> Vec<Page> {
    let mut v = vec![
        page!(
            "appearance",
            "Appearance",
            Some(APPEARANCE_GROUP),
            0,
            &["theme", "colour", "color", "dark", "light", "zoom", "font", "compact"],
            &[
                "Theme",
                "Sync with OS",
                "Editor color scheme",
                "File icon theme",
                "Accent colour",
                "Different tool window background",
                "Accessibility",
                "Zoom",
                "Use custom font",
                "UI font",
                "Fallback font",
                "Size",
                "Use contrast scrollbars",
                "Adjust colors for red-green vision deficiency",
                "UI Options",
                "Main menu",
                "Compact mode",
                "Always show full path in window header",
                "Use project colors in main toolbar",
                "Drag-and-drop with Alt pressed only",
                "Use smaller indents in trees",
                "Display icons in menu items",
                "Antialiasing",
                "IDE",
                "Editor",
                "Tool Windows",
                "Show tool window bars",
                "Show tool window names",
                "Show tool window badges",
                "Widescreen tool window layout",
            ],
            true
        ),
        page!(
            "general",
            "System Settings",
            Some(APPEARANCE_GROUP),
            1,
            &["general", "startup", "exit", "quit", "autosave", "save", "local history"],
            &[
                "Project",
                "Reopen projects on startup",
                "Open project in",
                "Default directory",
                "Autosave",
                "Save files if the IDE is idle for",
                "seconds",
                "Save files when switching to a different application or a built-in terminal",
                "Synchronize external changes when switching to the IDE window",
                "Local History",
                "Keep local history for",
                "working days",
                "Maximum local history size per project",
                "Updates",
                "Update source",
                "Automatic",
                "GitHub",
                "CNB (China mirror)",
                "Exit",
                "Confirm before exiting the IDE",
            ],
            true
        ),
        page!(
            "general.language",
            "Language and Region",
            None,
            0,
            &["locale", "translation"],
            &["Language", "English"],
            true
        ),
        page!(
            "general.dateFormats",
            "Date Formats",
            None,
            1,
            &["date", "time", "pretty", "24-hour"],
            &[
                "Override system date and time format",
                "Date format",
                "Use 24-hour time format",
                "Use pretty formatting",
                "Preview"
            ],
            true
        ),
        page!(
            "general.httpProxy",
            "HTTP Proxy",
            None,
            2,
            &["proxy", "network", "socks", "http_proxy", "no_proxy", "connection"],
            &[
                "Proxy",
                "No proxy",
                "Auto-detect proxy settings",
                "Manual proxy configuration",
                "Proxy type",
                "HTTP",
                "SOCKS",
                "Host name",
                "Port number",
                "No proxy for",
                "Proxy authentication",
                "Login",
                "Password",
                "Check connection…"
            ],
            true
        ),
        page!(
            "notifications",
            "Notifications",
            Some(APPEARANCE_GROUP),
            2,
            &["balloon", "popup", "sound", "alerts"],
            &[
                "Display balloon notifications",
                "Play sound",
                "Groups",
                "Notification groups",
                "Group",
                "Popup type",
                "Show in tool window",
                "Balloon",
                "Sticky balloon",
                "No popup"
            ],
            true
        ),
        page!(
            "keymap",
            "Keymap",
            None,
            10,
            &["shortcut", "keyboard", "hotkey", "binding", "preset", "vs code", "intellij"],
            &["Keymap", "Search actions", "Actions", "Restore Defaults", "Duplicate…", "Rename…"],
            true
        ),
        Page {
            id: "editor.general",
            title: "General",
            group: Some(EDITOR_GROUP),
            order: 20,
            keywords: &["mouse", "scroll", "wrap", "trailing spaces", "save"],
            project_scope: true,
            labels: &[
                "Markdown Images",
                "Image folder",
                "Image name pattern",
                "Mouse Control",
                "Change font size with Command+Mouse Wheel",
                "Enable drag-and-drop functionality in editor",
                "Scrolling",
                "When caret is moved",
                "Soft Wraps",
                "Soft-wrap files",
                "File patterns",
                "Use original line's indent for wrapped parts",
                "Virtual Space",
                "Show virtual space at file bottom",
                "Save Files",
                "Remove trailing spaces on:",
                "Modified lines",
                "All lines",
                "Keep trailing spaces on caret line",
                "Remove trailing blank lines at the end of saved files",
                "Ensure every saved file ends with a line break",
                "Reformat code on save",
            ],
            wired: true,
        },
        page!(
            "editor.general.autoImport",
            "Auto Import",
            None,
            0,
            &["imports", "paste"],
            &[
                "Insert imports on paste",
                "Always",
                "Ask",
                "Never",
                "Add unambiguous imports on the fly",
                "Optimize imports on the fly"
            ],
            false
        ),
        page!(
            "editor.general.appearance",
            "Appearance",
            None,
            1,
            &["caret", "whitespace", "guides"],
            &[
                "Caret blinking (ms):",
                "Block caret",
                "Show whitespace:",
                "Leading",
                "Inner",
                "Trailing",
                "Indent guides",
                "Hard wrap guide",
                "Method separators",
                "Intention bulb",
                "Distraction-free width"
            ],
            false
        ),
        page!(
            "editor.general.breadcrumbs",
            "Breadcrumbs",
            None,
            2,
            &["breadcrumbs", "navigation"],
            &["Show breadcrumbs", "Top", "Bottom"],
            false
        ),
        page!(
            "editor.general.codeCompletion",
            "Code Completion",
            None,
            3,
            &["completion", "autopopup"],
            &[
                "Match case:",
                "First letter only",
                "Prefix match",
                "Case insensitive",
                "Autopopup",
                "Auto-insert single proposal",
                "Show documentation in completion popup"
            ],
            false
        ),
        page!(
            "editor.general.codeFolding",
            "Code Folding",
            None,
            4,
            &["folding", "outline"],
            &["Show code folding outline", "File header", "Imports", "Region descriptors"],
            false
        ),
        page!(
            "editor.general.editorTabs",
            "Editor Tabs",
            None,
            5,
            &["tabs", "placement"],
            &[
                "Tab placement",
                "Top",
                "Bottom",
                "Left",
                "Right",
                "None",
                "Show tabs in one row",
                "Close tab with middle click",
                "Preview tab",
                "Open new tabs at the end",
                "Tab limit"
            ],
            false
        ),
        page!(
            "editor.general.gutterIcons",
            "Gutter Icons",
            None,
            6,
            &["gutter", "icons"],
            &["Show gutter icons", "Run and Debug", "Bookmarks", "Version control"],
            false
        ),
        page!(
            "editor.general.inlineCompletion",
            "Inline Completion",
            None,
            7,
            &["inline", "ghost"],
            &["Show inline completion", "Trigger only after typing pause", "Delay (ms):"],
            false
        ),
        page!(
            "editor.general.richTextCopy",
            "Rich-Text Copy",
            None,
            8,
            &["copy", "rtf"],
            &["Copy as rich text by default"],
            false
        ),
        page!(
            "editor.general.smartKeys",
            "Smart Keys",
            None,
            9,
            &["home", "enter", "backspace"],
            &[
                "Home moves caret to first non-whitespace character",
                "Use \"CamelHumps\" words",
                "Insert documentation comment stub",
                "Smart backspace and enter"
            ],
            false
        ),
        page!(
            "editor.general.stickyLines",
            "Sticky Lines",
            None,
            10,
            &["sticky", "scrolling"],
            &["Show sticky lines while scrolling", "Maximum number of lines"],
            false
        ),
        Page {
            id: "editor.codeEditing",
            title: "Code Editing",
            group: Some(EDITOR_GROUP),
            order: 21,
            keywords: &["highlight", "usages", "documentation"],
            project_scope: true,
            labels: &[
                "Usages of element at caret",
                "Matched brace",
                "Occurrences of selected text",
                "Show quick documentation on hover",
                "Next Error action considers only errors",
            ],
            wired: true,
        },
        Page {
            id: "editor.font",
            title: "Font",
            group: Some(EDITOR_GROUP),
            order: 22,
            keywords: &["font", "size", "line height", "ligature", "weight"],
            project_scope: true,
            labels: &[
                "Font",
                "Size",
                "Line height",
                "Fallback font",
                "Enable ligatures",
                "Main font weight",
                "Bold font weight",
                "Thin",
                "ExtraLight",
                "Light",
                "Regular",
                "Medium",
                "SemiBold",
                "Bold",
                "ExtraBold",
                "Black",
                "Preview",
            ],
            wired: true,
        },
        page!(
            "editor.colorScheme",
            "Color Scheme",
            Some(EDITOR_GROUP),
            23,
            &["scheme", "colors", "import", "export"],
            &["Scheme", "Theme default", "Import Scheme", "Export Scheme", "Delete Scheme", "Restore Defaults"],
            false
        ),
        page!("editor.colorScheme.general", "General", None, 1, &[], &[], false),
        page!("editor.colorScheme.language-defaults", "Language Defaults", None, 2, &[], &[], false),
        page!("editor.colorScheme.debugger", "Debugger", None, 3, &[], &[], false),
        Page {
            id: "editor.inlayHints",
            title: "Inlay Hints",
            group: Some(EDITOR_GROUP),
            order: 33,
            keywords: &["hints", "types", "parameters"],
            project_scope: true,
            labels: &["Show inlay hints", "Types", "Parameter names", "Others", "Code Vision", "Usages", "Author"],
            wired: true,
        },
        Page {
            id: "editor.files",
            title: "File Types",
            group: Some(EDITOR_GROUP),
            order: 29,
            keywords: &[
                "ignore",
                "ignored",
                "excluded",
                "glob",
                "exclude patterns",
                "associate",
                "association",
                "extension",
            ],
            project_scope: true,
            labels: &["Ignored Files and Folders", "Ignore files and folders", "Exclude patterns"],
            wired: true,
        },
        page!("vcs", "Version Control", None, 300, &["git", "vcs", "history"], &[], true),
        pagep!(
            "vcs.commit",
            "Commit",
            1,
            &["commit checks", "commit message", "modal commit", "commit dialog"],
            &[
                "Use non-modal commit interface",
                "Clear initial commit message",
                "Commit Message Inspections",
                "Blank line between subject and body",
                "Limit subject line",
                "Limit body line",
                "Show right margin",
                "Wrap when typing reaches right margin",
                "Commit Checks",
                "Analyze code",
                "Check TODO",
                "Reformat code",
                "Optimize imports",
                "Cleanup",
                "before commit"
            ]
        ),
        pagep!(
            "vcs.confirmation",
            "Confirmation",
            2,
            &["add to git", "remove from git", "ask"],
            &[
                "Confirmation",
                "When files are created",
                "Ask",
                "Add silently",
                "Do not add",
                "When files are deleted",
                "Remove silently",
                "Do not remove",
                "Show options before Update",
                "Ask for confirmation to drop commits",
                "Changes",
                "Highlight directories that contain modified files in the Project tree",
                "When patch is created",
                "Limit history to",
                "rows",
                "file history"
            ]
        ),
        pagep!(
            "vcs.mappings",
            "Directory Mappings",
            3,
            &["root", "repository", "vcs root"],
            &["Directory mappings", "Directory", "VCS", "Git"]
        ),
        pagep!(
            "vcs.issueNavigation",
            "Issue Navigation",
            5,
            &["issue", "tracker", "jira", "youtrack", "link"],
            &[
                "Issue navigation",
                "Pattern",
                "Link",
                "Add pattern",
                "Add JIRA Pattern",
                "Add YouTrack Pattern",
                "Add GitHub Pattern"
            ]
        ),
        page!(
            "vcs.log",
            "Log",
            None,
            6,
            &["git log", "references", "tags", "columns", "commit time"],
            &[
                "Show only the first reference",
                "Show tag names",
                "Show commit time rather than author time",
                "Show references on the left",
                "Show lines added and deleted",
                "Visible columns:",
                "Author",
                "Hash",
                "Date",
                "GitHub Commit Checks"
            ],
            true
        ),
        pagep!("vcs.shelf", "Shelf", 7, &["shelve", "unshelve"], &["Remove successfully applied files from the shelf"]),
        pagep!(
            "vcs.git",
            "Git",
            8,
            &["git", "executable", "push", "pull", "update"],
            &[
                "Path to Git executable",
                "Test",
                "Auto-detected",
                "Show inline blame for the current line",
                "Commit",
                "Warn if CRLF line separators are about to be committed",
                "Warn when committing in detached HEAD or during rebase",
                "Sign-off commit",
                "Warn when committing files larger than",
                "MB",
                "Warn when committing files with names that might cause issues on other systems",
                "Push",
                "Auto-update if push of the current branch was rejected",
                "Show Push dialog for Commit and Push",
                "Show Push dialog only when committing to protected branches",
                "Protected branches",
                "Update",
                "Update method",
                "Merge",
                "Rebase",
                "Explicitly check for incoming commits on remotes",
                "Auto",
                "Always",
                "Never",
                "Passwords",
                "Stash",
                "Combine stashes and shelves in one tab"
            ]
        ),
        page!(
            "vcs.github",
            "GitHub",
            None,
            9,
            &["pull request", "viewed", "review"],
            &["Automatically mark opened files as viewed"],
            true
        ),
        page!("projectTrust", "Project Trust", Some(SECURITY_GROUP), 100, &[], &["Trusted projects", "Remove"], false),
    ];
    // The seven dynamic color-scheme language pages (g20 [dynamic] row): children of
    // editor.colorScheme by dotted id.
    for (i, lang) in ["Python", "Markdown", "RegExp", "Go", "Java", "Kotlin", "PHP"].iter().enumerate() {
        let id: &'static str = Box::leak(format!("editor.colorScheme.lang{i}").into_boxed_str());
        let t: &'static str = Box::leak((*lang).to_string().into_boxed_str());
        v.push(Page {
            id,
            title: t,
            group: None,
            order: 4 + i as i32,
            keywords: &[],
            project_scope: false,
            labels: &[],
            wired: false,
        });
    }
    v
}

/// A tree node (PageNode, pages.ts:10-19). Group folders are synthesized (`group:<title>`).
#[derive(Clone, Debug)]
pub struct Node {
    pub key: String,
    pub title: String,
    pub page: Option<Page>,
    pub children: Vec<Node>,
    pub order: i32,
    pub matched: bool,
}

pub fn group_key(group: &str) -> String {
    format!("group:{group}")
}

/// `buildPageTree` (pages.ts:25-64): nesting precedence = dotted-id prefix (LONGEST registered
/// ancestor) > group folder > top level; folder order = min member order; sort = (order, title).
pub fn build_tree(list: &[Page]) -> Vec<Node> {
    let ids: HashMap<&str, usize> = list.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); list.len()];
    let mut top: Vec<usize> = Vec::new();
    let mut folders: Vec<(String, i32, Vec<usize>)> = Vec::new();
    for (i, p) in list.iter().enumerate() {
        let mut parent: Option<usize> = None;
        let mut cut = p.id.len();
        while let Some(dot) = p.id[..cut].rfind('.') {
            if dot == 0 {
                break;
            }
            if let Some(&pi) = ids.get(&p.id[..dot]) {
                parent = Some(pi);
                break;
            }
            cut = dot;
        }
        if let Some(pi) = parent {
            children[pi].push(i);
            continue;
        }
        if let Some(group) = p.group {
            if let Some(f) = folders.iter_mut().find(|(t, _, _)| t == group) {
                f.1 = f.1.min(p.order);
                f.2.push(i);
                continue;
            }
            folders.push((group.to_string(), p.order, vec![i]));
            continue;
        }
        top.push(i);
    }
    fn node_of(i: usize, list: &[Page], children: &[Vec<usize>]) -> Node {
        Node {
            key: list[i].id.to_string(),
            title: list[i].title.to_string(),
            page: Some(list[i].clone()),
            children: children[i].iter().map(|&c| node_of(c, list, children)).collect(),
            order: list[i].order,
            matched: false,
        }
    }
    fn sort_rec(ns: &mut [Node]) {
        ns.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.title.cmp(&b.title)));
        for n in ns.iter_mut() {
            sort_rec(&mut n.children);
        }
    }
    let mut roots: Vec<Node> = Vec::new();
    for (title, order, kids) in &folders {
        roots.push(Node {
            key: group_key(title),
            title: title.clone(),
            page: None,
            children: kids.iter().map(|&i| node_of(i, list, &children)).collect(),
            order: *order,
            matched: false,
        });
    }
    for i in &top {
        roots.push(node_of(*i, list, &children));
    }
    sort_rec(&mut roots);
    roots
}

/// Depth-first list of nodes (flatten, pages.ts:67-69).
pub fn flatten(nodes: &[Node]) -> Vec<Node> {
    let mut out = Vec::new();
    fn walk(ns: &[Node], out: &mut Vec<Node>) {
        for n in ns {
            out.push(n.clone());
            walk(&n.children, out);
        }
    }
    walk(nodes, &mut out);
    out
}

/// Breadcrumb titles root→leaf (pages.ts:72-79).
pub fn breadcrumb(nodes: &[Node], key: &str) -> Vec<String> {
    for n in nodes {
        if n.key == key {
            return vec![n.title.clone()];
        }
        let sub = breadcrumb(&n.children, key);
        if !sub.is_empty() {
            let mut out = vec![n.title.clone()];
            out.extend(sub);
            return out;
        }
    }
    Vec::new()
}

/// Keys of the nodes above `key`, root first (SettingsDialog.tsx:48-55).
pub fn ancestor_keys(nodes: &[Node], key: &str) -> Vec<String> {
    for n in nodes {
        if n.key == key {
            return Vec::new();
        }
        let sub = ancestor_keys(&n.children, key);
        if !sub.is_empty() || n.children.iter().any(|c| c.key == key) {
            let mut out = vec![n.key.clone()];
            out.extend(sub);
            return out;
        }
    }
    Vec::new()
}

// ---------------------------------------------------------------------------
// Search (pages.ts:84-141 port; D-60: English identity texts)

pub fn query_terms(query: &str) -> Vec<String> {
    query.to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// Every term occurs in at least one of the texts (matchesTerms).
pub fn matches_terms(texts: &[String], terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let hay: Vec<String> = texts.iter().map(|t| t.to_lowercase()).collect();
    terms.iter().all(|term| hay.iter().any(|h| h.contains(term.as_str())))
}

/// Indices of `text` covered by any term (highlightIndices → the pill renderer).
pub fn highlight_indices(text: &str, query: &str) -> Option<Vec<usize>> {
    let terms = query_terms(query);
    if terms.is_empty() {
        return None;
    }
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let mut hit: Vec<usize> = Vec::new();
    for term in &terms {
        let tc: Vec<char> = term.chars().collect();
        if tc.is_empty() {
            continue;
        }
        let mut at = 0usize;
        while at + tc.len() <= lower.len() {
            if lower[at..at + tc.len()] == tc[..] {
                hit.extend(at..at + tc.len());
                at += tc.len();
            } else {
                at += 1;
            }
        }
    }
    hit.sort_unstable();
    hit.dedup();
    (!hit.is_empty()).then_some(hit)
}

/// `filterPageTree` (pages.ts:125-141).
pub fn filter_tree(nodes: &[Node], query: &str) -> Vec<Node> {
    fn walk(nodes: &[Node], terms: &[String], trail_parent: &[String]) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        for n in nodes {
            let mut trail: Vec<String> = trail_parent.to_vec();
            trail.push(n.title.clone());
            let children = walk(&n.children, terms, &trail);
            let self_match = n.page.as_ref().is_some_and(|pg| {
                let mut texts: Vec<String> = trail.clone();
                texts.push(pg.title.to_string());
                texts.push(pg.group.unwrap_or("").to_string());
                texts.extend(pg.keywords.iter().map(|k| k.to_string()));
                texts.extend(pg.labels.iter().map(|l| l.to_string()));
                matches_terms(&texts, terms)
            });
            if self_match || !children.is_empty() {
                out.push(Node { children, matched: self_match, ..n.clone() });
            }
        }
        out
    }
    let terms = query_terms(query);
    if terms.is_empty() {
        return nodes.to_vec();
    }
    walk(nodes, &terms, &[])
}

/// The page a query navigates to (firstPage, SettingsDialog.tsx:57-60).
pub fn first_page(nodes: &[Node]) -> Option<String> {
    let list = flatten(nodes);
    let pages: Vec<&Node> = list.iter().filter(|n| n.page.is_some()).collect();
    pages.iter().find(|n| n.matched).or_else(|| pages.first()).map(|n| n.key.clone())
}

// ---------------------------------------------------------------------------
// Staging (staging.ts port)

/// The edit target of a staged key (ScopeSwitch, SettingsDialog.tsx:92-113).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Global,
    Project,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Global => "global",
            Scope::Project => "project",
        }
    }
}

/// One staged edit (StagedChange, staging.ts:30-44).
#[derive(Clone, Debug, PartialEq)]
pub struct StagedChange {
    pub scope: Scope,
    pub key: String,
    pub value: Json,
    pub page: &'static str,
}

/// getAt: a dotted path read over the settings JSON (staging.ts getAt).
pub fn get_at(v: &Json, key: &str) -> Json {
    let mut cur = v.clone();
    for seg in key.split('.') {
        cur = cur.get(seg).cloned().unwrap_or(Json::Null);
    }
    cur
}

/// The dialog store (useSettingsDialog state this build needs).
#[derive(Clone, Debug)]
pub struct SettingsDialog {
    pub open: bool,
    /// "Settings for New Projects": hides the scope switch, forces the global layer.
    pub new_projects: bool,
    pub page_id: String,
    pub query: String,
    pub search: TextEdit,
    pub staged: Vec<StagedChange>,
    pub scopes: HashMap<String, Scope>,
    /// Page history (Back/Forward): the stack + cursor.
    pub history: Vec<String>,
    pub history_at: usize,
    pub error: Option<String>,
    /// Persistent text buffers per staged key ("g|key"/"p|key").
    pub fields: HashMap<String, TextEdit>,
    /// The Keymap page's action filter (its own field).
    pub km_filter: TextEdit,
    /// Git page Test result line.
    pub git_test: Option<String>,
    /// Incremented on every successful apply (tests + evidence read it).
    pub applied: u64,
}

impl Default for SettingsDialog {
    fn default() -> Self {
        Self {
            open: false,
            new_projects: false,
            // DEFAULT_PAGE = "appearance" (model/pages.ts).
            page_id: "appearance".into(),
            query: String::new(),
            search: TextEdit::default(),
            staged: Vec::new(),
            scopes: HashMap::new(),
            history: Vec::new(),
            history_at: usize::MAX,
            error: None,
            fields: HashMap::new(),
            km_filter: TextEdit::default(),
            git_test: None,
            applied: 0,
        }
    }
}

/// The staged entry id (stageKey, staging.ts:46-49).
pub fn stage_key(scope: Scope, key: &str) -> String {
    let s = if scope == Scope::Global { "g" } else { "p" };
    format!("{s}|{key}")
}

impl SettingsDialog {
    /// stage(): re-setting the scope's base value REMOVES the entry (staging.ts deepEqual).
    pub fn stage(&mut self, base: &Json, scope: Scope, key: &str, value: Json, page: &'static str) {
        let id = stage_key(scope, key);
        self.staged.retain(|c| stage_key(c.scope, &c.key) != id);
        if get_at(base, key) != value {
            self.staged.push(StagedChange { scope, key: key.to_string(), value, page });
        }
        self.error = None;
    }

    /// pendingChanges: staged vs the scope base (staging.ts:297-315).
    pub fn pending(&self, global_base: &Json, project_base: &Json) -> Vec<StagedChange> {
        self.staged
            .iter()
            .filter(|c| {
                let base = if c.scope == Scope::Global { global_base } else { project_base };
                get_at(base, &c.key) != c.value
            })
            .cloned()
            .collect()
    }

    /// Apply order: global before project, keys by string compare (staging.ts:411-476).
    pub fn apply_order(changes: &[StagedChange]) -> Vec<StagedChange> {
        let mut v = changes.to_vec();
        v.sort_by(|a, b| (a.scope != Scope::Global).cmp(&(b.scope != Scope::Global)).then_with(|| a.key.cmp(&b.key)));
        v
    }

    /// The live value of a key: staged ?? base(scope) (useSetting read).
    pub fn live(&self, base: &Json, scope: Scope, key: &str) -> Json {
        let id = stage_key(scope, key);
        if let Some(c) = self.staged.iter().find(|c| stage_key(c.scope, &c.key) == id) {
            return c.value.clone();
        }
        get_at(base, key)
    }

    pub fn dirty_pages(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for c in &self.staged {
            if !out.contains(&c.page) {
                out.push(c.page);
            }
        }
        out
    }

    /// resetPage: drop only the edits owned by `page` (+ clear the error).
    pub fn reset_page(&mut self, page: &str) {
        self.staged.retain(|c| c.page != page);
        self.error = None;
    }

    /// closeSettings: discard staged + fields + error (staging.ts:194-205).
    pub fn close(&mut self) {
        self.open = false;
        self.staged.clear();
        self.fields.clear();
        self.error = None;
        self.query.clear();
        self.search = TextEdit::default();
        self.new_projects = false;
        self.history.clear();
        self.history_at = usize::MAX;
    }

    /// selectPage + the history stack (picking truncates forward entries).
    /// W13 FIX: only REAL page ids are selectable — a group-folder key (`group:<title>`,
    /// build_tree) is a container, not a page (IntelliJ parity: clicking a header is inert),
    /// and it must never land in `page_id` where `page_by_id_opt` would have no answer.
    pub fn select_page(&mut self, page: &str) {
        if self.page_id == page || page.is_empty() {
            return;
        }
        if pages().iter().all(|p| p.id != page) {
            return;
        }
        let mut stack: Vec<String> = if self.history_at < self.history.len() {
            self.history[..=self.history_at].to_vec()
        } else {
            self.history.clone()
        };
        if stack.last().map(String::as_str) != Some(self.page_id.as_str()) {
            stack.push(self.page_id.clone());
        }
        if stack.last().map(String::as_str) != Some(page) {
            stack.push(page.to_string());
        }
        self.history_at = stack.len() - 1;
        self.history = stack;
        self.page_id = page.to_string();
    }

    pub fn can_back(&self) -> bool {
        !self.history.is_empty() && self.history_at > 0 && self.history_at <= self.history.len()
    }

    pub fn can_forward(&self) -> bool {
        self.history_at < self.history.len().saturating_sub(1)
    }

    pub fn back(&mut self) {
        if self.can_back() {
            self.history_at -= 1;
            self.page_id = self.history[self.history_at].clone();
        }
    }

    pub fn forward(&mut self) {
        if self.can_forward() {
            self.history_at += 1;
            self.page_id = self.history[self.history_at].clone();
        }
    }
}

/// The scope a page edits (the switch shows only for projectScope pages with a project;
/// newProjects forces global; default choice = global).
pub fn scope_for(dlg: &SettingsDialog, page: &Page, has_project: bool) -> Scope {
    if dlg.new_projects || !page.project_scope || !has_project {
        return Scope::Global;
    }
    *dlg.scopes.get(page.id).unwrap_or(&Scope::Global)
}

// ---------------------------------------------------------------------------
// The scope bases + live reads (the SAME stores; nothing parallel)

fn global_base_json(a: &App) -> Json {
    serde_json::to_value(a.engine.settings_global_base()).unwrap_or(Json::Null)
}
fn effective_json(a: &App) -> Json {
    serde_json::to_value(&a.settings).unwrap_or(Json::Null)
}

pub fn snapshot_json(a: &App, scope: Scope) -> Json {
    match scope {
        Scope::Global => global_base_json(a),
        Scope::Project => effective_json(a),
    }
}

/// The live value of a key under a scope (staged ?? base).
pub fn live_value(a: &App, scope: Scope, key: &str) -> Json {
    let base = snapshot_json(a, scope);
    a.settings_dialog.live(&base, scope, key)
}

/// The page for `id`, or None when the id names no registered page (W13 FIX: `page_id` can
/// only become a group/unknown key through a legacy or future code path, so every live caller
/// resolves through this and a fallback instead of unwrapping existence).
fn page_by_id_opt(id: &str) -> Option<Page> {
    pages().into_iter().find(|p| p.id == id)
}

/// The rendered page for `page_id`: the page itself, else the dialog's default page
/// ("appearance", DEFAULT_PAGE in model/pages.ts), else the first contributed page.
/// Never panics: an unknown id yields a real page, so the main thread survives.
fn resolved_page(id: &str) -> Option<Page> {
    page_by_id_opt(id).or_else(|| page_by_id_opt("appearance")).or_else(|| pages().into_iter().next())
}

/// Test-only: the page for a VALID id (the inline tests pass real ids).
#[cfg(test)]
fn page_by_id(id: &str) -> Page {
    page_by_id_opt(id).expect("page exists")
}

/// The scope of the CURRENT page (what every control of the body edits).
pub fn current_scope(a: &App) -> Scope {
    let Some(page) = resolved_page(&a.settings_dialog.page_id) else { return Scope::Global };
    scope_for(&a.settings_dialog, &page, !a.root_path.is_empty())
}

fn field_text(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Number(n) => n.to_string(),
        Json::Array(items) => items.iter().filter_map(Json::as_str).collect::<Vec<_>>().join("; "),
        Json::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// Stages one key edit for the CURRENT page (every control's onChange).
pub fn stage_current(a: &mut App, key: &str, value: Json) {
    let scope = current_scope(a);
    let base = snapshot_json(a, scope);
    // W13 FIX: no expect — an unknown page_id stages against the fallback page (or nothing).
    let Some(page) = resolved_page(&a.settings_dialog.page_id) else { return };
    a.settings_dialog.stage(&base, scope, key, value.clone(), page.id);
    // Keep the field buffer coherent with the staged value.
    let id = stage_key(scope, key);
    if a.settings_dialog.fields.contains_key(&id) {
        let text = field_text(&value);
        if let Some(e) = a.settings_dialog.fields.get_mut(&id) {
            if e.text != text {
                *e = TextEdit::new(&text);
            }
        }
    }
    // The Keymap page recomputes the override count from the live value on render.
}

fn live_bool(a: &App, scope: Scope, key: &str, fallback: bool) -> bool {
    live_value(a, scope, key).as_bool().unwrap_or(fallback)
}
fn live_str(a: &App, scope: Scope, key: &str, fallback: &str) -> String {
    live_value(a, scope, key).as_str().map(str::to_string).unwrap_or_else(|| fallback.to_string())
}
fn live_num(a: &App, scope: Scope, key: &str) -> f64 {
    live_value(a, scope, key).as_f64().unwrap_or(f64::NAN)
}

/// Re-seeds the field buffers from the live values (page/scope switch + after apply).
pub fn sync_fields(a: &mut App) {
    let scope = current_scope(a);
    let base = snapshot_json(a, scope);
    for key in FIELD_KEYS {
        let id = stage_key(scope, key);
        if a.settings_dialog.fields.contains_key(&id) {
            continue;
        }
        let v = a.settings_dialog.live(&base, scope, key);
        a.settings_dialog.fields.insert(id, TextEdit::new(field_text(&v)));
    }
}

/// Keys with text/number buffers on this build's pages.
pub const FIELD_KEYS: &[&str] = &[
    "general.defaultProjectDirectory",
    "general.idleSeconds",
    "files.localHistoryDays",
    "files.localHistoryMaxMb",
    "general.dateFormat.pattern",
    "proxy.host",
    "proxy.port",
    "proxy.noProxy",
    "proxy.login",
    "proxy.password",
    "vcs.git.executable",
    "vcs.git.protectedBranches",
    "vcs.git.largeFileMb",
    "vcs.commit.subjectLimit",
    "vcs.commit.bodyLimit",
    "vcs.historyLimit",
    "editor.fontFamily",
    "editor.fontSize",
    "editor.lineHeight",
    "editor.fallbackFont",
    "appearance.uiFontFamily",
    "appearance.uiFontFallback",
    "appearance.uiFontSize",
    "editor.general.markdownImageFolder",
    "editor.general.markdownImageNamePattern",
    "editor.general.softWrapFiles",
    "files.ignoredNames",
    "files.exclude",
];

// ---------------------------------------------------------------------------
// Notification groups (behavior.tsx:528-582 + notificationStore.ts:31-41)

pub fn groups_from(v: &Json) -> BTreeMap<String, (String, bool)> {
    let mut out = BTreeMap::new();
    if let Some(o) = v.as_object() {
        for (k, e) in o {
            let display = e.get("display").and_then(Json::as_str).unwrap_or("balloon").to_string();
            let log = e.get("log").and_then(Json::as_bool).unwrap_or(true);
            out.insert(k.clone(), (display, log));
        }
    }
    out
}

/// `update()` (behavior.tsx:530-537): a group back at {balloon, log:true} is DELETED so the
/// TOML stays minimal.
pub fn groups_update(
    cur: &BTreeMap<String, (String, bool)>,
    id: &str,
    display: Option<&str>,
    log: Option<bool>,
) -> BTreeMap<String, (String, bool)> {
    let (d, l) = cur.get(id).cloned().unwrap_or_else(|| ("balloon".into(), true));
    let next = (display.unwrap_or(&d).to_string(), log.unwrap_or(l));
    let mut all = cur.clone();
    if next.0 == "balloon" && next.1 {
        all.remove(id);
    } else {
        all.insert(id.to_string(), next);
    }
    all
}

pub fn groups_json(map: &BTreeMap<String, (String, bool)>) -> Json {
    let mut o = serde_json::Map::new();
    for (k, v) in map {
        o.insert(k.clone(), serde_json::json!({ "display": v.0, "log": v.1 }));
    }
    Json::Object(o)
}

// ---------------------------------------------------------------------------
// Keymap page data (KeymapPage.tsx subset; the g17 ledger is the table)

pub struct KmRow {
    pub id: &'static str,
    pub title: &'static str,
    pub chord: &'static str,
}

pub fn keymap_rows() -> Vec<KmRow> {
    crate::menutable::KEYMAP_G17
        .iter()
        .map(|(id, chord)| KmRow {
            id,
            chord,
            title: crate::model::action_title(id).unwrap_or_else(|| id.rsplit('.').next().unwrap_or(id)),
        })
        .collect()
}

/// Name-mode search: word match over title, id and shortcut (KeymapPage.tsx:318-376).
pub fn keymap_filter<'a>(rows: &'a [KmRow], query: &str) -> Vec<&'a KmRow> {
    let terms = query_terms(query);
    rows.iter()
        .filter(|r| {
            terms.is_empty() || {
                let texts = vec![r.title.to_string(), r.id.to_string(), r.chord.to_string()];
                matches_terms(&texts, &terms)
            }
        })
        .collect()
}

/// "1 modified action" / "N modified actions" (KeymapPage.tsx:311-315).
pub fn modified_note(n: usize) -> String {
    if n == 1 { "1 modified action".to_string() } else { format!("{n} modified actions") }
}

// ---------------------------------------------------------------------------
// Apply / OK / Cancel (staging.ts:411-476 + SettingsDialog.tsx:352-367)

/// Writes every pending change through the engine, one settings_set per key, global layer first;
/// stops at the first error — earlier writes are KEPT (IDEA parity), the failed key stays staged
/// and surfaces as "Could not save: <key>: <message>".
pub fn apply_settings(a: &mut App) -> bool {
    let gb = global_base_json(a);
    let pb = effective_json(a);
    let ordered = SettingsDialog::apply_order(&a.settings_dialog.pending(&gb, &pb));
    for c in ordered {
        let r = match c.scope {
            Scope::Global => a.engine.settings_set(&c.key, c.value.clone()),
            Scope::Project => a.engine.settings_set_project(&c.key, c.value.clone()),
        };
        match r {
            Ok(settings) => {
                let id = stage_key(c.scope, &c.key);
                a.settings_dialog.staged.retain(|x| stage_key(x.scope, &x.key) != id);
                a.settings = settings;
                apply_runtime_settings(a);
            }
            Err(e) => {
                a.settings_dialog.error = Some(format!("{}: {e}", c.key));
                return false;
            }
        }
    }
    a.settings_dialog.applied += 1;
    sync_fields(a);
    true
}

/// Re-applies the settings that drive runtime state after any write (the reference's
/// SettingsChanged reload → trackRuntimeSettings, appearanceRuntime.ts): palette, compact
/// chrome, main-toolbar layout, git executable, proxy.
///
/// hf18: this is the process-global palette/compact WRITE lane (`theme::set_mode`/`set_compact`),
/// so it holds `THEME_LOCK` — the rule `theme.rs:314` states ("tests that flip the mode must hold
/// THEME_LOCK"). Pre-hf18 the settings `w13_*` tests drove it with no guard (default
/// `appearance.theme = "light"`, ide-core settings.rs:436), so a concurrent dark-asserting app.rs
/// test could read a flipped palette; the lock makes every caller compliant (no caller holds the
/// lock already, so there is no nesting).
pub fn apply_runtime_settings(a: &mut App) {
    let _theme_guard = crate::theme::THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let s = a.settings.clone();
    let dark = match s.appearance.theme.as_str() {
        "dark" | "dark-hc" | "one-dark" | "solarized-dark" => true,
        "light" | "one-light" | "solarized-light" => false,
        // "system": the shell has no OS matchMedia channel (D-62) — keep the current mode.
        _ => theme::is_dark(),
    };
    theme::set_mode(dark);
    a.theme = theme::gitrune_theme();
    a.compact = s.appearance.compact_mode;
    crate::theme::set_compact(a.compact); // hf18: mirror for the dialog_button lane
    a.widget_overrides = s.appearance.status_bar_widgets.clone();
    a.toolbar = s.appearance.main_toolbar.as_ref().and_then(|m| {
        let v = serde_json::to_value(m).unwrap_or_default();
        crate::model::ToolbarLayout::from_json(&v).filter(|l| *l != crate::model::ToolbarLayout::default())
    });
    a.engine.apply_git_executable(&s.vcs.git.executable);
    ide_core::proxy_settings::set_proxy(s.proxy.clone());
    // Hotfix-3a A4: "Show tool window names" joins the runtime lane (ToolWindows.tsx:1108-1114:
    // a settings change recomputes the stripes and clears any per-side drag override).
    // Hotfix-8: the lane now syncs the whole stripe family — names + BARS (frame gate) +
    // BADGES (stripe badge layer) inside sync_stripe_settings.
    crate::app::sync_stripe_settings(a);
    // Hotfix-8: `vcs.showDirtyDirectories` re-decorates the tree live on change (reference
    // store.ts:306-311). The decoration paint cache is tree_rev-guarded (app.rs
    // tree_refresh_caches), and by the time this runs the snapshot ALREADY carries the new
    // value (apply_settings assigns before calling) — so the cheap honest lane is an
    // unconditional bump: applying settings re-decorates the tree, one cache rebuild.
    crate::app::tree_bump(a);
}

/// OK: apply, close only when EVERYTHING saved (SettingsDialog.tsx:355-359).
pub fn ok(a: &mut App) {
    if apply_settings(a) {
        a.settings_dialog.close();
    }
}

/// Opens (or re-focuses) the dialog; `page` is the window_open_settings page argument.
pub fn open(a: &mut App, page: Option<&str>, new_projects: bool) {
    a.settings_dialog.open = true;
    a.settings_dialog.new_projects = new_projects;
    a.settings_dialog.error = None;
    a.settings_dialog.fields.clear();
    if let Some(p) = page {
        a.settings_dialog.select_page(p);
    }
    sync_fields(a);
}

/// Cancel / Esc / ⌘W: closeSettings discards all staged work (staging.ts:194-205).
pub fn cancel(a: &mut App) {
    a.settings_dialog.close();
}

/// The Escape chain inside the dialog (Esc in the search clears the query FIRST).
/// True = the dialog consumed the key.
pub fn escape(a: &mut App) -> bool {
    if !a.settings_dialog.open {
        return false;
    }
    if !a.settings_dialog.query.is_empty() {
        a.settings_dialog.query.clear();
        a.settings_dialog.search = TextEdit::default();
        return true;
    }
    cancel(a);
    true
}

/// Search auto-navigation (SettingsDialog.tsx:259-267).
pub fn apply_query(a: &mut App, q: &str) {
    let tree = build_tree(&pages());
    let filtered = filter_tree(&tree, q);
    let still = flatten(&filtered).iter().any(|n| n.key == a.settings_dialog.page_id && n.matched);
    a.settings_dialog.query = q.to_string();
    if !still {
        let Some(first) = first_page(&filtered) else { return };
        a.settings_dialog.select_page(&first);
        sync_fields(a);
    }
}

// ---------------------------------------------------------------------------
// Option tables (behavior.tsx literals, verbatim)

pub const THEME_OPTIONS: &[(&str, &str)] = &[
    ("light", "Islands Light"),
    ("dark", "Islands Dark"),
    ("dark-hc", "High Contrast"),
    ("solarized-light", "Solarized Light"),
    ("solarized-dark", "Solarized Dark"),
    ("one-light", "One Light"),
    ("one-dark", "One Dark"),
];
pub const OPEN_IN: &[(&str, &str)] =
    &[("new", "New window"), ("attach", "Attach"), ("same", "Current window"), ("ask", "Ask")];
pub const UPDATE_SOURCES: &[(&str, &str)] =
    &[("auto", "Automatic"), ("github", "GitHub"), ("cnb", "CNB (China mirror)")];
pub const LOCALES: &[(&str, &str)] = &[("en", "English"), ("zh", "简体中文 (Chinese, Simplified)")];
pub const AA_OPTIONS: &[(&str, &str)] =
    &[("subpixel", "Subpixel"), ("greyscale", "Greyscale"), ("none", "No antialiasing")];
pub const ZOOMS: &[&str] = &["50", "67", "75", "80", "90", "100", "110", "125", "150", "175", "200", "250", "300"];
pub const MENU_STYLE: &[(&str, &str)] = &[("hamburger", "Hamburger button"), ("merged", "Merged with main toolbar")];
pub const NOTIF_DISPLAY: &[(&str, &str)] =
    &[("balloon", "Balloon"), ("sticky", "Sticky balloon"), ("none", "No popup")];
pub const PROXY_MODES: &[(&str, &str)] =
    &[("none", "No proxy"), ("auto", "Auto-detect proxy settings"), ("manual", "Manual proxy configuration")];
pub const PROXY_MODE_AUTO_HINT: &str =
    "Uses the system proxy: the HTTP_PROXY, HTTPS_PROXY and NO_PROXY environment variables.";
pub const PROXY_KINDS: &[(&str, &str)] = &[("http", "HTTP"), ("socks", "SOCKS")];
pub const UPDATE_METHODS: &[(&str, &str)] = &[("merge", "Merge"), ("rebase", "Rebase")];
pub const INCOMING: &[(&str, &str)] = &[("auto", "Auto"), ("always", "Always"), ("never", "Never")];
pub const PATCH_CREATED: &[(&str, &str)] = &[("ask", "Ask"), ("no", "Do not show"), ("reveal", "Show in File Manager")];
pub const CREATE_CHOICES: &[(&str, &str)] = &[("ask", "Ask"), ("silently", "Add silently"), ("never", "Do not add")];
pub const DELETE_CHOICES: &[(&str, &str)] =
    &[("ask", "Ask"), ("silently", "Remove silently"), ("never", "Do not remove")];
pub const CARET_SCROLL: &[(&str, &str)] = &[
    ("center", "Prefer scrolling editor canvas to keep caret line centered"),
    ("minimize", "Prefer moving caret line to minimize editor scrolling"),
];
pub const KEYMAPS: &[(&str, &str)] = &[
    ("intellij-macos", "macOS"),
    ("intellij-windows", "Windows (default)"),
    ("vscode-macos", "VS Code (macOS)"),
    ("vscode-windows", "VS Code (Windows)"),
    ("eclipse-macos", "Eclipse (macOS)"),
    ("eclipse-windows", "Eclipse (Windows)"),
];
pub const FONT_WEIGHTS: &[(&str, &str)] = &[
    ("100", "Thin"),
    ("200", "ExtraLight"),
    ("300", "Light"),
    ("400", "Regular"),
    ("500", "Medium"),
    ("600", "SemiBold"),
    ("700", "Bold"),
    ("800", "ExtraBold"),
    ("900", "Black"),
];
pub const ACCENTS: &[&str] = &["#3871e1", "#24a394", "#955ae0", "#e08855"];

// ---------------------------------------------------------------------------
// View primitives

fn label_pill(kit: &Kit, key: &str, label: &str, query: &str, color: rune::Color) -> El {
    let t = theme::tokens();
    let mut el = text(label.to_string()).key(key.to_string()).font(kit.ty.ui).color(color).label(label.to_string());
    if let Some(hits) = highlight_indices(label, query) {
        // Char indices -> byte ranges (El::pills is byte-addressed; contiguous runs merge).
        let byte_of: Vec<usize> = {
            let mut acc = vec![0usize; label.chars().count() + 1];
            for (i, c) in label.chars().enumerate() {
                acc[i + 1] = acc[i] + c.len_utf8();
            }
            acc
        };
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for &idx in &hits {
            if idx + 1 >= byte_of.len() {
                continue;
            }
            let (a, b) = (byte_of[idx], byte_of[idx + 1]);
            match runs.last_mut() {
                Some(r) if r.1 == a => r.1 = b,
                _ => runs.push((a, b)),
            }
        }
        el = el.pills(
            runs.into_iter()
                .map(|(a, b)| ((a..b), PillStyle::new().bg(t.bg_search_match).fg(t.fg_search_match)))
                .collect::<Vec<(std::ops::Range<usize>, PillStyle)>>(),
        );
    }
    el
}

fn toggle_line(
    kit: &Kit,
    key: &str,
    label: &str,
    on: bool,
    hint: Option<&'static str>,
    press: impl Fn(&mut App) + 'static,
) -> El {
    let t = theme::tokens();
    let mut el = row()
        .key(key.to_string())
        .role("checkbox")
        .label(label.to_string())
        .gap(6.0)
        .items_center()
        .min_h(24.0)
        .w_full()
        .child(
            row()
                .w(14.0)
                .h(14.0)
                .shrink()
                .radius(3.0)
                .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
                .fill(if on { t.accent } else { t.bg_input }),
        )
        .child(text(label.to_string()).font(kit.ty.ui).color(t.fg_strong).label(label.to_string()))
        .checked(on);
    if let Some(h) = hint {
        el = el.child(text(h.to_string()).font(kit.ty.small).color(t.fg_subtle).label(h.to_string()));
    }
    el.on_press(move |a: &mut App, _tx: &mut rune::Tx| press(a))
}

fn choice_line(
    kit: &Kit,
    key: &str,
    label: &str,
    aria: &str,
    options: &[(&'static str, &'static str)],
    current: &str,
    pick: impl Fn(&mut App, &'static str) + Clone + 'static,
) -> El {
    let t = theme::tokens();
    let body: Vec<El> = options
        .iter()
        .map(|(value, text_label)| {
            let on = *value == current;
            let v = *value;
            row()
                .key(format!("{key}-{v}"))
                .role("radio")
                .label(text_label.to_string())
                .checked(on)
                .a11y_selected(on)
                .gap(6.0)
                .items_center()
                .h(22.0)
                .px(6.0)
                .shrink()
                .radius(4.0)
                .fill(if on { t.bg_selected } else { rune::Color::TRANSPARENT })
                .hover(t.bg_toolbar_hover)
                .child(
                    row()
                        .w(12.0)
                        .h(12.0)
                        .shrink()
                        .radius(6.0)
                        .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
                        .center()
                        .child(if on { row().w(5.0).h(5.0).shrink().radius(2.5).fill(t.accent) } else { row() }),
                )
                .child(
                    text(text_label.to_string())
                        .font(kit.ty.ui)
                        .color(if on { t.fg_strong } else { t.fg_secondary })
                        .label(text_label.to_string()),
                )
                .on_press({
                    let pick = pick.clone();
                    move |a: &mut App, _tx: &mut rune::Tx| pick(a, v)
                })
        })
        .collect();
    row()
        .key(key.to_string())
        .role("radiogroup")
        .label(aria.to_string())
        .gap(4.0)
        .items_center()
        .min_h(26.0)
        .w_full()
        .child(text(label.to_string()).font(kit.ty.ui).color(t.fg_strong).w(240.0).shrink().label(label.to_string()))
        .children(body)
}

fn field_of(a: &App, scope: Scope, key: &str) -> TextEdit {
    let id = stage_key(scope, key);
    a.settings_dialog.fields.get(&id).cloned().unwrap_or_default()
}

#[allow(clippy::too_many_arguments)] // the reference field row needs label+setting+placeholder+width+hint
fn text_line(
    a: &App,
    kit: &Kit,
    key: &str,
    label: &str,
    setting: &'static str,
    placeholder: &str,
    width: f32,
    hint: Option<&'static str>,
) -> El {
    let scope = current_scope(a);
    let field = field_of(a, scope, setting);
    let id = stage_key(scope, setting);
    let id2 = id.clone();
    let mut el = row()
        .key(key.to_string())
        .gap(8.0)
        .items_center()
        .min_h(26.0)
        .w_full()
        .child(
            text(label.to_string())
                .font(kit.ty.ui)
                .color(theme::tokens().fg_strong)
                .w(240.0)
                .shrink()
                .label(label.to_string()),
        )
        .child(
            TextInput::new(&field)
                .label(label)
                .placeholder(placeholder)
                .plain()
                .width(Some(width))
                .on_edit(move |app: &mut App| match app.settings_dialog.fields.get_mut(&id) {
                    Some(e) => e,
                    None => &mut app.settings_dialog.search,
                })
                .on_change(move |app: &mut App, _tx: &mut rune::Tx| {
                    let raw = app.settings_dialog.fields.get(&id2).map(|e| e.text.clone()).unwrap_or_default();
                    // List-valued keys (files.exclude/ignoredNames) stage as arrays split on ';'.
                    let value = if setting.starts_with("files.") {
                        Json::Array(
                            raw.split([';', ','])
                                .map(str::trim)
                                .filter(|p| !p.is_empty())
                                .map(|p| Json::String(p.to_string()))
                                .collect(),
                        )
                    } else {
                        Json::String(raw)
                    };
                    stage_current(app, setting, value);
                })
                .build(kit)
                .key(format!("{key}-input")),
        );
    if let Some(h) = hint {
        el = el.child(text(h.to_string()).font(kit.ty.small).color(theme::tokens().fg_subtle).label(h.to_string()));
    }
    el
}

#[allow(clippy::too_many_arguments)] // same row shape as text_line
fn number_line(
    a: &App,
    kit: &Kit,
    key: &str,
    label: &str,
    setting: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
) -> El {
    let scope = current_scope(a);
    let field = field_of(a, scope, setting);
    let id = stage_key(scope, setting);
    let id2 = id.clone();
    let mut el = row()
        .key(key.to_string())
        .gap(8.0)
        .items_center()
        .min_h(26.0)
        .w_full()
        .child(
            text(label.to_string())
                .font(kit.ty.ui)
                .color(theme::tokens().fg_strong)
                .w(240.0)
                .shrink()
                .label(label.to_string()),
        )
        .child(
            TextInput::new(&field)
                .label(label)
                .plain()
                .width(Some(90.0))
                .on_edit(move |app: &mut App| match app.settings_dialog.fields.get_mut(&id) {
                    Some(e) => e,
                    None => &mut app.settings_dialog.search,
                })
                .on_change(move |app: &mut App, _tx: &mut rune::Tx| {
                    let raw = app.settings_dialog.fields.get(&id2).map(|e| e.text.clone()).unwrap_or_default();
                    let parsed: f64 = raw.trim().parse().unwrap_or(f64::NAN);
                    let fallback = live_num(app, scope, setting);
                    let fallback = if fallback.is_finite() { fallback } else { min };
                    let v = clamp_number(parsed, min, max, fallback);
                    // Integer fields (u32 in the engine) reject 15.0 — stage whole values as
                    // i64, fractional ones stay f64 (schema.ts rounds the integer-flagged set).
                    let value = if v == v.trunc() { serde_json::json!(v as i64) } else { serde_json::json!(v) };
                    stage_current(app, setting, value);
                })
                .build(kit)
                .key(format!("{key}-input")),
        );
    if !unit.is_empty() {
        el = el
            .child(text(unit.to_string()).font(kit.ty.small).color(theme::tokens().fg_subtle).label(unit.to_string()));
    }
    el
}

fn readout(kit: &Kit, key: &str, label: &str, value: String) -> El {
    let t = theme::tokens();
    row()
        .key(key.to_string())
        .gap(8.0)
        .items_center()
        .min_h(26.0)
        .w_full()
        .child(text(label.to_string()).font(kit.ty.ui).color(t.fg_strong).w(240.0).shrink().label(label.to_string()))
        .child(text(value.clone()).font(kit.ty.ui).color(t.fg_secondary).label(value))
}

fn hint_line(kit: &Kit, key: &str, msg: impl Into<String>) -> El {
    let m: String = msg.into();
    let shown = m.clone();
    text(m).key(key.to_string()).font(kit.ty.small).color(theme::tokens().fg_subtle).label(shown)
}

fn section(kit: &Kit, key: &str, title: &str, kids: Vec<El>) -> El {
    let t = theme::tokens();
    col()
        .key(key.to_string())
        .role("group")
        .label(title.to_string())
        .gap(2.0)
        .w_full()
        .items_start()
        .pt(8.0)
        .child(text(title.to_string()).font(kit.ty.ui_medium).color(t.fg_strong).label(title.to_string()))
        .children(kids)
}

// ---------------------------------------------------------------------------
// Page bodies

fn page_appearance(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let theme_cur = live_str(a, sc, "appearance.theme", "light");
    let sync = live_bool(a, sc, "appearance.syncWithOs", false);
    out.push(section(
        kit,
        "set-theme-sec",
        "Theme",
        vec![
            choice_line(kit, "set-theme", "Theme", "Theme", THEME_OPTIONS, &theme_cur, move |app, v| {
                stage_current(app, "appearance.theme", Json::String(v.to_string()));
                // theme.ts:232 — an explicit choice ends "Sync with OS".
                stage_current(app, "appearance.syncWithOs", Json::Bool(false));
            }),
            toggle_line(kit, "set-sync-os", "Sync with OS", sync, None, move |app| {
                let on = live_bool(app, sc, "appearance.syncWithOs", false);
                stage_current(app, "appearance.syncWithOs", Json::Bool(!on));
                // Turning it off while theme=system makes the choice concrete (behavior.tsx:98).
                if on && live_str(app, sc, "appearance.theme", "light") == "system" {
                    stage_current(app, "appearance.theme", Json::String("light".into()));
                }
            }),
            choice_line(
                kit,
                "set-scheme",
                "Editor color scheme",
                "Editor color scheme",
                &[("theme-default", "Theme default")],
                &live_str(a, sc, "editor.colorScheme", "theme-default"),
                move |app, v| stage_current(app, "editor.colorScheme", Json::String(v.to_string())),
            ),
            choice_line(
                kit,
                "set-icontheme",
                "File icon theme",
                "File icon theme",
                &[("", "Default")],
                &live_str(a, sc, "appearance.fileIconTheme", ""),
                move |app, v| stage_current(app, "appearance.fileIconTheme", Json::String(v.to_string())),
            ),
        ],
    ));
    let accent_cur = live_str(a, sc, "appearance.accent", "#3871e1");
    let accent_opts: Vec<(&'static str, &'static str)> = ACCENTS.iter().map(|h| (*h, *h)).collect();
    out.push(section(
        kit,
        "set-accent-sec",
        "Accent colour",
        vec![
            choice_line(
                kit,
                "set-accent",
                "Accent colour",
                "Accent colour",
                &accent_opts,
                &accent_cur,
                move |app, v| stage_current(app, "appearance.accent", Json::String(v.to_string())),
            ),
            toggle_line(
                kit,
                "set-tw-bg-diff",
                "Different tool window background",
                live_bool(a, sc, "appearance.differentToolWindowBackground", false),
                Some("Use lighter color in the dark theme and darker color in the light theme as a background"),
                move |app| {
                    let on = live_bool(app, sc, "appearance.differentToolWindowBackground", false);
                    stage_current(app, "appearance.differentToolWindowBackground", Json::Bool(!on));
                },
            ),
        ],
    ));
    let zoom_cur = format!("{}", live_num(a, sc, "appearance.zoom") as i64);
    out.push(section(
        kit,
        "set-a11y-sec",
        "Accessibility",
        vec![
            choice_line(
                kit,
                "set-zoom",
                "Zoom",
                "Zoom",
                &ZOOMS.iter().map(|z| (*z, *z)).collect::<Vec<_>>(),
                &zoom_cur,
                move |app, v| {
                    stage_current(app, "appearance.zoom", Json::Number(v.parse::<i64>().unwrap_or(100).into()))
                },
            ),
            text_line(a, kit, "set-uifont", "UI font", "appearance.uiFontFamily", "Inter", 200.0, None),
            text_line(a, kit, "set-uifont-fb", "Fallback font:", "appearance.uiFontFallback", "None", 200.0, None),
            number_line(a, kit, "set-uisize", "Size:", "appearance.uiFontSize", "px", 10.0, 18.0),
            toggle_line(
                kit,
                "set-contrast",
                "Use contrast scrollbars",
                live_bool(a, sc, "appearance.contrastScrollbars", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.contrastScrollbars", false);
                    stage_current(app, "appearance.contrastScrollbars", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-redgreen",
                "Adjust colors for red-green vision deficiency",
                live_bool(a, sc, "appearance.redGreenVision", false),
                Some("For protanopia and deuteranopia."),
                move |app| {
                    let on = live_bool(app, sc, "appearance.redGreenVision", false);
                    stage_current(app, "appearance.redGreenVision", Json::Bool(!on));
                },
            ),
        ],
    ));
    let style_cur = live_str(a, sc, "appearance.mainMenuStyle", "hamburger");
    out.push(section(
        kit,
        "set-uiopt-sec",
        "UI Options",
        vec![
            choice_line(kit, "set-mainmenu", "Main menu", "Main menu", MENU_STYLE, &style_cur, move |app, v| {
                stage_current(app, "appearance.mainMenuStyle", Json::String(v.to_string()));
                // W2's merged-menu presentation follows the key immediately.
                apply_runtime_settings(app);
            }),
            toggle_line(
                kit,
                "set-compact",
                "Compact mode",
                live_bool(a, sc, "appearance.compactMode", false),
                Some("UI elements take up less screen space"),
                move |app| {
                    let on = live_bool(app, sc, "appearance.compactMode", false);
                    stage_current(app, "appearance.compactMode", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-fullpath",
                "Always show full path in window header",
                live_bool(a, sc, "appearance.fullPathInTitle", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.fullPathInTitle", false);
                    stage_current(app, "appearance.fullPathInTitle", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-projcolors",
                "Use project colors in main toolbar",
                live_bool(a, sc, "appearance.projectColorsInToolbar", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.projectColorsInToolbar", true);
                    stage_current(app, "appearance.projectColorsInToolbar", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-dndalt",
                "Drag-and-drop with Alt pressed only",
                live_bool(a, sc, "appearance.dndWithAltOnly", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.dndWithAltOnly", false);
                    stage_current(app, "appearance.dndWithAltOnly", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-smallindents",
                "Use smaller indents in trees",
                live_bool(a, sc, "appearance.smallTreeIndents", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.smallTreeIndents", false);
                    stage_current(app, "appearance.smallTreeIndents", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-menuicons",
                "Display icons in menu items",
                live_bool(a, sc, "appearance.menuIcons", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.menuIcons", true);
                    stage_current(app, "appearance.menuIcons", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-aa-sec",
        "Antialiasing",
        vec![
            choice_line(
                kit,
                "set-aa-ide",
                "IDE",
                "IDE",
                AA_OPTIONS,
                &live_str(a, sc, "appearance.ideAntialiasing", "greyscale"),
                move |app, v| stage_current(app, "appearance.ideAntialiasing", Json::String(v.to_string())),
            ),
            choice_line(
                kit,
                "set-aa-editor",
                "Editor",
                "Editor",
                AA_OPTIONS,
                &live_str(a, sc, "appearance.editorAntialiasing", "greyscale"),
                move |app, v| stage_current(app, "appearance.editorAntialiasing", Json::String(v.to_string())),
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-tw-sec",
        "Tool Windows",
        vec![
            toggle_line(
                kit,
                "set-tw-bars",
                "Show tool window bars",
                live_bool(a, sc, "appearance.showToolWindowBars", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.showToolWindowBars", true);
                    stage_current(app, "appearance.showToolWindowBars", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-tw-names",
                "Show tool window names",
                live_bool(a, sc, "appearance.showToolWindowNames", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.showToolWindowNames", false);
                    stage_current(app, "appearance.showToolWindowNames", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-tw-badges",
                "Show tool window badges",
                live_bool(a, sc, "appearance.showToolWindowBadges", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.showToolWindowBadges", true);
                    stage_current(app, "appearance.showToolWindowBadges", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-tw-wide",
                "Widescreen tool window layout",
                live_bool(a, sc, "appearance.widescreenToolWindows", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "appearance.widescreenToolWindows", false);
                    stage_current(app, "appearance.widescreenToolWindows", Json::Bool(!on));
                },
            ),
        ],
    ));
}

fn page_general(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-project-sec",
        "Project",
        vec![
            toggle_line(
                kit,
                "set-reopen",
                "Reopen projects on startup",
                live_bool(a, sc, "general.reopenLastProject", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "general.reopenLastProject", true);
                    stage_current(app, "general.reopenLastProject", Json::Bool(!on));
                },
            ),
            choice_line(
                kit,
                "set-openin",
                "Open project in",
                "Open project in",
                OPEN_IN,
                &live_str(a, sc, "general.openProjectIn", "ask"),
                move |app, v| stage_current(app, "general.openProjectIn", Json::String(v.to_string())),
            ),
            text_line(
                a,
                kit,
                "set-defdir",
                "Default directory",
                "general.defaultProjectDirectory",
                "System default",
                320.0,
                Some("This directory is preselected in \"Open…\" and \"New Window\" dialogs."),
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-autosave-sec",
        "Autosave",
        vec![
            toggle_line(
                kit,
                "set-idle",
                "Save files if the IDE is idle for",
                live_bool(a, sc, "general.saveOnIdle", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "general.saveOnIdle", false);
                    stage_current(app, "general.saveOnIdle", Json::Bool(!on));
                },
            ),
            number_line(a, kit, "set-idle-seconds", "seconds", "general.idleSeconds", "seconds", 1.0, 3600.0),
            toggle_line(
                kit,
                "set-autosave-focus",
                "Save files when switching to a different application or a built-in terminal",
                live_bool(a, sc, "files.autoSave", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "files.autoSave", true);
                    stage_current(app, "files.autoSave", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-syncfocus",
                "Synchronize external changes when switching to the IDE window",
                live_bool(a, sc, "files.syncOnFocus", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "files.syncOnFocus", true);
                    stage_current(app, "files.syncOnFocus", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-lh-sec",
        "Local History",
        vec![
            number_line(
                a,
                kit,
                "set-lh-days",
                "Keep local history for",
                "files.localHistoryDays",
                "working days",
                1.0,
                365.0,
            ),
            number_line(
                a,
                kit,
                "set-lh-mb",
                "Maximum local history size per project",
                "files.localHistoryMaxMb",
                "MB",
                16.0,
                16384.0,
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-updates-sec",
        "Updates",
        vec![choice_line(
            kit,
            "set-updatesrc",
            "Update source",
            "Update source",
            UPDATE_SOURCES,
            &live_str(a, sc, "general.updateSource", "auto"),
            move |app, v| stage_current(app, "general.updateSource", Json::String(v.to_string())),
        )],
    ));
    out.push(section(
        kit,
        "set-exit-sec",
        "Exit",
        vec![toggle_line(
            kit,
            "set-confirm-exit",
            "Confirm before exiting the IDE",
            live_bool(a, sc, "general.confirmExit", true),
            None,
            move |app| {
                let on = live_bool(app, sc, "general.confirmExit", true);
                stage_current(app, "general.confirmExit", Json::Bool(!on));
            },
        )],
    ));
}

fn page_language(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-lang-sec",
        "Language",
        vec![choice_line(
            kit,
            "set-lang",
            "Language",
            "Language",
            LOCALES,
            &live_str(a, sc, "appearance.locale", "en"),
            move |app, v| stage_current(app, "appearance.locale", Json::String(v.to_string())),
        )],
    ));
}

fn date_patch(a: &mut App, field: &'static str, value: Json) {
    let sc = current_scope(a);
    let cur = live_value(a, sc, "general.dateFormat");
    let mut obj = cur.as_object().cloned().unwrap_or_default();
    obj.insert(field.to_string(), value);
    stage_current(a, "general.dateFormat", Json::Object(obj));
}

fn page_date_formats(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let cur = live_value(a, sc, "general.dateFormat");
    let on = |f: &str, d: bool| cur.get(f).and_then(Json::as_bool).unwrap_or(d);
    let ov = on("overrideSystem", false);
    let h24 = on("use24Hour", true);
    let pretty = on("pretty", true);
    let preview = {
        let now = crate::app::epoch_ms();
        format!(
            "{} · {}",
            crate::log::format_timestamp(now - 2.0 * 3_600_000.0, now),
            crate::log::format_timestamp(now - 3.0 * 86_400_000.0, now)
        )
    };
    out.push(section(
        kit,
        "set-date-sec",
        "Date Formats",
        vec![
            toggle_line(kit, "set-date-override", "Override system date and time format", ov, None, move |app| {
                date_patch(app, "overrideSystem", Json::Bool(!ov))
            }),
            text_line(
                a,
                kit,
                "set-date-pattern",
                "Date format",
                "general.dateFormat.pattern",
                "dd.MM.yyyy",
                160.0,
                Some("Placeholders: yyyy, yy, MMMM, MMM, MM, M, dd, d"),
            ),
            toggle_line(kit, "set-date-24", "Use 24-hour time format", h24, None, move |app| {
                date_patch(app, "use24Hour", Json::Bool(!h24))
            }),
            toggle_line(
                kit,
                "set-date-pretty",
                "Use pretty formatting",
                pretty,
                Some("Show \"Today\", \"Yesterday\" and \"N min ago\" for recent dates"),
                move |app| date_patch(app, "pretty", Json::Bool(!pretty)),
            ),
            readout(kit, "set-date-preview", "Preview", preview),
        ],
    ));
}

fn page_http_proxy(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let mode = live_str(a, sc, "proxy.mode", "none");
    let hint: &'static str = match mode.as_str() {
        "auto" => PROXY_MODE_AUTO_HINT,
        "manual" => "Enter the host and port of the proxy server.",
        _ => "Connect directly to the internet.",
    };
    out.push(section(
        kit,
        "set-proxy-sec",
        "Proxy",
        vec![
            choice_line(kit, "set-proxy-mode", "Proxy", "Proxy", PROXY_MODES, &mode, move |app, v| {
                stage_current(app, "proxy.mode", Json::String(v.to_string()))
            }),
            hint_line(kit, "set-proxy-hint", hint),
            choice_line(
                kit,
                "set-proxy-kind",
                "Proxy type",
                "Proxy type",
                PROXY_KINDS,
                &live_str(a, sc, "proxy.kind", "http"),
                move |app, v| {
                    // Switching kind moves a DEFAULT port along (http 80 -> socks 1080).
                    stage_current(app, "proxy.kind", Json::String(v.to_string()));
                    stage_current(app, "proxy.port", Json::Number((if v == "socks" { 1080 } else { 80 }).into()));
                },
            ),
            text_line(a, kit, "set-proxy-host", "Host name", "proxy.host", "", 260.0, None),
            number_line(a, kit, "set-proxy-port", "Port number", "proxy.port", "", 1.0, 65535.0),
            text_line(
                a,
                kit,
                "set-proxy-noproxy",
                "No proxy for",
                "proxy.noProxy",
                "",
                260.0,
                Some("Comma-separated host names; * matches any characters, e.g. *.example.com, 192.168.*"),
            ),
            toggle_line(
                kit,
                "set-proxy-auth",
                "Proxy authentication",
                live_bool(a, sc, "proxy.authenticate", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "proxy.authenticate", false);
                    stage_current(app, "proxy.authenticate", Json::Bool(!on));
                },
            ),
            text_line(a, kit, "set-proxy-login", "Login", "proxy.login", "", 200.0, None),
            text_line(a, kit, "set-proxy-password", "Password", "proxy.password", "", 200.0, None),
            Button::new("Check connection…")
                .variant(ButtonVariant::Ghost)
                .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                    // D-63: no proxy-check command exists in the engine (bindings.ts has none);
                    // applying already routes the proxy into git fetch/push/clone.
                    app.status_message =
                        "Proxy applies on OK/Apply; it routes git fetch/push/clone through ide-core".to_string();
                })
                .build(kit)
                .key("set-proxy-check"),
        ],
    ));
}

fn page_notifications(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let map = groups_from(&live_value(a, sc, "notifications.groups"));
    let mut rows: Vec<El> = Vec::new();
    for (gid, gtitle) in notify::GROUPS {
        let gid = *gid;
        let gtitle = *gtitle;
        let (display, log) = map.get(gid).cloned().unwrap_or_else(|| ("balloon".into(), true));
        rows.push(choice_line(
            kit,
            &format!("set-notif-{gid}"),
            gtitle,
            &format!("{gtitle} popup type"),
            NOTIF_DISPLAY,
            &display,
            move |app, v| {
                let cur = groups_from(&live_value(app, sc, "notifications.groups"));
                let next = groups_update(&cur, gid, Some(v), None);
                stage_current(app, "notifications.groups", groups_json(&next));
            },
        ));
        rows.push(toggle_line(
            kit,
            &format!("set-notif-{gid}-log"),
            &format!("{gtitle}: Show in tool window"),
            log,
            None,
            move |app| {
                let cur = groups_from(&live_value(app, sc, "notifications.groups"));
                let next = groups_update(&cur, gid, None, Some(!log));
                stage_current(app, "notifications.groups", groups_json(&next));
            },
        ));
    }
    out.push(section(
        kit,
        "set-notif-sec",
        "Notifications",
        vec![
            toggle_line(
                kit,
                "set-balloons",
                "Display balloon notifications",
                live_bool(a, sc, "notifications.balloons", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "notifications.balloons", true);
                    stage_current(app, "notifications.balloons", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-sound",
                "Play sound",
                live_bool(a, sc, "notifications.sound", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "notifications.sound", false);
                    stage_current(app, "notifications.sound", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(kit, "set-notif-groups", "Groups", rows));
}

fn page_keymap(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let cur = live_str(a, sc, "keymap", "intellij-windows");
    let rows = keymap_rows();
    let hits = keymap_filter(&rows, &a.settings_dialog.km_filter.text);
    let shown: Vec<&KmRow> = hits.iter().copied().take(60).collect();
    let t = theme::tokens();
    let mut table = col()
        .key("set-keymap-table")
        .role("table")
        .label("Actions")
        .gap(1.0)
        .w_full()
        .max_h(360.0)
        .scroll(ScrollSpec::default());
    for r in &shown {
        table = table.child(
            row()
                .key(format!("set-km-{}", r.id))
                .role("row")
                .label(r.title.to_string())
                .w_full()
                .h(22.0)
                .gap(8.0)
                .items_center()
                .px(6.0)
                .child(
                    text(r.title.to_string())
                        .font(kit.ty.ui)
                        .color(t.fg_strong)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .label(r.title.to_string()),
                )
                .child(
                    text(r.id.to_string())
                        .font(kit.ty.small)
                        .color(t.fg_subtle)
                        .w(260.0)
                        .shrink()
                        .truncate()
                        .label(r.id.to_string()),
                )
                .child(
                    text(r.chord.to_string())
                        .font(kit.ty.ui)
                        .color(t.fg_secondary)
                        .w(150.0)
                        .shrink()
                        .label(r.chord.to_string()),
                ),
        );
    }
    let modified = live_value(a, sc, "keymapOverrides").as_object().map(|m| m.len()).unwrap_or(0);
    out.push(section(
        kit,
        "set-keymap-sec",
        "Keymap",
        vec![
            choice_line(kit, "set-keymap-pick", "Keymap:", "Keymap", KEYMAPS, &cur, move |app, v| {
                // KeymapPage rule: the preset is a GLOBAL key; overrides re-base onto it.
                stage_current(app, "keymap", Json::String(v.to_string()));
                app.pending_keymap = Some(v.to_string());
            }),
            TextInput::new(&a.settings_dialog.km_filter)
                .label("Search actions")
                .placeholder("Search actions")
                .plain()
                .width(Some(280.0))
                .on_edit(|app: &mut App| &mut app.settings_dialog.km_filter)
                .build(kit)
                .key("set-keymap-filter"),
            text(format!("{} of {} actions", shown.len(), hits.len()))
                .key("set-keymap-count")
                .font(kit.ty.small)
                .color(t.fg_subtle)
                .label("action count"),
            text(modified_note(modified))
                .key("set-keymap-modified")
                .font(kit.ty.small)
                .color(t.fg_subtle)
                .label(modified_note(modified)),
            table,
            Button::new("Restore Defaults")
                .variant(ButtonVariant::Ghost)
                .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                    stage_current(app, "keymapOverrides", Json::Object(Default::default()));
                })
                .build(kit)
                .key("set-keymap-restore"),
        ],
    ));
}

fn page_vcs_parent(_a: &App, kit: &Kit, out: &mut Vec<El>) {
    // Group page: description + child link list (GroupPage, SettingsDialog.tsx:72-90).
    let t = theme::tokens();
    let kids: Vec<Page> = pages().into_iter().filter(|p| p.id.starts_with("vcs.") && p.id != "vcs").collect();
    out.push(
        col()
            .key("set-vcs")
            .role("group")
            .label("Version Control")
            .gap(4.0)
            .w_full()
            .items_start()
            .child(
                text("Configure the settings related to version control used in your project")
                    .font(kit.ty.ui)
                    .color(t.fg_secondary)
                    .label("Version Control description"),
            )
            .children(
                kids.into_iter()
                    .map(|p| {
                        row()
                            .key(format!("set-vcs-link-{}", p.id))
                            .role("button")
                            .label(p.title.to_string())
                            .h(22.0)
                            .w_full()
                            .px(6.0)
                            .radius(4.0)
                            .hover(t.bg_toolbar_hover)
                            .child(text(p.title.to_string()).font(kit.ty.ui).color(t.link).label(p.title.to_string()))
                            .on_press(move |app: &mut App, _tx: &mut rune::Tx| {
                                app.settings_dialog.select_page(p.id);
                                sync_fields(app);
                            })
                    })
                    .collect::<Vec<El>>(),
            ),
    );
}

fn page_commit(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-vcscommit-sec",
        "Commit",
        vec![
            toggle_line(
                kit,
                "set-nonmodal",
                "Use non-modal commit interface",
                live_bool(a, sc, "vcs.commit.nonModal", true),
                Some("When off, Local Changes and Stash are tabs of the Git tool window and Commit opens a dialog."),
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.nonModal", true);
                    stage_current(app, "vcs.commit.nonModal", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-clearinitial",
                "Clear initial commit message",
                live_bool(a, sc, "vcs.commit.clearInitialMessage", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.clearInitialMessage", false);
                    stage_current(app, "vcs.commit.clearInitialMessage", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-inspect-sec",
        "Commit Message Inspections",
        vec![
            toggle_line(
                kit,
                "set-blankline",
                "Blank line between subject and body",
                live_bool(a, sc, "vcs.commit.blankLineAfterSubject", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.blankLineAfterSubject", true);
                    stage_current(app, "vcs.commit.blankLineAfterSubject", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-limitsubject",
                "Limit subject line",
                live_bool(a, sc, "vcs.commit.limitSubject", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.limitSubject", true);
                    stage_current(app, "vcs.commit.limitSubject", Json::Bool(!on));
                },
            ),
            number_line(
                a,
                kit,
                "set-subject-limit",
                "Subject limit",
                "vcs.commit.subjectLimit",
                "characters",
                1.0,
                500.0,
            ),
            toggle_line(
                kit,
                "set-limitbody",
                "Limit body line",
                live_bool(a, sc, "vcs.commit.limitBody", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.limitBody", false);
                    stage_current(app, "vcs.commit.limitBody", Json::Bool(!on));
                },
            ),
            number_line(a, kit, "set-body-limit", "Body limit", "vcs.commit.bodyLimit", "characters", 1.0, 500.0),
            toggle_line(
                kit,
                "set-rightmargin",
                "Show right margin",
                live_bool(a, sc, "vcs.commit.showRightMargin", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.showRightMargin", true);
                    stage_current(app, "vcs.commit.showRightMargin", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-wrapmargin",
                "Wrap when typing reaches right margin",
                live_bool(a, sc, "vcs.commit.wrapAtMargin", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.wrapAtMargin", false);
                    stage_current(app, "vcs.commit.wrapAtMargin", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-checks-sec",
        "Commit Checks",
        vec![
            toggle_line(
                kit,
                "set-analyze",
                "Analyze code",
                live_bool(a, sc, "vcs.commit.analyzeCode", true),
                Some("Reports errors and warnings from language servers."),
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.analyzeCode", true);
                    stage_current(app, "vcs.commit.analyzeCode", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-checktodo",
                "Check TODO",
                live_bool(a, sc, "vcs.commit.checkTodo", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.checkTodo", true);
                    stage_current(app, "vcs.commit.checkTodo", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-reformat-check",
                "Reformat code",
                live_bool(a, sc, "vcs.commit.reformat", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.reformat", false);
                    stage_current(app, "vcs.commit.reformat", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-optimize",
                "Optimize imports",
                live_bool(a, sc, "vcs.commit.optimizeImports", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.optimizeImports", false);
                    stage_current(app, "vcs.commit.optimizeImports", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-cleanup",
                "Cleanup",
                live_bool(a, sc, "vcs.commit.cleanup", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.commit.cleanup", false);
                    stage_current(app, "vcs.commit.cleanup", Json::Bool(!on));
                },
            ),
        ],
    ));
}

fn page_confirmation(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-conf-sec",
        "Confirmation",
        vec![
            choice_line(
                kit,
                "set-oncreate",
                "When files are created",
                "When files are created",
                CREATE_CHOICES,
                &live_str(a, sc, "vcs.confirmation.onCreate", "ask"),
                move |app, v| stage_current(app, "vcs.confirmation.onCreate", Json::String(v.to_string())),
            ),
            choice_line(
                kit,
                "set-ondelete",
                "When files are deleted",
                "When files are deleted",
                DELETE_CHOICES,
                &live_str(a, sc, "vcs.confirmation.onDelete", "ask"),
                move |app, v| stage_current(app, "vcs.confirmation.onDelete", Json::String(v.to_string())),
            ),
            toggle_line(
                kit,
                "set-showupdate",
                "Show options before Update",
                live_bool(a, sc, "vcs.confirmation.showUpdateOptions", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.confirmation.showUpdateOptions", true);
                    stage_current(app, "vcs.confirmation.showUpdateOptions", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-confdrop",
                "Ask for confirmation to drop commits",
                live_bool(a, sc, "vcs.confirmation.confirmDropCommits", true),
                Some("Applicable to Git"),
                move |app| {
                    let on = live_bool(app, sc, "vcs.confirmation.confirmDropCommits", true);
                    stage_current(app, "vcs.confirmation.confirmDropCommits", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-confchanges-sec",
        "Changes",
        vec![
            toggle_line(
                kit,
                "set-dirtydirs",
                "Highlight directories that contain modified files in the Project tree",
                live_bool(a, sc, "vcs.showDirtyDirectories", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.showDirtyDirectories", false);
                    stage_current(app, "vcs.showDirtyDirectories", Json::Bool(!on));
                },
            ),
            choice_line(
                kit,
                "set-patch",
                "When patch is created",
                "When patch is created",
                PATCH_CREATED,
                &live_str(a, sc, "vcs.confirmation.onPatchCreated", "ask"),
                move |app, v| stage_current(app, "vcs.confirmation.onPatchCreated", Json::String(v.to_string())),
            ),
            toggle_line(
                kit,
                "set-histlimit",
                "Limit history to",
                live_bool(a, sc, "vcs.limitHistory", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.limitHistory", false);
                    stage_current(app, "vcs.limitHistory", Json::Bool(!on));
                },
            ),
            number_line(a, kit, "set-histrows", "rows (file history)", "vcs.historyLimit", "rows", 1.0, 100000.0),
        ],
    ));
}

fn page_mappings(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let t = theme::tokens();
    let mut table = col().key("set-mappings").role("table").label("Directory mappings").gap(1.0).w_full();
    table = table.child(
        row()
            .key("set-mappings-head")
            .w_full()
            .h(22.0)
            .gap(8.0)
            .child(text("Directory").font(kit.ty.small).color(t.fg_subtle).grow(1.0).label("Directory"))
            .child(text("VCS").font(kit.ty.small).color(t.fg_subtle).w(120.0).shrink().label("VCS")),
    );
    if !a.root_path.is_empty() {
        table = table.child(
            row()
                .key("set-mappings-row")
                .w_full()
                .h(22.0)
                .gap(8.0)
                .items_center()
                .child(icon(&icons::FOLDER, 16.0).color(t.fg_icon))
                .child(
                    text("<Project>".to_string())
                        .font(kit.ty.ui)
                        .color(t.fg_strong)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .label("<Project>"),
                )
                .child(text("Git".to_string()).font(kit.ty.ui).color(t.fg_strong).w(120.0).shrink().label("Git")),
        );
    }
    out.push(table);
}

fn issue_add(a: &mut App, pattern: &'static str, link: &'static str) {
    let sc = current_scope(a);
    let mut arr = live_value(a, sc, "vcs.issueNavigation").as_array().cloned().unwrap_or_default();
    arr.push(serde_json::json!({ "pattern": pattern, "link": link }));
    stage_current(a, "vcs.issueNavigation", Json::Array(arr));
}

fn page_issue(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let list = live_value(a, sc, "vcs.issueNavigation").as_array().cloned().unwrap_or_default();
    let t = theme::tokens();
    let mut table = col().key("set-issue-table").role("table").label("Issue navigation").gap(1.0).w_full();
    for (i, e) in list.iter().enumerate() {
        let pat = e.get("pattern").and_then(Json::as_str).unwrap_or("").to_string();
        let link = e.get("link").and_then(Json::as_str).unwrap_or("").to_string();
        table = table.child(
            row()
                .key(format!("set-issue-{i}"))
                .w_full()
                .h(22.0)
                .gap(8.0)
                .items_center()
                .child(text(pat.clone()).font(kit.ty.ui).color(t.fg_strong).grow(1.0).min_w(0.0).truncate().label(pat))
                .child(
                    text(link.clone())
                        .font(kit.ty.ui)
                        .color(t.fg_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .label(link),
                ),
        );
    }
    out.push(section(
        kit,
        "set-issue-sec",
        "Issue navigation",
        vec![
            table,
            row().key("set-issue-add").gap(6.0).items_center().children(vec![
                Button::new("Add JIRA Pattern")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                        issue_add(app, "[A-Z][A-Z0-9]+-\\d+", "https://jira.example.com/browse/$0")
                    })
                    .build(kit)
                    .key("set-issue-jira"),
                Button::new("Add YouTrack Pattern")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                        issue_add(app, "[A-Z][A-Z0-9]+-\\d+", "https://youtrack.example.com/issue/$0")
                    })
                    .build(kit)
                    .key("set-issue-youtrack"),
                Button::new("Add GitHub Pattern")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                        issue_add(app, "#(\\d+)", "https://github.com/owner/repo/issues/$1")
                    })
                    .build(kit)
                    .key("set-issue-github"),
            ]),
        ],
    ));
}

fn log_flag(kit: &Kit, key: &'static str, label: &'static str, on: bool, set: fn(&mut App)) -> El {
    toggle_line(kit, key, label, on, None, move |app| set(app))
}

fn page_log(a: &App, kit: &Kit, out: &mut Vec<El>) {
    // The reference's Log page bypasses staging: options apply at once to the log-options store
    // (LogSettingsPage.tsx:2-4; localStorage openidea.vcs.logOptions). The shell's W7 blob
    // (log-options.json) IS that store — the toggles write it directly.
    let o = a.log_panel.opts;
    out.push(section(
        kit,
        "set-log-sec",
        "Log",
        vec![
            log_flag(kit, "set-log-refs", "Show only the first reference", o.compact_refs, |app| {
                app.log_panel.opts.compact_refs = !app.log_panel.opts.compact_refs;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
            log_flag(kit, "set-log-tags", "Show tag names", o.tag_names, |app| {
                app.log_panel.opts.tag_names = !app.log_panel.opts.tag_names;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
            log_flag(kit, "set-log-ts", "Show commit time rather than author time", o.commit_timestamp, |app| {
                app.log_panel.opts.commit_timestamp = !app.log_panel.opts.commit_timestamp;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
                app.log_panel.rev += 1;
            }),
            log_flag(kit, "set-log-left", "Show references on the left", o.refs_on_left, |app| {
                app.log_panel.opts.refs_on_left = !app.log_panel.opts.refs_on_left;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
            log_flag(kit, "set-log-stats", "Show lines added and deleted", o.show_line_stats, |app| {
                app.log_panel.opts.show_line_stats = !app.log_panel.opts.show_line_stats;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
                app.log_panel.rev += 1;
            }),
            text("Visible columns:").font(kit.ty.ui_medium).color(theme::tokens().fg_strong).label("Visible columns:"),
            log_flag(kit, "set-log-author", "Author", o.show_author, |app| {
                app.log_panel.opts.show_author = !app.log_panel.opts.show_author;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
            log_flag(kit, "set-log-hash", "Hash", o.show_hash, |app| {
                app.log_panel.opts.show_hash = !app.log_panel.opts.show_hash;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
            log_flag(kit, "set-log-date", "Date", o.show_date, |app| {
                app.log_panel.opts.show_date = !app.log_panel.opts.show_date;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
            log_flag(kit, "set-log-checks", "GitHub Commit Checks", o.github_checks, |app| {
                app.log_panel.opts.github_checks = !app.log_panel.opts.github_checks;
                crate::log::save_options(app.engine.config_dir(), &app.log_panel.opts);
            }),
        ],
    ));
}

fn page_shelf(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-shelf-sec",
        "Shelf",
        vec![toggle_line(
            kit,
            "set-shelf-remove",
            "Remove successfully applied files from the shelf",
            live_bool(a, sc, "vcs.shelf.removeApplied", false),
            None,
            move |app| {
                let on = live_bool(app, sc, "vcs.shelf.removeApplied", false);
                stage_current(app, "vcs.shelf.removeApplied", Json::Bool(!on));
            },
        )],
    ));
}

fn page_git(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    let detect = a.engine.vcs_detected_git().unwrap_or_default();
    let detect_hint: &'static str = "Placeholder shows the auto-detected git executable (vcs_detected_git).";
    out.push(section(
        kit,
        "set-gitpath-sec",
        "Git",
        vec![
            text_line(
                a,
                kit,
                "set-git-exec",
                "Path to Git executable",
                "vcs.git.executable",
                "git",
                320.0,
                Some(detect_hint),
            ),
            hint_line(kit, "set-git-detect", &format!("Auto-detected: {detect}")),
            Button::new("Test")
                .variant(ButtonVariant::Ghost)
                .on_press(move |app: &mut App, _tx: &mut rune::Tx| {
                    let mut path = live_str(app, sc, "vcs.git.executable", "");
                    if path.trim().is_empty() {
                        path = app.engine.vcs_detected_git().unwrap_or_default();
                    }
                    app.settings_dialog.git_test = match app.engine.vcs_git_version(&path) {
                        Ok((v, p)) => Some(format!("{v} — {p}")),
                        Err(e) => Some(format!("error: {e}")),
                    };
                })
                .build(kit)
                .key("set-git-test"),
            match a.settings_dialog.git_test.clone() {
                Some(line) => readout(kit, "set-git-testout", "Test result", line),
                None => row().key("set-git-testout-empty"),
            },
            toggle_line(
                kit,
                "set-inlineblame",
                "Show inline blame for the current line",
                live_bool(a, sc, "vcs.git.inlineBlame", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.git.inlineBlame", false);
                    stage_current(app, "vcs.git.inlineBlame", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-gitcommit-sec",
        "Commit",
        vec![
            toggle_line(
                kit,
                "set-warncrlf",
                "Warn if CRLF line separators are about to be committed",
                live_bool(a, sc, "vcs.git.warnCrlf", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.git.warnCrlf", true);
                    stage_current(app, "vcs.git.warnCrlf", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-warndetached",
                "Warn when committing in detached HEAD or during rebase",
                live_bool(a, sc, "vcs.git.warnDetachedHead", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.git.warnDetachedHead", true);
                    stage_current(app, "vcs.git.warnDetachedHead", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-signoff",
                "Sign-off commit",
                live_bool(a, sc, "vcs.git.signOff", false),
                Some("Adds a Signed-off-by trailer by default; it can still be switched per commit in Commit Options."),
                move |app| {
                    let on = live_bool(app, sc, "vcs.git.signOff", false);
                    stage_current(app, "vcs.git.signOff", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-warnlarge",
                "Warn when committing files larger than",
                live_bool(a, sc, "vcs.git.warnLargeFiles", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.git.warnLargeFiles", true);
                    stage_current(app, "vcs.git.warnLargeFiles", Json::Bool(!on));
                },
            ),
            number_line(a, kit, "set-large-mb", "MB", "vcs.git.largeFileMb", "MB", 1.0, 1024.0),
            toggle_line(
                kit,
                "set-warnbadnames",
                "Warn when committing files with names that might cause issues on other systems",
                live_bool(a, sc, "vcs.git.warnBadFileNames", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "vcs.git.warnBadFileNames", true);
                    stage_current(app, "vcs.git.warnBadFileNames", Json::Bool(!on));
                },
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-gitpush-sec",
        "Push",
        vec![
            toggle_line(kit, "set-autoupdate", "Auto-update if push of the current branch was rejected", live_bool(a, sc, "vcs.git.autoUpdateOnPushRejected", false), None, move |app| {
                let on = live_bool(app, sc, "vcs.git.autoUpdateOnPushRejected", false);
                stage_current(app, "vcs.git.autoUpdateOnPushRejected", Json::Bool(!on));
            }),
            toggle_line(kit, "set-pushdialog", "Show Push dialog for Commit and Push", live_bool(a, sc, "vcs.git.showPushDialog", false), None, move |app| {
                let on = live_bool(app, sc, "vcs.git.showPushDialog", false);
                stage_current(app, "vcs.git.showPushDialog", Json::Bool(!on));
            }),
            toggle_line(kit, "set-pushprot", "Show Push dialog only when committing to protected branches", live_bool(a, sc, "vcs.git.pushDialogOnlyProtected", false), None, move |app| {
                let on = live_bool(app, sc, "vcs.git.pushDialogOnlyProtected", false);
                stage_current(app, "vcs.git.pushDialogOnlyProtected", Json::Bool(!on));
            }),
            text_line(a, kit, "set-protected", "Protected branches", "vcs.git.protectedBranches", "main;release/*", 260.0, Some("Force push is not allowed to these branches. Separate patterns with ; (wildcards * and ? are supported).")),
        ],
    ));
    out.push(section(
        kit,
        "set-gitupdate-sec",
        "Update",
        vec![
            choice_line(
                kit,
                "set-updatemethod",
                "Update method",
                "Update method",
                UPDATE_METHODS,
                &live_str(a, sc, "vcs.git.updateMethod", "merge"),
                move |app, v| stage_current(app, "vcs.git.updateMethod", Json::String(v.to_string())),
            ),
            choice_line(
                kit,
                "set-incoming",
                "Explicitly check for incoming commits on remotes",
                "Explicitly check for incoming commits on remotes",
                INCOMING,
                &live_str(a, sc, "vcs.git.incomingCheck", "auto"),
                move |app, v| stage_current(app, "vcs.git.incomingCheck", Json::String(v.to_string())),
            ),
        ],
    ));
    out.push(section(
        kit,
        "set-gitstash-sec",
        "Stash",
        vec![toggle_line(
            kit,
            "set-combinestash",
            "Combine stashes and shelves in one tab",
            live_bool(a, sc, "vcs.git.combineStashAndShelf", false),
            None,
            move |app| {
                let on = live_bool(app, sc, "vcs.git.combineStashAndShelf", false);
                stage_current(app, "vcs.git.combineStashAndShelf", Json::Bool(!on));
            },
        )],
    ));
    out.push(section(
        kit,
        "set-gitpass-sec",
        "Passwords",
        vec![text("Saved git HTTPS credentials: the reference's git_credentials commands are absent from its own bindings (g20 row 167) — NOTE arm.").font(kit.ty.ui).color(theme::tokens().fg_subtle).label("Passwords")],
    ));
}

fn page_github(a: &App, kit: &Kit, out: &mut Vec<El>) {
    // D-64: the reference persists openidea.github.reviewDiff.v1 (localStorage) and APPLIES at
    // once — this page bypasses staging (staging.ts:219 names exactly these pages). The shell's
    // store is github_panel.review + github.json (github.rs, D-25 family).
    let on = a.github_panel.review.auto_mark_viewed;
    out.push(section(
        kit,
        "set-github-sec",
        "GitHub",
        vec![toggle_line(
            kit,
            "set-github-viewed",
            "Automatically mark opened files as viewed",
            on,
            None,
            move |app| {
                let now = app.github_panel.review.auto_mark_viewed;
                crate::github::set_review_mark_viewed(app, !now);
            },
        )],
    ));
}

fn page_editor_general(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-eg-sec",
        "General",
        vec![
            text_line(
                a,
                kit,
                "set-md-folder",
                "Image folder",
                "editor.general.markdownImageFolder",
                "assets",
                200.0,
                Some("Relative to the Markdown file."),
            ),
            text_line(
                a,
                kit,
                "set-md-pattern",
                "Image name pattern",
                "editor.general.markdownImageNamePattern",
                "{timestamp}",
                220.0,
                None,
            ),
            toggle_line(
                kit,
                "set-wheelzoom",
                "Change font size with Command+Mouse Wheel",
                live_bool(a, sc, "editor.general.wheelZoom", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.general.wheelZoom", false);
                    stage_current(app, "editor.general.wheelZoom", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-eg-dnd",
                "Enable drag-and-drop functionality in editor",
                live_bool(a, sc, "editor.general.dragAndDrop", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.general.dragAndDrop", true);
                    stage_current(app, "editor.general.dragAndDrop", Json::Bool(!on));
                },
            ),
            choice_line(
                kit,
                "set-caretscroll",
                "When caret is moved",
                "When caret is moved",
                CARET_SCROLL,
                &live_str(a, sc, "editor.general.caretScroll", "minimize"),
                move |app, v| stage_current(app, "editor.general.caretScroll", Json::String(v.to_string())),
            ),
            toggle_line(
                kit,
                "set-softwrap",
                "Soft-wrap files",
                live_bool(a, sc, "editor.softWrap", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.softWrap", true);
                    stage_current(app, "editor.softWrap", Json::Bool(!on));
                },
            ),
            text_line(
                a,
                kit,
                "set-softpatterns",
                "File patterns",
                "editor.general.softWrapFiles",
                "*.md; *.txt; *.rst; *.adoc",
                260.0,
                Some("Use ; to separate patterns. * matches every file."),
            ),
            toggle_line(
                kit,
                "set-softindent",
                "Use original line's indent for wrapped parts",
                live_bool(a, sc, "editor.general.softWrapIndent", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.general.softWrapIndent", false);
                    stage_current(app, "editor.general.softWrapIndent", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-scrollpastend",
                "Show virtual space at file bottom",
                live_bool(a, sc, "editor.general.scrollPastEnd", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.general.scrollPastEnd", false);
                    stage_current(app, "editor.general.scrollPastEnd", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-trimtrailing",
                "Remove trailing spaces on:",
                live_bool(a, sc, "files.trimTrailingWhitespace", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "files.trimTrailingWhitespace", true);
                    stage_current(app, "files.trimTrailingWhitespace", Json::Bool(!on));
                },
            ),
            choice_line(
                kit,
                "set-stripscope",
                "Strip scope",
                "Strip scope",
                &[("modified", "Modified lines"), ("all", "All lines")],
                &live_str(a, sc, "editor.general.stripTrailingScope", "modified"),
                move |app, v| stage_current(app, "editor.general.stripTrailingScope", Json::String(v.to_string())),
            ),
            toggle_line(
                kit,
                "set-keepcaret",
                "Keep trailing spaces on caret line",
                live_bool(a, sc, "editor.general.keepTrailingOnCaretLine", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.general.keepTrailingOnCaretLine", false);
                    stage_current(app, "editor.general.keepTrailingOnCaretLine", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-trimblank",
                "Remove trailing blank lines at the end of saved files",
                live_bool(a, sc, "editor.general.removeTrailingBlankLines", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.general.removeTrailingBlankLines", false);
                    stage_current(app, "editor.general.removeTrailingBlankLines", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-finalnewline",
                "Ensure every saved file ends with a line break",
                live_bool(a, sc, "files.ensureFinalNewline", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "files.ensureFinalNewline", true);
                    stage_current(app, "files.ensureFinalNewline", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-formatsave",
                "Reformat code on save",
                live_bool(a, sc, "editor.formatOnSave", false),
                Some("Runs the language server's formatter before an explicit save (Actions on Save)."),
                move |app| {
                    let on = live_bool(app, sc, "editor.formatOnSave", false);
                    stage_current(app, "editor.formatOnSave", Json::Bool(!on));
                },
            ),
        ],
    ));
}

fn page_code_editing(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-ce-sec",
        "Code Editing",
        vec![
            toggle_line(
                kit,
                "set-hl-usages",
                "Usages of element at caret",
                live_bool(a, sc, "editor.codeEditing.highlightUsages", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.codeEditing.highlightUsages", true);
                    stage_current(app, "editor.codeEditing.highlightUsages", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-hl-braces",
                "Matched brace",
                live_bool(a, sc, "editor.codeEditing.highlightBraces", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.codeEditing.highlightBraces", true);
                    stage_current(app, "editor.codeEditing.highlightBraces", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-hl-selection",
                "Occurrences of selected text",
                live_bool(a, sc, "editor.codeEditing.highlightSelection", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.codeEditing.highlightSelection", true);
                    stage_current(app, "editor.codeEditing.highlightSelection", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-qdoc-hover",
                "Show quick documentation on hover",
                live_bool(a, sc, "editor.codeEditing.quickDocOnHover", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.codeEditing.quickDocOnHover", false);
                    stage_current(app, "editor.codeEditing.quickDocOnHover", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-nexterr",
                "Next Error action considers only errors",
                live_bool(a, sc, "editor.codeEditing.nextErrorErrorsOnly", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.codeEditing.nextErrorErrorsOnly", false);
                    stage_current(app, "editor.codeEditing.nextErrorErrorsOnly", Json::Bool(!on));
                },
            ),
        ],
    ));
}

fn page_font(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-font-sec",
        "Font",
        vec![
            text_line(a, kit, "set-font-family", "Font", "editor.fontFamily", "JetBrains Mono", 220.0, None),
            number_line(a, kit, "set-font-size", "Size", "editor.fontSize", "px", 6.0, 72.0),
            number_line(a, kit, "set-font-lh", "Line height", "editor.lineHeight", "px", 8.0, 120.0),
            text_line(
                a,
                kit,
                "set-font-fallback",
                "Fallback font",
                "editor.fallbackFont",
                "None",
                200.0,
                Some("For symbols not supported by the main font"),
            ),
            toggle_line(
                kit,
                "set-ligatures",
                "Enable ligatures",
                live_bool(a, sc, "editor.ligatures", false),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.ligatures", false);
                    stage_current(app, "editor.ligatures", Json::Bool(!on));
                },
            ),
            choice_line(
                kit,
                "set-weight",
                "Main font weight",
                "Main font weight",
                FONT_WEIGHTS,
                &format!("{}", live_num(a, sc, "editor.fontWeight") as i64),
                move |app, v| {
                    stage_current(app, "editor.fontWeight", Json::Number(v.parse::<i64>().unwrap_or(400).into()))
                },
            ),
            choice_line(
                kit,
                "set-boldweight",
                "Bold font weight",
                "Bold font weight",
                FONT_WEIGHTS,
                &format!("{}", live_num(a, sc, "editor.boldFontWeight") as i64),
                move |app, v| {
                    stage_current(app, "editor.boldFontWeight", Json::Number(v.parse::<i64>().unwrap_or(700).into()))
                },
            ),
            readout(
                kit,
                "set-font-preview",
                "Preview",
                "The quick brown fox jumps over the lazy dog 0123456789".to_string(),
            ),
        ],
    ));
}

fn page_inlay(a: &App, kit: &Kit, out: &mut Vec<El>) {
    let sc = current_scope(a);
    out.push(section(
        kit,
        "set-inlay-sec",
        "Inlay Hints",
        vec![
            toggle_line(
                kit,
                "set-inlay-master",
                "Show inlay hints",
                live_bool(a, sc, "editor.inlayHints", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.inlayHints", true);
                    stage_current(app, "editor.inlayHints", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-inlay-types",
                "Types",
                live_bool(a, sc, "editor.inlay.types", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.inlay.types", true);
                    stage_current(app, "editor.inlay.types", Json::Bool(!on));
                },
            ),
            toggle_line(
                kit,
                "set-inlay-params",
                "Parameter names",
                live_bool(a, sc, "editor.inlay.parameters", true),
                None,
                move |app| {
                    let on = live_bool(app, sc, "editor.inlay.parameters", true);
                    stage_current(app, "editor.inlay.parameters", Json::Bool(!on));
                },
            ),
        ],
    ));
}

fn page_files(a: &App, kit: &Kit, out: &mut Vec<El>) {
    out.push(section(
        kit,
        "set-files-sec",
        "Ignored Files and Folders",
        vec![
            text_line(a, kit, "set-ignored", "Ignore files and folders", "files.ignoredNames", ".DS_Store; *.pyc", 360.0, Some("Names (e.g. .DS_Store, *.pyc) hidden from the project tree, navigation bar, search, indexing and Git changes. Separate patterns with ;.")),
            text_line(a, kit, "set-exclude", "Exclude patterns", "files.exclude", "**/node_modules", 360.0, Some("Glob patterns (e.g. **/dist, *.log) hidden from the project tree and skipped by search and indexing. Separate patterns with ;.")),
        ],
    ));
}

fn page_note(kit: &Kit, page: &Page, out: &mut Vec<El>) {
    let t = theme::tokens();
    out.push(
        col()
            .key(format!("set-note-{}", page.id))
            .role("group")
            .label(page.title.to_string())
            .gap(6.0)
            .w_full()
            .items_start()
            .child(text(page.title.to_string()).font(kit.ty.ui_medium).color(t.fg_strong).label(page.title.to_string()))
            .child(text("This page's controls live behind subsystems this build defers (coverage G20 row class; three-questioned).").font(kit.ty.ui).color(t.fg_subtle).label("deferred")),
    );
}

fn render_page(a: &App, kit: &Kit, page: &Page, out: &mut Vec<El>) {
    match page.id {
        "appearance" => page_appearance(a, kit, out),
        "general" => page_general(a, kit, out),
        "general.language" => page_language(a, kit, out),
        "general.dateFormats" => page_date_formats(a, kit, out),
        "general.httpProxy" => page_http_proxy(a, kit, out),
        "notifications" => page_notifications(a, kit, out),
        "keymap" => page_keymap(a, kit, out),
        "vcs" => page_vcs_parent(a, kit, out),
        "vcs.commit" => page_commit(a, kit, out),
        "vcs.confirmation" => page_confirmation(a, kit, out),
        "vcs.mappings" => page_mappings(a, kit, out),
        "vcs.issueNavigation" => page_issue(a, kit, out),
        "vcs.log" => page_log(a, kit, out),
        "vcs.shelf" => page_shelf(a, kit, out),
        "vcs.git" => page_git(a, kit, out),
        "vcs.github" => page_github(a, kit, out),
        "editor.general" => page_editor_general(a, kit, out),
        "editor.codeEditing" => page_code_editing(a, kit, out),
        "editor.font" => page_font(a, kit, out),
        "editor.inlayHints" => page_inlay(a, kit, out),
        "editor.files" => page_files(a, kit, out),
        _ => page_note(kit, page, out),
    }
}

// ---------------------------------------------------------------------------
// The card

pub const WIDTH: f32 = 980.0;
pub const SIDEBAR: f32 = 240.0;
pub const CARD_H: f32 = 720.0;

pub fn title(new_projects: bool) -> &'static str {
    if new_projects { "Settings for New Projects" } else { "Settings" }
}

fn tree_rows(a: &App, kit: &Kit, nodes: &[Node], depth: usize, out: &mut Vec<El>) {
    let t = theme::tokens();
    let dlg = &a.settings_dialog;
    let dirty = dlg.dirty_pages();
    for n in nodes {
        let sel = n.key == dlg.page_id;
        let is_dirty = n.page.as_ref().is_some_and(|p| dirty.contains(&p.id));
        out.push(
            row()
                .key(format!("settings-tree-{}", n.key))
                .role("treeitem")
                .label(n.title.clone())
                .a11y_selected(sel)
                .w_full()
                .h(24.0)
                .gap(4.0)
                .items_center()
                .pl(6.0 + depth as f32 * 14.0)
                .pr(6.0)
                .radius(4.0)
                .fill(if sel { t.bg_tree_selected } else { rune::Color::TRANSPARENT })
                .hover(t.bg_tree_hover)
                .children(if depth > 0 { vec![row().w(10.0).h(10.0).shrink()] } else { Vec::new() })
                .child(label_pill(
                    kit,
                    &format!("settings-tree-label-{}", n.key),
                    &n.title,
                    &dlg.query,
                    if is_dirty { t.accent } else { t.fg_strong },
                ))
                .on_press({
                    let key = n.key.clone();
                    move |app: &mut App, _tx: &mut rune::Tx| {
                        app.settings_dialog.select_page(&key);
                        sync_fields(app);
                    }
                }),
        );
        if !n.children.is_empty() {
            // D-71: fully expanded (no twisties); the filtered tree already prunes to matches.
            tree_rows(a, kit, &n.children, depth + 1, out);
        }
    }
}

/// The Settings card (role dialog; the reference's window chrome minus the native frame).
pub fn card(a: &App, kit: &Kit) -> Option<El> {
    if !a.settings_dialog.open {
        return None;
    }
    let dlg = &a.settings_dialog;
    let t = theme::tokens();
    let tree = build_tree(&pages());
    let filtered = if dlg.query.is_empty() { tree.clone() } else { filter_tree(&tree, &dlg.query) };
    let current = flatten(&tree).into_iter().find(|n| n.page.as_ref().is_some_and(|p| p.id == dlg.page_id))?;
    let page = current.page.clone()?;
    let scope = scope_for(dlg, &page, !a.root_path.is_empty());

    // Sidebar.
    let mut rows: Vec<El> = Vec::new();
    tree_rows(a, kit, &filtered, 0, &mut rows);
    let sidebar = col()
        .key("settings-sidebar")
        .label("Search settings")
        .w(SIDEBAR)
        .shrink()
        .h_full()
        .gap(4.0)
        .pt(8.0)
        .px(8.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(
            TextInput::new(&dlg.search)
                .label("Search settings")
                .plain()
                .width(None)
                .autofocus()
                .on_edit(|app: &mut App| &mut app.settings_dialog.search)
                .on_change(|app: &mut App, _tx: &mut rune::Tx| {
                    let q = app.settings_dialog.search.text.clone();
                    apply_query(app, &q);
                })
                .build(kit)
                .key("settings-search")
                .h(28.0)
                .w_full(),
        )
        .child(
            col()
                .key("settings-tree")
                .role("tree")
                .label("Settings pages")
                .gap(1.0)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .children(rows),
        );

    // Page body.
    let mut body: Vec<El> = Vec::new();
    render_page(a, kit, &page, &mut body);

    // Header: breadcrumb, scope switch, Reset, Back/Forward.
    let crumbs = breadcrumb(&tree, page.id).join(" › ");
    let mut head: Vec<El> =
        vec![text(crumbs.clone()).key("settings-crumb").font(kit.ty.ui_medium).color(t.fg_strong).label(crumbs)];
    let show_scope = page.project_scope && !a.root_path.is_empty() && !dlg.new_projects;
    if show_scope {
        for (label, sc) in [("Global", Scope::Global), ("This project", Scope::Project)] {
            let on = scope == sc;
            head.push(
                row()
                    .key(format!("settings-scope-{}", sc.as_str()))
                    .role("radio")
                    .label(label.to_string())
                    .checked(on)
                    .a11y_selected(on)
                    .h(20.0)
                    .px(8.0)
                    .shrink()
                    .radius(4.0)
                    .fill(if on { t.bg_selected } else { rune::Color::TRANSPARENT })
                    .child(text(label.to_string()).font(kit.ty.ui).color(t.fg_strong).label(label.to_string()))
                    .on_press(move |app: &mut App, _tx: &mut rune::Tx| {
                        app.settings_dialog.scopes.insert(page.id.to_string(), sc);
                        sync_fields(app);
                    }),
            );
        }
    }
    if scope == Scope::Project {
        head.push(hint_line(
            kit,
            "settings-scope-note",
            "Saved to .gitrune/settings.toml in this project; overrides the global value.",
        ));
    }
    if dlg.new_projects {
        head.push(hint_line(
            kit,
            "settings-global-note",
            "Saved to the global settings: used by new projects and by projects without their own value.",
        ));
    }
    if dlg.dirty_pages().contains(&page.id) {
        head.push(
            row()
                .key("settings-reset")
                .role("button")
                .label("Reset")
                .h(20.0)
                .px(8.0)
                .shrink()
                .radius(4.0)
                .hover(t.bg_toolbar_hover)
                .child(text("Reset".to_string()).font(kit.ty.ui).color(t.link).label("Reset"))
                .on_press(move |app: &mut App, _tx: &mut rune::Tx| {
                    app.settings_dialog.reset_page(page.id);
                    sync_fields(app);
                }),
        );
    }
    head.push(
        row()
            .key("settings-history")
            .gap(2.0)
            .shrink()
            .child(
                IconButton::new(&icons::ARROW_LEFT)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .label("Back")
                    .help("Back")
                    .disabled(!dlg.can_back())
                    .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                        app.settings_dialog.back();
                        sync_fields(app);
                    })
                    .build(kit)
                    .key("settings-back"),
            )
            .child(
                IconButton::new(&icons::ARROW_RIGHT)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .label("Forward")
                    .help("Forward")
                    .disabled(!dlg.can_forward())
                    .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                        app.settings_dialog.forward();
                        sync_fields(app);
                    })
                    .build(kit)
                    .key("settings-forward"),
            ),
    );

    let pending = !dlg.pending(&global_base_json(a), &effective_json(a)).is_empty();
    let mut footer: Vec<El> = Vec::new();
    if let Some(err) = &dlg.error {
        footer.push(
            row()
                .key("settings-error")
                .role("status")
                .gap(6.0)
                .items_center()
                .child(icon(&icons::STATUS_ERROR, 14.0).color(t.danger))
                .child(
                    text(format!("Could not save: {err}"))
                        .font(kit.ty.ui)
                        .color(t.danger)
                        .label(format!("Could not save: {err}")),
                ),
        );
    }
    footer.push(row().grow(1.0).min_w(0.0));
    footer.push(
        theme::dialog_button("OK")
            .variant(ButtonVariant::Submit)
            .on_press(|app: &mut App, _tx: &mut rune::Tx| ok(app))
            .build(kit)
            .key("settings-ok"),
    );
    footer.push(
        theme::dialog_button("Cancel")
            .variant(ButtonVariant::Ghost)
            .on_press(|app: &mut App, _tx: &mut rune::Tx| cancel(app))
            .build(kit)
            .key("settings-cancel"),
    );
    footer.push(
        theme::dialog_button("Apply")
            .variant(ButtonVariant::Ghost)
            .disabled(!pending)
            .on_press(|app: &mut App, _tx: &mut rune::Tx| {
                apply_settings(app);
            })
            .build(kit)
            .key("settings-apply"),
    );

    Some(
        col()
            .key("settings-dialog")
            .role("dialog")
            .label(title(dlg.new_projects))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(kit.c.scrim)
            .on_press(|app: &mut App, _tx: &mut rune::Tx| cancel(app))
            .child(
                col()
                    .key("settings-card")
                    .w(WIDTH)
                    .h(CARD_H)
                    .shrink()
                    // Hotfix-14 AUDIT #10: the settings window IS a titled centered dialog →
                    // --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                    .gap(0.0)
                    .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                    .child(
                        row()
                            .key("settings-head")
                            .gap(8.0)
                            .items_center()
                            .w_full()
                            .px(16.0)
                            .pt(12.0)
                            .pb(8.0)
                            .child(
                                text(title(dlg.new_projects))
                                    .font(kit.ty.ui_medium)
                                    .color(t.fg_strong)
                                    .label(title(dlg.new_projects)),
                            )
                            .children(head),
                    )
                    .child(row().key("settings-split").w_full().grow(1.0).min_h(0.0).children(vec![
                            sidebar,
                            col()
                                .key("settings-main")
                                .grow(1.0)
                                .min_w(0.0)
                                .h_full()
                                .gap(4.0)
                                .px(16.0)
                                .items_start()
                                .child(
                                    col()
                                        .key("settings-body")
                                        .grow(1.0)
                                        .min_h(0.0)
                                        .w_full()
                                        .gap(2.0)
                                        .items_start()
                                        .scroll(ScrollSpec::default())
                                        .children(body),
                                ),
                        ]))
                    .child(
                        row()
                            .key("settings-footer")
                            .gap(8.0)
                            .items_center()
                            .w_full()
                            .px(16.0)
                            .pt(8.0)
                            .pb(12.0)
                            .children(footer),
                    ),
            ),
    )
}

// ---------------------------------------------------------------------------
// Tests

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let a = App::new(dir.path().to_path_buf());
        (dir, a)
    }

    #[test]
    fn w13_tree_roots_match_the_reference() {
        let tree = build_tree(&pages());
        let roots: Vec<String> = tree.iter().map(|n| n.key.clone()).collect();
        assert_eq!(
            roots,
            vec![
                group_key(APPEARANCE_GROUP),
                "keymap".to_string(),
                group_key(EDITOR_GROUP),
                group_key(SECURITY_GROUP),
                "vcs".to_string()
            ]
        );
        let ab = &tree[0];
        let kids: Vec<String> = ab.children.iter().map(|n| n.key.clone()).collect();
        assert_eq!(
            kids,
            vec!["appearance".to_string(), "general".to_string(), "notifications".to_string()],
            "group order = member order"
        );
    }

    #[test]
    fn w13_tree_nests_dotted_ids() {
        let tree = build_tree(&pages());
        let general = flatten(&tree).into_iter().find(|n| n.key == "general").expect("general");
        let kids: Vec<String> = general.children.iter().map(|n| n.key.clone()).collect();
        assert_eq!(
            kids,
            vec!["general.language".to_string(), "general.dateFormats".to_string(), "general.httpProxy".to_string()]
        );
        let eg = flatten(&tree).into_iter().find(|n| n.key == "editor.general").expect("editor.general");
        assert_eq!(eg.children.len(), 11, "autoImport..stickyLines nest under editor.general");
        let vcs = tree.iter().find(|n| n.key == "vcs").expect("vcs root");
        let vcs_kids: Vec<String> = vcs.children.iter().map(|n| n.key.clone()).collect();
        assert_eq!(
            vcs_kids,
            vec![
                "vcs.commit".to_string(),
                "vcs.confirmation".to_string(),
                "vcs.mappings".to_string(),
                "vcs.issueNavigation".to_string(),
                "vcs.log".to_string(),
                "vcs.shelf".to_string(),
                "vcs.git".to_string(),
                "vcs.github".to_string()
            ]
        );
    }

    #[test]
    fn w13_breadcrumb_and_ancestors() {
        let tree = build_tree(&pages());
        let b = breadcrumb(&tree, "general.dateFormats");
        assert_eq!(b, vec![APPEARANCE_GROUP, "System Settings", "Date Formats"]);
        let a = ancestor_keys(&tree, "general.dateFormats");
        assert_eq!(a, vec![group_key(APPEARANCE_GROUP), "general".to_string()]);
    }

    #[test]
    fn w13_search_requires_every_term() {
        let tree = build_tree(&pages());
        let f = filter_tree(&tree, "executable");
        let keys: Vec<String> = flatten(&f).iter().map(|n| n.key.clone()).collect();
        assert!(keys.iter().any(|k| k == "vcs.git"), "option label match");
        assert!(keys.iter().any(|k| k == "vcs"), "ancestor kept");
        assert!(!keys.iter().any(|k| k == "appearance"));
        let f2 = filter_tree(&tree, "date 24-hour");
        assert!(flatten(&f2).iter().any(|n| n.key == "general.dateFormats"), "both terms hit the same page");
        let f3 = filter_tree(&tree, "zzzz");
        assert!(flatten(&f3).is_empty());
    }

    #[test]
    fn w13_search_path_and_first_page() {
        let tree = build_tree(&pages());
        // "editor font" matches through the combined title path.
        let f = filter_tree(&tree, "editor font");
        assert!(flatten(&f).iter().any(|n| n.key == "editor.font"));
        let f2 = filter_tree(&tree, "compact");
        assert_eq!(first_page(&f2).as_deref(), Some("appearance"));
    }

    #[test]
    fn w13_highlight_indices() {
        let hits = highlight_indices("Reopen projects", "reopen").expect("some hits");
        assert_eq!(hits, (0..6).collect::<Vec<_>>());
        assert!(highlight_indices("abc", "zz").is_none());
        assert!(highlight_indices("abc", "").is_none());
    }

    #[test]
    fn w13_stage_reverts_equal_to_base() {
        let base = serde_json::json!({ "appearance": { "theme": "light" } });
        let mut d = SettingsDialog::default();
        d.stage(&base, Scope::Global, "appearance.theme", Json::String("dark".into()), "appearance");
        assert_eq!(d.staged.len(), 1);
        d.stage(&base, Scope::Global, "appearance.theme", Json::String("light".into()), "appearance");
        assert!(d.staged.is_empty(), "value back to base drops the entry");
        d.stage(&base, Scope::Project, "appearance.theme", Json::String("dark".into()), "appearance");
        assert_eq!(d.staged.len(), 1);
        assert_eq!(d.dirty_pages(), vec!["appearance"]);
    }

    #[test]
    fn w13_apply_order_is_global_then_key() {
        let changes = vec![
            StagedChange { scope: Scope::Project, key: "vcs.x".into(), value: Json::Bool(true), page: "vcs" },
            StagedChange { scope: Scope::Global, key: "zzz".into(), value: Json::Bool(true), page: "general" },
            StagedChange { scope: Scope::Global, key: "aaa".into(), value: Json::Bool(true), page: "general" },
        ];
        let order = SettingsDialog::apply_order(&changes);
        let keys: Vec<(&str, &str)> = order.iter().map(|c| (c.scope.as_str(), c.key.as_str())).collect();
        assert_eq!(keys, vec![("global", "aaa"), ("global", "zzz"), ("project", "vcs.x")]);
    }

    #[test]
    fn w13_live_value_prefers_staged() {
        let base = serde_json::json!({ "general": { "confirmExit": true } });
        let mut d = SettingsDialog::default();
        assert_eq!(d.live(&base, Scope::Global, "general.confirmExit"), Json::Bool(true));
        d.stage(&base, Scope::Global, "general.confirmExit", Json::Bool(false), "general");
        assert_eq!(d.live(&base, Scope::Global, "general.confirmExit"), Json::Bool(false));
        assert_eq!(d.live(&base, Scope::Project, "general.confirmExit"), Json::Bool(true), "other scope unaffected");
    }

    #[test]
    fn w13_reset_page_scoped() {
        let base = Json::Null;
        let mut d = SettingsDialog::default();
        d.stage(&base, Scope::Global, "appearance.theme", Json::String("dark".into()), "appearance");
        d.stage(&base, Scope::Global, "general.confirmExit", Json::Bool(false), "general");
        d.reset_page("appearance");
        assert_eq!(d.staged.len(), 1);
        assert_eq!(d.staged[0].key, "general.confirmExit");
    }

    #[test]
    fn w13_history_back_forward() {
        let mut d = SettingsDialog::default();
        d.select_page("keymap");
        d.select_page("general");
        assert!(d.can_back());
        d.back();
        assert_eq!(d.page_id, "keymap");
        d.back();
        assert_eq!(d.page_id, "appearance");
        assert!(!d.can_back());
        d.forward();
        assert_eq!(d.page_id, "keymap");
        d.select_page("notifications");
        assert!(!d.can_forward(), "picking truncates forward");
    }

    #[test]
    fn w13_notification_groups_default_not_persisted() {
        let empty: BTreeMap<String, (String, bool)> = BTreeMap::new();
        let m = groups_update(&empty, "vcs", Some("none"), None);
        assert_eq!(m["vcs"], ("none".to_string(), true));
        let m2 = groups_update(&m, "vcs", Some("balloon"), None);
        assert!(!m2.contains_key("vcs"), "default pair deletes the entry");
        let m3 = groups_update(&empty, "system", None, Some(false));
        let json = groups_json(&m3);
        let back = groups_from(&json);
        assert_eq!(back["system"], ("balloon".to_string(), false));
    }

    #[test]
    fn w13_keymap_table_and_search() {
        let rows = keymap_rows();
        assert_eq!(rows.len(), crate::menutable::KEYMAP_G17.len(), "table = the g17 ledger");
        let hits = keymap_filter(&rows, "commit");
        assert!(hits.iter().any(|r| r.id == "vcs.commit"), "'commit' finds Commit…");
        let by_chord = keymap_filter(&rows, "Ctrl+K");
        assert!(by_chord.iter().any(|r| r.chord == "Ctrl+K"));
        assert!(keymap_filter(&rows, "zzz-nothing").is_empty());
        assert_eq!(modified_note(1), "1 modified action");
        assert_eq!(modified_note(0), "0 modified actions");
    }

    #[test]
    fn w13_stage_apply_persists_roundtrip() {
        let (_d, mut a) = tmp_app();
        open(&mut a, Some("general"), false);
        stage_current(&mut a, "general.reopenLastProject", Json::Bool(false));
        assert_eq!(a.settings_dialog.staged.len(), 1);
        assert!(apply_settings(&mut a), "apply lands");
        let raw = std::fs::read_to_string(a.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(raw.contains("reopenLastProject = false"), "persisted: {raw}");
        assert!(!a.settings.general.reopen_last_project);
        assert!(a.settings_dialog.staged.is_empty(), "staged drains on success");
        // A fresh Engine (simulated restart) reads the same file back.
        let b = crate::engine::Engine::new(a.engine.config_dir().to_path_buf());
        assert!(!b.settings_get_global().general.reopen_last_project, "launch sees the toggle");
    }

    #[test]
    fn w13_ok_applies_then_closes() {
        let (_d, mut a) = tmp_app();
        open(&mut a, Some("general"), false);
        stage_current(&mut a, "general.confirmExit", Json::Bool(false));
        ok(&mut a);
        assert!(!a.settings_dialog.open, "OK closed after everything saved");
        let raw = std::fs::read_to_string(a.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(raw.contains("confirmExit = false"), "landed: {raw}");
    }

    #[test]
    fn w13_cancel_discards_staged() {
        let (_d, mut a) = tmp_app();
        open(&mut a, None, false);
        stage_current(&mut a, "appearance.theme", Json::String("dark".into()));
        cancel(&mut a);
        assert!(!a.settings_dialog.open);
        assert!(a.settings_dialog.staged.is_empty());
        let raw = std::fs::read_to_string(a.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(!raw.contains("theme"), "Cancel wrote nothing: {raw}");
    }

    #[test]
    fn w13_apply_error_keeps_earlier_writes() {
        let (_d, mut a) = tmp_app();
        open(&mut a, Some("general"), false);
        stage_current(&mut a, "general.confirmExit", Json::Bool(false));
        let base = global_base_json(&a);
        a.settings_dialog.stage(&base, Scope::Global, "no.such.key", Json::Bool(true), "general");
        assert!(!apply_settings(&mut a), "apply reports failure");
        let err = a.settings_dialog.error.clone().expect("error set");
        assert!(err.contains("no.such.key"), "error names the key: {err}");
        // The valid key (sorted first) was KEPT (staging.ts partial-apply parity).
        let raw = std::fs::read_to_string(a.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(raw.contains("confirmExit = false"), "first write kept: {raw}");
        assert!(a.settings_dialog.staged.iter().any(|c| c.key == "no.such.key"), "failed key stays staged");
    }

    #[test]
    fn w13_escape_clears_query_then_closes() {
        let (_d, mut a) = tmp_app();
        open(&mut a, None, false);
        a.settings_dialog.query = "font".into();
        assert!(escape(&mut a));
        assert!(a.settings_dialog.open, "first Escape only cleared the query");
        assert!(a.settings_dialog.query.is_empty());
        assert!(escape(&mut a));
        assert!(!a.settings_dialog.open, "second Escape = Cancel");
    }

    #[test]
    fn w13_project_scope_writes_the_project_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = App::new(dir.path().to_path_buf());
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let out = std::process::Command::new("git")
            .args(["-c", "core.autocrlf=false", "init", "-q", "-b", "main"])
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "git init: {}", String::from_utf8_lossy(&out.stderr));
        crate::app::open_project(&mut a, &repo);
        assert!(!a.root_path.is_empty(), "root_path set");
        open(&mut a, Some("vcs.commit"), false);
        let page = page_by_id("vcs.commit");
        assert!(page.project_scope, "g20: vcs.commit is projectScope");
        a.settings_dialog.scopes.insert("vcs.commit".to_string(), Scope::Project);
        assert_eq!(scope_for(&a.settings_dialog, &page, true), Scope::Project);
        stage_current(&mut a, "vcs.commit.nonModal", Json::Bool(false));
        assert!(apply_settings(&mut a));
        let raw = std::fs::read_to_string(ide_core::project_dir::path(&repo, "settings.toml")).unwrap_or_default();
        assert!(raw.contains("nonModal = false"), "project file: {raw}");
        // The GLOBAL file was NOT touched by the project-scope write.
        let g = std::fs::read_to_string(a.engine.config_dir().join("settings.toml")).unwrap_or_default();
        assert!(!g.contains("nonModal"), "global untouched: {g}");
    }

    #[test]
    fn w13_scope_switch_gating() {
        let page = page_by_id("general");
        let d = SettingsDialog::default();
        // "general" is NOT projectScope (behavior.tsx): no switch even with a project.
        assert!(!page.project_scope);
        assert_eq!(scope_for(&d, &page, true), Scope::Global);
        let git = page_by_id("vcs.git");
        assert!(git.project_scope, "g20: vcs.git is projectScope");
        let mut e = SettingsDialog::default();
        e.scopes.insert("vcs.git".to_string(), Scope::Project);
        assert_eq!(scope_for(&e, &git, false), Scope::Global, "no project -> global");
        assert_eq!(scope_for(&e, &git, true), Scope::Project);
        e.new_projects = true;
        assert_eq!(scope_for(&e, &git, true), Scope::Global, "newProjects forces global");
    }

    #[test]
    fn w13_page_tree_covers_the_g20_pages() {
        let ids: Vec<&str> = pages().iter().map(|p| p.id).collect();
        for want in [
            "appearance",
            "general",
            "general.language",
            "general.dateFormats",
            "general.httpProxy",
            "notifications",
            "keymap",
            "editor.general",
            "editor.general.autoImport",
            "editor.general.stickyLines",
            "editor.codeEditing",
            "editor.font",
            "editor.colorScheme",
            "editor.files",
            "editor.inlayHints",
            "vcs",
            "vcs.commit",
            "vcs.confirmation",
            "vcs.mappings",
            "vcs.issueNavigation",
            "vcs.log",
            "vcs.shelf",
            "vcs.git",
            "vcs.github",
            "projectTrust",
        ] {
            assert!(ids.contains(&want), "missing page {want}");
        }
        // The seven dynamic scheme language pages nest under editor.colorScheme.
        let tree = build_tree(&pages());
        let cs = flatten(&tree).into_iter().find(|n| n.key == "editor.colorScheme").expect("colorScheme");
        assert_eq!(cs.children.len(), 10, "general, language-defaults, debugger + 7 languages");
    }

    #[test]
    fn w13_reopen_toggle_drives_launch_gate() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = App::new(dir.path().to_path_buf());
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let _ = std::process::Command::new("git")
            .args(["-c", "core.autocrlf=false", "init", "-q", "-b", "main"])
            .current_dir(&repo)
            .output()
            .unwrap();
        a.engine.open_project(&repo).unwrap();
        a.recents = a.engine.recent_projects();
        assert!(!a.recents.is_empty(), "open_project recorded the recent");
        // Toggle off -> the launch gate refuses; toggle on -> it reopens the newest recent.
        open(&mut a, Some("general"), false);
        stage_current(&mut a, "general.reopenLastProject", Json::Bool(false));
        assert!(apply_settings(&mut a));
        assert!(!a.settings.general.reopen_last_project, "snapshot refreshed");
        assert!(!crate::app::reopen_gate(&a), "gate closed");
        open(&mut a, Some("general"), false);
        stage_current(&mut a, "general.reopenLastProject", Json::Bool(true));
        assert!(apply_settings(&mut a));
        assert!(crate::app::reopen_gate(&a), "gate open with a recent to reopen");
    }

    #[test]
    fn w13_proxy_kind_moves_default_port() {
        let (_d, mut a) = tmp_app();
        open(&mut a, Some("general.httpProxy"), false);
        let base = snapshot_json(&a, Scope::Global);
        assert_eq!(get_at(&base, "proxy.port"), Json::Number(80.into()), "engine default");
        stage_current(&mut a, "proxy.kind", Json::String("socks".into()));
        stage_current(&mut a, "proxy.port", Json::Number(1080.into()));
        assert_eq!(a.settings_dialog.live(&base, Scope::Global, "proxy.port"), Json::Number(1080.into()));
    }

    #[test]
    fn w13_clamp_number_discipline() {
        assert_eq!(clamp_number(5.0, 10.0, 18.0, 13.0), 10.0);
        assert_eq!(clamp_number(99.0, 10.0, 18.0, 13.0), 18.0);
        assert_eq!(clamp_number(f64::NAN, 10.0, 18.0, 13.0), 13.0);
        assert_eq!(clamp_number(13.6, 10.0, 18.0, 13.0), 14.0);
    }

    // W13 FIX (group-row crash, `page exists` at page_by_id): a tree group folder is a
    // container, so its synthesized `group:<title>` key must never become the current page.

    #[test]
    fn w13fix_group_key_not_selectable() {
        let mut d = SettingsDialog::default();
        let before = d.page_id.clone();
        let back_before = d.can_back();
        let history_before = d.history.clone();
        let at_before = d.history_at;
        d.select_page(&group_key(APPEARANCE_GROUP));
        assert_eq!(d.page_id, before, "a group row is inert: page_id unchanged");
        assert_eq!(d.can_back(), back_before, "no phantom history entry");
        assert_eq!(d.history, history_before, "history untouched");
        assert_eq!(d.history_at, at_before, "history cursor untouched");
        // A group key is not a page id at all (the same set page_by_id_opt resolves).
        assert!(pages().iter().all(|p| p.id != group_key(APPEARANCE_GROUP)));
        // The dialog still renders its default page.
        assert_eq!(resolved_page(&d.page_id).map(|p| p.id), Some("appearance"));
    }

    #[test]
    fn w13fix_every_group_key_inert() {
        let groups: Vec<String> = flatten(&build_tree(&pages()))
            .into_iter()
            .filter(|n| n.page.is_none())
            .map(|n| n.key.clone())
            .collect();
        assert!(!groups.is_empty(), "the tree does synthesize group folders");
        for g in &groups {
            let mut d = SettingsDialog::default();
            let before = d.page_id.clone();
            d.select_page(g);
            assert_eq!(&d.page_id, &before, "group key {g} must not be selectable");
            assert!(d.history.is_empty(), "group key {g} wrote history");
            // And from a non-default page too (no path where it lands in page_id).
            d.select_page("keymap");
            let mid = d.page_id.clone();
            d.select_page(g);
            assert_eq!(d.page_id, mid, "group key {g} hijacked a real page");
            assert_eq!(&d.history[d.history_at], "keymap", "history top stays real");
        }
        // An unknown id is rejected by the same guard.
        let mut d = SettingsDialog::default();
        d.select_page("no-such-page");
        assert_eq!(d.page_id, "appearance", "unknown ids are inert too");
    }

    #[test]
    fn w13fix_current_scope_safe_after_forced_group() {
        let (_d, mut a) = tmp_app();
        open(&mut a, None, false);
        // Bypass select_page: the guard alone must not be what keeps the app alive.
        a.settings_dialog.page_id = "group:Xyz".to_string();
        let sc = current_scope(&a);
        assert!(matches!(sc, Scope::Global | Scope::Project), "current_scope returned {sc:?}");
        assert_eq!(sc, Scope::Global, "fallback page = appearance (not projectScope)");
        // stage_current resolves the same fallback page instead of panicking.
        stage_current(&mut a, "appearance.zoom", Json::Number(120.into()));
        let staged = a.settings_dialog.staged.clone();
        assert_eq!(staged.len(), 1, "the edit landed against the fallback page");
        assert_eq!(staged[0].page, "appearance", "staged owner is a real page");
        // The tree card finds a page to render for the bogus id (never a hard exit).
        assert_eq!(resolved_page(&a.settings_dialog.page_id).map(|p| p.id), Some("appearance"));
    }
}
