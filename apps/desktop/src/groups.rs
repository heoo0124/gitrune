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

    // `flatten` already advanced `depth` when it recursed into this folder, so the files here
    // are at that level; adding one again would indent them past their own folder.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A changed file, as the change list holds it.
    fn change(rel: &str, mark: char, staged: bool, unstaged: bool) -> Change {
        Change { rel: rel.to_string(), mark, path: PathBuf::from(rel), included: true, staged, unstaged }
    }

    /// A modified file with both sides changed, the common case.
    fn modified(rel: &str) -> Change {
        change(rel, 'M', false, true)
    }

    fn no_folds() -> Folded {
        Folded::new()
    }

    /// The file indexes a group holds, for asserting a shape without dates or labels.
    fn files(rows: &[Row]) -> Vec<usize> {
        rows.iter()
            .filter_map(|r| match r {
                Row::File { index, .. } => Some(*index),
                _ => None,
            })
            .collect()
    }

    /// The headings, in order, as `Group`/`Dir` names.
    fn headings(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .filter_map(|r| match r {
                Row::Group { group, .. } => Some(group.label().to_string()),
                Row::Dir { label, .. } => Some(format!("dir:{label}")),
                Row::File { .. } => None,
            })
            .collect()
    }

    #[test]
    fn a_flat_list_groups_by_kind() {
        let changes = vec![modified("b.rs"), change("new.rs", '?', false, false), modified("a.rs")];
        let rows = rows(&changes, Options::default(), &no_folds());
        // Changes come before Unversioned Files; inside a group the order is the input's.
        assert_eq!(headings(&rows), vec!["Changes", "Unversioned Files"]);
        assert_eq!(files(&rows), vec![0, 2, 1]);
    }

    #[test]
    fn conflicts_come_first() {
        let changes = vec![modified("a.rs"), change("c.rs", '!', false, false)];
        let rows = rows(&changes, Options::default(), &no_folds());
        assert_eq!(headings(&rows), vec!["Merge Conflicts", "Changes"]);
        assert_eq!(files(&rows), vec![1, 0]);
    }

    #[test]
    fn unversioned_files_start_folded() {
        let changes = vec![modified("a.rs"), change("new.rs", '?', false, false)];
        let rows = rows(&changes, Options::default(), &default_folded());
        // The heading is there with its count, and nothing under it.
        let unversioned = rows.iter().find_map(|r| match r {
            Row::Group { group: Group::Unversioned, count, folded } => Some((*count, *folded)),
            _ => None,
        });
        assert_eq!(unversioned, Some((1, true)));
        assert_eq!(files(&rows), vec![0], "only the Changes file is listed");
    }

    #[test]
    fn by_directory_nests_and_sorts() {
        let changes = vec![modified("src/b.rs"), modified("docs/a.md"), modified("src/a.rs")];
        let opts = Options { by_directory: true, by_staging: false };
        let rows = rows(&changes, opts, &no_folds());
        assert_eq!(headings(&rows), vec!["Changes", "dir:docs", "dir:src"]);
        // Within a folder the files sort by path, not by their order in `changes`.
        assert_eq!(files(&rows), vec![1, 2, 0]);
    }

    /// A chain of single-child folders is one heading, as IDEA compacts it.
    #[test]
    fn a_single_child_chain_becomes_one_heading() {
        let changes = vec![modified("src/main/kotlin/App.kt")];
        let opts = Options { by_directory: true, by_staging: false };
        let rows = rows(&changes, opts, &no_folds());
        assert_eq!(headings(&rows), vec!["Changes", "dir:src/main/kotlin"]);
        assert_eq!(files(&rows), vec![0]);
    }

    /// A folder holding a file of its own is not compacted into its child. Each heading carries
    /// only its own name — the indentation is what says which folder it is inside — so the nested
    /// one reads `sub`, one level in.
    #[test]
    fn a_folder_with_its_own_file_is_not_compacted() {
        let changes = vec![modified("src/a.rs"), modified("src/sub/b.rs")];
        let opts = Options { by_directory: true, by_staging: false };
        let rows = rows(&changes, opts, &no_folds());
        assert_eq!(headings(&rows), vec!["Changes", "dir:src", "dir:sub"]);
        // Folders come before the files of the level that holds them, so `sub` is listed above
        // `src/a.rs` — the tree order IDEA draws.
        assert_eq!(files(&rows), vec![1, 0]);
        // `src` at 0, the nested folder `sub` at 1, `sub/b.rs` at 2, and `src`'s own file `a.rs`
        // back at 1 — each row one level inside the heading that names its folder.
        let depths: Vec<usize> = rows
            .iter()
            .filter_map(|r| match r {
                Row::Dir { depth, .. } | Row::File { depth, .. } => Some(*depth),
                _ => None,
            })
            .collect();
        assert_eq!(depths, vec![0, 1, 2, 1]);
    }

    #[test]
    fn folding_a_directory_hides_its_files() {
        let changes = vec![modified("src/a.rs"), modified("src/b.rs")];
        let opts = Options { by_directory: true, by_staging: false };
        let mut folded = Folded::new();
        folded.insert(FoldKey::Dir(Group::Changes, "src".to_string()));
        let rows = rows(&changes, opts, &folded);
        assert_eq!(headings(&rows), vec!["Changes", "dir:src"]);
        assert!(files(&rows).is_empty(), "a folded folder lists nothing");
    }

    /// Without staging-state grouping a partly staged file appears once.
    #[test]
    fn a_partly_staged_file_appears_once_without_staging_grouping() {
        let changes = vec![change("a.rs", 'M', true, true)];
        let rows = rows(&changes, Options::default(), &no_folds());
        assert_eq!(headings(&rows), vec!["Changes"]);
        assert_eq!(files(&rows), vec![0]);
    }

    /// With it, the same file appears under both headings, each with its own side.
    #[test]
    fn a_partly_staged_file_appears_under_both_with_staging_grouping() {
        let changes = vec![change("a.rs", 'M', true, true)];
        let opts = Options { by_directory: false, by_staging: true };
        let rows = rows(&changes, opts, &no_folds());
        assert_eq!(headings(&rows), vec!["Staged Changes", "Unstaged Changes"]);
        let sides: Vec<Option<bool>> = rows
            .iter()
            .filter_map(|r| match r {
                Row::File { staged, .. } => Some(*staged),
                _ => None,
            })
            .collect();
        assert_eq!(sides, vec![Some(true), Some(false)]);
    }

    /// An untracked file is not "unstaged": git has nothing to compare it against.
    #[test]
    fn an_untracked_file_stays_unversioned_under_staging_grouping() {
        let changes = vec![change("new.rs", '?', false, false), change("a.rs", 'M', false, true)];
        let opts = Options { by_directory: false, by_staging: true };
        let rows = rows(&changes, opts, &no_folds());
        assert_eq!(headings(&rows), vec!["Unstaged Changes", "Unversioned Files"]);
        assert_eq!(files(&rows), vec![1, 0]);
    }

    /// A file that is only staged appears in Staged Changes alone.
    #[test]
    fn a_fully_staged_file_is_only_staged() {
        let changes = vec![change("a.rs", 'M', true, false)];
        let opts = Options { by_directory: false, by_staging: true };
        let rows = rows(&changes, opts, &no_folds());
        assert_eq!(headings(&rows), vec!["Staged Changes"]);
        assert_eq!(files(&rows), vec![0]);
    }

    #[test]
    fn an_empty_list_has_no_rows() {
        assert!(rows(&[], Options::default(), &no_folds()).is_empty());
        assert!(rows(&[], Options { by_directory: true, by_staging: true }, &no_folds()).is_empty());
    }

    #[test]
    fn split_path_separates_the_name_from_its_folder() {
        assert_eq!(split_path("src/app/main.rs"), ("main.rs".to_string(), "src/app/".to_string()));
        assert_eq!(split_path("main.rs"), ("main.rs".to_string(), String::new()));
    }

    /// The depth of a row, so indentation follows the tree: a compacted chain is one heading at
    /// the level it started, and its files sit one level inside it.
    #[test]
    fn a_nested_file_carries_its_depth() {
        let changes = vec![modified("src/sub/a.rs")];
        let opts = Options { by_directory: true, by_staging: false };
        let rows = rows(&changes, opts, &no_folds());
        let depths: Vec<usize> = rows
            .iter()
            .filter_map(|r| match r {
                Row::Dir { depth, .. } | Row::File { depth, .. } => Some(*depth),
                _ => None,
            })
            .collect();
        // `src/sub` is one heading (the chain compacts), and the file is one level inside it.
        assert_eq!(depths, vec![0, 1]);
    }
}
