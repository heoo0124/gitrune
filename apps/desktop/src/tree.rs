//! V5 W3: the project-tree data layer (gap G4), ported function-for-function from the
//! reference's pure model `src/features/project-tree/model.ts` + its VCS decoration model
//! `src/features/vcs/model.ts` + the name filter `src/platform/ignoredNames.ts`. No React, no
//! IPC, no rune widgets: the listings arrive as [`Entry`] views of `fs_read_dir` results, the
//! tree comes out as rows, and every rule the reference applies client-side is applied here
//! (dirs-first/natural sort, hidden/ignored filters, Compact Middle Packages chains, folder
//! colour propagation, the New-placeholder row).
//!
//! Keys are the reference's node keys: a folder's own path (`model.ts:40-43`), plus the
//! `PLACEHOLDER_SUFFIX` row under the folder being created into. Paths are `/`-separated IPC
//! paths (`ide_core::ipc_path::to_ipc`, which also strips `\\?\` -?lessons §4.2).

use std::collections::HashMap;

use ide_core::ipc_path::to_ipc;
use ide_vcs::{ChangeKind, FileStatus};
use ide_vfs::{EntryKind, FileEntry};

// ---------------------------------------------------------------------------
// Options (model.ts:11-37 + store.ts:39-63 ViewOptions)

/// Tree ordering within a folder (`model.ts:27 SortKey`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Name,
    Type,
    Modified,
}

/// The view options of the Project pane. Field order and defaults mirror `ViewOptions`
/// (store.ts:39-63); the unity-only toggles exist so persisted values survive (they are only
/// rendered in unity mode, which GitRune's shell has no source for yet -?NOTE in coverage).
///
/// `to_json` / `from_json` below stand in for the reference's JSON `localStorage` blob
/// (`openidea.projectTree.options`, store.ts:124,65-69): the same camelCase field names, so a
/// persisted value round-trips the way the reference's does.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeOptions {
    /// model.ts:30 -?Unity-only, hidden outside the unity pane.
    pub show_unity_meta: bool,
    /// model.ts:31 -?Unity-only.
    pub show_unity_generated: bool,
    /// model.ts:32 `showHidden`: ignored names (`.git`, `Thumbs.db`, -? visible; dotfiles
    /// themselves are always shown (they are not "ignored names").
    pub show_hidden: bool,
    /// model.ts:33 `showExcluded` (default true): entries matched by .gitignore are hidden
    /// when false (`isVisible`, model.ts:98).
    pub show_excluded: bool,
    /// model.ts:34 `compact`: merge single-child folder chains.
    pub compact: bool,
    /// model.ts:35 `foldersFirst`.
    pub folders_first: bool,
    /// model.ts:36 `sortBy` ("name" default).
    pub sort_by: SortBy,
    /// store.ts:41 -?IDEA's "Always Select Opened File"; hides the Select Opened File
    /// toolbar button while on (HeaderActions.tsx:42,45).
    pub autoscroll_from_source: bool,
    /// store.ts:43 -?opening the selected file in the editor while navigating.
    pub autoscroll_to_source: bool,
    /// store.ts:45 -?single click opens files.
    pub single_click_open: bool,
    /// store.ts:47 -?single click toggles folders.
    pub single_click_expand: bool,
    /// store.ts:49 -?"Enable Preview Tab".
    pub preview_tab: bool,
    /// store.ts:51 -?"Show Members" (file declarations; the reference loads empty outlines -?    /// store.ts:537-539 -?so no member rows ever appear).
    pub show_members: bool,
}

impl Default for TreeOptions {
    /// `DEFAULT_VIEW_OPTIONS` (store.ts:54-63).
    fn default() -> Self {
        Self {
            show_unity_meta: false,
            show_unity_generated: false,
            show_hidden: false,
            show_excluded: true,
            compact: true,
            folders_first: true,
            sort_by: SortBy::default(),
            autoscroll_from_source: false,
            autoscroll_to_source: false,
            single_click_open: false,
            single_click_expand: false,
            preview_tab: false,
            show_members: false,
        }
    }
}

impl TreeOptions {
    /// The JSON shape of the stored options blob -?the reference's `localStorage` keys verbatim
    /// (camelCase, `openidea.projectTree.options`, store.ts:65-69,124). The shell persists this
    /// object under the settings key `plugins.projectTree.options` in the recents-dir
    /// `settings.toml` (the schema's only free-form map; NOTE in coverage vs localStorage).
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "showUnityMeta": self.show_unity_meta,
            "showUnityGenerated": self.show_unity_generated,
            "showHidden": self.show_hidden,
            "showExcluded": self.show_excluded,
            "compact": self.compact,
            "foldersFirst": self.folders_first,
            "sortBy": match self.sort_by {
                SortBy::Name => "name",
                SortBy::Type => "type",
                SortBy::Modified => "modified",
            },
            "autoscrollFromSource": self.autoscroll_from_source,
            "autoscrollToSource": self.autoscroll_to_source,
            "singleClickOpen": self.single_click_open,
            "singleClickExpand": self.single_click_expand,
            "previewTab": self.preview_tab,
            "showMembers": self.show_members,
        })
    }

    /// `storedOptions()` (store.ts:65-69): defaults merged with the stored blob; an unknown
    /// `sortBy` falls back to "name".
    pub fn from_json(value: &serde_json::Value) -> Self {
        let mut o = Self::default();
        let bit = |k: &str, f: &mut bool| {
            if let Some(v) = value.get(k).and_then(|x| x.as_bool()) {
                *f = v;
            }
        };
        bit("showUnityMeta", &mut o.show_unity_meta);
        bit("showUnityGenerated", &mut o.show_unity_generated);
        bit("showHidden", &mut o.show_hidden);
        bit("showExcluded", &mut o.show_excluded);
        bit("compact", &mut o.compact);
        bit("foldersFirst", &mut o.folders_first);
        bit("autoscrollFromSource", &mut o.autoscroll_from_source);
        bit("autoscrollToSource", &mut o.autoscroll_to_source);
        bit("singleClickOpen", &mut o.single_click_open);
        bit("singleClickExpand", &mut o.single_click_expand);
        bit("previewTab", &mut o.preview_tab);
        bit("showMembers", &mut o.show_members);
        match value.get("sortBy").and_then(|x| x.as_str()) {
            Some("type") => o.sort_by = SortBy::Type,
            Some("modified") => o.sort_by = SortBy::Modified,
            _ => o.sort_by = SortBy::Name,
        }
        o
    }
}

/// The pane switcher ids/labels (`VIEW_MODES`, store.ts:74-81). The shell implements "project"
/// only; the others are spec-registered menu rows (NOTE in coverage for their panes).
pub const VIEW_MODES: &[(&str, &str)] = &[
    ("unity", "Unity"),
    ("project", "Project"),
    ("projectFiles", "Project Files"),
    ("openFiles", "Open Files"),
    ("changedFiles", "All Changed Files"),
    ("scratches", "Scratches and Consoles"),
];

/// Where the shell persists the options blob. The reference uses the browser localStorage key
/// `openidea.projectTree.options` (store.ts:124); this shell has no localStorage and the
/// settings schema rejects unknown keys (crates/ide-workspace/src/settings.rs:245), so the same
/// JSON shape lives in a sidecar file of the recents dir, beside the tool-window layout JSON -
/// declared deviation, NOTE in coverage.
pub const OPTIONS_FILE: &str = "project-tree-options.json";

/// `storedOptions()` (store.ts:65-69): the persisted blob merged over the defaults; a missing or
/// broken file yields the defaults exactly like the reference's try/catch.
pub fn read_options(dir: &std::path::Path) -> TreeOptions {
    std::fs::read_to_string(dir.join(OPTIONS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .map(|v| TreeOptions::from_json(&v))
        .unwrap_or_default()
}

/// Persists the options (setViewOption writes the whole blob back, store.ts:405-409).
pub fn write_options(dir: &std::path::Path, opts: &TreeOptions) -> std::io::Result<()> {
    std::fs::write(dir.join(OPTIONS_FILE), serde_json::to_string(&opts.to_json()).unwrap_or_default())
}

// ---------------------------------------------------------------------------
// Entries + visibility (fs_read_dir result view, model.ts:94-142)

/// One listed entry reduced to the fields the tree model reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// IPC path (`/`-separated, `\\?\` stripped).
    pub path: String,
    /// `isDirEntry` (model.ts:109): a dir, or a symlink whose size is 0 (folder target).
    pub dir: bool,
    pub symlink: bool,
    /// `.gitignore` / exclude match (dim + optional filter).
    pub ignored: bool,
    /// Exclude-settings match only (IDEA's "excluded").
    pub excluded: bool,
    pub mtime_ms: f64,
}

impl Entry {
    pub fn from_file_entry(e: &FileEntry) -> Self {
        Self {
            name: e.name.clone(),
            path: to_ipc(e.path.as_ref()),
            dir: matches!(e.kind, EntryKind::Dir) || (matches!(e.kind, EntryKind::Symlink) && e.size == 0),
            symlink: matches!(e.kind, EntryKind::Symlink),
            ignored: e.ignored,
            excluded: e.excluded,
            mtime_ms: e.mtime_ms,
        }
    }
}

/// `DEFAULT_IGNORED_NAMES` (ignoredNames.ts:5-23) -?used while no project settings are loaded;
/// the shell passes `settings.files.ignoredNames` when the user changed them (isIgnoredName
/// consults settings, ignoredNames.ts:46).
pub const DEFAULT_IGNORED_NAMES: &[&str] = &[
    "*.pyc",
    "*.pyo",
    "*.rbc",
    "*.yarb",
    "*~",
    ".DS_Store",
    ".git",
    ".hg",
    ".jj",
    ".svn",
    "CVS",
    "__pycache__",
    "_svn",
    "vssver.scc",
    "vssver2.scc",
    "Thumbs.db",
    "desktop.ini",
];

/// Whether `name` matches a `files.ignoredNames` pattern (exact entry or `*`/`?` wildcard,
/// never a pattern containing `/` -?ignoredNames.ts:31-42).
pub fn is_ignored_name(name: &str, patterns: &[String]) -> bool {
    let pats: Vec<&str> = patterns.iter().map(|p| p.as_str()).collect();
    let pats: &[&str] = if pats.is_empty() { DEFAULT_IGNORED_NAMES } else { &pats };
    pats.iter().any(|raw| {
        let n = raw.trim();
        if n.is_empty() || n.contains('/') {
            return false;
        }
        if !n.contains('*') && !n.contains('?') {
            return n == name;
        }
        glob_match(n, name)
    })
}

/// Whole-string glob with `*` and `?` (the reference compiles these to `^-?` regexes,
/// ignoredNames.ts:35-41; `s` flag -?`*` spans everything, which for single names = any chars).
fn glob_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            ti = mark + 1;
            mark = ti;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

/// `isVisible` (model.ts:94-100), minus the unity branch (no unity pane in this shell).
pub fn is_visible(e: &Entry, opts: &TreeOptions, ignored_names: &[String]) -> bool {
    if is_ignored_name(&e.name, ignored_names) {
        return opts.show_hidden;
    }
    if !opts.show_excluded && e.ignored {
        return false;
    }
    true
}

/// `compareNames` (model.ts:104-106): numeric-aware, base-sensitivity collation -?the same
/// order the backend sorts with (`ide_vfs::natural_cmp`), so a re-sort never disagrees.
pub fn compare_names(a: &str, b: &str) -> std::cmp::Ordering {
    ide_vfs::natural_cmp(a, b)
}

/// `sortEntries` (model.ts:116-135): folders first, then name / extension / newest-mtime,
/// each falling back to the name collation.
pub fn sort_entries(entries: &[Entry], folders_first: bool, sort_by: SortBy) -> Vec<Entry> {
    let mut out = entries.to_vec();
    out.sort_by(|a, b| {
        if folders_first {
            let d = b.dir.cmp(&a.dir);
            if d != std::cmp::Ordering::Equal {
                return d;
            }
        }
        match sort_by {
            SortBy::Type => {
                let t = compare_names(extension_of(&a.name), extension_of(&b.name));
                if t != std::cmp::Ordering::Equal {
                    return t;
                }
            }
            SortBy::Modified => {
                let m = b.mtime_ms.partial_cmp(&a.mtime_ms).unwrap_or(std::cmp::Ordering::Equal);
                if m != std::cmp::Ordering::Equal {
                    return m;
                }
            }
            SortBy::Name => {}
        }
        compare_names(&a.name, &b.name)
    });
    out
}

/// `extensionOf` (model.ts:111-114): text after the last dot, empty for dotfiles.
pub fn extension_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[i + 1..],
        _ => "",
    }
}

