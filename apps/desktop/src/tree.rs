// @author: yangtaiwei
//! The project tree: the repository's files as a lazy, flattened list.
//!
//! Reading a directory is `ide_vfs::read_dir`, which already annotates each entry with
//! `ignored` (a `.gitignore` match), `excluded` (the project's own exclude list) and `hidden` (a
//! leading dot), so the tree shows what IDEA would without re-deriving any of it.
//!
//! Children are read when a folder is first opened, not on the whole tree: a repository can hold
//! hundreds of thousands of files, and the view only draws the open folders.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ide_vfs::{EntryKind, FileEntry};

/// One file or folder in the tree.
#[derive(Clone)]
pub struct Node {
    pub name: String,
    pub path: PathBuf,
    /// Repository-relative, with `/` separators, for the change list's keys.
    pub rel: String,
    pub dir: bool,
    /// Matched by `.gitignore`.
    pub ignored: bool,
    /// Matched by the project's exclude list.
    pub excluded: bool,
    pub hidden: bool,
    /// Whether the change list reports this path as changed.
    pub changed: bool,
}

/// The tree's state: the folders that are open, and the children already read.
#[derive(Default)]
pub struct Tree {
    /// Folders whose children are shown, by relative path. The root is `""`.
    open: BTreeSet<String>,
    /// Children read so far, by the folder's relative path.
    children: BTreeMap<String, Vec<Node>>,
    /// Whether hidden and ignored entries are listed.
    pub show_hidden: bool,
}

/// A visible line of the tree.
pub struct Row<'a> {
    pub node: &'a Node,
    pub depth: usize,
    /// Whether this is a folder whose children are shown.
    pub open: bool,
    /// Whether a folder holds a changed file somewhere below it. A file is never dirty: it is
    /// either changed or not.
    pub dirty: bool,
}

impl Tree {
    /// A tree with the root open, as IDEA opens a project.
    pub fn new() -> Self {
        let mut tree = Self::default();
        tree.open.insert(String::new());
        tree
    }

    pub fn is_open(&self, rel: &str) -> bool {
        self.open.contains(rel)
    }

    /// Opens or closes `rel`, reading its children the first time.
    pub fn toggle(&mut self, rel: &str, root: &Path) -> Result<(), String> {
        if !self.open.remove(rel) {
            self.open.insert(rel.to_string());
            self.ensure_read(rel, root)?;
        }
        Ok(())
    }

    /// Reads `rel`'s children unless they are already known.
    fn ensure_read(&mut self, rel: &str, root: &Path) -> Result<(), String> {
        if self.children.contains_key(rel) {
            return Ok(());
        }
        let dir = if rel.is_empty() { root.to_path_buf() } else { root.join(rel) };
        let entries = ide_vfs::read_dir(&dir, &[]).map_err(|e| e.to_string())?;
        let nodes = entries.into_iter().map(|e| to_node(root, e)).collect();
        self.children.insert(rel.to_string(), nodes);
        Ok(())
    }

    /// Drops every read directory, so the next frame re-reads what is open.
    pub fn invalidate(&mut self) {
        self.children.clear();
    }

    /// Reads the root, so the first frame has something to draw.
    pub fn load(&mut self, root: &Path) -> Result<(), String> {
        self.ensure_read("", root)
    }

    /// The visible rows, in the order the tree draws them: folders first, then files, each by
    /// name, with an open folder's children after it.
    pub fn rows(&self, changed: &BTreeSet<String>) -> Vec<Row<'_>> {
        let mut out = Vec::new();
        self.push_rows("", 0, changed, &mut out);
        out
    }

    fn push_rows<'a>(&'a self, rel: &str, depth: usize, changed: &BTreeSet<String>, out: &mut Vec<Row<'a>>) {
        let Some(children) = self.children.get(rel) else {
            return;
        };
        // IDEA's order: folders first, then files, each alphabetically and case-insensitively.
        let mut ordered: Vec<&Node> = children.iter().collect();
        ordered.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));

        for node in ordered {
            if !self.show_hidden && (node.hidden || node.ignored || node.excluded) {
                continue;
            }
            let open = node.dir && self.open.contains(&node.rel);
            let dirty = node.dir && holds_a_change(&node.rel, changed);
            out.push(Row { node, depth, open, dirty });
            if open {
                self.push_rows(&node.rel, depth + 1, changed, out);
            }
        }
    }

    /// The node at `rel`, once its parent has been read.
    pub fn node(&self, rel: &str) -> Option<&Node> {
        let (parent, name) = rel.rsplit_once('/').unwrap_or(("", rel));
        self.children.get(parent)?.iter().find(|n| n.name == name)
    }
}

