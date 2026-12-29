//! V5 W5 (gaps G7/G8): the pure Local-Changes / Commit model. Ported function-for-function
//! from the Tauri reference's `src/features/vcs/model.ts` (effective kinds, file counts),
//! `changes.ts` (group order, tree build, inclusion state machine, commit plan) and
//! `changelists.ts` (list assignment sync, validation, list-defaults) — the reference modules
//! are the spec; each item cites its file:line. No engine, no UI: everything here is testable
//! without a repository.
//!
//! Key discipline: `FileStatus.path` is an `IpcPath`; the reference keys trees/checks by the
//! frontend's `/`-separated absolute string (`bindings.ts`). This module uses `fpath`
//! (`ide_core::ipc_path::to_ipc`, the W3 pattern from tree.rs:804) for every map key.

use std::collections::{BTreeMap, HashMap, HashSet};

use ide_core::ipc_path::to_ipc;
use ide_vcs::{ChangeKind, ChangelistState, FileStatus};

use crate::tree::{VcsKind, effective_kind};

/// The `/`-display absolute path of a status entry (the reference's `f.path`).
pub fn fpath(fs: &FileStatus) -> String {
    to_ipc(fs.path.as_ref())
}

// ---------------------------------------------------------------------------
// ids + groups (changes.ts:6-14, GROUP_LABEL; 49-65)

/// Group ids (`GroupId`, changes.ts:6). `cl:<id>` groups carry a changelist id separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupId {
    Conflicts,
    Changes,
    Unversioned,
    Staged,
    Unstaged,
}

impl GroupId {
    /// `GROUP_LABEL` (changes.ts:8-14): the translated group header text.
    pub fn label(self) -> &'static str {
        match self {
            GroupId::Conflicts => "Merge Conflicts",
            GroupId::Changes => "Changes",
            GroupId::Unversioned => "Unversioned Files",
            GroupId::Staged => "Staged Changes",
            GroupId::Unstaged => "Unstaged Changes",
        }
    }

    /// Group key of the tree row (`group:<id>`, changes.ts:258/280/295). Changelist groups
    /// are `group:cl:<listId>` and keep the list name as label (user names are NOT
    /// translated, CommitView.tsx:98-100).
    pub fn key(self) -> &'static str {
        match self {
            GroupId::Conflicts => "conflicts",
            GroupId::Changes => "changes",
            GroupId::Unversioned => "unversioned",
            GroupId::Staged => "staged",
            GroupId::Unstaged => "unstaged",
        }
    }
}

/// `groupOf` (changes.ts:49-55): ignored files belong to no group (they show only in the
/// project tree, dimmed).
pub fn group_of(fs: &FileStatus) -> Option<GroupId> {
    let kind = effective_kind(fs.staged, fs.unstaged)?;
    match kind {
        VcsKind::Ignored => None,
        VcsKind::Conflicted => Some(GroupId::Conflicts),
        VcsKind::Untracked => Some(GroupId::Unversioned),
        _ => Some(GroupId::Changes),
    }
}

/// `isPartiallyStaged` (changes.ts:57-65): staged AND working-tree changes at once.
pub fn is_partially_staged(fs: &FileStatus) -> bool {
    fs.staged.is_some()
        && fs.unstaged.is_some()
        && fs.unstaged != Some(ChangeKind::Untracked)
        && fs.unstaged != Some(ChangeKind::Conflicted)
        && fs.staged != Some(ChangeKind::Conflicted)
}

// ---------------------------------------------------------------------------
// paths (model.ts:50-52, 81-83, 103-113, 169-171)

/// `stripSlash` (model.ts:50-52).
pub fn strip_slash(path: &str) -> &str {
    if path.len() > 1 && path.ends_with('/') { &path[..path.len() - 1] } else { path }
}

/// `relTo` (model.ts:81-83).
pub fn rel_to(root: &str, path: &str) -> String {
    let prefix = format!("{root}/");
    path.strip_prefix(&prefix).unwrap_or(path).to_string()
}

/// `baseName` (model.ts:103-107).
pub fn base_name(path: &str) -> &str {
    let p = strip_slash(path);
    match p.rfind('/') {
        Some(i) => &p[i + 1..],
        None => p,
    }
}

/// `dirName` (model.ts:109-113).
pub fn dir_name(path: &str) -> String {
    let p = strip_slash(path);
    match p.rfind('/') {
        Some(i) => p[..i].to_string(),
        None => String::new(),
    }
}

/// `fileCount` (model.ts:169-171): "1 file" / "N files".
pub fn file_count(n: usize) -> String {
    if n == 1 { "1 file".to_string() } else { format!("{n} files") }
}

// ---------------------------------------------------------------------------
// inclusion (changes.ts:21-28 CheckState, 67-92, 392-398, 428-430; changelists.ts:113-126)

/// `CheckState` (changes.ts:28): what the next commit takes of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    /// Stage everything before committing.
    All,
    /// Keep out (unstage).
    None,
    /// Commit only what is already staged (partially staged files).
    Staged,
    /// Commit only non-excluded hunks (IDEA partial commit) — hunk geometry is W6; the
    /// state is modelled so toggles round-trip.
    Hunks,
}

/// `initialCheck` (changes.ts:67-72): unversioned + conflicts are opt-in; a partially
/// staged file defaults to its staged side; everything else starts included.
pub fn initial_check(fs: &FileStatus) -> CheckState {
    match group_of(fs) {
        Some(GroupId::Changes) => {
            if is_partially_staged(fs) { CheckState::Staged } else { CheckState::All }
        }
        _ => CheckState::None,
    }
}

/// `checkOf` (changes.ts:74-76) over a checks map keyed by the status path verbatim (dir
/// entries keep their trailing `/` exactly as the reference keys `checks`).
pub fn check_of(fs: &FileStatus, checks: &HashMap<String, CheckState>) -> CheckState {
    match checks.get(&fpath(fs)) {
        Some(c) => *c,
        None => initial_check(fs),
    }
}

/// `aggregateCheck` (changes.ts:79-92): the group/dir checkbox state over its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aggregate {
    pub checked: bool,
    pub indeterminate: bool,
    pub on: usize,
}

pub fn aggregate_check(files: &[FileStatus], checks: &HashMap<String, CheckState>) -> Aggregate {
    let mut on = 0usize;
    let mut partial = false;
    for f in files {
        let c = check_of(f, checks);
        if c != CheckState::None {
            on += 1;
        }
        if c == CheckState::Staged || c == CheckState::Hunks {
            partial = true;
        }
    }
    Aggregate { checked: on > 0 && on == files.len() && !partial, indeterminate: (on > 0 && on < files.len()) || partial, on }
}

/// `toggledCheck` (changes.ts:428-430): anything included → none; none → all.
pub fn toggled_check(current: CheckState) -> CheckState {
    match current {
        CheckState::None => CheckState::All,
        _ => CheckState::None,
    }
}

/// `remainingOverrides` (changes.ts:392-398): overrides kept after a commit — committed
/// files start over, left-out ones keep their override.
pub fn remaining_checks(checks: &HashMap<String, CheckState>, committed: &[FileStatus]) -> HashMap<String, CheckState> {
    let done: HashSet<String> = committed.iter().map(|f| strip_slash(&fpath(f)).to_string()).collect();
    checks
        .iter()
        .filter(|(p, _)| !done.contains(strip_slash(p)))
        .map(|(p, c)| (p.clone(), *c))
        .collect()
}

// ---------------------------------------------------------------------------
// changelists (changelists.ts:16-107, 129-170; changelistsUi.tsx:182-195)

pub const DEFAULT_LIST_ID: &str = "default";
pub const DEFAULT_LIST_NAME: &str = "Changes";

/// `initialChangelists` (changelists.ts:19-21).
pub fn initial_changelists() -> ChangelistState {
    ChangelistState::initial()
}

/// `listOf` (changelists.ts:24-27): the list a project-relative file belongs to.
pub fn list_of(state: &ChangelistState, rel: &str) -> String {
    if let Some(id) = state.files.get(rel)
        && state.lists.iter().any(|l| &l.id == id)
    {
        return id.clone();
    }
    state.active.clone()
}

/// `validateListName` (changelists.ts:60-66): the two error strings verbatim.
pub fn validate_list_name(state: &ChangelistState, name: &str, except_id: Option<&str>) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return Some("Name must not be empty".to_string());
    }
    if state.lists.iter().any(|l| Some(l.id.as_str()) != except_id && l.name.eq_ignore_ascii_case(n)) {
        return Some(format!("A changelist named '{n}' already exists"));
    }
    None
}

/// `addList` (changelists.ts:75-83) with a deterministic id (the reference uses
/// `cl-<ts>-<rand>`; the shell counts — same uniqueness contract). Returns (state, new id).
pub fn add_list(state: &ChangelistState, name: &str, comment: &str, make_active: bool) -> (ChangelistState, String) {
    let mut i = 1;
    let id = loop {
        let candidate = format!("cl-{i}");
        if !state.lists.iter().any(|l| l.id == candidate) {
            break candidate;
        }
        i += 1;
    };
    let mut next = state.clone();
    next.lists.push(ide_vcs::Changelist { id: id.clone(), name: name.trim().to_string(), comment: comment.to_string() });
    if make_active {
        next.active = id.clone();
    }
    (next, id)
}

/// `editList` (changelists.ts:85-87).
pub fn edit_list(state: &ChangelistState, id: &str, name: &str, comment: &str) -> ChangelistState {
    let mut next = state.clone();
    for l in &mut next.lists {
        if l.id == id {
            l.name = name.trim().to_string();
            l.comment = comment.to_string();
        }
    }
    next
}

/// `setActiveList` (changelists.ts:89-91).
pub fn set_active_list(state: &ChangelistState, id: &str) -> ChangelistState {
    if state.lists.iter().any(|l| l.id == id) {
        let mut next = state.clone();
        next.active = id.to_string();
        next
    } else {
        state.clone()
    }
}

/// `removeList` (changelists.ts:93-100): never the active one; its files move to the active.
pub fn remove_list(state: &ChangelistState, id: &str) -> ChangelistState {
    if id == state.active || !state.lists.iter().any(|l| l.id == id) {
        return state.clone();
    }
    let mut next = state.clone();
    for (_, l) in next.files.iter_mut() {
        if l == id {
            *l = state.active.clone();
        }
    }
    next.lists.retain(|l| l.id != id);
    next
}

