// @author: yangtaiwei
//! The change list's shape: which files sit under which heading, as IDEA's Local Changes shows
//! them, flattened into the rows a list draws.
//!
//! Two view options decide the shape, both from IDEA's View Options menu:
//!
//! - **Group by Directory** nests the files under their folders, compacting a chain of
//!   single-child folders into one row (`src/main/kotlin`), and sorts the folders and the files
//!   by name.
//! - **Group by Staging State** splits `Changes` into `Staged Changes` and `Unstaged Changes`. A
//!   partly staged file then appears under both, each row showing its own side of the index.
//!
//! Flattening keeps the view a plain list: no recursion while drawing, and the same rows can be
//! virtualized later without touching this module.

use std::collections::BTreeSet;

use crate::git::Change;

/// A heading in the change list.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Conflicts,
    Changes,
    Staged,
    Unstaged,
    /// Contained by `Changes` unless staging-state grouping splits it.
    Unversioned,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Conflicts => "Merge Conflicts",
            Group::Changes => "Changes",
            Group::Staged => "Staged Changes",
            Group::Unstaged => "Unstaged Changes",
            Group::Unversioned => "Unversioned Files",
        }
    }
}

/// Which headings exist and in what order, without staging-state grouping.
const ORDER_PLAIN: [Group; 3] = [Group::Conflicts, Group::Changes, Group::Unversioned];

/// With staging-state grouping on: `Changes` splits in two where it stood.
const ORDER_STAGED: [Group; 4] = [Group::Conflicts, Group::Staged, Group::Unstaged, Group::Unversioned];

/// IDEA's View Options for this list.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub by_directory: bool,
    pub by_staging: bool,
}

/// What a folded heading is keyed by. A directory carries its path so two groups can hold the
/// same folder name without folding together.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FoldKey {
    Group(Group),
    Dir(Group, String),
}

/// The headings the user folded.
pub type Folded = BTreeSet<FoldKey>;

/// One line of the list.
pub enum Row {
    /// A group heading with everything it holds.
    Group { group: Group, count: usize, folded: bool },
    /// A folder heading, `depth` levels in.
    Dir { group: Group, path: String, label: String, depth: usize, count: usize, folded: bool },
    /// A changed file, `depth` levels in. `staged` says which side of the index its diff shows
    /// when staging-state grouping is on.
    File { index: usize, depth: usize, staged: Option<bool> },
}

/// Builds the rows: headings and files, in IDEA's order, with folded headings left empty.
pub fn rows(changes: &[Change], opts: Options, folded: &Folded) -> Vec<Row> {
    let order: &[Group] = if opts.by_staging { &ORDER_STAGED } else { &ORDER_PLAIN };
    let mut out = Vec::new();
    for &group in order {
        let members = members(changes, group, opts);
        if members.is_empty() {
            continue;
        }
        let key = FoldKey::Group(group);
        let is_folded = folded.contains(&key);
        out.push(Row::Group { group, count: members.len(), folded: is_folded });
        if is_folded {
            continue;
        }
        push_body(&mut out, changes, &members, group, opts, folded, 0);
    }
    out
}

/// The file indexes belonging to a group, in list order.
fn members(changes: &[Change], group: Group, opts: Options) -> Vec<usize> {
    changes.iter().enumerate().filter(|(_, c)| membership(c, group, opts).is_some()).map(|(i, _)| i).collect()
}

/// Which side of the index a row's diff shows.
fn membership(change: &Change, group: Group, opts: Options) -> Option<Option<bool>> {
    match group {
        Group::Conflicts => (change.mark == '!').then_some(None),
        Group::Unversioned => (change.mark == '?').then_some(None),
        Group::Changes => {
            if change.mark == '!' || change.mark == '?' || opts.by_staging {
                None
            } else {
                Some(None)
            }
        }
        Group::Staged => (opts.by_staging && change.staged).then_some(Some(true)),
        // An untracked or conflicted file is not "unstaged": IDEA keeps those in their own
        // groups, and only a file git already tracks can be staged or unstaged.
        Group::Unstaged => {
            let ordinary = change.mark != '?' && change.mark != '!';
            (opts.by_staging && ordinary && change.unstaged).then_some(Some(false))
        }
    }
}