/// `visibleEntries` (model.ts:138-142): filtered (and only re-sorted when the backend's own
/// dirs-first natural order does not already match).
pub fn visible_entries(listing: &[Entry], opts: &TreeOptions, ignored_names: &[String]) -> Vec<Entry> {
    let filtered: Vec<Entry> = listing.iter().filter(|e| is_visible(e, opts, ignored_names)).cloned().collect();
    if opts.folders_first && opts.sort_by == SortBy::Name {
        filtered
    } else {
        sort_entries(&filtered, opts.folders_first, opts.sort_by)
    }
}

// ---------------------------------------------------------------------------
// Path helpers (paths.ts)

pub fn name_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

pub fn parent_of(path: &str) -> String {
    match path.rfind('/') {
        Some(i) if i > 0 => path[..i].to_string(),
        _ => "/".to_string(),
    }
}

pub fn join_path(dir: &str, name: &str) -> String {
    if name.is_empty() {
        return dir.to_string();
    }
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

pub fn is_same_or_inside(path: &str, ancestor: &str) -> bool {
    path == ancestor || is_inside(path, ancestor)
}

pub fn is_inside(path: &str, ancestor: &str) -> bool {
    path != ancestor && (path.starts_with(&format!("{ancestor}/")) || ancestor.ends_with('/') && path.starts_with(ancestor))
}

/// `relativeTo` (paths.ts:25-28): `""` for the root itself; unchanged when outside.
pub fn relative_to(root: &str, path: &str) -> String {
    if path == root {
        return String::new();
    }
    if is_inside(path, root) {
        path[root.len() + 1..].to_string()
    } else {
        path.to_string()
    }
}

// ---------------------------------------------------------------------------
// Nodes and the model (model.ts:39-66, 162-267)

/// `PLACEHOLDER_SUFFIX` (model.ts:160).
pub const PLACEHOLDER_SUFFIX: &str = "\u{0}new";

/// The kind of the inline-create placeholder row (`Placeholder`, model.ts:154-158).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewKind {
    File,
    Dir,
}

/// One tree row (a subset of `ProjectNode` with the fields this pane uses).
#[derive(Clone, Debug)]
pub struct Node {
    /// Node key: the path of a folder/file (chain head for compacted folders).
    pub key: String,
    /// Effective path (chain tail for compacted folders) -?operations target it.
    pub path: String,
    /// Folder paths merged into this node (model.ts:45).
    pub chain: Vec<String>,
    pub label: String,
    pub dir: bool,
    pub root: bool,
    pub ignored: bool,
    pub excluded: bool,
    pub symlink: bool,
    /// The inline "new file / folder" placeholder row (model.ts:55).
    pub placeholder: Option<NewKind>,
    /// Grey trailing detail text (root = tildify(path); model.ts:59).
    pub detail: Option<String>,
}

/// The derived tree (`TreeModel`, model.ts:68-75).
#[derive(Clone, Debug, Default)]
pub struct TreeModel {
    pub roots: Vec<Node>,
    pub children: HashMap<String, Vec<Node>>,
    pub by_key: HashMap<String, Node>,
    /// Any known path -?the key of the node showing it (compact chains included).
    pub key_of_path: HashMap<String, String>,
}

/// JVM-style source folders join compacted chains with `.` (model.ts:145).
fn is_package_rel(rel: &str) -> bool {
    rel.split('/').any(|seg| matches!(seg, "java" | "kotlin" | "scala" | "groovy"))
}

/// `src/main/kotlin`-style source roots end a chain (model.ts:148).
fn is_source_root(rel: &str) -> bool {
    let segs: Vec<&str> = rel.split('/').collect();
    segs.len() >= 2
        && matches!(segs[segs.len() - 2], "main" | "test")
        && matches!(segs[segs.len() - 1], "java" | "kotlin" | "scala" | "groovy")
}

/// `chainSeparator` (model.ts:150-152): `.` under a java|kotlin|scala|groovy root else `/`.
pub fn chain_separator(root: &str, head: &str) -> &'static str {
    if is_package_rel(&relative_to(root, &parent_of(head))) { "." } else { "/" }
}

/// Rebuilds the model from loaded listings -?`buildModel` (model.ts:162-267). `placeholder`
/// inserts the inline-editor row under that folder (and stops chains at it).
pub fn build_model(
    root_path: &str,
    root_name: &str,
    listings: &HashMap<String, Vec<Entry>>,
    opts: &TreeOptions,
    ignored_names: &[String],
    placeholder: Option<(&str, NewKind)>,
) -> TreeModel {
    let mut model = TreeModel::default();
    let root_node = Node {
        key: root_path.to_string(),
        path: root_path.to_string(),
        chain: vec![root_path.to_string()],
        label: root_name.to_string(),
        dir: true,
        root: true,
        ignored: false,
        excluded: false,
        symlink: false,
        placeholder: None,
        detail: None,
    };
    model.key_of_path.insert(root_path.to_string(), root_node.key.clone());
    let mut roots = vec![root_node.clone()];

    let make_node = |entry: &Entry| -> Node {
        if !entry.dir {
            return Node {
                key: entry.path.clone(),
                path: entry.path.clone(),
                chain: vec![entry.path.clone()],
                label: entry.name.clone(),
                dir: false,
                root: false,
                ignored: entry.ignored,
                excluded: entry.excluded,
                symlink: entry.symlink,
                placeholder: None,
                detail: None,
            };
        }
        let mut chain = vec![entry.path.clone()];
        let mut names = vec![entry.name.clone()];
        let mut end = entry.clone();
        if opts.compact && placeholder.is_none_or(|(p, _)| p != entry.path) {
            loop {
                if is_source_root(&relative_to(root_path, &end.path)) {
                    break;
                }
                let Some(listing) = listings.get(&end.path) else { break };
                let visible = visible_entries(listing, opts, ignored_names);
                if visible.len() != 1 {
                    break;
                }
                let only = &visible[0];
                if !only.dir || only.ignored != entry.ignored || only.excluded != entry.excluded {
                    break;
                }
                if placeholder.is_some_and(|(p, _)| p == only.path) {
                    break;
                }
                end = only.clone();
                chain.push(only.path.clone());
                names.push(only.name.clone());
            }
        }
        let label = if names.len() > 1 {
            names.join(chain_separator(root_path, &entry.path))
        } else {
            entry.name.clone()
        };
        Node {
            key: entry.path.clone(),
            path: end.path.clone(),
            chain,
            label,
            dir: true,
            root: false,
            ignored: entry.ignored,
            excluded: entry.excluded,
            symlink: entry.symlink,
            placeholder: None,
            detail: None,
        }
    };

    fn fill(
        node: &Node,
        listings: &HashMap<String, Vec<Entry>>,
        opts: &TreeOptions,
        ignored_names: &[String],
        placeholder: Option<(&str, NewKind)>,
        make_node: &dyn Fn(&Entry) -> Node,
        out: &mut TreeModel,
    ) {
        let Some(listing) = listings.get(&node.path) else { return };
        let mut kids: Vec<Node> = visible_entries(listing, opts, ignored_names).iter().map(make_node).collect();
        if let Some((parent, kind)) = placeholder {
            if parent == node.path {
                kids.insert(
                    0,
                    Node {
                        key: format!("{}{PLACEHOLDER_SUFFIX}", node.path),
                        path: node.path.clone(),
                        chain: Vec::new(),
                        label: String::new(),
                        dir: kind == NewKind::Dir,
                        root: false,
                        ignored: false,
                        excluded: false,
                        symlink: false,
                        placeholder: Some(kind),
                        detail: None,
                    },
                );
            }
        }
        for kid in kids.iter() {
            if let Some(path) = (kid.placeholder.is_none()).then(|| kid.path.clone()) {
                out.key_of_path.entry(path).or_insert_with(|| kid.key.clone());
            }
            for p in &kid.chain {
                out.key_of_path.entry(p.clone()).or_insert_with(|| kid.key.clone());
            }
        }
        out.children.insert(node.key.clone(), kids.clone());
        for kid in kids.iter() {
            out.by_key.insert(kid.key.clone(), kid.clone());
            if kid.dir && kid.placeholder.is_none() {
                fill(kid, listings, opts, ignored_names, placeholder, make_node, out);
            }
        }
    }

    fill(&root_node, listings, opts, ignored_names, placeholder, &make_node, &mut model);
    model.by_key.insert(root_node.key.clone(), root_node.clone());
    roots[0] = root_node;
    model.roots = roots;
    model
}

/// `visibleInfo` (model.ts:552-566): the flattened visible row keys/paths in order plus the
/// expanded-but-unloaded folders that need `fs_read_dir`.
pub fn visible_rows(model: &TreeModel, expanded: &[String]) -> (Vec<String>, Vec<String>) {
    let mut rows: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    fn walk(
        nodes: &[Node],
        expanded: &HashMap<&str, ()>,
        model: &TreeModel,
        rows: &mut Vec<String>,
        pending: &mut Vec<String>,
    ) {
        for n in nodes {
            rows.push(n.key.clone());
            if !n.dir || !expanded.contains_key(n.key.as_str()) {
                continue;
            }
            match model.children.get(&n.key) {
                Some(kids) => walk(kids, expanded, model, rows, pending),
                None => pending.push(n.path.clone()),
            }
        }
    }
    let set: HashMap<&str, ()> = expanded.iter().map(|k| (k.as_str(), ())).collect();
    walk(&model.roots, &set, model, &mut rows, &mut pending);
    (rows, pending)
}

/// `nodeKeyFor` (model.ts:569-575): the node showing `path` or its closest shown ancestor.
pub fn node_key_for(model: &TreeModel, path: &str) -> Option<String> {
    let mut p = path.to_string();
    loop {
        if let Some(k) = model.key_of_path.get(&p) {
            return Some(k.clone());
        }
        if p == "/" || p.is_empty() {
            return None;
        }
        let next = parent_of(&p);
        if next == p {
            return None;
        }
        p = next;
    }
}