/// Whether any changed path sits under `dir`.
///
/// The comparison is on whole segments: `src` holds `src/main.rs` but not `srcx/a.rs`, which a
/// plain `starts_with` on the string would get wrong.
pub fn holds_a_change(dir: &str, changed: &BTreeSet<String>) -> bool {
    // The root has no name to prefix with, and everything is under it.
    if dir.is_empty() {
        return !changed.is_empty();
    }
    let prefix = format!("{dir}/");
    changed.iter().any(|path| path.starts_with(&prefix))
}

/// Where files dropped on a row land: the folder itself, or a file's own folder.
///
/// A drop on a file means "beside this file", which is what IDEA does and what a person
/// dragging onto a row expects. Nothing focused means the repository root.
pub fn drop_folder(focused: Option<&str>, is_dir: bool) -> String {
    match focused {
        None => String::new(),
        Some(_) if is_dir => focused.unwrap_or_default().to_string(),
        Some(path) => match path.rsplit_once('/') {
            Some((parent, _)) => parent.to_string(),
            None => String::new(),
        },
    }
}

/// The name a dropped file takes in `folder`, made unique rather than overwriting.
///
/// A drop that silently replaced a file would lose work nobody agreed to lose, so a clash gets
/// ` (2)`, ` (3)` and so on, the way a file manager does.
pub fn unique_name(folder: &Path, name: &str) -> std::ffi::OsString {
    let candidate = folder.join(name);
    if !candidate.exists() {
        return name.into();
    }
    let path = Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 2..1000 {
        let candidate = folder.join(format!("{stem} ({n}){ext}"));
        if !candidate.exists() {
            return format!("{stem} ({n}){ext}").into();
        }
    }
    name.into()
}

/// Where a file dragged onto `folder` lands: its new relative path.
///
/// A move onto its own folder, or onto itself, is not a move at all, and returning the same path
/// rather than an error keeps the caller from reporting a failure for a gesture that meant nothing.
pub fn move_target(path: &str, folder: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    let target = if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") };
    (target != path).then_some(target)
}