/// A folder in the built tree: its subfolders by name, and the files directly in it.
#[derive(Default)]
struct Dir {
    dirs: std::collections::BTreeMap<String, Dir>,
    files: Vec<usize>,
}

impl Dir {
    /// How many files the whole subtree holds, for the heading's count.
    fn count(&self) -> usize {
        self.files.len() + self.dirs.values().map(Dir::count).sum::<usize>()
    }
}

/// One group's body: either a directory tree or a flat list of files.
fn push_body(
    out: &mut Vec<Row>,
    changes: &[Change],
    members: &[usize],
    group: Group,
    opts: Options,
    folded: &Folded,
    depth: usize,
) {
    if !opts.by_directory {
        for &i in members {
            out.push(Row::File { index: i, depth, staged: membership(&changes[i], group, opts).flatten() });
        }
        return;
    }

    // Build the tree: each file hangs under its folder's components.
    let mut root = Dir::default();
    for &i in members {
        let mut node = &mut root;
        if let Some((dir, _)) = changes[i].rel.rsplit_once('/') {
            for part in dir.split('/') {
                node = node.dirs.entry(part.to_string()).or_default();
            }
        }
        node.files.push(i);
    }
    flatten(out, changes, &root, group, opts, folded, "", depth);
}

/// Walks the tree into rows, compacting a chain of single-child folders into one heading.
///
/// The recursion goes one folder deeper each call, so it is bounded by the path's depth.
fn flatten(
    out: &mut Vec<Row>,
    changes: &[Change],
    dir: &Dir,
    group: Group,
    opts: Options,
    folded: &Folded,
    prefix: &str,
    depth: usize,
) {
    for (name, sub) in &dir.dirs {
        // `src` holding only `app`, which holds only `main` — IDEA writes that as one heading
        // `src/app` rather than three nested ones.
        let mut label = name.clone();
        let mut node = sub;
        let mut path = join(prefix, name);
        while node.files.is_empty() && node.dirs.len() == 1 {
            let (next_name, next) = node.dirs.iter().next().expect("one child");
            label = format!("{label}/{next_name}");
            path = join(&path, next_name);
            node = next;
        }

        let is_folded = folded.contains(&FoldKey::Dir(group, path.clone()));
        out.push(Row::Dir { group, path: path.clone(), label, depth, count: node.count(), folded: is_folded });
        if !is_folded {
            flatten(out, changes, node, group, opts, folded, &path, depth + 1);
        }
    }

    let mut here = dir.files.clone();
    here.sort_by(|&a, &b| changes[a].rel.cmp(&changes[b].rel));
    for i in here {
        out.push(Row::File { index: i, depth, staged: membership(&changes[i], group, opts).flatten() });
    }
}

/// `prefix/name`, or just `name` at the top.
fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_string() } else { format!("{prefix}/{name}") }
}

/// Whether a group starts folded. IDEA leaves Unversioned Files closed.
pub fn starts_folded(group: Group) -> bool {
    group == Group::Unversioned
}

/// The default `Folded` set: whatever IDEA keeps closed on first run.
pub fn default_folded() -> Folded {
    [Group::Conflicts, Group::Changes, Group::Staged, Group::Unstaged, Group::Unversioned]
        .into_iter()
        .filter(|g| starts_folded(*g))
        .map(FoldKey::Group)
        .collect()
}

/// A file row's display name and containing folder, for the row's two text halves.
pub fn split_path(rel: &str) -> (String, String) {
    match rel.rsplit_once('/') {
        Some((dir, name)) => (name.to_string(), format!("{dir}/")),
        None => (rel.to_string(), String::new()),
    }
}