/// The row metrics the reference's Tree + ProjectView CSS define (source cited per field):
/// row height 24 (Tree.tsx:39,330-331), indent 20 per level (Tree.tsx:255,667 +
/// Tree.module.css `--tree-indent`), chevron column 16 wide (Tree.tsx:727-740,
/// Tree.module.css:112-120), row gap 4 / radius --radius-selection 5 / padding-right 8
/// (Tree.module.css:43-55), icon 16 (ProjectView.tsx:308-317), detail --fs-tiny,
/// the inline input 18px tall with a 1px --accent border, radius --radius-small, min-width 60
/// (ProjectView.module.css:96-118).
pub mod metrics {
    pub const ROW_H: f32 = 24.0;
    pub const INDENT: f32 = 20.0;
    /// Hotfix-8 `appearance.smallTreeIndents`: "Use smaller indents in trees"
    /// (behavior.tsx:342-344 "Project, Structure, Commit and other tool window trees indent
    /// less per level") sets `--tree-indent: 12px` (appearanceRuntime.ts:28
    /// SMALL_TREE_INDENT) vs the Tree.tsx:255 default 20; the row pad is
    /// `calc(4px + depth * var(--tree-indent, 20px))` (Tree.tsx:667) — so ONLY the per-level
    /// delta changes, the 4px base stays.
    pub const INDENT_SMALL: f32 = 12.0;
    /// The 4px base pad of every tree row (Tree.tsx:667).
    pub const INDENT_BASE: f32 = 4.0;
    pub const CHEVRON_W: f32 = 16.0;
    pub const ICON: f32 = 16.0;
    /// `.row { gap: 4px }` (Tree.module.css:50). Hotfix-14 AUDIT #13: the value was 5, which
    /// contradicted BOTH the CSS and this module's own doc-comment ("row gap 4"). The icon adds
    /// a further 2px `margin-right` (:123) on the icon box, so icon→label reads 6 effective.
    pub const ROW_GAP: f32 = 4.0;
    /// `.icon { margin-right: 2px }` (Tree.module.css:121-125) — hotfix-14 AUDIT #13.
    pub const ICON_MR: f32 = 2.0;
    pub const ROW_RADIUS: f32 = 5.0;
    pub const ROW_PAD_R: f32 = 8.0;
    pub const OVERSCAN: usize = 12;
    pub const INPUT_H: f32 = 18.0;
    pub const INPUT_MIN_W: f32 = 60.0;
    pub const INPUT_RADIUS: f32 = 4.0;
    /// `color-mix(in srgb, var(--vcs-ignored) 14%, transparent)` (ProjectView.module.css:60).
    pub const EXCLUDED_MIX: f32 = 0.14;
    /// Cut rows render at .45 alpha (ProjectView.module.css:87-89).
    pub const CUT_OPACITY: f32 = 0.45;
    pub const DRAG_THRESHOLD: f32 = 4.0;
}

/// Hotfix-8 `appearance.smallTreeIndents` (behaviorSchema.ts:93 default FALSE): the tree-row
/// pad every tree in the shell shares — `4 + depth * INDENT` normally, `4 + depth * 12` in the
/// small variant (Tree.tsx:667 `calc(4px + depth * var(--tree-indent, 20px))` with
/// appearanceRuntime.ts:49-50 setting the variable to 12px). Callers pass
/// `s.settings.appearance.small_tree_indents` (the same render snapshot the stripe gates use).
pub fn row_indent(depth: usize, small: bool) -> f32 {
    metrics::INDENT_BASE + depth as f32 * if small { metrics::INDENT_SMALL } else { metrics::INDENT }
}

// ---------------------------------------------------------------------------
// VCS decoration (features/vcs/model.ts:10-79)

/// One effective kind per file (`EffectiveKind`, vcs/model.ts:10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VcsKind {
    Modified,
    Renamed,
    Added,
    Deleted,
    Untracked,
    Ignored,
    Conflicted,
}

/// `effectiveKind` (vcs/model.ts:10-25).
pub fn effective_kind(staged: Option<ChangeKind>, unstaged: Option<ChangeKind>) -> Option<VcsKind> {
    let k = |c: ChangeKind| match c {
        ChangeKind::Added => VcsKind::Added,
        ChangeKind::Modified => VcsKind::Modified,
        ChangeKind::Deleted => VcsKind::Deleted,
        ChangeKind::Renamed => VcsKind::Renamed,
        ChangeKind::Untracked => VcsKind::Untracked,
        ChangeKind::Ignored => VcsKind::Ignored,
        ChangeKind::Conflicted => VcsKind::Conflicted,
    };
    let conflicted = |c: Option<ChangeKind>| c == Some(ChangeKind::Conflicted);
    if conflicted(staged) || conflicted(unstaged) {
        return Some(VcsKind::Conflicted);
    }
    if unstaged == Some(ChangeKind::Untracked) {
        return staged.map(k).or(Some(VcsKind::Untracked));
    }
    if unstaged == Some(ChangeKind::Ignored) {
        return Some(VcsKind::Ignored);
    }
    // A file added to the index stays "added" (green) while it has further edits.
    if staged == Some(ChangeKind::Added) {
        return if unstaged == Some(ChangeKind::Deleted) { None } else { Some(VcsKind::Added) };
    }
    if unstaged == Some(ChangeKind::Deleted) || staged == Some(ChangeKind::Deleted) {
        return Some(VcsKind::Deleted);
    }
    if staged == Some(ChangeKind::Renamed) {
        return Some(VcsKind::Renamed);
    }
    if staged.is_some() || unstaged.is_some() {
        return Some(VcsKind::Modified);
    }
    None
}

impl VcsKind {
    /// `KIND_LABEL` (vcs/model.ts:37-45) -?the decoration tooltip text.
    pub fn label(self) -> &'static str {
        match self {
            VcsKind::Modified => "Modified",
            VcsKind::Renamed => "Renamed",
            VcsKind::Added => "Added",
            VcsKind::Deleted => "Deleted",
            VcsKind::Untracked => "Unversioned",
            VcsKind::Ignored => "Ignored",
            VcsKind::Conflicted => "Merge conflict",
        }
    }

    /// `KIND_COLOR` (vcs/model.ts:27-35): the tokens.css variable driving the label colour.
    pub fn token(self) -> &'static str {
        match self {
            VcsKind::Modified | VcsKind::Renamed => "vcs-modified",
            VcsKind::Added => "vcs-added",
            VcsKind::Deleted => "vcs-deleted",
            VcsKind::Untracked => "vcs-untracked",
            VcsKind::Ignored => "vcs-ignored",
            VcsKind::Conflicted => "vcs-conflict",
        }
    }
}

/// A row decoration (`FileDecoration`, contributions.ts -?colour/tooltip/faded).
#[derive(Clone, Debug, PartialEq)]
pub struct Deco {
    pub kind: VcsKind,
    pub tooltip: String,
    /// Ignored rows fade (vcs/model.ts:68).
    pub faded: bool,
}

/// Folder colour precedence: earlier kinds win (vcs/model.ts:48).
fn rank(kind: VcsKind) -> u8 {
    match kind {
        VcsKind::Conflicted => 0,
        VcsKind::Modified => 1,
        VcsKind::Renamed => 2,
        VcsKind::Added => 3,
        VcsKind::Deleted => 4,
        VcsKind::Untracked => 5,
        VcsKind::Ignored => 6,
    }
}

fn strip_slash(path: &str) -> &str {
    if path.len() > 1 && path.ends_with('/') { &path[..path.len() - 1] } else { path }
}

/// The row decorations keyed by path (`statusDecorations`, vcs/model.ts:59-79 + the
/// `setFileDecorations` propagation the frontend store applies): a file uses its own entry; a
/// folder takes the colour of the most significant propagating descendant ("highlight
/// directories that contain modified files"), and an untracked/ignored `dir/` entry decorates
/// its whole subtree (`deco.subtree`).
#[derive(Clone, Debug, Default)]
pub struct Decorations {
    entries: Vec<(String, Deco, u8, bool /* propagate */, bool /* subtree */)>,
}

impl Decorations {
    /// Builds the map from `vcs_status` rows, sorted by precedence (earliest wins).
    /// Hotfix-8 WIRE-NOW: `propagate` is the reference's second argument —
    /// `statusDecorations(status, workflowSettings().vcs.showDirtyDirectories)`
    /// (store.ts:243, re-applied on change :306-311; "Show directories with changed
    /// descendants", behaviorSchema.ts default FALSE; model.ts:69-70: `else if (propagate)` —
    /// ignored rows stay faded either way, and `dir/` subtree untracked entries stay (they are
    /// git-reported folder rows, not propagation)).
    pub fn from_status(status: &[FileStatus], dirty_dirs: bool) -> Self {
        let mut rows: Vec<(String, Deco, u8, bool, bool)> = Vec::new();
        for fs in status {
            let kind = match effective_kind(fs.staged, fs.unstaged) {
                Some(k) => k,
                None => continue,
            };
            let tooltip = match &fs.renamed_from {
                Some(from) => format!("{} (from {from})", kind.label()),
                None => kind.label().to_string(),
            };
            let faded = kind == VcsKind::Ignored;
            // Settings › Version Control › "Show directories with changed descendants"
            // (vcs.showDirtyDirectories, store.ts:243 — the propagate= argument).
            let propagate = !faded && dirty_dirs;
            let path_str = to_ipc(fs.path.as_ref());
            // Git reports untracked/ignored folders as one `dir/` entry: decorate their whole
            // content (subtree), and the folder itself by the exact key.
            let subtree = path_str.ends_with('/');
            let path = strip_slash(&path_str).to_string();
            rows.push((path, Deco { kind, tooltip, faded }, rank(kind), propagate, subtree));
        }
        rows.sort_by_key(|(_, _, r, _, _)| *r);
        // First entry per path wins (the reference's Map keeps the first insertion after the
        // precedence sort).
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        rows.retain(|(p, _, _, _, _)| seen.insert(p.clone()));
        Self { entries: rows }
    }

    /// Every stored entry (path, deco) in precedence order (the paint cache builder).
    pub fn entries_ref(&self) -> impl Iterator<Item = (&String, &Deco)> {
        self.entries.iter().map(|(p, d, ..)| (p, d))
    }

    /// The decoration of `path`: its own entry, else (for a folder) the first
    /// precedence-sorted entry that reaches it -?a propagating descendant change
    /// (`deco.propagate`, vcs/model.ts:70) or the whole content of a `dir/` entry
    /// (`deco.subtree`, vcs/model.ts:72).
    pub fn get(&self, path: &str) -> Option<Deco> {
        let path = strip_slash(path).to_string();
        if let Some((_, d, ..)) = self.entries.iter().find(|(p, ..)| *p == path) {
            return Some(d.clone());
        }
        self.entries
            .iter()
            .find(|(p, _, _, propagate, subtree)| {
                (*propagate && is_same_or_inside(p, &path) && *p != path)
                    || (*subtree && is_same_or_inside(&path, p) && path != *p)
            })
            .map(|(_, d, ..)| d.clone())
    }
}

// ---------------------------------------------------------------------------
// Name validation (paths.ts:86-117) -?inline editor + dialogs

/// `validateName` result (`NameCheck`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameCheck {
    pub error: Option<String>,
    pub warning: Option<String>,
}

const WINDOWS_INVALID: &[char] = &['<', '>', ':', '"', '|', '?', '*', '\\'];

