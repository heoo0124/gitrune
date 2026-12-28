//! Hotfix-3b (user screenshot 2): the top-bar Branches popup model — collapsible group
//! headers, the Recent / favorites stores, prefix folders, tags and the gear options,
//! ported from the reference one function at a time:
//! * `src/features/vcs/branches.ts:159-289` (sort/rank/recent/tags/prefixTreeRows/buildBranchRows),
//! * `src/features/vcs/branchOps.ts:17-36, 688-726` (recents + favorites storage),
//! * `src/features/vcs/BranchWidget.tsx:128-227, 286-484` (options + popup panel).
//!
//! The reference keeps its lists in browser `localStorage` keyed
//! `openidea.vcs.recentBranches:<root>` / `openidea.vcs.favoriteBranches:<root>` /
//! `openidea.vcs.branchesPopup.options`; this shell maps them onto its own per-project
//! json blob lane under the config dir (`branches-popup.json`, one project-keyed map —
//! the same pattern as `github.rs`'s `github.json`), declared deviation in v5-log.md.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::model::fuzzy_match;

/// `branches.ts:179 MAX_RECENT` — rows the RECENT section shows. The STORE cap is
/// separate: `branchOps.ts:32` calls `pushRecent` with its default `max = 20`
/// (`branches.ts:287`), so 5 is only the display slice (recon correction).
pub const MAX_RECENT: usize = 5;
/// `branches.ts:287` `pushRecent(list, name, max = 20)`.
pub const RECENT_STORE_CAP: usize = 20;
/// `branches.ts:291 DEFAULT_FAVORITES`.
pub const DEFAULT_FAVORITES: [&str; 2] = ["main", "master"];

// ---------------------------------------------------------------------------
// pure row model (`branches.ts:20-37 BranchRow`)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupRowKind {
    /// `type: "action"` — one of the popup's top actions.
    Action,
    /// `type: "section"` — a separator (empty label; `branches.ts:22`).
    Section,
    /// `type: "group"` — Recent/Local/Remote/Tags header (depth 0) or a prefix folder.
    Group,
    /// `type: "branch"`.
    Branch,
    /// `type: "tag"`.
    Tag,
}

/// One visual row of the popup list. `key` mirrors the reference's React keys
/// (`group:local`, `folder:local:feat`, `local:feat/x`, `tag:v1.0`, `action:vcs.push`,
/// `separator:tree`) so evidence and a11y speak the same ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupRow {
    pub kind: PopupRowKind,
    pub key: String,
    /// Group label / folder name / shown branch name (last segment inside a folder) / tag.
    pub label: String,
    /// Full branch or tag name for Branch/Tag rows.
    pub name: Option<String>,
    pub depth: u32,
    /// Group rows: whether their subtree shows.
    pub expanded: bool,
    /// Branch rows.
    pub current: bool,
    pub remote: bool,
    pub favorite: bool,
    /// Which of the four sections a Group/Branch row belongs to (`recent`/`local`/`remote`/`tags`).
    pub group: Option<&'static str>,
    /// Action rows: the action id.
    pub action_id: Option<&'static str>,
}

/// A branch as the model needs it (subset of `ide_vcs::Branch`, so the pure layer tests
/// without the engine).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Br {
    pub name: String,
    pub remote: bool,
    pub current: bool,
}

impl Br {
    pub fn new(name: &str, remote: bool) -> Self {
        Self { name: name.into(), remote, current: false }
    }
}

// ---------------------------------------------------------------------------
// recents (`branches.ts:287-289 pushRecent`, `branchOps.ts:17-36`)

/// `pushRecent`: move `name` to the front, dedupe, cap at `max`.
pub fn push_recent(list: &[String], name: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(list.len() + 1);
    out.push(name.to_string());
    out.extend(list.iter().filter(|n| n.as_str() != name).cloned());
    out.truncate(max);
    out
}