/// `moveFiles` (changelists.ts:102-107).
pub fn move_files(state: &ChangelistState, rels: &[String], id: &str) -> ChangelistState {
    if !state.lists.iter().any(|l| l.id == id) {
        return state.clone();
    }
    let mut next = state.clone();
    for rel in rels {
        next.files.insert(rel.clone(), id.to_string());
    }
    next
}

/// `syncAssignments` (changelists.ts:39-58): pins newly changed files to the active list,
/// forgets assignments of files that stopped being changed (unless `keep_gone`). `None`
/// when nothing changed. Keys are project-relative paths with `/` separators.
pub fn sync_assignments(state: &ChangelistState, changed: &HashSet<String>, keep_gone: bool) -> Option<ChangelistState> {
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut dirty = false;
    for (rel, id) in &state.files {
        if (keep_gone || changed.contains(rel)) && state.lists.iter().any(|l| &l.id == id) {
            files.insert(rel.clone(), id.clone());
        } else {
            dirty = true;
        }
    }
    for rel in changed {
        if !files.contains_key(rel) {
            files.insert(rel.clone(), state.active.clone());
            dirty = true;
        }
    }
    if !dirty {
        return None;
    }
    let mut next = state.clone();
    next.files = files;
    Some(next)
}

/// `withListDefaults` (changelists.ts:113-126): with ≥2 lists, files of non-active lists
/// start EXCLUDED unless the user checked them.
pub fn with_list_defaults(
    status: &[FileStatus],
    root: &str,
    state: &ChangelistState,
    checks: &HashMap<String, CheckState>,
) -> HashMap<String, CheckState> {
    let mut out = checks.clone();
    if state.lists.len() < 2 {
        return out;
    }
    for f in status {
        let key = fpath(f);
        if out.contains_key(&key) || group_of(f) != Some(GroupId::Changes) {
            continue;
        }
        if list_of(state, &rel_to(root, strip_slash(&key))) != state.active {
            out.insert(key, CheckState::None);
        }
    }
    out
}

/// `checksForList` (changelists.ts:129-141): checks that include exactly list `id`
/// (Commit… on a change list, changelistsUi.tsx:182-186).
pub fn checks_for_list(status: &[FileStatus], root: &str, state: &ChangelistState, id: &str) -> HashMap<String, CheckState> {
    let mut out = HashMap::new();
    for f in status {
        if group_of(f) != Some(GroupId::Changes) {
            continue;
        }
        let key = fpath(f);
        let in_list = list_of(state, &rel_to(root, strip_slash(&key))) == id;
        out.insert(key, if in_list { CheckState::All } else { CheckState::None });
    }
    out
}

/// `commitFiles` (changelistsUi.tsx:188-195): include EXACTLY `paths` (Commit File…),
/// every other "changes"-group file excluded.
pub fn checks_for_paths(status: &[FileStatus], paths: &[String]) -> HashMap<String, CheckState> {
    let chosen: HashSet<String> = paths.iter().map(|p| strip_slash(p).to_string()).collect();
    let mut out = HashMap::new();
    for f in status {
        if group_of(f) != Some(GroupId::Changes) {
            continue;
        }
        let key = fpath(f);
        out.insert(key.clone(), if chosen.contains(strip_slash(&key)) { CheckState::All } else { CheckState::None });
    }
    out
}

/// `changedRels` (changelists.ts:168-170): project-relative paths of "changes"-group files.
pub fn changed_rels(status: &[FileStatus], root: &str) -> Vec<String> {
    status
        .iter()
        .filter(|f| group_of(f) == Some(GroupId::Changes))
        .map(|f| rel_to(root, strip_slash(&fpath(f))))
        .collect()
}

// ---------------------------------------------------------------------------
// the tree (changes.ts:94-298 buildChangeTree: dirs-first + compact chains;
// CommitView.tsx:515 — the tree starts with Unversioned Files collapsed)

/// One row of the change tree (`ChangeNode`, changes.ts:30-47).
#[derive(Clone, Debug)]
pub struct ChangeNode {
    pub key: String,
    pub ty: NodeType,
    pub label: String,
    pub group: GroupId,
    pub children: Vec<ChangeNode>,
    /// Indices into the status vector (the reference stores the FileStatuses; indices keep
    /// this module clone-free while `files_of` resolves them).
    pub files: Vec<usize>,
    pub kind: Option<VcsKind>,
    pub path: Option<String>,
    /// Trailing muted detail: flat-mode dir, rename source, list comment (changes.ts:109-116,
    /// 288).
    pub detail: Option<String>,
    pub changelist: Option<String>,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeType {
    Group,
    Dir,
    File,
}

/// Natural-name compare (the reference's `localeCompare`, changes.ts:126/150) — same rule
/// the W3 tree pins (`tree::compare_names`).
fn cmp_names(a: &str, b: &str) -> std::cmp::Ordering {
    crate::tree::compare_names(a, b)
}

/// The absolute path of a staged rename's source (`renamedFromPath`, changes.ts:355-360);
/// `renamedFrom` is repository-relative.
pub fn renamed_from_path(fs: &FileStatus) -> Option<String> {
    let from = fs.renamed_from.as_ref()?;
    let path = strip_slash(&fpath(fs)).to_string();
    let root = path.strip_suffix(fs.rel_path.as_str())?;
    Some(format!("{root}{from}"))
}

/// Builds the group roots: `buildChangeTree` (changes.ts:229-298) for ONE repository root
/// (the shell opens single-root projects; the multi-repo repository nodes of
/// changes.ts:183-212 are registered absent). `lists = Some` splits "Changes" into one
/// group per changelist; `by_staging` swaps it for Staged/Unstaged sides.
pub fn build_change_tree(
    status: &[FileStatus],
    root: &str,
    group_by_dir: bool,
    lists: Option<&ChangelistState>,
    by_staging: bool,
) -> Vec<ChangeNode> {
    let mut by_group: HashMap<GroupId, Vec<usize>> = HashMap::new();
    for (i, fs) in status.iter().enumerate() {
        if let Some(g) = group_of(fs) {
            by_group.entry(g).or_default().push(i);
        }
    }
    let mut out: Vec<ChangeNode> = Vec::new();
    // KIND_ORDER (changes.ts:94): conflicts → changes → unversioned.
    for g in [GroupId::Conflicts, GroupId::Changes, GroupId::Unversioned] {
        let files = by_group.remove(&g).unwrap_or_default();
        if g == GroupId::Changes && by_staging {
            // A partially staged file is listed under BOTH sides (changes.ts:248-267).
            for side in [GroupId::Staged, GroupId::Unstaged] {
                let own: Vec<usize> = files
                    .iter()
                    .copied()
                    .filter(|&i| match side {
                        GroupId::Staged => status[i].staged.is_some(),
                        _ => status[i].unstaged.is_some(),
                    })
                    .collect();
                if own.is_empty() {
                    continue;
                }
                out.push(group_node(
                    side,
                    side.key().to_string(),
                    format!("group:{}", side.key()),
                    side.label().to_string(),
                    own,
                    None,
                    true,
                    None,
                    status,
                    root,
                    group_by_dir,
                ));
            }
            continue;
        }
        if g == GroupId::Changes && lists.is_some_and(|l| !l.lists.is_empty()) {
            let ls = lists.unwrap();
            // One group per list (changes.ts:268-291); empty lists stay hidden while only
            // the default one exists; the list comment's first line is the detail.
            let mut by_list: HashMap<String, Vec<usize>> = HashMap::new();
            for i in &files {
                let rel = rel_to(root, strip_slash(&fpath(&status[*i])));
                let id = ls.files.get(&rel).filter(|id| ls.lists.iter().any(|l| &l.id == *id)).cloned();
                by_list.entry(id.unwrap_or_else(|| ls.active.clone())).or_default().push(*i);
            }
            for l in &ls.lists {
                let own = by_list.remove(&l.id).unwrap_or_default();
                if own.is_empty() && ls.lists.len() < 2 {
                    continue;
                }
                out.push(group_node(
                    g,
                    format!("changes@{}", l.id),
                    format!("group:cl:{}", l.id),
                    l.name.clone(),
                    own,
                    Some(l.id.clone()),
                    l.id == ls.active,
                    l.comment.split('\n').next().filter(|s| !s.is_empty()).map(str::to_string),
                    status,
                    root,
                    group_by_dir,
                ));
            }
            continue;
        }
        if files.is_empty() {
            continue;
        }
        out.push(group_node(
            g,
            g.key().to_string(),
            format!("group:{}", g.key()),
            g.label().to_string(),
            files,
            None,
            true,
            None,
            status,
            root,
            group_by_dir,
        ));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn group_node(
    group: GroupId,
    scope: String,
    key: String,
    label: String,
    files: Vec<usize>,
    changelist: Option<String>,
    active: bool,
    detail: Option<String>,
    status: &[FileStatus],
    root: &str,
    group_by_dir: bool,
) -> ChangeNode {
    let children = if group_by_dir {
        dir_children(&files, &scope, status, root, group, changelist.as_deref())
    } else {
        // Flat mode: sorted by base name, the directory rides in the detail column
        // (childNodes flat arm, changes.ts:178-181 + fileNode `flat`).
        let mut fs = files.clone();
        fs.sort_by(|a, b| cmp_names(base_name(&fpath(&status[*a])), base_name(&fpath(&status[*b]))));
        fs.iter().map(|&i| file_node(i, status, root, group, &scope, true, changelist.as_deref())).collect()
    };
    ChangeNode { key, ty: NodeType::Group, label, group, children, files, kind: None, path: None, detail, changelist, active }
}

/// `dirNodes` (changes.ts:124-153): dirs first (BTreeMap order = sorted), compact chains of
/// single-dir folders merged ("src/main/kotlin"), files last sorted by name. `changelist`
/// tags every descendant (`tagList`, changes.ts:214-220).
fn dir_children(
    files: &[usize],
    scope: &str,
    status: &[FileStatus],
    root: &str,
    group: GroupId,
    changelist: Option<&str>,
) -> Vec<ChangeNode> {
    #[derive(Default)]
    struct Trie {
        dirs: BTreeMap<String, Trie>,
        files: Vec<usize>,
    }
    fn insert(trie: &mut Trie, parts: &[&str], i: usize) {
        if parts.is_empty() {
            trie.files.push(i);
            return;
        }
        let (head, rest) = parts.split_first().unwrap();
        insert(trie.dirs.entry((*head).to_string()).or_default(), rest, i);
    }
    fn collect(trie: &Trie, out: &mut Vec<usize>) {
        out.extend(trie.files.iter().copied());
        for sub in trie.dirs.values() {
            collect(sub, out);
        }
    }
    fn walk(
        trie: &Trie,
        prefix: &str,
        scope: &str,
        status: &[FileStatus],
        root: &str,
        group: GroupId,
        changelist: Option<&str>,
    ) -> Vec<ChangeNode> {
        let mut out: Vec<ChangeNode> = Vec::new();
        for (name, sub) in &trie.dirs {
            // Compact chains (changes.ts:132-137).
            let mut label = name.clone();
            let mut node = sub;
            let mut rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            while node.files.is_empty() && node.dirs.len() == 1 {
                let (n, s) = node.dirs.iter().next().unwrap();
                label.push('/');
                label.push_str(n);
                rel.push('/');
                rel.push_str(n);
                node = s;
            }
            let mut all: Vec<usize> = Vec::new();
            collect(node, &mut all);
            let children = walk(node, &rel, scope, status, root, group, changelist);
            let abs = format!("{root}/{rel}");
            out.push(ChangeNode {
                key: format!("{scope}:dir:{rel}"),
                ty: NodeType::Dir,
                label,
                group,
                children,
                files: all,
                kind: None,
                path: Some(abs),
                detail: None,
                changelist: changelist.map(str::to_string),
                active: true,
            });
        }
        let mut fs = trie.files.clone();
        fs.sort_by(|a, b| cmp_names(base_name(&fpath(&status[*a])), base_name(&fpath(&status[*b]))));
        for i in fs {
            out.push(file_node(i, status, root, group, scope, false, changelist));
        }
        out
    }
    let mut root_trie = Trie::default();
    for &i in files {
        let rel = rel_to(root, strip_slash(&fpath(&status[i])));
        let mut parts: Vec<&str> = rel.split('/').collect();
        parts.pop();
        insert(&mut root_trie, &parts, i);
    }
    walk(&root_trie, "", scope, status, root, group, changelist)
}

/// `fileNode` (changes.ts:96-117) incl. the rename detail formats ("dir · from X" / "from X").
fn file_node(
    i: usize,
    status: &[FileStatus],
    root: &str,
    group: GroupId,
    scope: &str,
    flat: bool,
    changelist: Option<&str>,
) -> ChangeNode {
    let fs = &status[i];
    let path = strip_slash(&fpath(fs)).to_string();
    let rel = rel_to(root, &path);
    let kind = effective_kind(fs.staged, fs.unstaged).unwrap_or(VcsKind::Modified);
    let dir = dir_name(&rel);
    let detail = match &fs.renamed_from {
        None if flat && !dir.is_empty() => Some(dir),
        None => None,
        Some(from) => Some(if flat && !dir.is_empty() {
            format!("{dir} \u{b7} from {from}")
        } else {
            format!("from {from}")
        }),
    };
    ChangeNode {
        key: format!("{scope}:{path}"),
        ty: NodeType::File,
        label: base_name(&path).to_string(),
        group,
        children: Vec::new(),
        files: vec![i],
        kind: Some(kind),
        path: Some(path),
        detail,
        changelist: changelist.map(str::to_string),
        active: true,
    }
}

/// `filesOf` (changes.ts:455-465): the deduplicated status indices under the given nodes.
pub fn files_of<'a>(nodes: &[&ChangeNode], status: &'a [FileStatus]) -> Vec<&'a FileStatus> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for n in nodes {
        for &i in &n.files {
            if seen.insert(i) {
                out.push(&status[i]);
            }
        }
    }
    out
}