/// `validateName` (paths.ts:90-117) with the shell's fixed options: nested paths allowed for
/// New (the backend creates parents), case-insensitive + Windows rules on this host.
pub fn validate_name(
    raw: &str,
    siblings: &[String],
    allow_nested: bool,
    current: Option<&str>,
    windows: bool,
    case_insensitive: bool,
) -> NameCheck {
    let fold = |s: &str| -> String { if case_insensitive { s.to_lowercase() } else { s.to_string() } };
    if raw.trim().is_empty() {
        return NameCheck { error: Some("Name cannot be empty".into()), warning: None };
    }
    if raw.contains('\0') {
        return NameCheck { error: Some("Name contains an invalid character".into()), warning: None };
    }
    if raw.starts_with('/') {
        return NameCheck { error: Some("Name cannot start with '/'".into()), warning: None };
    }
    let segments: Vec<&str> = raw.split('/').collect();
    if segments.len() > 1 && !allow_nested {
        return NameCheck { error: Some("Name cannot contain '/'".into()), warning: None };
    }
    for seg in &segments {
        if seg.is_empty() {
            return NameCheck { error: Some("Name contains an empty path segment".into()), warning: None };
        }
        if *seg == "." || *seg == ".." {
            return NameCheck { error: Some(format!("'{seg}' is not a valid name")), warning: None };
        }
        if windows
            && (seg.contains(WINDOWS_INVALID)
                || WINDOWS_RESERVED.iter().any(|re| re.is_match(seg)))
        {
            return NameCheck { error: Some(format!("'{seg}' is not a valid file name")), warning: None };
        }
        if seg.chars().count() > 255 {
            return NameCheck { error: Some("Name is too long".into()), warning: None };
        }
    }
    let first = fold(segments[0]);
    if current.is_some_and(|c| raw == c) {
        return NameCheck { error: None, warning: None };
    }
    let cur = current.map(fold);
    for s in siblings {
        if fold(s) != first {
            continue;
        }
        if cur.as_deref() == Some(fold(s).as_str()) {
            continue;
        }
        if segments.len() > 1 {
            continue;
        }
        return NameCheck { error: Some(format!("'{}' already exists", segments[0])), warning: None };
    }
    let warning = (raw != raw.trim()).then(|| "Name has leading or trailing spaces".to_string());
    NameCheck { error: None, warning }
}

/// `WINDOWS_RESERVED` (paths.ts:87): con/prn/aux/nul/com1-9/lpt1-9 with any extension.
struct ReservedPattern;
impl ReservedPattern {
    fn is_match(&self, seg: &str) -> bool {
        let stem = seg.split('.').next().unwrap_or(seg).to_lowercase();
        stem == "con"
            || stem == "prn"
            || stem == "aux"
            || stem == "nul"
            || (stem.starts_with("com") && stem[3..].chars().all(|c| c.is_ascii_digit()) && stem.len() == 4)
            || (stem.starts_with("lpt") && stem[3..].chars().all(|c| c.is_ascii_digit()) && stem.len() == 4)
    }
}
const WINDOWS_RESERVED: [ReservedPattern; 1] = [ReservedPattern];

/// `uniqueName` (paths.ts:57-64): "Foo.kt" -?"Foo copy.kt" -?"Foo copy 2.kt".
pub fn unique_name(name: &str, taken: &dyn Fn(&str) -> bool, is_dir: bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = if is_dir {
        (name.to_string(), String::new())
    } else {
        match name.rfind('.') {
            Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
            _ => (name.to_string(), String::new()),
        }
    };
    for n in 1.. {
        let candidate = format!("{stem} copy{}{ext}", if n > 1 { format!(" {n}") } else { String::new() });
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

// ---------------------------------------------------------------------------
// Speed search + keyboard navigation (Tree.tsx:455-577)

/// `findMatch` (Tree.tsx:455-470) over visible row labels: fuzzy (subsequence) match,
/// wrapping, optionally starting at `from` itself; `from = None` mirrors `from < 0` -?the scan
/// begins at the first row going forward, the last going back.
pub fn find_match(
    labels: &[String],
    from: Option<usize>,
    dir: i64,
    query: &str,
    inclusive: bool,
    wrap: bool,
) -> Option<usize> {
    if query.is_empty() {
        return None;
    }
    let n = labels.len();
    if n == 0 {
        return None;
    }
    let test = |i: usize| crate::model::fuzzy_match(&labels[i], query).is_some();
    let start: i64 = match from {
        Some(f) => f as i64,
        None => if dir >= 0 { 0 } else { n as i64 - 1 },
    };
    let steps = n as i64 + if inclusive { 0 } else { 1 };
    let mut s = if inclusive { 0 } else { 1 };
    while s < steps {
        let raw = start + dir * s;
        if !wrap && (raw < 0 || raw >= n as i64) {
            return None;
        }
        let i = raw.rem_euclid(n as i64) as usize;
        if test(i) {
            return Some(i);
        }
        s += 1;
    }
    None
}

/// Where an arrow key takes the tree selection (Tree.tsx:516-544, in the flattened visible
/// rows): `Expand`/`Collapse` mutate expansion, `Select` moves the lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nav {
    /// Move the lead to this row index.
    Select(usize),
    /// Expand this key (row stays the lead).
    Expand(String),
    /// Collapse this key.
    Collapse(String),
    /// Nothing (leaf with no children / first/last row).
    None,
}

/// ArrowRight / ArrowLeft per Tree.tsx:529-544. `rows` are the visible keys in order,
/// `child_of` answers "is the next (resp. previous) row a child of this one".
pub fn nav_horizontal(
    rows: &[String],
    lead: usize,
    right: bool,
    expanded: &[String],
    is_dir: &dyn Fn(&str) -> bool,
    parent_key: &dyn Fn(&str) -> Option<String>,
) -> Nav {
    let Some(key) = rows.get(lead) else { return Nav::None };
    let open = expanded.iter().any(|k| k == key);
    if right {
        if !is_dir(key) {
            return Nav::None;
        }
        if !open {
            return Nav::Expand(key.clone());
        }
        if let Some(next) = rows.get(lead + 1) {
            if parent_key(next).as_deref() == Some(key.as_str()) {
                return Nav::Select(lead + 1);
            }
        }
        Nav::None
    } else {
        if open {
            return Nav::Collapse(key.clone());
        }
        match parent_key(key) {
            Some(p) => rows.iter().position(|r| *r == p).map(Nav::Select).unwrap_or(Nav::None),
            None => Nav::None,
        }
    }
}

/// Arrow Up / Down over the visible rows (`Tree.tsx` step():516-528 + selectIndex():387-389).
/// With no lead, Down selects the first row and Up the last (`step(-1, 1)` / `step(len, -1)`);
/// at the bounds the lead does not move (the row the reference would fetch does not exist).
pub fn nav_step(lead: Option<usize>, len: usize, dir: i64) -> Option<usize> {
    if len == 0 {
        return None;
    }
    // No lead: Tree.tsx:522-524 selects step(-1, 1) -?the FIRST row -?in both directions.
    let Some(cur) = lead else { return Some(0) };
    let next = if dir >= 0 {
        if cur + 1 >= len {
            return Some(cur);
        }
        cur + 1
    } else {
        if cur == 0 {
            return Some(0);
        }
        cur - 1
    };
    Some(next)
}

/// Home / End: first / last visible row (Tree.tsx:545-552).
pub fn nav_edge(len: usize, first: bool) -> Option<usize> {
    if len == 0 {
        None
    } else {
        Some(if first { 0 } else { len - 1 })
    }
}

/// PageUp / PageDown: `min(len-1, max(0, lead) + pageSize)` / `max(0, lead - pageSize)`
/// (Tree.tsx:554-561), with pageSize from `page_rows`.
pub fn nav_page(lead: Option<usize>, len: usize, dir: i64, page: i64) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let cur = lead.unwrap_or(0) as i64;
    Some(if dir >= 0 { ((cur + page).min(len as i64 - 1)).max(0) } else { (cur - page).max(0) } as usize)
}

/// Page step: `Math.max(1, floor(viewportH / rowH) - 1)` (Tree.tsx:486, row height 24).
pub fn page_rows(viewport_h: f32, row_h: f32) -> usize {
    ((viewport_h / row_h).floor() as i64 - 1).max(1) as usize
}

/// Shift-extend range selection over visible rows (Tree.tsx:399-406): every non-loading row
/// between the anchor and the target, ordered.
pub fn range_keys(rows: &[String], anchor: Option<usize>, target: usize) -> Vec<String> {
    let len = rows.len();
    if len == 0 {
        return Vec::new();
    }
    let a = anchor.unwrap_or(target).min(len - 1);
    let t = target.min(len - 1);
    let (s, e) = if a <= t { (a, t) } else { (t, a) };
    rows[s..=e].to_vec()
}

// ---------------------------------------------------------------------------
// File-type icons (ui/icons.tsx: FILE_NAMES 896-939, NAME_PATTERNS 942-951, EXT_ICONS
// 954-1045, CODE_EXT 1048, fileIconName 1071-1092) and the folder-role glyphs
// (icons.tsx folderIconName 1111-1142 + ProjectView.tsx iconFor 123-145).

/// The reference's `FILE_NAMES` table (exact lower-case names).
const FILE_NAMES: &[(&str, &str)] = &[
    ("file-docker", "dockerfile containerfile"),
    ("file-makefile", "makefile gnumakefile bsdmakefile makefile.am makefile.in kbuild"),
    ("file-cmake", "cmakelists.txt cmakecache.txt"),
    ("file-perl", "makefile.pl build.pl cpanfile"),
    ("file-git", ".gitattributes .gitmodules .gitconfig .git-blame-ignore-revs .mailmap"),
    ("file-ignored", ".gitignore .gitignore_global .dockerignore .npmignore .prettierignore .eslintignore .stylelintignore .hgignore .ignore .rgignore .fdignore .helmignore .vscodeignore .gcloudignore .slugignore .cfignore .bzrignore .containerignore"),
    ("file-config", ".editorconfig justfile procfile .npmrc .nvmrc .yarnrc .node-version .python-version .ruby-version .tool-versions .browserslistrc .pypirc .flake8 .pylintrc pylintrc setup.cfg tox.ini pytest.ini mypy.ini .coveragerc .hgrc hgrc credentials .jshintrc .gemrc .clang-format .clang-tidy .clangd .watchmanconfig .arcconfig"),
    ("file-npm", "package.json"),
    ("file-lock", "package-lock.json npm-shrinkwrap.json pnpm-lock.yaml bun.lockb deno.lock go.sum go.work.sum package.resolved"),
    ("file-cargo", "cargo.toml"),
    ("file-cargo-lock", "cargo.lock"),
    ("file-gomod", "go.mod"),
    ("file-gowork", "go.work"),
    ("file-pyproject", "pyproject.toml"),
    ("file-pipenv", "pipfile"),
    ("file-python", "sconstruct sconscript"),
    ("file-ruby", "gemfile rakefile podfile vagrantfile brewfile guardfile fastfile appfile capfile dangerfile steepfile .irbrc .pryrc"),
    ("file-shell", ".bashrc .bash_profile .bash_login .bash_logout .bash_aliases .profile .zshrc .zshenv .zprofile .zlogin .zlogout .kshrc pkgbuild apkbuild .envrc"),
    ("file-dotenv", ".flaskenv"),
    ("file-gradle", "gradlew"),
    ("file-maven", "pom.xml mvnw"),
    ("file-jenkins", "jenkinsfile"),
    ("file-bazel", "build workspace .bazelrc .bazelversion"),
    ("file-terraform", ".terraformrc terraform.rc"),
    ("file-clojure", "deps.edn project.clj bb.edn"),
    ("file-erlang", "rebar.config sys.config"),
    ("file-r", ".rprofile"),
    ("file-lua", ".luacheckrc"),
    ("file-yaml", "citation.cff"),
    ("file-manifest", "manifest.mf"),
    ("file-readme", "readme readme.txt"),
    ("file-text", "authors notice codeowners contributors changelog"),
];