/// `recentLocal` (`branches.ts:182-188`): stored recents that still exist as LOCAL
/// branches, newest first, the current one excluded, sliced to MAX_RECENT.
pub fn recent_local(local: &[Br], recent: &[String]) -> Vec<Br> {
    let by_name: HashMap<&str, &Br> = local.iter().map(|b| (b.name.as_str(), b)).collect();
    recent
        .iter()
        .filter_map(|n| by_name.get(n.as_str()).copied())
        .filter(|b| !b.current)
        .take(MAX_RECENT)
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------
// favorites (`branches.ts:291-297`, `branchOps.ts:709-726`)

/// `shortRemoteName` (`branches.ts:174-177`): `origin/feature/x` → `feature/x`.
pub fn short_remote_name(name: &str) -> &str {
    match name.find('/') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

/// `isFavoriteBranch` (`branches.ts:294-297`): the stored list wins; until the user edits
/// it, `main` / `master` are favorites (remote names compared on their short form).
pub fn is_favorite_branch(b: &Br, stored: Option<&[String]>) -> bool {
    match stored {
        Some(list) => list.iter().any(|n| n == &b.name),
        None => {
            let shown = if b.remote { short_remote_name(&b.name) } else { &b.name };
            DEFAULT_FAVORITES.contains(&shown)
        }
    }
}

/// `toggleFavoriteBranch` (`branchOps.ts:709-726`): the FIRST edit seeds the base from the
/// defaults currently shown (main/master among `branches`), then toggles `name`.
pub fn toggle_favorite(
    stored: Option<&[String]>,
    branches: &[Br],
    name: &str,
) -> Vec<String> {
    let base: Vec<String> = match stored {
        Some(list) => list.to_vec(),
        None => branches.iter().filter(|b| is_favorite_branch(b, None)).map(|b| b.name.clone()).collect(),
    };
    if base.iter().any(|n| n == name) {
        base.into_iter().filter(|n| n != name).collect()
    } else {
        base.into_iter().chain(std::iter::once(name.to_string())).collect()
    }
}

// ---------------------------------------------------------------------------
// ordering (`branches.ts:159-171`)

fn rank(b: &Br, favorites: Option<&[String]>) -> u8 {
    if b.current {
        0
    } else if is_favorite_branch(b, favorites) {
        1
    } else {
        2
    }
}

/// `localeCompare` stand-in: case-insensitive, ties on the raw name (NOTE: no ICU collation
/// in std — ASCII branch names order identically; declared in v5-log).
fn name_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// `sortLocal` (`branches.ts:165-167`): current → favorites → rest, name order within rank.
pub fn sort_local(branches: &[Br], favorites: Option<&[String]>) -> Vec<Br> {
    let mut v: Vec<Br> = branches.iter().filter(|b| !b.remote).cloned().collect();
    v.sort_by(|a, b| rank(a, favorites).cmp(&rank(b, favorites)).then_with(|| name_cmp(&a.name, &b.name)));
    v
}

/// `sortRemote` (`branches.ts:169-171`): same rank order, drops `*/HEAD` rows.
pub fn sort_remote(branches: &[Br], favorites: Option<&[String]>) -> Vec<Br> {
    let mut v: Vec<Br> = branches.iter().filter(|b| b.remote && !b.name.ends_with("/HEAD")).cloned().collect();
    v.sort_by(|a, b| rank(a, favorites).cmp(&rank(b, favorites)).then_with(|| name_cmp(&a.name, &b.name)));
    v
}

/// `sortTags` (`branches.ts:191-192`): newest version first — the reverse numeric
/// `localeCompare(..., {numeric:true})`: v2.0 before v1.0, v10 before v9.
pub fn sort_tags(tags: &[String]) -> Vec<String> {
    let mut v = tags.to_vec();
    v.sort_by(|a, b| numeric_cmp(b, a));
    v
}

/// Numeric-aware string compare (the ICU `numeric: true` stand-in): digit runs compare by
/// value, text runs case-insensitively (ties raw).
fn numeric_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let ra = num_runs(a);
    let rb = num_runs(b);
    let mut i = 0;
    while i < ra.len() && i < rb.len() {
        let ord = match (&ra[i], &rb[i]) {
            (Run::Num(x), Run::Num(y)) => x.cmp(y),
            (Run::Num(_), Run::Txt(_)) => std::cmp::Ordering::Less,
            (Run::Txt(_), Run::Num(_)) => std::cmp::Ordering::Greater,
            (Run::Txt(x), Run::Txt(y)) => x.to_lowercase().cmp(&y.to_lowercase()).then_with(|| x.cmp(y)),
        };
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
        i += 1;
    }
    (ra.len() - i).cmp(&(rb.len() - i))
}

enum Run<'a> {
    Num(u128),
    Txt(&'a str),
}

fn num_runs(s: &str) -> Vec<Run<'_>> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let n = s[start..i].parse::<u128>().unwrap_or(u128::MAX);
            out.push(Run::Num(n));
        } else {
            let start = i;
            while i < bytes.len() && !bytes[i].is_ascii_digit() {
                i += 1;
            }
            out.push(Run::Txt(&s[start..i]));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// the gear options (`BranchWidget.tsx:142-175`)

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PopupOptions {
    pub group_by_prefix: bool,
    pub show_recent: bool,
    pub show_tags: bool,
}

impl Default for PopupOptions {
    /// `loadOptions` (`BranchWidget.tsx:151`): all three on.
    fn default() -> Self {
        Self { group_by_prefix: true, show_recent: true, show_tags: true }
    }
}

// ---------------------------------------------------------------------------
// build the rows (`branches.ts:203-283 buildBranchRows`)

/// One popup action: (id, label, group) — `BranchWidget.tsx:128-134 POPUP_ACTIONS`.
pub type PopupAction<'a> = (&'a str, &'a str, &'a str);