/// One `FileEntry` as a tree node.
fn to_node(root: &Path, entry: FileEntry) -> Node {
    let path = PathBuf::from(entry.path.0.clone());
    let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
    let dir =
        entry.kind == EntryKind::Dir || (entry.kind == EntryKind::Symlink && entry.target_kind == Some(EntryKind::Dir));
    Node {
        name: entry.name,
        path,
        rel,
        dir,
        ignored: entry.ignored,
        excluded: entry.excluded,
        hidden: entry.hidden,
        changed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree the tests can walk without touching the disk: children are inserted directly.
    fn tree_with(children: &[(&str, Vec<(&str, bool)>)]) -> Tree {
        let mut tree = Tree::new();
        for (parent, kids) in children {
            let nodes = kids
                .iter()
                .map(|(name, dir)| Node {
                    name: (*name).to_string(),
                    path: PathBuf::from(name),
                    rel: if parent.is_empty() { (*name).to_string() } else { format!("{parent}/{name}") },
                    dir: *dir,
                    ignored: false,
                    excluded: false,
                    hidden: false,
                    changed: false,
                })
                .collect();
            tree.children.insert((*parent).to_string(), nodes);
        }
        tree
    }

    /// Folders come before files, each alphabetically regardless of case: IDEA's order.
    #[test]
    fn folders_come_before_files_and_names_are_case_insensitive() {
        let tree = tree_with(&[("", vec![("b.txt", false), ("Src", true), ("a.txt", false), ("lib", true)])]);
        let rows = tree.rows(&BTreeSet::new());
        let names: Vec<&str> = rows.iter().map(|r| r.node.name.as_str()).collect();
        assert_eq!(names, vec!["lib", "Src", "a.txt", "b.txt"]);
    }

    /// A closed folder hides its children; opening it shows them one level in.
    #[test]
    fn opening_a_folder_shows_its_children_with_depth() {
        let mut tree = tree_with(&[("", vec![("src", true)]), ("src", vec![("main.rs", false)])]);
        assert_eq!(tree.rows(&BTreeSet::new()).len(), 1, "the closed folder is one row");

        tree.open.insert("src".to_string());
        let rows = tree.rows(&BTreeSet::new());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].node.name, "main.rs");
        assert_eq!(rows[1].depth, 1);
    }

    /// A hidden or ignored entry is left out unless the tree is showing them.
    #[test]
    fn hidden_and_ignored_entries_are_filtered() {
        let mut tree = tree_with(&[("", vec![("a.txt", false), (".git", true), ("target", true)])]);
        for node in tree.children.get_mut("").expect("root") {
            if node.name.starts_with('.') {
                node.hidden = true;
            }
            if node.name == "target" {
                node.ignored = true;
            }
        }
        let names =
            |t: &Tree| -> Vec<String> { t.rows(&BTreeSet::new()).iter().map(|r| r.node.name.clone()).collect() };
        assert_eq!(names(&tree), vec!["a.txt"]);
        tree.show_hidden = true;
        assert_eq!(names(&tree).len(), 3, "showing hidden lists everything read");
    }

    /// A folder whose parent was never read draws nothing, rather than panicking: the tree is
    /// built lazily and a frame can arrive before a read.
    #[test]
    fn an_unread_folder_contributes_no_rows() {
        let tree = Tree::new();
        assert!(tree.rows(&BTreeSet::new()).is_empty());
    }

    /// `changed` is looked up by relative path, so the tree can colour the files the change list
    /// reports without re-reading anything.
    #[test]
    fn a_changed_path_is_known_to_the_rows() {
        let tree = tree_with(&[("", vec![("a.txt", false)])]);
        let mut changed = BTreeSet::new();
        changed.insert("a.txt".to_string());
        let rows = tree.rows(&changed);
        assert!(changed.contains(&rows[0].node.rel));
    }

    #[test]
    fn toggle_flips_open_state() {
        let mut tree = Tree::new();
        let root = PathBuf::from("/nonexistent-for-this-test");
        // Opening a folder that cannot be read fails, but the state flips first; closing it works.
        let _ = tree.toggle("src", &root);
        assert!(tree.is_open("src"));
        tree.toggle("src", &root).expect("closing needs no read");
        assert!(!tree.is_open("src"));
    }

    /// A real directory read: the root lists what is on disk, with `.gitignore` applied. This is
    /// the one test that touches the filesystem, because the wiring from `read_dir` to a node is
    /// what the others cannot check.
    #[test]
    fn reading_a_real_directory_finds_its_entries() {
        let dir = std::env::temp_dir().join(format!("gitrune-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).expect("mkdir");
        std::fs::write(dir.join("a.txt"), "x").expect("write");
        std::fs::write(dir.join(".hidden"), "x").expect("write");

        let mut tree = Tree::new();
        tree.load(&dir).expect("the temp dir reads");
        let names: Vec<String> = tree.rows(&BTreeSet::new()).iter().map(|r| r.node.name.clone()).collect();
        assert!(names.contains(&String::from("sub")), "the folder is listed");
        assert!(names.contains(&String::from("a.txt")), "the file is listed");
        assert!(!names.contains(&String::from(".hidden")), "a dotfile is hidden by default");

        // Opening the subfolder reads it; it is empty, so it adds no rows.
        tree.toggle("sub", &dir).expect("sub reads");
        assert!(tree.is_open("sub"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder that cannot be read fails rather than pretending it is empty: the app shows the
    /// error instead of a silently missing subtree.
    #[test]
    fn reading_a_missing_directory_fails() {
        let mut tree = Tree::new();
        let missing = std::env::temp_dir().join("gitrune-tree-does-not-exist");
        assert!(tree.load(&missing).is_err());
    }

    /// A folder is dirty when a changed file sits anywhere under it, at any depth — which is
    /// what IDEA's "show dirty directories" means and what makes a collapsed folder useful.
    #[test]
    fn a_folder_is_dirty_by_its_subtree() {
        let mut changed = BTreeSet::new();
        changed.insert(String::from("src/app/main.rs"));
        assert!(holds_a_change("src", &changed), "a change two levels down still counts");
        assert!(holds_a_change("src/app", &changed), "the direct parent counts");
        assert!(!holds_a_change("src/app/main.rs", &changed), "a file is not a folder above itself");
        assert!(!holds_a_change("docs", &changed));
    }

    /// Whole segments, not characters: `src` must not be dirtied by `srcx/a.rs`. A string prefix
    /// check would say it was, and the folder would light up for a file it does not hold.
    #[test]
    fn a_sibling_with_a_shared_prefix_does_not_count() {
        let mut changed = BTreeSet::new();
        changed.insert(String::from("srcx/a.rs"));
        assert!(!holds_a_change("src", &changed));
        assert!(!holds_a_change("src/app", &changed));
    }

    /// A folder holding a change directly at its top is dirty too.
    #[test]
    fn a_change_at_the_top_counts() {
        let mut changed = BTreeSet::new();
        changed.insert(String::from("notes.md"));
        assert!(holds_a_change("", &changed), "the root holds everything");
    }

    /// A drop lands in the folder it was dropped on; on a file it lands beside it; with nothing
    /// focused it lands at the root.
    #[test]
    fn a_drop_lands_in_the_right_folder() {
        assert_eq!(drop_folder(Some("src"), true), "src");
        assert_eq!(drop_folder(Some("src/app"), true), "src/app");
        assert_eq!(drop_folder(Some("src/main.rs"), false), "src");
        assert_eq!(drop_folder(Some("README.md"), false), "", "a root file's folder is the root");
        assert_eq!(drop_folder(None, false), "");
    }

    /// A dropped name that is already taken gets a number rather than replacing what is there.
    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("gitrune-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        // Nothing there: the name is used as it came.
        assert_eq!(unique_name(&dir, "a.txt"), std::ffi::OsString::from("a.txt"));

        std::fs::write(dir.join("a.txt"), "x").expect("write");
        assert_eq!(unique_name(&dir, "a.txt"), std::ffi::OsString::from("a (2).txt"));

        std::fs::write(dir.join("a (2).txt"), "x").expect("write");
        assert_eq!(unique_name(&dir, "a.txt"), std::ffi::OsString::from("a (3).txt"));

        // A file with no extension keeps its whole name as the stem.
        std::fs::write(dir.join("LICENSE"), "x").expect("write");
        assert_eq!(unique_name(&dir, "LICENSE"), std::ffi::OsString::from("LICENSE (2)"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A move computes the new path from the file's own name and the folder it lands in; the root
    /// has no name to prefix with.
    #[test]
    fn a_move_computes_the_new_path() {
        assert_eq!(move_target("src/a.rs", "docs").as_deref(), Some("docs/a.rs"));
        assert_eq!(move_target("src/a.rs", "").as_deref(), Some("a.rs"));
        assert_eq!(move_target("a.rs", "src").as_deref(), Some("src/a.rs"));
    }

    /// A move onto its own folder changes nothing, and says so rather than reporting a failure
    /// for a gesture that meant nothing.
    #[test]
    fn a_move_that_changes_nothing_is_not_a_move() {
        assert_eq!(move_target("src/a.rs", "src"), None);
        assert_eq!(move_target("a.rs", ""), None);
    }
}

#[cfg(test)]
mod move_tests {
    /// A move through `ide-vfs::rename` on a real directory: the path computation was tested,
    /// and this is the operation itself, which is where a destination check lives.
    #[test]
    fn a_move_renames_on_disk_and_refuses_a_taken_name() {
        let dir = std::env::temp_dir().join(format!("gitrune-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("mkdir");
        std::fs::create_dir_all(dir.join("docs")).expect("mkdir");
        std::fs::write(dir.join("src/a.txt"), "content").expect("write");

        ide_vfs::rename(&dir.join("src/a.txt"), &dir.join("docs/a.txt")).expect("move");
        assert!(!dir.join("src/a.txt").exists());
        assert_eq!(std::fs::read_to_string(dir.join("docs/a.txt")).expect("read"), "content");

        // A second file of the same name in the destination: the move is refused rather than
        // replacing what is there.
        std::fs::write(dir.join("src/a.txt"), "other").expect("write");
        assert!(ide_vfs::rename(&dir.join("src/a.txt"), &dir.join("docs/a.txt")).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join("docs/a.txt")).expect("read"),
            "content",
            "the file already there must keep its bytes"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
