// @author: yangtaiwei
//! The commit message history, kept per repository in `.gitrune/commit-messages.json`.
//!
//! The Tauri shell keeps the same list per repository; the file lives beside `changelists.json`
//! so both shells and the user see one directory of per-project state.

use std::path::{Path, PathBuf};

/// How many messages the history keeps, as the Tauri shell's `MAX_HISTORY` does.
const MAX: usize = 20;

fn history_path(root: &Path) -> PathBuf {
    ide_core::project_dir::path(root, "commit-messages.json")
}

/// The messages most recently committed from this repository, newest first.
pub fn load(root: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(history_path(root)) else {
        return Vec::new();
    };
    let Ok(values) = serde_json::from_str::<Vec<String>>(text.as_str()) else {
        return Vec::new();
    };
    values.into_iter().filter(|m| !m.trim().is_empty()).take(MAX).collect()
}

/// Puts `message` at the front, dropping an earlier copy of the same text.
///
/// A write failure is not the commit's problem: the history is a convenience, so the error is
/// swallowed rather than shown.
pub fn remember(root: &Path, message: &str) {
    let message = message.trim();
    if message.is_empty() {
        return;
    }
    let mut list = load(root);
    list.retain(|m| m != message);
    list.insert(0, message.to_string());
    list.truncate(MAX);
    let path = history_path(root);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
        // `.gitrune/` is per-user state, not part of the repository: keep it out of `git status`
        // the way the Tauri shell keeps its change lists out (ide-host's `PRIVATE_ENTRIES`).
        let _ = ide_vcs::changelists::ensure_ignored(dir, &["commit-messages.json"]);
    }
    if let Ok(text) = serde_json::to_string_pretty(&list) {
        let _ = std::fs::write(path, text);
    }
}