/// The five rows on top of the single-repo popup (reference order verbatim; the sync
/// group separates from the branch group by a separator, `branches.ts:141-157`).
pub const POPUP_ACTIONS: [PopupAction<'static>; 5] = [
    ("vcs.update", "Update Project…", "sync"),
    ("vcs.commit", "Commit…", "sync"),
    ("vcs.push", "Push…", "sync"),
    ("vcs.newBranch", "New Branch…", "branch"),
    ("vcs.checkoutRevision", "Checkout Tag or Revision…", "branch"),
];

/// `withExpanded` (`branches.ts:50-52`): the map copy with `key` set.
pub fn with_expanded(expanded: &HashMap<String, bool>, key: &str, open: bool) -> HashMap<String, bool> {
    let mut m = expanded.clone();
    m.insert(key.to_string(), open);
    m
}

/// `buildBranchRows(branches, recent, query, actions, favorites, tags, options + expanded)`.
/// Row order = reference: actions (group-separated), then a separator, then the tree
/// Recent → Local → Remote → Tags. With a query every group opens and Recent is dropped
/// so each branch appears once (`branches.ts:200-201`).
pub fn build_popup_rows(
    branches: &[Br],
    recents: &[String],
    query: &str,
    actions: &[PopupAction<'static>],
    favorites: Option<&[String]>,
    tags: &[String],
    options: &PopupOptions,
    expanded: &HashMap<String, bool>,
) -> Vec<PopupRow> {
    let q = query.trim();
    let has_q = !q.is_empty();
    // branches.ts:214-217: with a query, a row survives only when its name fuzzy-matches.
    let matches = |text: &str| -> bool { q.is_empty() || fuzzy_match(text, q).is_some() };
    // branches.ts:218: a query forces every group open, else the stored/default state.
    let open = |key: &str, by_default: bool| has_q || *expanded.get(key).unwrap_or(&by_default);

    // actionRows(actions, match, separators = !q)  (branches.ts:141-157, 219)
    let mut rows: Vec<PopupRow> = Vec::new();
    let mut last_group: Option<&str> = None;
    for (id, label, group) in actions {
        if !matches(label) {
            continue;
        }
        if !has_q && !rows.is_empty() && Some(*group) != last_group {
            rows.push(section(&format!("separator:action:{id}")));
        }
        last_group = Some(group);
        rows.push(PopupRow {
            kind: PopupRowKind::Action,
            key: format!("action:{id}"),
            label: (*label).to_string(),
            name: None,
            depth: 0,
            expanded: false,
            current: false,
            remote: false,
            favorite: false,
            group: None,
            action_id: Some(id),
        });
    }

    let mut tree: Vec<PopupRow> = Vec::new();
    let push_group = |group: &'static str,
                          label: &str,
                          list: &[Br],
                          by_default: bool,
                          tree: &mut Vec<PopupRow>| {
        let items: Vec<&Br> = list.iter().filter(|b| matches(&b.name)).collect();
        if items.is_empty() {
            return;
        }
        let key = format!("group:{group}");
        let expanded_now = open(&key, by_default);
        tree.push(PopupRow {
            kind: PopupRowKind::Group,
            key,
            label: label.to_string(),
            name: None,
            depth: 0,
            expanded: expanded_now,
            current: false,
            remote: false,
            favorite: false,
            group: Some(group),
            action_id: None,
        });
        if !expanded_now {
            return;
        }
        prefix_level(
            tree,
            group,
            &items,
            &format!("folder:{group}:"),
            "",
            1,
            options.group_by_prefix,
            &open,
            favorites,
        );
    };

    let local = sort_local(branches, favorites);
    // branches.ts:266: the Recent section is skipped while searching or when Show Recent is off.
    let rec: Vec<Br> = if has_q || !options.show_recent { Vec::new() } else { recent_local(&local, recents) };
    push_group("recent", "Recent", &rec, true, &mut tree);
    push_group("local", "Local", &local, rec.is_empty(), &mut tree);
    let remote = sort_remote(branches, favorites);
    push_group("remote", "Remote", &remote, false, &mut tree);
    if options.show_tags {
        let tag_rows: Vec<PopupRow> = sort_tags(tags)
            .into_iter()
            .filter(|t| matches(t))
            .map(|t| PopupRow {
                kind: PopupRowKind::Tag,
                key: format!("tag:{t}"),
                label: t.clone(),
                name: Some(t),
                depth: 1,
                expanded: false,
                current: false,
                remote: false,
                favorite: false,
                group: Some("tags"),
                action_id: None,
            })
            .collect();
        if !tag_rows.is_empty() {
            let expanded_now = open("group:tags", false);
            tree.push(PopupRow {
                kind: PopupRowKind::Group,
                key: "group:tags".to_string(),
                label: "Tags".to_string(),
                name: None,
                depth: 0,
                expanded: expanded_now,
                current: false,
                remote: false,
                favorite: false,
                group: Some("tags"),
                action_id: None,
            });
            if expanded_now {
                tree.extend(tag_rows);
            }
        }
    }
    if !tree.is_empty() && !rows.is_empty() {
        rows.push(section("separator:tree"));
    }
    rows.extend(tree);
    rows
}

fn section(key: &str) -> PopupRow {
    PopupRow {
        kind: PopupRowKind::Section,
        key: key.to_string(),
        label: String::new(),
        name: None,
        depth: 0,
        expanded: false,
        current: false,
        remote: false,
        favorite: false,
        group: None,
        action_id: None,
    }
}

/// `prefixTreeRows` (`branches.ts:75-131`) inlined recursively: at each level the pinned
/// leaves (current / favorites) first, then the folders by name (expanded ones emit their
/// children), then the remaining leaves in list order. Ungrouped: the full names.
fn prefix_level<'a>(
    out: &mut Vec<PopupRow>,
    group: &'static str,
    list: &[&'a Br],
    key_prefix: &str,
    path: &str,
    depth: u32,
    grouped: bool,
    open: &dyn Fn(&str, bool) -> bool,
    favorites: Option<&[String]>,
) {
    if !grouped {
        for b in list {
            out.push(branch_row(group, b, &b.name, depth, favorites));
        }
        return;
    }
    let mut folders: Vec<(String, Vec<&'a Br>)> = Vec::new();
    let mut leaves: Vec<&'a Br> = Vec::new();
    for b in list {
        // branches.ts:95-101: the split segment ends at the first '/', but "x/" / "/x"
        // remain plain leaves.
        let rest = b.name.strip_prefix(path).unwrap_or(&b.name);
        if let Some(i) = rest.find('/') {
            if i > 0 && i < rest.len() - 1 {
                let seg = &rest[..i];
                match folders.iter_mut().find(|(s, _)| s == seg) {
                    Some((_, v)) => v.push(b),
                    None => folders.push((seg.to_string(), vec![b])),
                }
                continue;
            }
        }
        leaves.push(b);
    }
    for b in leaves.iter().filter(|b| is_pinned(b, favorites)) {
        let shown = b.name.strip_prefix(path).unwrap_or(&b.name);
        out.push(branch_row(group, b, shown, depth, favorites));
    }
    folders.sort_by(|a, b| name_cmp(&a.0, &b.0));
    for (seg, inner) in folders {
        let folder_path = format!("{path}{seg}");
        let key = format!("{key_prefix}{folder_path}");
        // defaultFolderOpen (branches.ts:134-136): in Recent every folder opens; in Remote
        // the top-level remotes do; a folder holding the current branch does.
        let has_current = inner.iter().any(|b| b.current);
        let by_default = group == "recent" || (group == "remote" && !folder_path.contains('/')) || has_current;
        let expanded = open(&key, by_default);
        out.push(PopupRow {
            kind: PopupRowKind::Group,
            key: key.clone(),
            label: seg,
            name: None,
            depth,
            expanded,
            current: false,
            remote: false,
            favorite: false,
            group: Some(group),
            action_id: None,
        });
        if expanded {
            prefix_level(out, group, &inner, key_prefix, &format!("{folder_path}/"), depth + 1, true, open, favorites);
        }
    }
    for b in leaves.iter().filter(|b| !is_pinned(b, favorites)) {
        let shown = b.name.strip_prefix(path).unwrap_or(&b.name);
        out.push(branch_row(group, b, shown, depth, favorites));
    }
}

fn is_pinned(b: &Br, favorites: Option<&[String]>) -> bool {
    b.current || is_favorite_branch(b, favorites)
}

fn branch_row(group: &'static str, b: &Br, label: &str, depth: u32, favorites: Option<&[String]>) -> PopupRow {
    PopupRow {
        kind: PopupRowKind::Branch,
        // branches.ts:254: the React key is the GROUP + FULL name.
        key: format!("{group}:{}", b.name),
        label: label.to_string(),
        name: Some(b.name.clone()),
        depth,
        expanded: false,
        current: b.current,
        remote: b.remote,
        favorite: is_favorite_branch(b, favorites),
        group: Some(group),
        action_id: None,
    }
}

/// A DOM/a11y-safe element-key fragment for a row key (`:` and `/` would collide with the
/// kit's key path joins; `github.rs:3198 sanitize_key` is the precedent).
pub fn row_key(prefix: &str, key: &str) -> String {
    let mut out = String::with_capacity(prefix.len() + key.len() + 4);
    out.push_str(prefix);
    for c in key.chars() {
        out.push(if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' { c } else { '-' });
    }
    out
}

// ---------------------------------------------------------------------------
// persistence: the per-project json blob lane

/// One project's three persisted pieces (reference localStorage equivalents):
/// `openidea.vcs.recentBranches:<root>` + `openidea.vcs.favoriteBranches:<root>` +
/// `openidea.vcs.branchesPopup.options` (a single global key in the reference; ours lives
/// per project — closer to the reference's intent for per-root recents/favorites and a
/// declared deviation for options).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStores {
    #[serde(default)]
    pub recent_branches: Vec<String>,
    /// `null` = defaults (main/master), mirroring the reference's absent key.
    #[serde(default)]
    pub favorite_branches: Option<Vec<String>>,
    #[serde(default)]
    pub options: PopupOptions,
}

pub fn stores_file(dir: &Path) -> std::path::PathBuf {
    dir.join("branches-popup.json")
}

/// Load one project's stores (defaults when absent/corrupt — the reference's localStorage
/// catch arms return defaults, `branchOps.ts:19-27, 695-707`).
pub fn load_stores(dir: &Path, root: &str) -> ProjectStores {
    let v: serde_json::Value =
        std::fs::read_to_string(stores_file(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    v.get("projects")
        .and_then(|p| p.get(root))
        .and_then(|p| serde_json::from_value::<ProjectStores>(p.clone()).ok())
        .unwrap_or_default()
}

/// Merge one project's stores back into the blob (atomic temp+rename, `log.rs:1365` lane).
pub fn save_stores(dir: &Path, root: &str, stores: &ProjectStores) {
    let file = stores_file(dir);
    let mut body: serde_json::Value =
        std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| serde_json::json!({}));
    let entry = serde_json::to_value(stores).unwrap_or_default();
    if !body.is_object() {
        body = serde_json::json!({});
    }
    let projects = body.as_object_mut().expect("object").entry("projects").or_insert_with(|| serde_json::json!({}));
    projects.as_object_mut().expect("object").insert(root.to_string(), entry);
    let tmp = file.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(&body) {
        let _ = std::fs::create_dir_all(&dir);
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}

/// `rememberBranch` (`branchOps.ts:29-36`): push onto the stored recents and persist.
/// Runs on the engine's worker thread after a successful checkout (no frame-loop IO).
pub fn remember_branch(dir: &Path, root: &str, name: &str) {
    if name.is_empty() {
        return;
    }
    let mut stores = load_stores(dir, root);
    stores.recent_branches = push_recent(&stores.recent_branches, name, RECENT_STORE_CAP);
    save_stores(dir, root, &stores);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brs(names: &[(&str, bool)]) -> Vec<Br> {
        names.iter().map(|(n, r)| Br::new(n, *r)).collect()
    }
    fn current(mut v: Vec<Br>, name: &str) -> Vec<Br> {
        for b in v.iter_mut() {
            b.current = b.name == name;
        }
        v
    }
    fn labels(rows: &[PopupRow]) -> Vec<(&str, &str)> {
        rows.iter().map(|r| (r.kind.label(), r.label.as_str())).collect()
    }
    trait KindLabel {
        fn label(&self) -> &'static str;
    }
    impl KindLabel for PopupRowKind {
        fn label(&self) -> &'static str {
            match self {
                PopupRowKind::Action => "action",
                PopupRowKind::Section => "section",
                PopupRowKind::Group => "group",
                PopupRowKind::Branch => "branch",
                PopupRowKind::Tag => "tag",
            }
        }
    }

    #[test]
    fn recent_store_caps_at_20_display_at_5() {
        // pushRecent default max = 20 (branches.ts:287), NOT 5 (recon correction):
        let mut list: Vec<String> = Vec::new();
        for i in 0..25 {
            list = push_recent(&list, &format!("b{i}"), RECENT_STORE_CAP);
        }
        assert_eq!(list.len(), RECENT_STORE_CAP);
        assert_eq!(list[0], "b24");
        // display slice: MAX_RECENT = 5 (branches.ts:187)
        let local = brs(&[("b24", false), ("b23", false), ("b22", false), ("b21", false), ("b20", false), ("b19", false)]);
        let shown = recent_local(&local, &list);
        assert_eq!(shown.len(), MAX_RECENT);
        assert_eq!(shown[0].name, "b24");
        // dedupe/move-to-front:
        let moved = push_recent(&list, "b5", RECENT_STORE_CAP);
        assert_eq!(moved[0], "b5");
        assert_eq!(moved.iter().filter(|n| *n == "b5").count(), 1);
    }

    #[test]
    fn recent_local_excludes_current_and_missing() {
        let local = current(brs(&[("main", false), ("dev", false)]), "main");
        let recent = vec!["main".to_string(), "gone".to_string(), "dev".to_string()];
        let shown = recent_local(&local, &recent);
        assert_eq!(shown.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), vec!["dev"]);
    }

    #[test]
    fn favorites_default_rule_and_toggle_seed() {
        let all = brs(&[("main", false), ("dev", false), ("origin/main", true), ("origin/x", true)]);
        // defaults: main/master, remotes compared on the short name (branches.ts:296)
        for b in &all {
            let want = matches!(b.name.as_str(), "main" | "origin/main");
            assert_eq!(is_favorite_branch(b, None), want, "{}", b.name);
        }
        // first edit seeds from the shown defaults (branchOps.ts:713-718)
        let after = toggle_favorite(None, &all, "dev");
        assert_eq!(after, vec!["main".to_string(), "origin/main".to_string(), "dev".to_string()]);
        // second edit is against the stored list only — origin/main stays listed, x never was
        let after2 = toggle_favorite(Some(&after), &all, "origin/main");
        assert_eq!(after2, vec!["main".to_string(), "dev".to_string()]);
        // stored empty = nothing is a favorite (the reference stores [] , not null)
        assert!(!is_favorite_branch(&all[0], Some(&Vec::new())));
    }

    #[test]
    fn rank_orders_current_then_favorites_then_alpha() {
        let all = current(brs(&["zeta", "main", "dev", "alpha", "release"].map_slice()), "zeta");
        let fav = Some(vec!["dev".to_string()]);
        let sorted = sort_local(&all, fav.as_deref());
        assert_eq!(sorted.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), vec!["zeta", "dev", "alpha", "main", "release"]);
        // remote list drops origin/HEAD (branches.ts:170)
        let rem = sort_remote(&brs(&[("origin/HEAD", true), ("origin/b", true), ("origin/a", true)]), None);
        assert_eq!(rem.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), vec!["origin/a", "origin/b"]);
    }

    #[test]
    fn tags_newest_numeric_first() {
        let tags: Vec<String> = ["v1.0", "v2.0", "v10.0", "v9.0"].iter().map(|s| s.to_string()).collect();
        let sorted = sort_tags(&tags);
        assert_eq!(sorted, vec!["v10.0", "v9.0", "v2.0", "v1.0"]);
    }

    #[test]
    fn popup_tree_order_headers_and_defaults() {
        let all = current(brs(&[("main", false), ("dev", false), ("origin/main", true)]), "main");
        let recents = vec!["dev".to_string()];
        let tags: Vec<String> = vec!["v1.0".to_string()];
        let rows = build_popup_rows(
            &all,
            &recents,
            "",
            &POPUP_ACTIONS,
            None,
            &tags,
            &PopupOptions::default(),
            &HashMap::new(),
        );
        let got = labels(&rows);
        // actions first (5, one separator between sync and branch groups), tree separator,
        // then Recent (open) / Local (COLLAPSED because Recent is non-empty) / Remote
        // (closed) / Tags (closed) — branches.ts:267-277 + 197.
        assert_eq!(
            got,
            vec![
                ("action", "Update Project…"),
                ("action", "Commit…"),
                ("action", "Push…"),
                ("section", ""),
                ("action", "New Branch…"),
                ("action", "Checkout Tag or Revision…"),
                ("section", ""),
                ("group", "Recent"),
                ("branch", "dev"),
                ("group", "Local"),
                ("group", "Remote"),
                ("group", "Tags"),
            ]
        );
        let local = rows.iter().find(|r| r.key == "group:local").unwrap();
        assert!(!local.expanded, "Local collapses while Recent shows (branches.ts:268)");
        let recent = rows.iter().find(|r| r.key == "group:recent").unwrap();
        assert!(recent.expanded);
        // keys verbatim incl. the group-prefixed branch key (branches.ts:254)
        assert_eq!(rows.iter().find(|r| r.kind == PopupRowKind::Branch).unwrap().key, "recent:dev");
        // NO counts on the headers (reference labels; user's "Local (3)" is an IDEA paraphrase)
        assert_eq!(local.label, "Local");
    }

    #[test]
    fn no_recent_local_opens_and_collapse_persists() {
        let all = current(brs(&[("main", false), ("dev", false)]), "main");
        let rows = build_popup_rows(&all, &[], "", &POPUP_ACTIONS, None, &[], &PopupOptions::default(), &HashMap::new());
        let local = rows.iter().find(|r| r.key == "group:local").unwrap();
        assert!(local.expanded, "Local opens by default when Recent is empty (branches.ts:268)");
        // current first, then favorites (main is a DEFAULT favorite but ALSO current → rank 0)
        assert_eq!(rows.iter().filter(|r| r.kind == PopupRowKind::Branch).map(|r| r.label.as_str()).collect::<Vec<_>>(), vec!["main", "dev"]);
        // user collapse sticks via the expanded map (withExpanded lane)
        let exp = with_expanded(&HashMap::new(), "group:local", false);
        let rows2 = build_popup_rows(&all, &[], "", &POPUP_ACTIONS, None, &[], &PopupOptions::default(), &exp);
        assert!(!rows2.iter().find(|r| r.key == "group:local").unwrap().expanded);
    }

    #[test]
    fn prefix_folders_build_and_expand() {
        let all = current(brs(&[("main", false), ("feat/login", false), ("feat/ui", false), ("fix/crash", false)]), "main");
        let rows = build_popup_rows(&all, &[], "", &[], None, &[], &PopupOptions::default(), &HashMap::new());
        // feat before fix (folder name order), children collapsed until opened — but the
        // FOLDER holding current would auto-open; none holds main. depth-1 folders.
        let folders: Vec<&PopupRow> = rows.iter().filter(|r| r.kind == PopupRowKind::Group && r.depth > 0).collect();
        assert_eq!(folders.iter().map(|f| f.label.as_str()).collect::<Vec<_>>(), vec!["feat", "fix"]);
        assert!(!folders[0].expanded);
        assert_eq!(folders[0].key, "folder:local:feat");
        let exp = with_expanded(&HashMap::new(), "folder:local:feat", true);
        let rows2 = build_popup_rows(&all, &[], "", &[], None, &[], &PopupOptions::default(), &exp);
        let kids: Vec<&PopupRow> = rows2.iter().filter(|r| r.kind == PopupRowKind::Branch && r.depth == 2).collect();
        // shown name = last segment, key = full name (branches.ts:31-34, 254)
        assert_eq!(kids.iter().map(|k| k.label.as_str()).collect::<Vec<_>>(), vec!["login", "ui"]);
        assert_eq!(kids[0].key, "local:feat/login");
        // groupByPrefix OFF: plain leaves with full names (branches.ts:84-85)
        let off = PopupOptions { group_by_prefix: false, show_recent: true, show_tags: true };
        let rows3 = build_popup_rows(&all, &[], "", &[], None, &[], &off, &HashMap::new());
        let names: Vec<&str> = rows3.iter().filter(|r| r.kind == PopupRowKind::Branch).map(|r| r.label.as_str()).collect();
        assert_eq!(names, vec!["main", "feat/login", "feat/ui", "fix/crash"]);
    }

    #[test]
    fn query_forces_groups_open_drops_recent_and_fuzzies() {
        let all = current(
            brs(&[("main", false), ("dev", false), ("origin/dev", true)]),
            "main",
        );
        let recents = vec!["dev".to_string()];
        let rows = build_popup_rows(&all, &recents, "dev", &POPUP_ACTIONS, None, &[], &PopupOptions::default(), &HashMap::new());
        // Recent group dropped while searching (branches.ts:266); dev appears once, under Local.
        assert!(!rows.iter().any(|r| r.key == "group:recent"));
        let branch_keys: Vec<&str> = rows.iter().filter(|r| r.kind == PopupRowKind::Branch).map(|r| r.key.as_str()).collect();
        // Remote also opens under a query and its origin/dev matches "dev".
        assert_eq!(branch_keys, vec!["local:dev", "remote:origin/dev"]);
        // every surviving group is open with a query (branches.ts:218)
        for g in ["group:local", "group:remote"] {
            if let Some(row) = rows.iter().find(|r| r.key == g) {
                assert!(row.expanded, "{g} open under query");
            }
        }
        // actions filter too: only "Update Project…" survives? it fuzzy-matches "dev"? no —
        // "dev" is not a subsequence of its label, so only the New Branch / Checkout rows
        // whose labels do not match are dropped; "vcs.push"… verify nothing bogus:
        assert!(!rows.iter().any(|r| r.kind == PopupRowKind::Action && r.label == "Commit…"));
    }

    #[test]
    fn options_toggle_sections() {
        let all = current(brs(&[("main", false), ("dev", false)]), "main");
        let recents = vec!["dev".to_string()];
        let tags: Vec<String> = vec!["v1.0".to_string()];
        let no_recent = PopupOptions { show_recent: false, ..Default::default() };
        let rows = build_popup_rows(&all, &recents, "", &[], None, &tags, &no_recent, &HashMap::new());
        assert!(!rows.iter().any(|r| r.key == "group:recent"), "showRecent=false drops Recent");
        assert!(rows.iter().find(|r| r.key == "group:local").unwrap().expanded, "Local re-opens");
        let no_tags = PopupOptions { show_tags: false, ..Default::default() };
        let rows2 = build_popup_rows(&all, &[], "", &[], None, &tags, &no_tags, &HashMap::new());
        assert!(!rows2.iter().any(|r| r.key == "group:tags"), "showTags=false drops Tags");
        // no tags at all: NO Tags header (branches.ts:275 skips empty group)
        let rows3 = build_popup_rows(&all, &[], "", &[], None, &[], &PopupOptions::default(), &HashMap::new());
        assert!(!rows3.iter().any(|r| r.key == "group:tags"));
    }

    #[test]
    fn stores_roundtrip_per_root_and_remember() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        // absent file = defaults
        let s = load_stores(d, "C:/repo/a");
        assert!(s.recent_branches.is_empty() && s.favorite_branches.is_none() && s.options == PopupOptions::default());
        // remember writes the store cap 20 and keeps other roots
        for i in 0..25 {
            remember_branch(d, "C:/repo/a", &format!("b{i}"));
        }
        remember_branch(d, "C:/repo/b", "other");
        let a = load_stores(d, "C:/repo/a");
        assert_eq!(a.recent_branches.len(), RECENT_STORE_CAP);
        assert_eq!(a.recent_branches[0], "b24");
        let b = load_stores(d, "C:/repo/b");
        assert_eq!(b.recent_branches, vec!["other".to_string()]);
        // favorites + options roundtrip through the same blob
        let mut a2 = a.clone();
        a2.favorite_branches = Some(vec!["x".to_string()]);
        a2.options.group_by_prefix = false;
        save_stores(d, "C:/repo/a", &a2);
        let a3 = load_stores(d, "C:/repo/a");
        assert_eq!(a3.favorite_branches.as_deref(), Some(["x".to_string()].as_slice()));
        assert!(!a3.options.group_by_prefix && a3.options.show_recent && a3.options.show_tags);
        assert_eq!(a3.recent_branches, a.recent_branches);
        // empty-name remember is a no-op (branchOps.ts:30)
        remember_branch(d, "C:/repo/a", "");
        assert_eq!(load_stores(d, "C:/repo/a").recent_branches, a3.recent_branches);
    }

    #[test]
    fn row_key_sanitizes_separators() {
        assert_eq!(row_key("branch-row-", "local:feat/login"), "branch-row-local-feat-login");
        assert_eq!(row_key("branch-grp-", "group:tags"), "branch-grp-group-tags");
    }

    // helper: &[[(&str,bool)]] -> owned tuples
    trait SliceBr {
        fn map_slice(&self) -> Vec<(&str, bool)>;
    }
    impl SliceBr for [&str] {
        fn map_slice(&self) -> Vec<(&str, bool)> {
            self.iter().map(|n| (*n, false)).collect()
        }
    }
}