/// `groupFileNodes` (changes.ts:315-327): the file nodes, in tree order, of the top-level
/// group a node belongs to (the diff-chain source, CommitView.tsx:202-209).
pub fn group_file_nodes(roots: &[ChangeNode], node: &ChangeNode) -> Vec<ChangeNode> {
    fn contains(n: &ChangeNode, key: &str) -> bool {
        if n.key == key {
            return true;
        }
        n.children.iter().any(|c| contains(c, key))
    }
    fn collect_files(n: &ChangeNode, out: &mut Vec<ChangeNode>) {
        if n.ty == NodeType::File {
            out.push(n.clone());
        }
        for c in &n.children {
            collect_files(c, out);
        }
    }
    let mut out: Vec<ChangeNode> = Vec::new();
    match roots.iter().find(|r| r.group == node.group && contains(r, &node.key)) {
        Some(g) => collect_files(g, &mut out),
        None => out.push(node.clone()),
    }
    out
}

// ---------------------------------------------------------------------------
// toggling + the commit plan (CommitView.tsx:600-609; changes.ts:363-384)

/// The reference's `toggle` (CommitView.tsx:600-609): an aggregate fully on collapses to
/// "none", otherwise everything below gets included; a single row flips per `toggledCheck`.
pub fn toggle_node(node: &ChangeNode, checks: &mut HashMap<String, CheckState>, status: &[FileStatus]) {
    let agg = aggregate_of(node, checks, status);
    let target = if agg.on == node.files.len() && !agg.indeterminate { CheckState::None } else { CheckState::All };
    if node.files.len() == 1 {
        let fs = &status[node.files[0]];
        let cur = check_of(fs, checks);
        checks.insert(fpath(fs), toggled_check(cur));
    } else {
        for &i in &node.files {
            checks.insert(fpath(&status[i]), target);
        }
    }
}

/// `aggregateCheck(filesOf(node))` (CommitView.tsx:749).
pub fn aggregate_of(node: &ChangeNode, checks: &HashMap<String, CheckState>, status: &[FileStatus]) -> Aggregate {
    let owned: Vec<FileStatus> = node.files.iter().map(|&i| status[i].clone()).collect();
    aggregate_check(&owned, checks)
}

/// What a commit takes beyond the index (changes.ts:329-338 `CommitPlan`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitPlan {
    /// Included files committed with their working-tree content (absolute).
    pub stage: Vec<String>,
    /// Staged files left out; they stay staged (absolute, incl. rename sources).
    pub exclude: Vec<String>,
    /// Indices into `status` of the files that end up in the commit.
    pub included: Vec<usize>,
    /// Absolute paths committed by hunk only (partial — geometry arrives with W6).
    pub partial: Vec<String>,
}

/// `planCommit` (changes.ts:363-384).
pub fn plan_commit(status: &[FileStatus], checks: &HashMap<String, CheckState>) -> CommitPlan {
    let mut plan = CommitPlan::default();
    for (i, fs) in status.iter().enumerate() {
        if group_of(fs).is_none() {
            continue;
        }
        let c = check_of(fs, checks);
        let path = strip_slash(&fpath(fs)).to_string();
        match c {
            CheckState::None => {
                if fs.staged.is_some() && fs.staged != Some(ChangeKind::Conflicted) {
                    plan.exclude.push(path.clone());
                    // A staged rename is a deletion + addition: leaving the deletion in
                    // would commit it (changes.ts:372-374).
                    if let Some(from) = renamed_from_path(fs) {
                        plan.exclude.push(from);
                    }
                }
            }
            CheckState::All => {
                if fs.unstaged.is_some() {
                    plan.stage.push(path.clone());
                }
                plan.included.push(i);
            }
            CheckState::Staged => {
                if fs.staged.is_none() {
                    continue;
                }
                plan.included.push(i);
            }
            CheckState::Hunks => {
                plan.partial.push(path);
                plan.included.push(i);
            }
        }
    }
    plan
}

/// `ignoreTargets` (changes.ts:436-452): unversioned files; one rule for a fully-untracked
/// directory (never a repository root).
pub fn ignore_targets(nodes: &[ChangeNode], repos: &[String], status: &[FileStatus]) -> Vec<String> {
    let roots: HashSet<String> = repos.iter().map(|r| strip_slash(r).to_string()).collect();
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    fn add(n: &ChangeNode, roots: &HashSet<String>, status: &[FileStatus], out: &mut Vec<String>, seen: &mut HashSet<String>) {
        let untracked: Vec<usize> =
            n.files.iter().copied().filter(|&i| status[i].unstaged == Some(ChangeKind::Untracked)).collect();
        if untracked.is_empty() {
            return;
        }
        if n.ty == NodeType::Dir
            && n.path.as_ref().is_some_and(|p| !roots.contains(strip_slash(p)))
            && n.files.len() == untracked.len()
        {
            let p = strip_slash(n.path.as_ref().unwrap()).to_string();
            if seen.insert(p.clone()) {
                out.push(p);
            }
            return;
        }
        if !n.children.is_empty() {
            for c in &n.children {
                add(c, roots, status, out, seen);
            }
        } else {
            for i in untracked {
                let p = strip_slash(&fpath(&status[i])).to_string();
                if seen.insert(p.clone()) {
                    out.push(p);
                }
            }
        }
    }
    for n in nodes {
        add(n, &roots, status, &mut out, &mut seen);
    }
    out
}

// ---------------------------------------------------------------------------
// rollback + delete (changeOps.tsx:149-197; CommitView.tsx:254-258)

/// `rollbackCandidates` (changeOps.tsx:150-170): changes + conflicts only (unversioned
/// files are NOT rolled back); a folder selection takes the changes below it. Empty
/// `paths` = every candidate.
pub fn rollback_candidates(paths: &[String], status: &[FileStatus]) -> Vec<usize> {
    let entries: HashSet<String> = status.iter().map(|f| strip_slash(&fpath(f)).to_string()).collect();
    let selected: HashSet<String> = paths.iter().map(|p| strip_slash(p).to_string()).collect();
    let folders: Vec<String> = selected.iter().filter(|s| !entries.contains(*s)).cloned().collect();
    status
        .iter()
        .enumerate()
        .filter(|(_, f)| matches!(group_of(f), Some(GroupId::Changes) | Some(GroupId::Conflicts)))
        .filter(|(_, f)| {
            if selected.is_empty() {
                return true;
            }
            let full = fpath(f);
            let p = strip_slash(&full);
            selected.contains(p) || folders.iter().any(|s| p.starts_with(&format!("{s}/")))
        })
        .map(|(i, _)| i)
        .collect()
}

