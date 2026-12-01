// @author: yangtaiwei
//! Project trust: a repository's hooks and filters are code, so opening one runs code unless the
//! user says otherwise.
//!
//! The Tauri shell enforces this in `ide-host` (`require_trust` on thirty-odd commands). This
//! shell calls `ide-vcs` directly, which has no such gate, so the decision is the shell's: a
//! repository nothing is known about opens restricted, and the restricted mode leaves out the
//! operations that would run something from it.
//!
//! The store is `ide-workspace`'s `RecentProjects`-shaped file beside the settings, so a project
//! trusted in one shell is trusted in the other.

use std::path::{Path, PathBuf};

/// What the shell knows about a repository's trust.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    /// Never decided; treated as untrusted until the user says so.
    Unknown,
    Trusted,
    Restricted,
}

impl Trust {
    pub fn is_trusted(self) -> bool {
        self == Trust::Trusted
    }

    /// Whether an operation may run. The restricted mode allows reading the repository — status,
    /// log, diff — and refuses what would execute something from it.
    pub fn allows(self, action: Op) -> bool {
        match action {
            // Reading never runs repository code: `git status`, `log` and `diff` are all git's
            // own code over data.
            Op::Read => true,
            // These run hooks, filters or a program the repository configures.
            Op::Write => self.is_trusted(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Trust::Unknown => "untrusted",
            Trust::Trusted => "trusted",
            Trust::Restricted => "restricted",
        }
    }
}

/// The two classes of operation trust decides between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Status, log, diff: git's own code over the repository's data.
    Read,
    /// Commit, checkout, merge, push: runs hooks, clean/smudge filters and credential helpers,
    /// which the repository configures.
    Write,
}

/// The decisions, stored beside the settings so both shells agree.
pub struct Store {
    file: PathBuf,
}

impl Store {
    /// Opens the store in `config_dir`. A missing file reads as no decisions.
    pub fn load(config_dir: &Path) -> Self {
        Self { file: config_dir.join("trust.json") }
    }

    /// The decision recorded for `root`.
    pub fn get(&self, root: &Path) -> Trust {
        self.read().into_iter().find(|(path, _)| path == root).map_or(Trust::Unknown, |(_, t)| t)
    }

    /// Records a decision and returns the new state.
    pub fn set(&self, root: &Path, trust: Trust) -> Result<Trust, String> {
        let mut entries = self.read();
        entries.retain(|(path, _)| path != root);
        entries.push((root.to_path_buf(), trust));
        self.write(&entries)?;
        Ok(trust)
    }

    fn read(&self) -> Vec<(PathBuf, Trust)> {
        let Ok(text) = std::fs::read_to_string(&self.file) else {
            return Vec::new();
        };
        let Ok(rows) = serde_json::from_str::<Vec<(String, String)>>(&text) else {
            return Vec::new();
        };
        rows.into_iter()
            .filter_map(|(path, kind)| {
                let trust = match kind.as_str() {
                    "trusted" => Trust::Trusted,
                    "restricted" => Trust::Restricted,
                    _ => return None,
                };
                Some((PathBuf::from(path), trust))
            })
            .collect()
    }

    fn write(&self, entries: &[(PathBuf, Trust)]) -> Result<(), String> {
        let rows: Vec<(String, String)> =
            entries.iter().map(|(path, trust)| (path.display().to_string(), trust.label().to_string())).collect();
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let text = serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, text).map_err(|e| format!("{}: {e}", self.file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each test gets its own directory: they run in parallel in one process, and a shared one
    /// made two of them race over the same file.
    fn temp_store(tag: &str) -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("gitrune-trust-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (Store::load(&dir), dir)
    }

    /// A project nothing is known about is untrusted, and the shell asks rather than assuming.
    #[test]
    fn an_unknown_project_is_untrusted() {
        let (store, dir) = temp_store("unknown");
        assert_eq!(store.get(Path::new("/tmp/some/project")), Trust::Unknown);
        assert!(!store.get(Path::new("/tmp/some/project")).is_trusted());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A decision survives a restart, because it is a file.
    #[test]
    fn a_decision_is_remembered() {
        let (store, dir) = temp_store("remembered");
        let root = PathBuf::from("/tmp/known/project");
        store.set(&root, Trust::Trusted).expect("write");
        let reopened = Store::load(&dir);
        assert_eq!(reopened.get(&root), Trust::Trusted);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Setting a decision twice does not duplicate the row.
    #[test]
    fn a_second_decision_replaces_the_first() {
        let (store, dir) = temp_store("replaces");
        let root = PathBuf::from("/tmp/flip");
        store.set(&root, Trust::Trusted).expect("write");
        store.set(&root, Trust::Restricted).expect("write");
        assert_eq!(store.get(&root), Trust::Restricted);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reading is always allowed; writing never is while the project is untrusted or restricted.
    /// This is the whole point of the mode: a repository's hooks cannot run because someone
    /// opened the folder.
    #[test]
    fn restricted_allows_reading_but_not_writing() {
        for trust in [Trust::Unknown, Trust::Restricted] {
            assert!(trust.allows(Op::Read), "{trust:?} must allow reading");
            assert!(!trust.allows(Op::Write), "{trust:?} must not allow writing");
        }
        assert!(Trust::Trusted.allows(Op::Write));
    }

    /// A corrupt file reads as no decisions rather than as a trust in everything.
    #[test]
    fn a_corrupt_file_trusts_nothing() {
        let (store, dir) = temp_store("corrupt");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("trust.json"), "{not json").expect("write");
        assert_eq!(store.get(Path::new("/tmp/anything")), Trust::Unknown);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
