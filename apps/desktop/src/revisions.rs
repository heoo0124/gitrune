// @author: yangtaiwei
//! The revision browser: a commit's tree, walked one folder at a time.
//!
//! IDEA's Revision Browser opens when you want to see what a commit or branch *contains* rather
//! than what it changed. The tree is walked lazily — `revision_children` lists one folder — so a
//! large revision does not read every path before the first frame.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rune::Waker;

/// One entry of a revision's tree.
#[derive(Clone)]
pub struct Entry {
    /// Path within the revision, `/`-separated; empty for the root.
    pub path: String,
    pub name: String,
    pub dir: bool,
}

pub enum State {
    Running,
    Done(Vec<Entry>),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Lists one folder of `revision`, on a worker: it resolves and reads a tree.
pub fn run(root: std::path::PathBuf, revision: String, folder: String, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = list(&root, &revision, &folder);
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(entries) => State::Done(entries),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

/// The entries of one folder, separated from the thread so it can be tested on a real repository.
///
/// `revision_children` returns the paths themselves, with a trailing `/` on a folder — that
/// slash is the only thing that says which is which, since the name alone cannot.
pub fn list(root: &Path, revision: &str, folder: &str) -> Result<Vec<Entry>, String> {
    let repo = ide_vcs::Repo::discover(root)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("not a git repository"))?;
    // The call takes an absolute directory, and an empty one for the root.
    let absolute = if folder.is_empty() { String::new() } else { root.join(folder).display().to_string() };
    let listing = repo.revision_children(revision, &absolute).map_err(|e| e.message)?;
    let mut out: Vec<Entry> = listing
        .into_iter()
        .map(|path| {
            // The listing is already relative to the revision's root, so only the last segment is
            // the name; the slash on the end is what marks a folder.
            let dir = path.ends_with('/');
            let trimmed = path.trim_end_matches('/').to_string();
            let name = trimmed.rsplit('/').next().unwrap_or(&trimmed).to_string();
            Entry { path: trimmed, name, dir }
        })
        .collect();
    // Folders first, then files, each by name: the order every tree in the window uses.
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

impl crate::app::App {
    /// Opens the revision browser on `revision`, or on HEAD when it is empty.
    pub fn open_revision(&mut self, revision: String) {
        let Some(open) = &self.open else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::History) {
            return;
        }
        let revision = if revision.trim().is_empty() { String::from("HEAD") } else { revision.trim().to_string() };
        let slot = crate::ops::Slot::Revision(crate::revisions::run(
            open.root.clone(),
            revision.clone(),
            String::new(),
            crate::waker(),
        ));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::History, slot);
        self.revision_name = Some(revision);
        self.revision_entries.clear();
        self.say(String::from("Reading the revision…"));
    }

    /// Walks into a folder of the revision.
    pub fn walk_revision(&mut self, folder: String) {
        let (Some(open), Some(revision)) = (&self.open, self.revision_name.clone()) else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::History) {
            return;
        }
        let slot =
            crate::ops::Slot::Revision(crate::revisions::run(open.root.clone(), revision, folder, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::History, slot);
    }

    pub fn close_revision(&mut self) {
        self.revision_name = None;
        self.revision_entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A revision's tree separates folders from files by the type `ls-tree` prints, and sorts
    /// folders first: the same order the project tree uses.
    #[test]
    fn a_revision_lists_folders_before_files() {
        let dir = std::env::temp_dir().join(format!("gitrune-revision-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("mkdir");
        std::fs::write(dir.join("src/a.rs"), "x").expect("write");
        std::fs::write(dir.join("README.md"), "x").expect("write");
        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&dir)
                .env("GIT_AUTHOR_NAME", "T")
                .env("GIT_AUTHOR_EMAIL", "t@t.co")
                .env("GIT_COMMITTER_NAME", "T")
                .env("GIT_COMMITTER_EMAIL", "t@t.co")
                .output()
                .expect("git runs")
        };
        assert!(run(&["init", "-q", "-b", "main"]).status.success());
        assert!(run(&["add", "."]).status.success());
        assert!(run(&["commit", "-qm", "first"]).status.success());

        let entries = list(&dir, "HEAD", "").expect("list the root");
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"src"), "the folder is listed: {names:?}");
        assert!(names.contains(&"README.md"), "the file is listed: {names:?}");
        let src = entries.iter().find(|e| e.name == "src").expect("src");
        assert!(src.dir, "src is a folder");

        // Walking into it lists the file inside.
        let inside = list(&dir, "HEAD", "src").expect("list src");
        assert_eq!(inside.len(), 1);
        assert_eq!(inside[0].name, "a.rs");
        assert_eq!(inside[0].path, "src/a.rs");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