/// `rollbackPlan` (changeOps.tsx:183-197): staged paths unstage first (a rename rolls back
/// both sides); added files are deleted from disk only when `delete_added`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RollbackPlan {
    pub unstage: Vec<String>,
    pub discard: Vec<String>,
}

pub fn rollback_plan(files: &[&FileStatus], delete_added: bool) -> RollbackPlan {
    let mut plan = RollbackPlan::default();
    for f in files {
        let path = strip_slash(&fpath(f)).to_string();
        let from = if f.staged == Some(ChangeKind::Renamed) { renamed_from_path(f) } else { None };
        if f.staged.is_some() {
            plan.unstage.push(path.clone());
            if let Some(from) = &from {
                plan.unstage.push(from.clone());
            }
        }
        match &from {
            Some(from) => {
                plan.discard.push(path);
                plan.discard.push(from.clone());
            }
            None => {
                if f.staged != Some(ChangeKind::Added) || delete_added {
                    plan.discard.push(path);
                }
            }
        }
    }
    plan
}

/// `deletableFiles` (CommitView.tsx:254-258): Delete… applies only when every selected
/// file still exists in the working tree.
pub fn deletable_files(files: &[&FileStatus]) -> Vec<String> {
    let on_disk = |f: &FileStatus| {
        f.unstaged != Some(ChangeKind::Deleted) && !(f.staged == Some(ChangeKind::Deleted) && f.unstaged.is_none())
    };
    if !files.is_empty() && files.iter().all(|f| on_disk(f)) {
        files.iter().map(|f| strip_slash(&fpath(f)).to_string()).collect()
    } else {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// the message history ring (commitStore.ts:122-144; CommitView.tsx:960, 971-973)

/// `MAX_HISTORY` (commitStore.ts:123).
pub const MAX_HISTORY: usize = 20;

/// `rememberMessage` (commitStore.ts:135-144): trim, newest first, deduped, capped at 20.
pub fn remember_message(history: &[String], message: &str) -> Vec<String> {
    let m = message.trim().to_string();
    if m.is_empty() {
        return history.to_vec();
    }
    let mut out: Vec<String> = Vec::with_capacity(MAX_HISTORY);
    out.push(m.clone());
    for x in history {
        if out.len() == MAX_HISTORY {
            break;
        }
        if x != &m {
            out.push(x.clone());
        }
    }
    out.truncate(MAX_HISTORY);
    out
}

/// The history menu row label (CommitView.tsx:973): first line, sliced to 80 chars.
pub fn history_label(message: &str) -> String {
    message.split('\n').next().unwrap_or("").chars().take(80).collect()
}

// ---------------------------------------------------------------------------
// inspections + labels + notifications (CommitView.tsx:833-854, 1067-1073;
// changeOps.tsx:20-27, 84-104, 244-246; commitStore.ts:199-226; changelistsUi.tsx:161-173)

/// The `vcs.commit` inspection settings (workflowSettings.ts:215-221 defaults:
/// blankLineAfterSubject true, limitSubject true/72, limitBody false/72).
#[derive(Clone, Copy, Debug)]
pub struct Inspect {
    pub blank_line_after_subject: bool,
    pub limit_subject: bool,
    pub subject_limit: usize,
    pub limit_body: bool,
    pub body_limit: usize,
}

impl Default for Inspect {
    fn default() -> Self {
        Inspect {
            blank_line_after_subject: true,
            limit_subject: true,
            subject_limit: 72,
            limit_body: false,
            body_limit: 72,
        }
    }
}

/// `messageProblems` (CommitView.tsx:833-854): warning strings; the panel joins them with
/// " · " and SUPPRESSES the subject-length one (shown as the counter instead, L946).
pub fn message_problems(message: &str, c: Inspect) -> Vec<String> {
    let lines: Vec<&str> = message.split('\n').collect();
    let mut out = Vec::new();
    if c.limit_subject && lines.first().map(|l| l.chars().count()).unwrap_or(0) > c.subject_limit {
        out.push(format!("Subject line is longer than {} characters", c.subject_limit));
    }
    if c.blank_line_after_subject && lines.len() > 1 && !lines[1].trim().is_empty() {
        out.push("Missing blank line between subject and body".to_string());
    }
    if c.limit_body {
        if let Some(idx) = lines[1..].iter().position(|l| l.chars().count() > c.body_limit) {
            out.push(format!("Body line {} is longer than {} characters", idx + 2, c.body_limit));
        }
    }
    out
}

/// `commitLabel` (CommitView.tsx:1068-1070).
pub fn commit_label(amend: bool, problems: bool) -> &'static str {
    if problems {
        "Commit Anyway"
    } else if amend {
        "Amend Commit"
    } else {
        "Commit"
    }
}

/// `commitAndPushLabel` (CommitView.tsx:1073).
pub fn commit_and_push_label(amend: bool) -> &'static str {
    if amend { "Amend and Push…" } else { "Commit and Push…" }
}

/// `firstLine` (changeOps.tsx:20-27): first non-blank line, trimmed.
pub fn first_line(message: &str) -> String {
    message.lines().find(|l| !l.trim().is_empty()).map(str::trim).unwrap_or("").to_string()
}

/// The success-balloon title (changeOps.tsx:84-104), single-repository form:
/// "{n} file(s) committed|amended", suffixed ": <subject first line>" when present.
/// (The multi-repository "… in N repositories" branch needs >1 root — absent in this shell.)
pub fn commit_success_title(n: usize, amend: bool, message: &str) -> String {
    let done = if amend {
        if n == 1 { "1 file amended".to_string() } else { format!("{n} files amended") }
    } else if n == 1 {
        "1 file committed".to_string()
    } else {
        format!("{n} files committed")
    };
    let summary = first_line(message);
    if summary.is_empty() { done } else { format!("{done}: {summary}") }
}

/// The Rollback dialog body (changeOps.tsx:244-246): singular/plural formats verbatim.
pub fn rollback_message(selected: usize, total: usize) -> String {
    let noun = if total == 1 { "file" } else { "files" };
    format!("{selected} of {total} {noun} will be reverted to their last committed state. Uncommitted changes are lost.")
}

/// `messageAfterCommit` (commitStore.ts:199-201): the committed message STAYS in the field
/// unless clearInitialMessage.
pub fn message_after_commit(committed: &str, clear: bool) -> String {
    if clear { String::new() } else { committed.trim().to_string() }
}

/// `preparedMessageText` (commitStore.ts:220-226): MERGE_MSG without git's `#` lines.
pub fn prepared_message_text(raw: &str) -> String {
    raw.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// The `Delete Changelist` confirm message (changelistsUi.tsx:161-173): singular/plural.
pub fn delete_changelist_message(name: &str, count: usize, active_name: &str) -> String {
    if count == 1 {
        format!("Changelist '{name}' contains {count} change. It will be moved to '{active_name}'. Delete the changelist?")
    } else {
        format!("Changelist '{name}' contains {count} changes. They will be moved to '{active_name}'. Delete the changelist?")
    }
}

// ---------------------------------------------------------------------------
// commit button state machine (CommitView.tsx:911; changeOps.tsx:30-54, 887-894)

/// What pressing Commit would report, in the reference's guard order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitBlock {
    /// Run the commit.
    Ready,
    /// Empty message: the reference KEEPS the button enabled and reports at the field
    /// ("Specify commit message", CommitView.tsx:889-894, 1017-1021).
    EmptyMessage,
    /// Nothing included without amend/merge: "No changes selected for commit"
    /// (changeOps.tsx:41-44).
    NothingIncluded,
    /// Included files still conflict: "Resolve merge conflicts before committing"
    /// (changeOps.tsx:45-54).
    Conflicts,
}

/// `canCommit` (CommitView.tsx:911): (included > 0 || amend || merging) && !busy.
pub fn can_commit(included: usize, amend: bool, merging: bool, busy: bool) -> bool {
    (included > 0 || amend || merging) && !busy
}

/// The press pipeline (useCommitRunner.run 887-894 → commitChanges 30-54).
pub fn commit_block(
    included: usize,
    amend: bool,
    merging: bool,
    busy: bool,
    message: &str,
    conflicts_included: bool,
) -> CommitBlock {
    if !can_commit(included, amend, merging, busy) {
        return CommitBlock::NothingIncluded;
    }
    if message.trim().is_empty() && !amend {
        return CommitBlock::EmptyMessage;
    }
    if included == 0 && !amend && !merging {
        return CommitBlock::NothingIncluded;
    }
    if conflicts_included {
        return CommitBlock::Conflicts;
    }
    CommitBlock::Ready
}

/// The balloon text a blocked press reports (None when Ready). NOTE: the reference's
/// empty-message guard surfaces at the FIELD (CommitView.tsx:1017-1021) from the button
/// runner; the same guard inside commitChanges balloons "Commit message is empty"
/// (changeOps.tsx:32-34) — the field alert is primary, the balloon text kept for parity.
pub fn commit_warning(block: CommitBlock) -> Option<&'static str> {
    match block {
        CommitBlock::Ready => None,
        CommitBlock::EmptyMessage => Some("Commit message is empty"),
        CommitBlock::NothingIncluded => Some("No changes selected for commit"),
        CommitBlock::Conflicts => Some("Resolve merge conflicts before committing"),
    }
}

/// The inline empty-message alert (CommitView.tsx:1019).
pub fn specify_commit_message() -> &'static str {
    "Specify commit message"
}

/// CommitView.tsx:515: the tree starts with the "Unversioned Files" group collapsed.
pub fn initial_collapsed() -> Vec<String> {
    vec!["group:unversioned".to_string()]
}