/// `NAME_PATTERNS` (icons.tsx:942-951) in order, as the JS source text; matched by [`re_match`]
/// (the tiny regex subset below implements exactly the syntax these use).
const NAME_PATTERNS: &[(&str, &str)] = &[
    (r"^(dockerfile|containerfile)[.-]", "file-docker"),
    (r"^(docker-)?compose([.-][\w-]+)?\.(ya?ml)$", "file-docker"),
    (r"^\.env(\.|$)", "file-dotenv"),
    (r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "file-license"),
    (r"^requirements([.-][\w.-]*)?\.(txt|in)$", "file-requirements"),
    (r"^(ts|js)config(\.[\w-]+)?\.json$", "file-config"),
    (r"\.config\.[cm]?[jt]s$", "file-config"),
    (
        r"^\.(eslintrc|prettierrc|stylelintrc|babelrc|swcrc|lintstagedrc|commitlintrc|markdownlintrc)(\.|$)",
        "file-config",
    ),
];

/// `EXT_ICONS` (icons.tsx:954-1045): lower-case extensions, two-part ones included.
const EXT_ICONS: &[(&str, &str)] = &[
    ("file-python", "py pyi pyw pyx pxd"),
    ("file-jupyter", "ipynb"),
    ("file-js", "js mjs cjs"),
    ("file-jsx", "jsx"),
    ("file-ts", "ts mts cts"),
    ("file-tsx", "tsx"),
    ("file-vue", "vue"),
    ("file-svelte", "svelte"),
    ("file-jsp", "jsp jspx jspf jsph tag tagf tagx"),
    ("file-astro", "astro"),
    ("file-json", "json jsonc json5 jsonl ndjson geojson topojson webmanifest har avsc code-workspace code-snippets map"),
    ("file-md", "md mdx markdown mdown mkd mkdn mdwn ronn workbook"),
    ("file-rst", "rst"),
    ("file-yaml", "yaml yml"),
    ("file-toml", "toml"),
    ("file-text", "txt text"),
    ("file-log", "log"),
    ("file-csv", "csv tsv"),
    ("file-html", "html htm shtml html.tmpl"),
    ("file-xhtml", "xhtml"),
    ("file-css", "css pcss postcss"),
    ("file-less", "less"),
    ("file-sass", "sass"),
    ("file-scss", "scss"),
    ("file-xml", "xml xsl xslt plist csproj fsproj vbproj props targets nuspec xaml axaml resx wsdl fxml iml jnlp rss atom xliff xlf storyboard xib tld pom"),
    ("file-xsd", "xsd"),
    ("file-shell", "sh bash zsh ksh ash dash bats fish command"),
    ("file-powershell", "ps1 psm1 psd1 pssc psrc"),
    ("file-windows", "bat cmd exe"),
    ("file-sql", "sql ddl dml psql pgsql mysql"),
    ("file-graphql", "graphql graphqls gql"),
    ("file-proto", "proto"),
    ("file-image", "png jpg jpeg gif svg webp ico icns bmp tif tiff avif"),
    ("file-archive", "zip tar gz tgz bz2 xz zst 7z rar jar war whl egg"),
    ("file-config", "ini cfg conf cnf inf reg url desktop service socket timer config"),
    ("file-dotenv", "env"),
    ("file-lock", "lock lockb"),
    ("file-ignored", "dockerignore gitignore"),
    ("file-properties", "properties prefs"),
    ("file-font", "ttf otf woff woff2"),
    ("file-patch", "patch diff rej"),
    ("file-java", "java"),
    ("file-kotlin", "kt"),
    ("file-kotlin-script", "kts"),
    ("file-groovy", "groovy gvy gy gsh"),
    ("file-gradle", "gradle"),
    ("file-gradle-kts", "gradle.kts"),
    ("file-scala", "scala sc sbt mill"),
    ("file-php", "php phtml php3 php4 php5 phps phpt"),
    ("file-perl", "pl pm pod psgi cgi"),
    ("file-c", "c"),
    ("file-h", "h hpp hh hxx h++"),
    ("file-cpp", "cpp cc cxx c++ ipp tpp inl ixx cppm ino"),
    ("file-objc", "m"),
    ("file-objcpp", "mm"),
    ("file-csharp", "cs csx"),
    ("file-fsharp", "fs fsi fsx"),
    ("file-swift", "swift swiftinterface"),
    ("file-go", "go"),
    ("file-rust", "rs"),
    ("file-ruby", "rb rake gemspec ru rbi jbuilder podspec erb rhtml"),
    ("file-lua", "lua luau rockspec"),
    ("file-zig", "zig zon"),
    ("file-gdscript", "gd"),
    ("file-godot", "tscn tres godot import"),
    ("file-gdshader", "gdshader gdshaderinc"),
    ("file-asciidoc", "adoc asciidoc"),
    ("file-d", "d di"),
    ("file-dart", "dart"),
    ("file-elixir", "ex exs"),
    ("file-erlang", "erl hrl escript app.src"),
    ("file-haskell", "hs lhs hs-boot hsig"),
    ("file-ocaml", "ml mli mll mly"),
    ("file-clojure", "clj cljs cljc cljd edn bb"),
    ("file-julia", "jl"),
    ("file-r", "r rprofile"),
    ("file-nix", "nix"),
    ("file-latex", "tex ltx sty cls dtx ins bbx cbx bib"),
    ("file-docker", "dockerfile containerfile"),
    ("file-makefile", "mk mak make"),
    ("file-cmake", "cmake"),
    ("file-bazel", "bazel bzl"),
    ("file-terraform", "tf tofu tfvars tftest.hcl"),
    ("file-hcl", "hcl nomad pkr.hcl"),
    ("file-http", "http rest"),
    ("file-regexp", "regexp"),
    ("file-idl", "idl"),
    ("file-binary", "class bin dat so dylib dll o a wasm pyc"),
];

/// `CODE_EXT` (icons.tsx:1048): sources without a file-type icon still read as code.
const CODE_EXT: &[&str] = &["nim", "wit", "wat", "sol", "v", "sv"];

/// `fileIconName` (icons.tsx:1071-1092) minus the theme/plugin overrides (the shell ships the
/// built-in set only): exact name -?name patterns -?two-part extension -?extension -?code -?/// unknown. The result is the reference icon name; `crate::fileicons::by_name()` resolves it.
pub fn file_icon_name(file_name: &str) -> &'static str {
    let lower = file_name.to_lowercase();
    for (icon, keys) in FILE_NAMES {
        if keys.split_whitespace().any(|k| k == lower) {
            return icon;
        }
    }
    for (pattern, icon) in NAME_PATTERNS {
        if re_match(pattern, &lower) {
            return icon;
        }
    }
    let dot = lower.rfind('.');
    match dot {
        None | Some(0) => "file-text",
        Some(i) => {
            let ext = &lower[i + 1..];
            let ext2 = lower[..i].rfind('.').filter(|p| *p > 0).map(|p| &lower[p + 1..]);
            if let Some(e2) = ext2 {
                for (icon, keys) in EXT_ICONS {
                    if keys.split_whitespace().any(|k| k == e2) {
                        return icon;
                    }
                }
            }
            for (icon, keys) in EXT_ICONS {
                if keys.split_whitespace().any(|k| k == ext) {
                    return icon;
                }
            }
            if CODE_EXT.contains(&ext) {
                return "file-code";
            }
            "file-unknown"
        }
    }
}

/// The row glyph name for a node (`iconFor`, ProjectView.tsx:123-145): placeholder rows take
/// the plain folder/file glyph, folders their role icon (folderKind -?`folderIconName`), the
/// project root the "module" glyph, plain folders "folder" (no file-icon theme in the shell, so
/// `themedFolderIconName` -?icons.tsx:619-632 -?returns null and the fallback applies), files
/// go through `fileIconName`.
pub fn node_icon_name(node: &Node, folder_role: Option<&str>) -> &'static str {
    if let Some(kind) = node.placeholder {
        return if kind == NewKind::Dir { "folder" } else { "file" };
    }
    if node.dir {
        if let Some(role) = folder_role {
            return match role {
                "source" => "folder-source",
                "test" => "folder-test",
                "resources" => "folder-resources",
                "testResources" => "folder-test-resources",
                "excluded" => "folder-excluded",
                "library" => "folder-library",
                "github" => "folder-github",
                _ => "folder",
            };
        }
        return if node.root { "module" } else { "folder" };
    }
    file_icon_name(&node.label)
}
// --- the tiny regex subset the NAME_PATTERNS vocabulary needs ---------------

/// Whether `pattern` matches `text`: semantics of JS `re.test` for the subset the reference's
/// NAME_PATTERNS use (literals, escapes, `.`, `[a-z-]` classes with `^`, `\w`, `\d`,
/// `(a|b|abc)` groups, `?`/`*`/`+` quantifiers, `^`/`$` anchors). Hand-written so the icon table
/// stays dependency-free; the unit tests pin every pattern against the JS regexes.
pub fn re_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let seq = parse_seq(&p, 0, p.len());
    (0..=t.len()).any(|s| match_nodes(&seq, &t, s))
}

/// One parsed regex node.
enum RNode {
    Lit(char),
    Any,
    Class(Vec<(char, char)>, bool /* negated */),
    Word,
    NotWord,
    Digit,
    /// Zero-width anchors (also legal inside groups, where JS asserts a string boundary).
    StartAnchor,
    EndAnchor,
    Alt(Vec<Vec<RNode>>),
    /// `min..=max` repetitions of the inner node (max None = unbounded).
    Repeat(Box<RNode>, usize, Option<usize>),
}

/// Parses `p[from..to]` into a node sequence (`^`/`$` become zero-width anchor nodes, so they
/// also work inside groups -?the reference's `(\.|$)` arm needs exactly that).
fn parse_seq(p: &[char], from: usize, to: usize) -> Vec<RNode> {
    let mut nodes: Vec<RNode> = Vec::new();
    let mut i = from;
    while i < to {
        let atom = match p[i] {
            '^' => {
                i += 1;
                nodes.push(RNode::StartAnchor);
                continue;
            }
            '$' => {
                i += 1;
                nodes.push(RNode::EndAnchor);
                continue;
            }
            '.' => {
                i += 1;
                RNode::Any
            }
            '\\' => {
                let c = p[i + 1];
                i += 2;
                match c {
                    'w' => RNode::Word,
                    'W' => RNode::NotWord,
                    'd' => RNode::Digit,
                    other => RNode::Lit(other),
                }
            }
            '[' => {
                let end = (i..to).find(|k| p[*k] == ']').unwrap_or(to);
                let neg = i + 1 < end && p[i + 1] == '^';
                let mut ranges = Vec::new();
                let mut k = if neg { i + 2 } else { i + 1 };
                while k < end {
                    if p[k] == '\\' && k + 1 < end {
                        // Escaped class member: \w / \d expand to ranges, else a literal.
                        match p[k + 1] {
                            'w' => {
                                ranges.push(('0', '9'));
                                ranges.push(('A', 'Z'));
                                ranges.push(('_', '_'));
                                ranges.push(('a', 'z'));
                            }
                            'd' => ranges.push(('0', '9')),
                            other => ranges.push((other, other)),
                        }
                        k += 2;
                        continue;
                    }
                    let a = p[k];
                    if k + 2 < end && p[k + 1] == '-' {
                        ranges.push((a, p[k + 2]));
                        k += 3;
                    } else {
                        ranges.push((a, a));
                        k += 1;
                    }
                }
                i = end + 1;
                RNode::Class(ranges, neg)
            }
            '(' => {
                let end = close_group(p, i, to);
                let body = i + 1;
                let alts = split_alternatives(&p[body..end]);
                let parsed = alts.iter().map(|&(s, e)| parse_seq(p, body + s, body + e)).collect();
                i = end + 1;
                RNode::Alt(parsed)
            }
            other => {
                i += 1;
                RNode::Lit(other)
            }
        };
        let node = match i < to {
            true => match p[i] {
                '?' => {
                    i += 1;
                    RNode::Repeat(Box::new(atom), 0, Some(1))
                }
                '*' => {
                    i += 1;
                    RNode::Repeat(Box::new(atom), 0, None)
                }
                '+' => {
                    i += 1;
                    RNode::Repeat(Box::new(atom), 1, None)
                }
                _ => atom,
            },
            false => atom,
        };
        nodes.push(node);
    }
    nodes
}