/// The message/amend/included edit effect (CommitView.tsx:925-928): failed before-commit
/// checks concern what was ABOUT to be committed, so any draft edit dismisses them (the
/// next Commit press re-runs the checks). The pure contract the panel applies in
/// `commit::message_edited`: whatever the block held, afterwards it is empty.
pub fn dismissed_check_problems(problems: &[String]) -> Vec<String> {
    let _ = problems;
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const ROOT: &str = "C:/repo";

    fn fs(path: &str, staged: Option<ChangeKind>, unstaged: Option<ChangeKind>) -> FileStatus {
        let rel = rel_to(ROOT, path);
        FileStatus { path: PathBuf::from(path).into(), rel_path: rel, staged, unstaged, renamed_from: None }
    }

    /// VCS status → row model mapping: all git status shapes (g07 tree-row + g08
    /// decorated-label rows) into groups and kinds.
    #[test]
    fn w5_status_kinds_map_to_groups_and_colors() {
        use crate::tree::VcsKind;
        let cases: Vec<(&str, Option<ChangeKind>, Option<ChangeKind>, Option<GroupId>, VcsKind, &str)> = vec![
            // staged modified (M in index)
            ("a.txt", Some(ChangeKind::Modified), None, Some(GroupId::Changes), VcsKind::Modified, "vcs-modified"),
            // unstaged modified (M in worktree)
            ("b.txt", None, Some(ChangeKind::Modified), Some(GroupId::Changes), VcsKind::Modified, "vcs-modified"),
            // both sides (partially staged)
            ("c.txt", Some(ChangeKind::Modified), Some(ChangeKind::Modified), Some(GroupId::Changes), VcsKind::Modified, "vcs-modified"),
            // staged added (A)
            ("d.txt", Some(ChangeKind::Added), None, Some(GroupId::Changes), VcsKind::Added, "vcs-added"),
            // staged added + working edits stay green (model.ts:16)
            ("e.txt", Some(ChangeKind::Added), Some(ChangeKind::Modified), Some(GroupId::Changes), VcsKind::Added, "vcs-added"),
            // staged deleted (D)
            ("f.txt", Some(ChangeKind::Deleted), None, Some(GroupId::Changes), VcsKind::Deleted, "vcs-deleted"),
            // unstaged deleted
            ("g.txt", None, Some(ChangeKind::Deleted), Some(GroupId::Changes), VcsKind::Deleted, "vcs-deleted"),
            // staged renamed (R) with source
            ("h.txt", Some(ChangeKind::Renamed), None, Some(GroupId::Changes), VcsKind::Renamed, "vcs-modified"),
            // untracked (??) → Unversioned Files, opt-in
            ("i.txt", None, Some(ChangeKind::Untracked), Some(GroupId::Unversioned), VcsKind::Untracked, "vcs-untracked"),
            // ignored (!!) → no group (hidden from the change tree)
            ("j.txt", None, Some(ChangeKind::Ignored), None, VcsKind::Ignored, "vcs-ignored"),
            // conflicted (UU)
            ("k.txt", Some(ChangeKind::Conflicted), Some(ChangeKind::Conflicted), Some(GroupId::Conflicts), VcsKind::Conflicted, "vcs-conflict"),
        ];
        for (path, staged, unstaged, group, kind, token) in cases {
            let f = fs(path, staged, unstaged);
            assert_eq!(group_of(&f), group, "{path}");
            let k = effective_kind(f.staged, f.unstaged);
            if path == "j.txt" {
                assert_eq!(k, Some(kind));
            } else {
                assert_eq!(k, Some(kind), "{path} kind");
            }
            assert_eq!(k.map(|x| x.token()), Some(token), "{path} token");
        }
        // staged-added + unstaged-deleted is the "null kind" arm (model.ts:16): no row.
        let gone = fs("l.txt", Some(ChangeKind::Added), Some(ChangeKind::Deleted));
        assert_eq!(effective_kind(gone.staged, gone.unstaged), None);
        assert_eq!(group_of(&gone), None);
    }

    /// Group order + tree structure (changes.ts:94 + buildChangeTree): conflicts first,
    /// then changes (dirs-first compact chains), then unversioned last.
    #[test]
    fn w5_tree_group_order_dirs_first_compact() {
        let status = vec![
            fs(&format!("{ROOT}/untracked.txt"), None, Some(ChangeKind::Untracked)),
            fs(&format!("{ROOT}/src/main.rs"), Some(ChangeKind::Modified), None),
            fs(&format!("{ROOT}/src/nested/deep/old.rs"), None, Some(ChangeKind::Modified)),
            fs(&format!("{ROOT}/merge.txt"), Some(ChangeKind::Conflicted), Some(ChangeKind::Conflicted)),
            fs(&format!("{ROOT}/target/out.bin"), None, Some(ChangeKind::Ignored)),
        ];
        let roots = build_change_tree(&status, ROOT, true, None, false);
        let keys: Vec<&str> = roots.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(keys, vec!["group:conflicts", "group:changes", "group:unversioned"]);
        // counts render "N files" / "1 file" (model.ts:169-171)
        assert_eq!(file_count(roots[1].files.len()), "2 files");
        // dirs-first + compact chain: src holds a file directly, so the chain merges only
        // nested/deep (changes.ts:132); the group's first child is the "src" dir row.
        let changes = &roots[1];
        assert_eq!(changes.children[0].ty, NodeType::Dir);
        assert_eq!(changes.children[0].label, "src");
        let nested = &changes.children[0].children[0];
        assert_eq!(nested.label, "nested/deep");
        assert_eq!(nested.key, "changes:dir:src/nested/deep");
        // the file row under the dir carries its kind for the colour
        let file = &nested.children[0];
        assert_eq!(file.ty, NodeType::File);
        assert_eq!(file.kind, Some(crate::tree::VcsKind::Modified));
        // main.rs follows the dirs (dirs-first within the parent)
        assert_eq!(changes.children[0].children[1].label, "main.rs");
        // unversioned defaults to NOT included (changes.ts:69 opt-in)
        let untracked = &roots[2];
        let checks = HashMap::new();
        assert_eq!(aggregate_of(untracked, &checks, &status).on, 0);
        // ...and conflicts are opt-in too
        assert_eq!(aggregate_of(&roots[0], &checks, &status).on, 0);
        // while a plain change starts included ("all")
        assert_eq!(aggregate_of(&roots[1], &checks, &status).on, 2);
    }

    /// Group By › Staging State (changes.ts:248-267): Staged + Unstaged sides, a partially
    /// staged file under BOTH.
    #[test]
    fn w5_group_by_staging_sides() {
        let status = vec![
            fs(&format!("{ROOT}/a.txt"), Some(ChangeKind::Modified), Some(ChangeKind::Modified)),
            fs(&format!("{ROOT}/b.txt"), Some(ChangeKind::Added), None),
            fs(&format!("{ROOT}/c.txt"), None, Some(ChangeKind::Modified)),
        ];
        let roots = build_change_tree(&status, ROOT, false, None, true);
        let keys: Vec<&str> = roots.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(keys, vec!["group:staged", "group:unstaged"]);
        let staged = &roots[0];
        let unstaged = &roots[1];
        assert_eq!(staged.label, "Staged Changes");
        assert_eq!(unstaged.label, "Unstaged Changes");
        // a.txt (partial) is listed on both sides
        assert!(staged.files.contains(&0) && unstaged.files.contains(&0));
        // stagingSide drives which index side the diff opens (changes.ts:17) — the tree key
        // scopes differ per side
        assert!(staged.children.iter().any(|n| n.key.starts_with("staged:")));
        assert!(unstaged.children.iter().any(|n| n.key.starts_with("unstaged:")));
    }

    /// Rename rows carry the "from X" detail (changes.ts:109-116).
    #[test]
    fn w5_rename_detail_formats() {
        let mut f = fs(&format!("{ROOT}/src/new.rs"), Some(ChangeKind::Renamed), None);
        f.renamed_from = Some("src/old.rs".into());
        let status = vec![f];
        let tree = build_change_tree(&status, ROOT, true, None, false);
        let dir = &tree[0].children[0];
        let node = &dir.children[0];
        assert_eq!(node.detail.as_deref(), Some("from src/old.rs"));
        // renamedFromPath (changes.ts:355-360): repo-relative source → absolute
        assert_eq!(renamed_from_path(&status[0]).as_deref(), Some("C:/repo/src/old.rs"));
        // flat mode renders "dir · from X"
        let flat = build_change_tree(&status, ROOT, false, None, false);
        assert_eq!(flat[0].children[0].detail.as_deref(), Some("src \u{b7} from src/old.rs"));
    }

    /// The inclusion state machine (g08 [keyboard] + behaviors 57/75): Space toggles,
    /// aggregates report mixed, partial files default to their staged side.
    #[test]
    fn w5_inclusion_toggles() {
        let status = vec![
            fs(&format!("{ROOT}/a.txt"), Some(ChangeKind::Modified), Some(ChangeKind::Modified)), // partial
            fs(&format!("{ROOT}/b.txt"), Some(ChangeKind::Modified), None),                        // staged
            fs(&format!("{ROOT}/u.txt"), None, Some(ChangeKind::Untracked)),                       // opt-in
        ];
        let mut checks = HashMap::new();
        // defaults: partial = "staged" (mixed badge), staged-only = all, untracked = none
        assert_eq!(initial_check(&status[0]), CheckState::Staged);
        assert_eq!(initial_check(&status[1]), CheckState::All);
        assert_eq!(initial_check(&status[2]), CheckState::None);
        assert!(is_partially_staged(&status[0]) && !is_partially_staged(&status[1]));
        // toggling a single file: all -> none, none -> all (changes.ts:428-430)
        assert_eq!(toggled_check(CheckState::Staged), CheckState::None);
        assert_eq!(toggled_check(CheckState::None), CheckState::All);
        // aggregate over ALL status rows: a "staged" + b "all" + u "none" -> mixed
        let agg = aggregate_check(&status, &checks);
        assert!(!agg.checked && agg.indeterminate && agg.on == 2);
        // toggle the whole changes group (two files): partial "staged" counts as on but
        // the aggregate is NOT fully-checked -> target All (L605)
        let roots = build_change_tree(&status, ROOT, false, None, false);
        let changes = roots.iter().find(|r| r.key == "group:changes").unwrap().clone();
        toggle_node(&changes, &mut checks, &status);
        assert_eq!(checks.get(&fpath(&status[0])), Some(&CheckState::All));
        assert_eq!(checks.get(&fpath(&status[1])), Some(&CheckState::All));
        let group_files: Vec<FileStatus> = changes.files.iter().map(|&i| status[i].clone()).collect();
        let agg = aggregate_check(&group_files, &checks);
        assert!(agg.checked && !agg.indeterminate);
        // toggle again: fully-on collapses to none (L605)
        toggle_node(&changes, &mut checks, &status);
        assert_eq!(aggregate_check(&status, &checks).on, 0);
        // single-file row flips per its CURRENT state (partial "staged" -> none)
        let file = &changes.children[0];
        checks.remove(&fpath(&status[0])); // back to the staged default
        toggle_node(file, &mut checks, &status);
        assert_eq!(checks.get(&fpath(&status[0])), Some(&CheckState::None));
        toggle_node(file, &mut checks, &status);
        assert_eq!(checks.get(&fpath(&status[0])), Some(&CheckState::All));
    }

    /// planCommit → the vcs_commit arg lists (g08 [ipc-flow] 51): stage = included working
    /// changes, exclude = left-out staged files (+ staged-rename sources).
    #[test]
    fn w5_plan_to_commit_args() {
        let mut ren = fs(&format!("{ROOT}/new.rs"), Some(ChangeKind::Renamed), None);
        ren.renamed_from = Some("old.rs".into());
        let status = vec![
            fs(&format!("{ROOT}/a.txt"), Some(ChangeKind::Modified), Some(ChangeKind::Modified)),
            fs(&format!("{ROOT}/b.txt"), Some(ChangeKind::Added), None),
            ren.clone(),
            fs(&format!("{ROOT}/u.txt"), None, Some(ChangeKind::Untracked)),
        ];
        // default checks (no overrides)
        let checks = HashMap::new();
        let plan = plan_commit(&status, &checks);
        // a.txt partial defaults to "staged": included, NOT staged-again (no unstaged push)
        assert_eq!(plan.included, vec![0, 1, 2]);
        // b.txt is staged-only (unstaged none): included, not in stage list
        assert!(plan.stage.is_empty(), "staged-only files need no stage step");
        // untracked stays out
        assert!(!plan.included.contains(&3));
        // exclude: nothing excluded by default (all changes-group files are included)
        assert!(plan.exclude.is_empty());
        // exclude a staged rename: BOTH sides land in exclude (changes.ts:372-374)
        let mut checks = HashMap::new();
        checks.insert(fpath(&status[2]), CheckState::None);
        checks.insert(fpath(&status[0]), CheckState::All); // force the working side in
        checks.insert(fpath(&status[1]), CheckState::All);
        let plan = plan_commit(&status, &checks);
        assert_eq!(plan.exclude, vec!["C:/repo/new.rs".to_string(), "C:/repo/old.rs".to_string()]);
        assert_eq!(plan.stage, vec!["C:/repo/a.txt".to_string()]); // unstaged side pushed
        // "hunks" partials list the path (geometry arrives with W6)
        let mut checks = HashMap::new();
        checks.insert(fpath(&status[0]), CheckState::Hunks);
        let plan = plan_commit(&status, &checks);
        assert_eq!(plan.partial, vec!["C:/repo/a.txt".to_string()]);
    }

    /// overrides survive as "kept for the left-out" after a commit (changes.ts:392-398).
    #[test]
    fn w5_remaining_overrides_prune_committed() {
        let committed = vec![fs(&format!("{ROOT}/a.txt"), Some(ChangeKind::Modified), None)];
        let left_out = fs(&format!("{ROOT}/b.txt"), None, Some(ChangeKind::Modified));
        let mut checks = HashMap::new();
        checks.insert(fpath(&committed[0]), CheckState::None);
        checks.insert(fpath(&left_out), CheckState::None);
        let kept = remaining_checks(&checks, &committed);
        assert!(!kept.contains_key(&fpath(&committed[0])), "committed files start over");
        assert!(kept.contains_key(&fpath(&left_out)), "left-out overrides are kept");
    }

    /// Changelist model ops (g07 [tree-structure]/[menu] + g08 rows): add/edit/active/
    /// delete/move + sync + list defaults (changelists.ts).
    #[test]
    fn w5_changelist_ops_model() {
        let mut st = initial_changelists();
        assert_eq!(st.lists.len(), 1);
        assert_eq!(st.active, DEFAULT_LIST_ID);
        // New Changelist: id is unique, Set active honoured (changelists.ts:75-83)
        let (next, id) = add_list(&st, " Feature ", "do it\nmore", false);
        st = next;
        assert_eq!(st.lists[1].name, "Feature");
        assert_eq!(st.lists[1].comment, "do it\nmore");
        assert_eq!(st.active, DEFAULT_LIST_ID, "not active unless asked");
        // validation strings verbatim (changelists.ts:62-64)
        assert_eq!(validate_list_name(&st, "  ", None).as_deref(), Some("Name must not be empty"));
        assert_eq!(validate_list_name(&st, "feature", None).as_deref(), Some("A changelist named 'feature' already exists"));
        assert_eq!(validate_list_name(&st, "Feature", Some(&id)), None, "self-exempt in Edit");
        // move files + list groups
        let moved = move_files(&st, &["src/a.txt".to_string()], &id);
        assert_eq!(list_of(&moved, "src/a.txt"), id);
        let roots = build_change_tree(
            &[fs(&format!("{ROOT}/src/a.txt"), Some(ChangeKind::Modified), None)],
            ROOT,
            false,
            Some(&moved),
            false,
        );
        // one group per list (changes.ts:274-290): with >=2 lists even empty ones render;
        // Feature holds the file, the comment's first line rides as detail
        let keys: Vec<String> = roots.iter().map(|n| n.key.clone()).collect();
        assert_eq!(keys, vec!["group:cl:default".to_string(), format!("group:cl:{id}")]);
        let feature = &roots[1];
        assert_eq!(feature.label, "Feature");
        assert_eq!(feature.detail.as_deref(), Some("do it"), "comment first line");
        assert_eq!(feature.files.len(), 1);
        // with >=2 lists the NON-active list's files default to excluded (changelists.ts:113)
        let defaults = with_list_defaults(
            &[fs(&format!("{ROOT}/plain.txt"), Some(ChangeKind::Modified), None)],
            ROOT,
            &moved,
            &HashMap::new(),
        );
        let key = fpath(&fs(&format!("{ROOT}/plain.txt"), Some(ChangeKind::Modified), None));
        assert!(!defaults.contains_key(&key), "the ACTIVE list's files take the normal defaults");
        // a file assigned to the INACTIVE list starts excluded instead
        let inactive_assigned = ChangelistState {
            files: [("assigned.txt".to_string(), id.clone())].into_iter().collect(),
            ..moved.clone()
        };
        let defaults = with_list_defaults(
            &[fs(&format!("{ROOT}/assigned.txt"), Some(ChangeKind::Modified), None)],
            ROOT,
            &inactive_assigned,
            &HashMap::new(),
        );
        let key = fpath(&fs(&format!("{ROOT}/assigned.txt"), Some(ChangeKind::Modified), None));
        assert_eq!(defaults.get(&key), Some(&CheckState::None), "non-active list stays out");
        // checksForList = exactly that list (changelists.ts:129-141)
        let checks = checks_for_list(
            &[fs(&format!("{ROOT}/src/a.txt"), Some(ChangeKind::Modified), None)],
            ROOT,
            &moved,
            &id,
        );
        assert_eq!(checks.values().next(), Some(&CheckState::All));
        // Delete: never the active list; its files move to the active (changelists.ts:93-100)
        let after_delete = remove_list(&moved, &id);
        assert_eq!(after_delete.lists.len(), 1);
        assert_eq!(after_delete.files.get("src/a.txt").map(String::as_str), Some(DEFAULT_LIST_ID));
        assert_eq!(remove_list(&moved, DEFAULT_LIST_ID), moved, "active list is kept");
        // syncAssignments: new changes pin to active, gone files forget (changelists.ts:39)
        let mut live = HashSet::new();
        live.insert("src/a.txt".to_string());
        live.insert("fresh.rs".to_string());
        let synced = sync_assignments(&moved, &live, false).unwrap();
        assert_eq!(synced.files.get("fresh.rs").map(String::as_str), Some(DEFAULT_LIST_ID));
        assert_eq!(synced.files.get("src/a.txt").map(String::as_str), Some(id.as_str()));
        // editList keeps id, replaces name/comment (changelists.ts:85)
        let edited = edit_list(&moved, &id, "Renamed", "");
        assert_eq!(edited.lists[1].name, "Renamed");
        assert_eq!(edited.lists[1].id, id);
    }

    /// Message history ring (commitStore.ts:122-144): trim, dedupe, newest-first, cap 20.
    #[test]
    fn w5_history_ring() {
        let h = remember_message(&[], "  first  ");
        assert_eq!(h, vec!["first"]);
        let h = remember_message(&h, "second");
        assert_eq!(h, vec!["second", "first"]);
        let h = remember_message(&h, "first"); // dedupe: moves to front
        assert_eq!(h, vec!["first", "second"]);
        let h = remember_message(&h, "   "); // blank messages never stored
        assert_eq!(h.len(), 2);
        // cap at 20 (MAX_HISTORY)
        let mut big: Vec<String> = (0..25).map(|i| format!("m{i}")).collect();
        big.reverse(); // newest first
        big.truncate(MAX_HISTORY);
        assert_eq!(big.len(), 20);
        let h = remember_message(&big, "new");
        assert_eq!(h.len(), 20);
        assert_eq!(h[0], "new");
        assert!(!h.contains(&"m0".to_string()), "oldest falls off");
        // menu rows: first line, 80 chars max (CommitView.tsx:973)
        let long = format!("{}\nbody", "x".repeat(120));
        assert_eq!(history_label(&long).chars().count(), 80);
        assert_eq!(history_label("one\ntwo"), "one");
    }

    /// The Commit button matrix (g08 [behaviours] canCommit + pipeline guards).
    #[test]
    fn w5_commit_button_matrix() {
        // no repo / no changes: nothing included -> disabled
        assert!(!can_commit(0, false, false, false));
        // busy disables everything
        assert!(!can_commit(3, true, true, true));
        // included > 0 enables
        assert!(can_commit(1, false, false, false));
        // amend alone enables (the reference allows amend with an unchanged/empty message)
        assert!(can_commit(0, true, false, false));
        // a concluded merge enables
        assert!(can_commit(0, false, true, false));
        // press matrix
        assert_eq!(commit_block(0, false, false, false, "msg", false), CommitBlock::NothingIncluded);
        assert_eq!(commit_block(2, false, false, false, "   ", false), CommitBlock::EmptyMessage, "button STAYS enabled");
        assert_eq!(commit_block(2, true, false, false, "", false), CommitBlock::Ready, "amend allows empty");
        assert_eq!(commit_block(2, false, false, false, "msg", true), CommitBlock::Conflicts);
        // an empty message blocks a merge conclusion too: changeOps.tsx:31 checks the
        // message BEFORE the merge/no-changes arms — pin that order:
        assert_eq!(commit_block(1, false, true, false, "", false), CommitBlock::EmptyMessage);
        // with a message, a merge conclusion commits even with nothing included
        assert_eq!(commit_block(0, false, true, false, "msg", false), CommitBlock::Ready);
        // warnings surface the exact reference texts
        assert_eq!(commit_warning(CommitBlock::EmptyMessage), Some("Commit message is empty"));
        assert_eq!(commit_warning(CommitBlock::NothingIncluded), Some("No changes selected for commit"));
        assert_eq!(commit_warning(CommitBlock::Conflicts), Some("Resolve merge conflicts before committing"));
        assert_eq!(commit_warning(CommitBlock::Ready), None);
        assert_eq!(specify_commit_message(), "Specify commit message");
    }

    /// Button labels + success notification formats (g08 rows 42/44/52).
    #[test]
    fn w5_labels_and_balloon_text() {
        assert_eq!(commit_label(false, false), "Commit");
        assert_eq!(commit_label(true, false), "Amend Commit");
        assert_eq!(commit_label(false, true), "Commit Anyway");
        assert_eq!(commit_label(true, true), "Commit Anyway");
        assert_eq!(commit_and_push_label(false), "Commit and Push…");
        assert_eq!(commit_and_push_label(true), "Amend and Push…");
        assert_eq!(commit_success_title(1, false, "subject\n\nbody"), "1 file committed: subject");
        assert_eq!(commit_success_title(3, false, ""), "3 files committed");
        assert_eq!(commit_success_title(1, true, "x"), "1 file amended: x");
        assert_eq!(commit_success_title(2, true, "   "), "2 files amended");
        assert_eq!(first_line("\n  second  \nthird"), "second");
        assert_eq!(first_line("   "), "");
    }

    /// Message inspections (g08 [validation] 39): blank-line + body limits; subject shown
    /// as the counter, not a problem row.
    #[test]
    fn w5_inspections() {
        let c = Inspect::default();
        assert!(message_problems("short", c).is_empty());
        let long_subject = "s".repeat(73);
        let probs = message_problems(&long_subject, c);
        assert_eq!(probs, vec!["Subject line is longer than 72 characters"]);
        assert_eq!(
            message_problems("subject\nbody right away", c),
            vec!["Missing blank line between subject and body"]
        );
        let body_limited = Inspect { limit_body: true, ..Inspect::default() };
        let long_body = format!("subject\n\n{}", "b".repeat(80));
        assert_eq!(message_problems(&long_body, body_limited), vec!["Body line 3 is longer than 72 characters"]);
    }

    /// The Rollback dialog text + state machine (g07 [dialog] 42).
    #[test]
    fn w5_discard_confirm_state_machine() {
        // exact singular/plural formats
        assert_eq!(
            rollback_message(1, 1),
            "1 of 1 file will be reverted to their last committed state. Uncommitted changes are lost."
        );
        assert_eq!(
            rollback_message(2, 3),
            "2 of 3 files will be reverted to their last committed state. Uncommitted changes are lost."
        );
        // candidates: changes + conflicts only, never unversioned/ignored
        let status = vec![
            fs(&format!("{ROOT}/m.txt"), Some(ChangeKind::Modified), None),
            fs(&format!("{ROOT}/u.txt"), None, Some(ChangeKind::Untracked)),
            fs(&format!("{ROOT}/i.txt"), None, Some(ChangeKind::Ignored)),
            fs(&format!("{ROOT}/c.txt"), Some(ChangeKind::Conflicted), None),
        ];
        let all = rollback_candidates(&[], &status);
        assert_eq!(all, vec![0, 3]);
        // a folder path takes the changes below it (changeOps.tsx:163-169)
        let dirsel = rollback_candidates(&[format!("{ROOT}/sub"), format!("{ROOT}/m.txt")], &status);
        assert_eq!(dirsel, vec![0]);
        // plan: unstage staged first; added files deleted only with the footer checkbox
        let m = &status[0];
        let plan = rollback_plan(&[m], false);
        assert_eq!(plan.unstage, vec!["C:/repo/m.txt".to_string()]);
        assert_eq!(plan.discard, vec!["C:/repo/m.txt".to_string()]);
        let added = fs(&format!("{ROOT}/a.txt"), Some(ChangeKind::Added), None);
        let plan = rollback_plan(&[&added], false);
        assert_eq!(plan.unstage, vec!["C:/repo/a.txt".to_string()]);
        assert!(plan.discard.is_empty(), "added files keep their local copy unless asked");
        let plan = rollback_plan(&[&added], true);
        assert_eq!(plan.discard, vec!["C:/repo/a.txt".to_string()]);
        // staged rename rolls back BOTH sides
        let mut ren = fs(&format!("{ROOT}/new.rs"), Some(ChangeKind::Renamed), None);
        ren.renamed_from = Some("old.rs".into());
        let plan = rollback_plan(&[&ren], false);
        assert_eq!(plan.unstage, vec!["C:/repo/new.rs".to_string(), "C:/repo/old.rs".to_string()]);
        assert_eq!(plan.discard, vec!["C:/repo/new.rs".to_string(), "C:/repo/old.rs".to_string()]);
        // Delete… applies only when every file exists on disk (CommitView.tsx:254-258)
        let deleted = fs(&format!("{ROOT}/d.txt"), None, Some(ChangeKind::Deleted));
        assert!(deletable_files(&[m]).len() == 1);
        assert!(deletable_files(&[m, &deleted]).is_empty(), "mixed selection hides Delete…");
        // staged-delete-only (file absent) is not deletable either
        let staged_del = fs(&format!("{ROOT}/s.txt"), Some(ChangeKind::Deleted), None);
        assert!(deletable_files(&[&staged_del]).is_empty());
    }

    /// ignoreTargets (changes.ts:436-452): a fully-untracked dir gets ONE rule.
    #[test]
    fn w5_ignore_targets() {
        let status = vec![
            fs(&format!("{ROOT}/sub/a.txt"), None, Some(ChangeKind::Untracked)),
            fs(&format!("{ROOT}/sub/b.txt"), None, Some(ChangeKind::Untracked)),
            fs(&format!("{ROOT}/keep.txt"), Some(ChangeKind::Modified), None),
        ];
        let roots = build_change_tree(&status, ROOT, true, None, false);
        let unversioned = roots.iter().find(|r| r.key == "group:unversioned").unwrap();
        let targets = ignore_targets(&[unversioned.clone()], &[ROOT.to_string()], &status);
        assert_eq!(targets, vec![format!("{ROOT}/sub")], "one dir rule, not two file rules");
        // a dir inside the UNVERSIONED group holds only untracked files, so it gets one
        // rule there (changes.ts:443-446) even when the same folder has tracked changes
        // elsewhere (they live in a different group and never join the target set)
        let status2 = vec![
            fs(&format!("{ROOT}/mix/a.txt"), None, Some(ChangeKind::Untracked)),
            fs(&format!("{ROOT}/mix/b.txt"), Some(ChangeKind::Modified), None),
        ];
        let roots2 = build_change_tree(&status2, ROOT, true, None, false);
        let t2 = ignore_targets(&roots2, &[ROOT.to_string()], &status2);
        assert_eq!(t2, vec![format!("{ROOT}/mix")]);
    }

    /// MERGE_MSG prefill + post-commit field rules (g08 [behaviours] 53 + 74).
    #[test]
    fn w5_message_rules() {
        assert_eq!(prepared_message_text("Merge branch 'x'\n# Conflicts:\n#\ty\n"), "Merge branch 'x'");
        assert_eq!(prepared_message_text("# only comments\n"), "");
        assert_eq!(message_after_commit("  committed  ", false), "committed");
        assert_eq!(message_after_commit("kept", true), "");
        // delete-changelist confirm texts (changelistsUi.tsx:165-168)
        assert_eq!(
            delete_changelist_message("Feature", 1, "Changes"),
            "Changelist 'Feature' contains 1 change. It will be moved to 'Changes'. Delete the changelist?"
        );
        assert_eq!(
            delete_changelist_message("Feature", 4, "Changes"),
            "Changelist 'Feature' contains 4 changes. They will be moved to 'Changes'. Delete the changelist?"
        );
    }

    /// The status-letters matrix (g07 [tree-row] + g08 [decorated-label]): ALL eight change
    /// kinds map to a label, a token colour and a group — the same table the row renderer
    /// consumes (KIND_LABEL / KIND_COLOR, model.ts:27-45).
    #[test]
    fn w5_status_letters_full_matrix() {
        let cases: &[(&str, Option<ChangeKind>, Option<ChangeKind>, &str, &str)] = &[
            ("M", Some(ChangeKind::Modified), None, "Modified", "vcs-modified"),
            ("A", Some(ChangeKind::Added), None, "Added", "vcs-added"),
            ("D", Some(ChangeKind::Deleted), None, "Deleted", "vcs-deleted"),
            ("R", Some(ChangeKind::Renamed), None, "Renamed", "vcs-modified"),
            ("?", None, Some(ChangeKind::Untracked), "Unversioned", "vcs-untracked"),
            ("!", None, Some(ChangeKind::Ignored), "Ignored", "vcs-ignored"),
            ("U", Some(ChangeKind::Conflicted), Some(ChangeKind::Conflicted), "Merge conflict", "vcs-conflict"),
            ("AM", Some(ChangeKind::Added), Some(ChangeKind::Modified), "Added", "vcs-added"),
        ];
        for (letter, staged, unstaged, label, token) in cases {
            let f = fs(&format!("{ROOT}/{letter}.txt"), *staged, *unstaged);
            let k = effective_kind(f.staged, f.unstaged).expect("kind for status letter");
            assert_eq!(k.label(), *label, "{letter} label");
            assert_eq!(k.token(), *token, "{letter} token");
            // the group the row lands in (tree-structure row 14): conflicts first, then
            // changes, unversioned last; ignored is hidden from the change tree.
            let want = match k {
                VcsKind::Ignored => None,
                VcsKind::Conflicted => Some(GroupId::Conflicts),
                VcsKind::Untracked => Some(GroupId::Unversioned),
                _ => Some(GroupId::Changes),
            };
            assert_eq!(group_of(&f), want, "{letter} group");
        }
    }

    /// Changelist delete rules at the MODEL edge (g07 [menu] 39 + [dialog] 45): the ACTIVE
    /// list can never be removed, removing an inactive one moves its files to the active.
    #[test]
    fn w5_changelist_delete_active_refused() {
        let (mut st, id) = add_list(&initial_changelists(), "Feature", "", true);
        assert_eq!(st.active, id, "addList(make_active) switched");
        // removeList on the active id is a no-op (the UI refuses earlier with the balloon).
        assert_eq!(remove_list(&st, &id), st);
        // A SECOND list, inactive: deleting it reassigns its files to the active list.
        let (next, other) = add_list(&st, "Other", "", false);
        st = move_files(&next, &["a.txt".to_string()], &other);
        let after = remove_list(&st, &other);
        assert!(!after.lists.iter().any(|l| l.id == other));
        assert_eq!(after.files.get("a.txt").map(String::as_str), Some(id.as_str()));
        // set_active_list ignores unknown ids.
        assert_eq!(set_active_list(&after, "nope").active, id);
        // sync_assignments: an assignment pointing at a DELETED list is dropped (repair).
        let broken = ChangelistState {
            files: [("x.txt".to_string(), other.clone())].into_iter().collect(),
            ..after.clone()
        };
        let mut live = HashSet::new();
        live.insert("x.txt".to_string());
        let synced = sync_assignments(&broken, &live, false).unwrap();
        assert_eq!(synced.files.get("x.txt").map(String::as_str), Some(id.as_str()), "repinned to active");
        // unchanged input -> None (no needless save)
        assert!(sync_assignments(&synced, &live, false).is_none());
    }

    /// Plan edge shapes for the engine args (g08 [ipc-flow] 51): a "none" file whose STAGED
    /// side is a conflict must not land in exclude (changes.ts:369); unversioned never
    /// excludes (no staged side).
    #[test]
    fn w5_plan_exclude_edges() {
        let conflict = fs(&format!("{ROOT}/c.txt"), Some(ChangeKind::Conflicted), Some(ChangeKind::Conflicted));
        let untracked = fs(&format!("{ROOT}/u.txt"), None, Some(ChangeKind::Untracked));
        let mut checks = HashMap::new();
        checks.insert(fpath(&conflict), CheckState::None);
        checks.insert(fpath(&untracked), CheckState::None);
        let plan = plan_commit(&[conflict, untracked], &checks);
        assert!(plan.exclude.is_empty(), "conflicts and untracked never go to exclude");
        assert!(plan.included.is_empty());
    }

    /// Hotfix-7 (user image q1, reference anatomy): with Group By Directory the tree nests
    /// DIRECTORY rows and every file leaf carries the BARE FILE NAME as its label — never a
    /// flat path (changes.ts:104 `baseName`, 124-153 `dirNodes`). Fixture: root file +
    /// 1-level + 2-level files, dirs-first order, "/" separators throughout.
    #[test]
    fn hf7_dirs_nested_leaves_bare_names() {
        let status = vec![
            fs(&format!("{ROOT}/README.md"), Some(ChangeKind::Modified), None),
            fs(&format!("{ROOT}/src/lib.rs"), Some(ChangeKind::Modified), None),
            fs(&format!("{ROOT}/src/util/helper.txt"), None, Some(ChangeKind::Modified)),
            fs(&format!("{ROOT}/src/other.ts"), None, Some(ChangeKind::Untracked)),
        ];
        let roots = build_change_tree(&status, ROOT, true, None, false);
        let changes = roots.iter().find(|n| n.key == "group:changes").unwrap();
        // dirs-first inside the group: README.md (root-level file) sits AFTER the src dir
        // (dirNodes pushes `out` dirs before the trie's own files, changes.ts:127-151).
        assert_eq!(changes.children[0].ty, NodeType::Dir);
        assert_eq!(changes.children[0].label, "src");
        assert_eq!(changes.children[1].label, "README.md");
        // Inside src: the util dir first, then lib.rs (dirs before files, names sorted).
        let src = &changes.children[0];
        assert_eq!(src.children[0].ty, NodeType::Dir);
        assert_eq!(src.children[0].label, "util");
        assert_eq!(src.children[1].label, "lib.rs");
        // The leaf under the 2-level chain is a BARE name, never `src/util/helper.txt`.
        let leaf = &src.children[0].children[0];
        assert_eq!(leaf.ty, NodeType::File);
        assert_eq!(leaf.label, "helper.txt");
        assert!(!leaf.label.contains('/'), "no path in the leaf label: {}", leaf.label);
        assert!(src.path.as_deref().unwrap().ends_with("/src"), "{:?}", src.path);
        // In the UNVERSIONED group the file nests the same way (src dir row + bare leaf).
        let unv = roots.iter().find(|n| n.key == "group:unversioned").unwrap();
        assert_eq!(unv.children[0].ty, NodeType::Dir);
        assert_eq!(unv.children[0].label, "src");
        assert_eq!(unv.children[0].children[0].label, "other.ts");
    }

    /// Hotfix-7: the single-child compaction rule, verbatim from changes.ts:132-137 —
    /// a dir with NO files and exactly ONE dir child merges into one "/"-joined label, the
    /// merge STOPS at the first dir that holds files or 2+ children, and the root-level dir
    /// keeps its plain name (no leading separator).
    #[test]
    fn hf7_compact_chain_rules() {
        let status = vec![
            // src holds lib.rs directly -> NO merge even though util exists below a file?
            fs(&format!("{ROOT}/app.rs"), Some(ChangeKind::Modified), None),
            fs(&format!("{ROOT}/src/main/kotlin/App.kt"), None, Some(ChangeKind::Added)),
            fs(&format!("{ROOT}/src/main/kotlin/util/Helper.kt"), None, Some(ChangeKind::Added)),
            fs(&format!("{ROOT}/deep/one/two/leaf.rs"), None, Some(ChangeKind::Modified)),
        ];
        let roots = build_change_tree(&status, ROOT, true, None, false);
        let changes = &roots[0];
        // `src/main/kotlin` is a single-child chain (src holds no files, one dir) -> one row.
        let src = &changes.children.iter().find(|n| n.label.starts_with("src")).unwrap();
        assert_eq!(src.label, "src/main/kotlin");
        // The chain BREAKS at kotlin (two dir children): util stays its own row, App.kt too.
        assert_eq!(src.children.len(), 2, "2-child break: {:?}", src.children.iter().map(|c| &c.label).collect::<Vec<_>>());
        let util = &src.children.iter().find(|n| n.label == "util").unwrap();
        assert_eq!(util.children[0].label, "Helper.kt");
        assert_eq!(src.children.iter().find(|n| n.ty == NodeType::File).unwrap().label, "App.kt");
        // 3-level single-child chain compacts fully under the deep root.
        let deep = &changes.children.iter().find(|n| n.label.starts_with("deep")).unwrap();
        assert_eq!(deep.label, "deep/one/two");
        assert_eq!(deep.children[0].label, "leaf.rs");
        // Root-level bare file is untouched by compaction.
        assert!(changes.children.iter().any(|n| n.label == "app.rs" && n.ty == NodeType::File));
    }

    /// Hotfix-7: inclusion is keyed by the file PATH, never by the row label — renaming the
    /// leaf label (dir-nested bare name vs flat detail) leaves the checks map, the
    /// aggregate and the commit plan byte-identical (W5 semantics unchanged by the fix).
    #[test]
    fn hf7_inclusion_keyed_by_path_not_label() {
        let status = vec![
            fs(&format!("{ROOT}/src/util/helper.txt"), None, Some(ChangeKind::Modified)),
            fs(&format!("{ROOT}/src/lib.rs"), Some(ChangeKind::Modified), None),
        ];
        let nested = build_change_tree(&status, ROOT, true, None, false);
        let flat = build_change_tree(&status, ROOT, false, None, false);
        // Same paths under both shapes; a toggle through the NESTED dir row must flip the
        // store fields the FLAT tree reads back (and vice versa).
        let mut checks: HashMap<String, CheckState> = HashMap::new();
        let dir = &nested[0].children[0]; // the src dir (compact: label "src/util" excluded?
        // src holds lib.rs directly -> children[0] is dir "src" with util+lib inside.
        assert_eq!(dir.ty, NodeType::Dir);
        toggle_node(dir, &mut checks, &status);
        let p_helper = fpath(&status[0]);
        let p_lib = fpath(&status[1]);
        assert_eq!(checks.get(&p_helper), Some(&CheckState::None), "dir toggle cascades by path");
        assert_eq!(checks.get(&p_lib), Some(&CheckState::None));
        // The flat tree's file nodes resolve the SAME keys (scope:path), so aggregate agrees.
        let agg_nested = aggregate_of(&nested[0], &checks, &status);
        let agg_flat = aggregate_of(&flat[0], &checks, &status);
        assert_eq!((agg_nested.on, agg_flat.on), (0, 0), "all excluded via path keys");
        let plan = plan_commit(&status, &checks);
        assert!(plan.included.is_empty() && plan.stage.is_empty(), "{plan:?}");
        // Toggling just the leaf back (by its nested node) is visible to the flat tree too.
        let leaf = nested[0].children[0].children.iter().find(|n| n.label == "util").unwrap().children[0].clone();
        toggle_node(&leaf, &mut checks, &status);
        assert_eq!(check_of(&status[0], &checks), CheckState::All, "label 'helper.txt' never a key");
        assert!(!checks.contains_key("helper.txt") && !checks.contains_key("util"), "keys are paths");
        let _ = p_lib;
    }

    /// The history ring's hard contract (commitStore.ts:135-144): pushing a duplicate
    /// message MOVES it to the front instead of inserting twice, and the 21st entry falls
    /// off the end.
    #[test]
    fn w5_history_ring_edge() {
        let mut h: Vec<String> = Vec::new();
        for i in 0..21 {
            h = remember_message(&h, &format!("msg{i:02}"));
        }
        assert_eq!(h.len(), MAX_HISTORY);
        assert_eq!(h[0], "msg20");
        assert!(!h.iter().any(|x| x == "msg00"), "the oldest dropped");
        // re-committing an older message dedupes and re-prioritises
        h = remember_message(&h, "msg05");
        assert_eq!(h.len(), MAX_HISTORY);
        assert_eq!(h[0], "msg05");
        assert_eq!(h.iter().filter(|x| *x == "msg05").count(), 1);
    }
}