fn close_group(p: &[char], open: usize, to: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < to {
        match p[i] {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            '\\' => i += 1,
            _ => {}
        }
        i += 1;
    }
    to
}

/// Splits a group body at top-level '|', returning (start, end) ranges into `body`.
fn split_alternatives(body: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < body.len() {
        match body[i] {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '\\' => i += 1,
            '|' if depth == 0 => {
                out.push((start, i));
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push((start, body.len()));
    out
}

fn test_node(node: &RNode, c: char) -> bool {
    match node {
        RNode::Lit(x) => *x == c,
        RNode::Any => true,
        RNode::Class(ranges, neg) => ranges.iter().any(|(a, b)| c >= *a && c <= *b) != *neg,
        RNode::Word => c.is_ascii_alphanumeric() || c == '_',
        RNode::NotWord => !(c.is_ascii_alphanumeric() || c == '_'),
        RNode::Digit => c.is_ascii_digit(),
        // Anchors never consume; they are checked in match_one.
        RNode::StartAnchor | RNode::EndAnchor | RNode::Alt(_) | RNode::Repeat(..) => false,
    }
}

/// The sorted/deduped positions a node sequence reaches from `from` (any instance count).
fn seq_ends(nodes: &[RNode], t: &[char], from: usize) -> Vec<usize> {
    let mut frontier = vec![from];
    for node in nodes {
        let mut next: Vec<usize> = Vec::new();
        match node {
            RNode::StartAnchor => next.extend(frontier.iter().copied().filter(|f| *f == 0)),
            RNode::EndAnchor => next.extend(frontier.iter().copied().filter(|f| *f == t.len())),
            RNode::Alt(alts) => {
                for f in &frontier {
                    for alt in alts {
                        next.extend(seq_ends(alt, t, *f));
                    }
                }
            }
            RNode::Repeat(inner, min, max) => {
                let maxn = max.unwrap_or(t.len() + 1);
                for f in &frontier {
                    if *min == 0 {
                        next.push(*f);
                    }
                    let mut cur = vec![*f];
                    let mut k = 0usize;
                    while k < maxn {
                        let mut grown: Vec<usize> = Vec::new();
                        for c in &cur {
                            grown.extend(one_more(inner, t, *c));
                        }
                        grown.sort_unstable();
                        grown.dedup();
                        grown.retain(|x| !cur.contains(x));
                        if grown.is_empty() {
                            break;
                        }
                        k += 1;
                        if k >= *min {
                            next.extend(grown.iter().copied());
                        }
                        cur = grown;
                    }
                }
            }
            other => {
                for f in &frontier {
                    if *f < t.len() && test_node(other, t[*f]) {
                        next.push(f + 1);
                    }
                }
            }
        }
        next.sort_unstable();
        next.dedup();
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    frontier
}

/// Positions reached after exactly one instance of `inner` (used by [`seq_ends`]).
fn one_more(inner: &RNode, t: &[char], from: usize) -> Vec<usize> {
    match inner {
        RNode::Alt(alts) => {
            let mut out = Vec::new();
            for alt in alts {
                out.extend(seq_ends(alt, t, from).into_iter().filter(|e| *e > from));
            }
            out
        }
        RNode::StartAnchor | RNode::EndAnchor => Vec::new(),
        node => {
            if from < t.len() && test_node(node, t[from]) {
                vec![from + 1]
            } else {
                Vec::new()
            }
        }
    }
}

fn match_nodes(nodes: &[RNode], t: &[char], from: usize) -> bool {
    match_one(nodes, 0, t, from)
}

fn match_one(nodes: &[RNode], i: usize, t: &[char], pos: usize) -> bool {
    if i == nodes.len() {
        return true;
    }
    match &nodes[i] {
        RNode::StartAnchor => pos == 0 && match_one(nodes, i + 1, t, pos),
        RNode::EndAnchor => pos == t.len() && match_one(nodes, i + 1, t, pos),
        RNode::Alt(alts) => {
            alts.iter().any(|alt| seq_ends(alt, t, pos).iter().any(|e| match_one(nodes, i + 1, t, *e)))
        }
        RNode::Repeat(inner, min, max) => {
            let maxn = max.unwrap_or(t.len() + 1);
            // Instance-by-instance frontier: a quantified group grows over alternative ends, a
            // quantified atom over single characters. Zero instances counts when min == 0.
            let mut frontier = vec![pos];
            let mut k = 0usize;
            if k >= *min && match_one(nodes, i + 1, t, pos) {
                return true;
            }
            while k < maxn {
                let mut grown: Vec<usize> = Vec::new();
                for f in &frontier {
                    grown.extend(one_more(inner, t, *f));
                }
                grown.sort_unstable();
                grown.dedup();
                grown.retain(|x| !frontier.contains(x));
                if grown.is_empty() {
                    break;
                }
                k += 1;
                if k >= *min && grown.iter().any(|e| match_one(nodes, i + 1, t, *e)) {
                    return true;
                }
                frontier = grown;
            }
            false
        }
        other => pos < t.len() && test_node(other, t[pos]) && match_one(nodes, i + 1, t, pos + 1),
    }
}

// ---------------------------------------------------------------------------
// Delete dialog texts (operations.ts:335-342)

/// The Delete dialog's question ("Delete 'src' and its contents?").
pub fn delete_question(names: &[String], folders: bool) -> String {
    match names.len() {
        0 => String::new(),
        1 => {
            if folders {
                format!("Delete '{}' and its contents?", names[0])
            } else {
                format!("Delete '{}'?", names[0])
            }
        }
        n => {
            if folders {
                format!("Delete {n} items (including folder contents)?")
            } else {
                format!("Delete {n} items?")
            }
        }
    }
}

/// `selectionAfterDelete` (operations.ts:360-370): the next surviving row after the deleted
/// block, else the previous one.
pub fn selection_after_delete(rows: &[String], deleted: &[String]) -> Option<String> {
    let gone = |p: &str| deleted.iter().any(|d| is_same_or_inside(p, d));
    let last = rows.iter().rposition(|r| deleted.contains(r))?;
    for i in last + 1..rows.len() {
        if !gone(&rows[i]) {
            return Some(rows[i].clone());
        }
    }
    for i in (0..last).rev() {
        if !gone(&rows[i]) {
            return Some(rows[i].clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY_NAMES: &[String] = &[];

    fn entry(root: &str, rel: &str, dir: bool, ignored: bool) -> Entry {
        let path = if rel.is_empty() { root.to_string() } else { format!("{root}/{rel}") };
        Entry {
            name: name_of(&path).to_string(),
            path,
            dir,
            symlink: false,
            ignored,
            excluded: false,
            mtime_ms: 0.0,
        }
    }

    #[test]
    fn dirs_first_natural_sort_matches_backend_order() {
        // Backend: dirs first then files, natural numbers (ide-vfs read_dir:177).
        let root = "C:/p";
        let listing = vec![
            entry(root, "a10.txt", false, false),
            entry(root, "zeta", true, false),
            entry(root, "a2.txt", false, false),
            entry(root, "alpha", true, false),
        ];
        let sorted = sort_entries(&listing, true, SortBy::Name);
        let names: Vec<&str> = sorted.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "zeta", "a2.txt", "a10.txt"]);
        // files first when foldersFirst is off.
        let sorted = sort_entries(&listing, false, SortBy::Name);
        assert_eq!(sorted[0].name, "a2.txt");
        // modified = newest first then name (model.ts:129-131).
        let mut l2 = listing.clone();
        l2[0].mtime_ms = 5.0;
        l2[2].mtime_ms = 9.0;
        let sorted = sort_entries(&l2, true, SortBy::Modified);
        assert_eq!(sorted[2].name, "a2.txt", "newest file first");
        // type = extension collation (model.ts:126-128).
        let sorted = sort_entries(&l2, true, SortBy::Type);
        assert!(sorted[2].name.ends_with(".txt"));
    }

    #[test]
    fn hidden_filter_and_dotfiles() {
        let root = "C:/p";
        let git = entry(root, ".git", true, false);
        let thumbs = entry(root, "Thumbs.db", false, false);
        let dot = entry(root, ".gitignore", false, false);
        let ignored = entry(root, "build", true, true);
        let opts = TreeOptions::default();
        // Default: .git + Thumbs.db hidden (ignored names), dotfiles shown, ignored shown.
        assert!(!is_visible(&git, &opts, &EMPTY_NAMES));
        assert!(!is_visible(&thumbs, &opts, &EMPTY_NAMES));
        assert!(is_visible(&dot, &opts, &EMPTY_NAMES));
        assert!(is_visible(&ignored, &opts, &EMPTY_NAMES));
        let on = TreeOptions { show_hidden: true, ..Default::default() };
        assert!(is_visible(&git, &on, &EMPTY_NAMES));
        let off = TreeOptions { show_excluded: false, ..Default::default() };
        assert!(!is_visible(&ignored, &off, &EMPTY_NAMES));
        // Custom patterns replace the defaults (ignoredNames.ts:46).
        assert!(is_ignored_name("x.tmp", &["*.tmp".to_string()]));
        assert!(!is_ignored_name("x.tmp", &["*.log".to_string()]));
        assert!(!is_ignored_name("git", &["a/b".to_string()])); // patterns with / are skipped
        assert!(glob_match("*~", "notes~"));
    }

    #[test]
    fn compact_package_chains() {
        let root = "C:/p";
        let mut listings = HashMap::new();
        listings.insert(root.into(), vec![entry(root, "src", true, false), entry(root, "README.md", false, false)]);
        listings.insert(format!("{root}/src"), vec![entry(root, "src/main", true, false)]);
        listings.insert(format!("{root}/src/main"), vec![entry(root, "src/main/kotlin", true, false)]);
        listings.insert(format!("{root}/src/main/kotlin"), vec![entry(root, "src/main/kotlin/com", true, false)]);
        listings.insert(format!("{root}/src/main/kotlin/com"), vec![
            entry(root, "src/main/kotlin/com/acme", true, false),
            entry(root, "src/main/kotlin/com/x.txt", false, false),
        ]);
        let opts = TreeOptions::default();
        let model = build_model(root, "p", &listings, &opts, EMPTY_NAMES, None);
        let kids = model.children.get(root).unwrap();
        let src = kids.iter().find(|n| n.dir).unwrap();
        // src -?main -?kotlin merge into one row ("/" separator: parent of the head is the
        // project root, not a java|kotlin package root -?chainSeparator, model.ts:150-152), and
        // the SOURCE_ROOT arm (main/kotlin) ends the chain (model.ts:148,208).
        assert_eq!(src.label, "src/main/kotlin");
        assert_eq!(src.path, format!("{root}/src/main/kotlin"));
        assert_eq!(src.chain, vec![format!("{root}/src"), format!("{root}/src/main"), format!("{root}/src/main/kotlin")]);
        // Under the chain tail, `com` is its own row (two visible children break the chain).
        let com = &model.children.get(&src.key).unwrap()[0];
        assert_eq!(com.label, "com");
        assert_eq!(com.chain.len(), 1);
        // Every chain path keys to the compact node (keyOfPath, model.ts:260).
        assert_eq!(model.key_of_path.get(&format!("{root}/src/main")), Some(&src.key));
        assert_eq!(model.by_key.contains_key(&src.key), true);
    }

    #[test]
    fn compact_dots_under_java_root() {
        let root = "C:/p";
        let mut listings = HashMap::new();
        listings.insert(root.into(), vec![entry(root, "src", true, false)]);
        listings.insert(format!("{root}/src"), vec![entry(root, "src/main", true, false)]);
        listings.insert(format!("{root}/src/main"), vec![entry(root, "src/main/java", true, false)]);
        listings.insert(format!("{root}/src/main/java"), vec![entry(root, "src/main/java/com", true, false)]);
        listings.insert(format!("{root}/src/main/java/com"), vec![entry(root, "src/main/java/com/acme", true, false)]);
        listings.insert(format!("{root}/src/main/java/com/acme"), vec![
            entry(root, "src/main/java/com/acme/App.java", false, false),
        ]);
        let opts = TreeOptions::default();
        let model = build_model(root, "p", &listings, &opts, EMPTY_NAMES, None);
        // src -?main -?java merge into ONE row (the SOURCE_ROOT arm breaks after java is
        // appended -?model.ts:206-219 checks the current end before extending), and the package
        // chain below it joins with "." (chainSeparator: parent rel src/main/java matches java).
        let first = &model.children.get(root).unwrap()[0];
        assert_eq!(first.label, "src/main/java");
        assert_eq!(first.path, format!("{root}/src/main/java"));
        let pkgs = model.children.get(&first.key).unwrap();
        assert_eq!(pkgs[0].label, "com.acme");
        assert_eq!(pkgs[0].path, format!("{root}/src/main/java/com/acme"));
    }

    #[test]
    fn placeholder_row_and_keys() {
        let root = "C:/p";
        let mut listings = HashMap::new();
        listings.insert(root.into(), vec![entry(root, "a.txt", false, false)]);
        let opts = TreeOptions::default();
        let model = build_model(root, "p", &listings, &opts, &EMPTY_NAMES, Some((root, NewKind::File)));
        let kids = model.children.get(root).unwrap();
        assert_eq!(kids[0].key, format!("{root}{PLACEHOLDER_SUFFIX}"));
        assert_eq!(kids[0].placeholder, Some(NewKind::File));
        assert_eq!(kids[1].label, "a.txt");
    }

    #[test]
    fn visible_rows_follow_expansion() {
        let root = "C:/p";
        let mut listings = HashMap::new();
        listings.insert(root.into(), vec![entry(root, "d", true, false), entry(root, "f.txt", false, false)]);
        listings.insert(format!("{root}/d"), vec![entry(root, "d/inner.txt", false, false)]);
        let opts = TreeOptions { compact: false, ..Default::default() };
        let model = build_model(root, "p", &listings, &opts, EMPTY_NAMES, None);
        let (rows, pending) = visible_rows(&model, &[root.into()]);
        assert_eq!(rows, vec![root.to_string(), format!("{root}/d"), format!("{root}/f.txt")]);
        assert!(pending.is_empty());
        // An expanded folder whose listing never loaded reports pending (Tree.tsx loading row).
        let mut unloaded = model.clone();
        unloaded.children.remove(&format!("{root}/d"));
        let (rows2, pending2) = visible_rows(&unloaded, &[root.into(), format!("{root}/d")]);
        assert_eq!(rows2, vec![root.to_string(), format!("{root}/d"), format!("{root}/f.txt")]);
        assert_eq!(pending2, vec![format!("{root}/d")]);
        // Collapse hides children.
        let (rows3, _) = visible_rows(&model, &[]);
        assert_eq!(rows3, vec![root.to_string()]);
        // keyOfPath holds every loaded path: the exact node wins (model.ts:569-575).
        assert_eq!(node_key_for(&model, &format!("{root}/d/inner.txt")).as_deref(), Some(format!("{root}/d/inner.txt").as_str()));
        // A path never loaded resolves to its closest shown ancestor.
        assert_eq!(node_key_for(&model, &format!("{root}/missing/deep.txt")).as_deref(), Some(root));
    }

    fn status(path: &str, staged: Option<ChangeKind>, unstaged: Option<ChangeKind>) -> FileStatus {
        FileStatus {
            path: path.into(),
            rel_path: path.to_string(),
            staged,
            unstaged,
            renamed_from: None,
        }
    }

    #[test]
    fn effective_kind_matches_reference_table() {
        // vcs/model.ts:10-25 arms.
        assert_eq!(effective_kind(None, Some(ChangeKind::Untracked)), Some(VcsKind::Untracked));
        assert_eq!(effective_kind(Some(ChangeKind::Added), Some(ChangeKind::Untracked)), Some(VcsKind::Added));
        assert_eq!(effective_kind(Some(ChangeKind::Modified), Some(ChangeKind::Untracked)), Some(VcsKind::Modified));
        assert_eq!(effective_kind(None, Some(ChangeKind::Ignored)), Some(VcsKind::Ignored));
        assert_eq!(effective_kind(Some(ChangeKind::Added), Some(ChangeKind::Deleted)), None);
        assert_eq!(effective_kind(Some(ChangeKind::Renamed), None), Some(VcsKind::Renamed));
        assert_eq!(effective_kind(Some(ChangeKind::Conflicted), None), Some(VcsKind::Conflicted));
        assert_eq!(effective_kind(None, None), None);
        assert_eq!(VcsKind::Untracked.label(), "Unversioned");
        assert_eq!(VcsKind::Conflicted.label(), "Merge conflict");
        assert_eq!(VcsKind::Modified.token(), "vcs-modified");
        assert_eq!(VcsKind::Renamed.token(), "vcs-modified");
    }

    fn decos(dirty_dirs: bool) -> Decorations {
        let root = "C:/p";
        Decorations::from_status(
            &[
                status(&format!("{root}/a/mod.txt"), None, Some(ChangeKind::Modified)),
                status(&format!("{root}/a/conflict.txt"), Some(ChangeKind::Conflicted), None),
                status(&format!("{root}/b/new.txt"), None, Some(ChangeKind::Untracked)),
                status(&format!("{root}/skip/x.txt"), None, Some(ChangeKind::Ignored)),
                // Git reports a whole untracked folder as one `dir/` entry (model.ts:71-72).
                status(&format!("{root}/brand/"), None, Some(ChangeKind::Untracked)),
            ],
            dirty_dirs,
        )
    }

    #[test]
    fn folder_colour_propagation_precedence() {
        // Hotfix-8: propagation is the `showDirtyDirectories` argument — ON here (the
        // reference default is OFF, tested in dirty_directories_gate below).
        let root = "C:/p";
        let decos = decos(true);
        // Own row keeps its kind.
        assert_eq!(decos.get(&format!("{root}/a/mod.txt")).unwrap().kind, VcsKind::Modified);
        // Folder a: conflicted beats modified (FOLDER_PRECEDENCE).
        assert_eq!(decos.get(&format!("{root}/a")).unwrap().kind, VcsKind::Conflicted);
        // Ignored rows fade and never propagate.
        let ig = decos.get(&format!("{root}/skip/x.txt")).unwrap();
        assert!(ig.faded && ig.kind == VcsKind::Ignored);
        assert!(decos.get(&format!("{root}/skip")).is_none() || decos.get(&format!("{root}/skip")).unwrap().kind != VcsKind::Ignored);
        // Untracked propagates.
        assert_eq!(decos.get(&format!("{root}/b")).unwrap().kind, VcsKind::Untracked);
    }

    #[test]
    fn dirty_directories_gate() {
        // vcs.showDirtyDirectories = false (behaviorSchema default; store.ts:243 passes it as
        // the propagate= argument): a folder no longer inherits a changed FILE descendant's
        // colour, but a git-reported `dir/` untracked entry still decorates its own row and
        // its subtree (model.ts:71-72 is not the propagate arm), and own rows keep their kind.
        let root = "C:/p";
        let off = decos(false);
        assert_eq!(off.get(&format!("{root}/a/mod.txt")).unwrap().kind, VcsKind::Modified, "own file row unaffected");
        assert_eq!(off.get(&format!("{root}/brand")).unwrap().kind, VcsKind::Untracked, "dir/ entry row itself");
        assert_eq!(off.get(&format!("{root}/brand/inner.java")).unwrap().kind, VcsKind::Untracked, "subtree arm survives");
        assert!(off.get(&format!("{root}/a")).is_none(), "no descendant propagation for changed files");
        assert!(off.get(&format!("{root}/b")).is_none(), "same for folder-of-untracked-file");
        // ON re-opens both arms (the hf8 before/after pair).
        let on = decos(true);
        assert_eq!(on.get(&format!("{root}/a")).unwrap().kind, VcsKind::Conflicted);
        assert_eq!(on.get(&format!("{root}/b")).unwrap().kind, VcsKind::Untracked);
    }

    #[test]
    fn name_validation_table() {
        let sibs = vec!["taken.txt".to_string()];
        assert_eq!(validate_name("", &sibs, true, None, true, true).error.as_deref(), Some("Name cannot be empty"));
        assert_eq!(
            validate_name("a<b", &sibs, true, None, true, true).error.as_deref(),
            Some("'a<b' is not a valid file name")
        );
        assert_eq!(
            validate_name("con.txt", &sibs, true, None, true, true).error.as_deref(),
            Some("'con.txt' is not a valid file name")
        );
        assert_eq!(validate_name("a/b", &sibs, false, None, true, true).error.as_deref(), Some("Name cannot contain '/'"));
        assert_eq!(
            validate_name("TAKEN.TXT", &sibs, true, None, true, true).error.as_deref(),
            Some("'TAKEN.TXT' already exists")
        );
        // Renaming to itself passes; nested creates are allowed for New.
        assert_eq!(validate_name("taken.txt", &sibs, true, Some("taken.txt"), true, true).error, None);
        assert_eq!(validate_name("a/b/c.txt", &sibs, true, None, true, true).error, None);
        assert_eq!(validate_name(" x ", &sibs, true, None, true, true).warning.as_deref(), Some("Name has leading or trailing spaces"));
        assert_eq!(validate_name("..", &sibs, true, None, true, true).error.as_deref(), Some("'..' is not a valid name"));
    }

    #[test]
    fn unique_copy_names() {
        let taken = |c: &str| c == "Foo.kt" || c == "Foo copy.kt";
        assert_eq!(unique_name("Foo.kt", &taken, false), "Foo copy 2.kt");
        assert_eq!(unique_name("Free.kt", &taken, false), "Free.kt");
        assert_eq!(unique_name("src", &|c| c == "src", true), "src copy");
    }

    #[test]
    fn typeahead_matches_fuzzily_and_wraps() {
        let labels: Vec<String> = ["README.md", "src", "settings.rs", "engine.rs"].iter().map(|s| s.to_string()).collect();
        // Speed search scans forward from the lead, inclusive (Tree.tsx:492 findMatch(lead, 1,
        // true, q)): from row 0, "en" first fuzzy-hits settings.rs (e…n), matching the reference.
        let hit = find_match(&labels, Some(0), 1, "en", true, true).unwrap();
        assert_eq!(labels[hit], "settings.rs");
        let eng = find_match(&labels, Some(3), 1, "eng", true, true).unwrap();
        assert_eq!(labels[eng], "engine.rs", "inclusive scan starts at the lead");
        // A lead after the hit wraps around to it.
        let wrap = find_match(&labels, Some(3), 1, "src", true, true).unwrap();
        assert_eq!(labels[wrap], "src");
        // Backward scan from the lead.
        let back = find_match(&labels, Some(2), -1, "src", true, true).unwrap();
        assert_eq!(labels[back], "src");
        // No wrap (Home/End in speed search, Tree.tsx:549) stops past the start.
        assert_eq!(find_match(&labels, Some(1), -1, "settings", false, false), None);
        assert_eq!(find_match(&labels, Some(0), 1, "zzz", true, true), None);
    }

    #[test]
    fn keyboard_nav_within_visible_rows() {
        let root = "C:/p";
        let mut listings = HashMap::new();
        listings.insert(root.into(), vec![entry(root, "d", true, false), entry(root, "f.txt", false, false)]);
        listings.insert(format!("{root}/d"), vec![entry(root, "d/i.txt", false, false)]);
        let opts = TreeOptions { compact: false, ..Default::default() };
        let model = build_model(root, "p", &listings, &opts, EMPTY_NAMES, None);
        let parent_of_key = |k: &str| -> Option<String> {
            for (pk, kids) in model.children.iter() {
                if kids.iter().any(|n| n.key == k) {
                    return Some(pk.clone());
                }
            }
            None
        };
        let is_dir = |k: &str| model.roots.iter().chain(model.children.values().flatten()).any(|n| n.key == k && n.dir);
        // Right on a collapsed folder expands.
        let rows = vec![root.to_string(), format!("{root}/d"), format!("{root}/f.txt")];
        let nav = nav_horizontal(&rows, 1, true, &[], &is_dir, &parent_of_key);
        assert_eq!(nav, Nav::Expand(format!("{root}/d")));
        // Right while open selects the child; Left collapses; Left on a leaf selects parent.
        let open = vec![root.to_string(), format!("{root}/d")];
        let rows2 = vec![root.to_string(), format!("{root}/d"), format!("{root}/d/i.txt")];
        assert_eq!(nav_horizontal(&rows2, 1, true, &open, &is_dir, &parent_of_key), Nav::Select(2));
        assert_eq!(nav_horizontal(&rows2, 2, false, &open, &is_dir, &parent_of_key), Nav::Select(1));
        // Vertical: with no lead, both arrows select the FIRST row (Tree.tsx:522-524 calls
        // step(-1, 1) either way); bounds hold; paging clamps.
        assert_eq!(nav_step(None, 3, 1), Some(0));
        assert_eq!(nav_step(None, 3, -1), Some(0));
        assert_eq!(nav_step(Some(2), 3, 1), Some(2), "last row stays (Tree.tsx step returns i)");
        assert_eq!(nav_step(Some(2), 3, -1), Some(1));
        assert_eq!(nav_edge(3, true), Some(0));
        assert_eq!(nav_edge(3, false), Some(2));
        assert_eq!(nav_page(Some(0), 10, 1, 4), Some(4));
        assert_eq!(nav_page(Some(9), 10, 1, 4), Some(9));
        assert_eq!(nav_page(Some(1), 10, -1, 4), Some(0));
        assert_eq!(page_rows(300.0, 24.0), 11, "floor(300/24)-1 (Tree.tsx:486)");
        let range = range_keys(&rows2, Some(0), 2);
        assert_eq!(range.len(), 3);
    }

    #[test]
    fn icon_mapping_table() {
        // Extension arms (EXT_ICONS).
        assert_eq!(file_icon_name("main.rs"), "file-rust");
        assert_eq!(file_icon_name("app.tsx"), "file-tsx");
        assert_eq!(file_icon_name("index.JS"), "file-js", "case-insensitive");
        assert_eq!(file_icon_name("a.gradle.kts"), "file-gradle-kts", "two-part extension wins");
        assert_eq!(file_icon_name("Cargo.lock"), "file-cargo-lock", "exact name arm beats extension");
        // Exact-name arms (FILE_NAMES) beat extensions.
        assert_eq!(file_icon_name("Cargo.toml"), "file-cargo");
        assert_eq!(file_icon_name("Dockerfile"), "file-docker");
        assert_eq!(file_icon_name("README"), "file-readme");
        assert_eq!(file_icon_name(".gitignore"), "file-ignored");
        assert_eq!(file_icon_name("package.json"), "file-npm");
        // Name patterns.
        assert_eq!(file_icon_name("docker-compose.yml"), "file-docker");
        assert_eq!(file_icon_name("compose.dev.yaml"), "file-docker");
        assert_eq!(file_icon_name("LICENSE"), "file-license");
        assert_eq!(file_icon_name("LICENSE.md"), "file-license");
        assert_eq!(file_icon_name("LICENSE-MIT"), "file-license");
        // Source-faithful quirk: the pattern's dot arm only accepts md/txt/rst, so the
        // extension lookup runs on "mit" and the glyph falls back (icons.tsx:946,1083-1091).
        assert_eq!(file_icon_name("LICENSE.MIT"), "file-unknown");
        assert_eq!(file_icon_name(".env.local"), "file-dotenv");
        assert_eq!(file_icon_name("requirements-dev.txt"), "file-requirements");
        assert_eq!(file_icon_name("tsconfig.app.json"), "file-config");
        assert_eq!(file_icon_name("vite.config.ts"), "file-config");
        assert_eq!(file_icon_name(".eslintrc.json"), "file-config");
        // No dot / dotfile without a name match -?file-text (icons.tsx:1083-1084 `dot <= 0`);
        // a known-shape name with an unmapped extension -?file-unknown.
        assert_eq!(file_icon_name("LICENSEX"), "file-text", "no dot: the extension lookup never runs");
        assert_eq!(file_icon_name("noext"), "file-text");
        assert_eq!(file_icon_name(".hidden"), "file-text");
        assert_eq!(file_icon_name("x.qqq"), "file-unknown");
        // CODE_EXT falls back to file-code.
        assert_eq!(file_icon_name("m.nim"), "file-code");
        assert_eq!(file_icon_name("a.sol"), "file-code");
    }

    #[test]
    fn node_icon_rules() {
        let mut node = Node {
            key: "C:/p/src".into(),
            path: "C:/p/src".into(),
            chain: vec!["C:/p/src".into()],
            label: "src".into(),
            dir: true,
            root: false,
            ignored: false,
            excluded: false,
            symlink: false,
            placeholder: None,
            detail: None,
        };
        assert_eq!(node_icon_name(&node, None), "folder");
        assert_eq!(node_icon_name(&node, Some("source")), "folder-source");
        assert_eq!(node_icon_name(&node, Some("excluded")), "folder-excluded");
        node.root = true;
        assert_eq!(node_icon_name(&node, None), "module", "project root uses the module glyph");
        node.root = false;
        node.dir = false;
        node.label = "main.rs".into();
        assert_eq!(node_icon_name(&node, None), "file-rust");
        node.placeholder = Some(NewKind::Dir);
        assert_eq!(node_icon_name(&node, None), "folder");
        node.placeholder = Some(NewKind::File);
        assert_eq!(node_icon_name(&node, None), "file");
    }

    #[test]
    fn regex_subset_matches_reference_patterns() {
        // The eight NAME_PATTERNS (icons.tsx:942-951), pinned against the JS semantics.
        assert!(re_match(r"^(dockerfile|containerfile)[.-]", "dockerfile.dev"));
        assert!(!re_match(r"^(dockerfile|containerfile)[.-]", "dockerfile"));
        assert!(re_match(r"^(docker-)?compose([.-][\w-]+)?\.(ya?ml)$", "compose.yaml"));
        assert!(re_match(r"^(docker-)?compose([.-][\w-]+)?\.(ya?ml)$", "docker-compose.dev.yml"));
        assert!(!re_match(r"^(docker-)?compose([.-][\w-]+)?\.(ya?ml)$", "compose.toml"));
        assert!(re_match(r"^\.env(\.|$)", ".env"));
        assert!(re_match(r"^\.env(\.|$)", ".env.local"));
        assert!(!re_match(r"^\.env(\.|$)", "env"));
        assert!(re_match(r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "license"));
        assert!(re_match(r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "licence"));
        assert!(re_match(r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "licence.md"));
        assert!(re_match(r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "copying.txt"));
        // JS semantics: ".mit" is not in (md|txt|rst), the "--? arm needs a leading dash -?the
        // reference leaves LICENSE.MIT to the extension lookup (file-unknown).
        assert!(!re_match(r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "licence.mit"));
        assert!(!re_match(r"^(licen[cs]e|copying)(-[\w.-]+|\.(md|txt|rst))?$", "licenses.md"));
        assert!(re_match(r"^requirements([.-][\w.-]*)?\.(txt|in)$", "requirements.txt"));
        assert!(re_match(r"^(ts|js)config(\.[\w-]+)?\.json$", "jsconfig.json"));
        assert!(re_match(r"\.config\.[cm]?[jt]s$", "rollup.config.mjs"));
        assert!(re_match(
            r"^\.(eslintrc|prettierrc|stylelintrc|babelrc|swcrc|lintstagedrc|commitlintrc|markdownlintrc)(\.|$)",
            ".babelrc"
        ));
        assert!(!re_match(
            r"^\.(eslintrc|prettierrc|stylelintrc|babelrc|swcrc|lintstagedrc|commitlintrc|markdownlintrc)(\.|$)",
            ".babelrcx"
        ));
        // Unanchored + multi-char alternatives + nested groups.
        assert!(re_match(r"^(a|abc)d$", "abcd"));
        assert!(re_match(r"x+", "axxb"));
    }

    #[test]
    fn options_json_roundtrip() {
        let mut o = TreeOptions::default();
        o.show_hidden = true;
        o.sort_by = SortBy::Modified;
        o.compact = false;
        let v = o.to_json();
        assert_eq!(v["showHidden"], serde_json::json!(true));
        assert_eq!(v["sortBy"], serde_json::json!("modified"));
        assert_eq!(TreeOptions::from_json(&v), o);
        // storedOptions(): a bad sortBy falls back to name (store.ts:67).
        let bad = serde_json::json!({ "sortBy": "size", "compact": false });
        let r = TreeOptions::from_json(&bad);
        assert_eq!(r.sort_by, SortBy::Name);
        assert!(!r.compact);
        assert!(r.show_excluded, "missing keys keep defaults");
    }

    #[test]
    fn delete_dialog_texts_and_next_selection() {        assert_eq!(delete_question(&["src".into()], true), "Delete 'src' and its contents?");
        assert_eq!(delete_question(&["a.txt".into()], false), "Delete 'a.txt'?");
        assert_eq!(delete_question(&["a".into(), "b".into()], false), "Delete 2 items?");
        let rows = vec!["x".to_string(), "y".to_string(), "z".to_string()];
        assert_eq!(selection_after_delete(&rows, &["y".to_string()]).as_deref(), Some("z"));
        assert_eq!(selection_after_delete(&rows, &["z".to_string()]).as_deref(), Some("y"));
        assert_eq!(selection_after_delete(&rows, &["x".to_string(), "y".to_string(), "z".to_string()]), None);
    }
}
