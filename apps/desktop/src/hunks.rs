// @author: yangtaiwei
//! Staging part of a file: IDEA's "Stage Hunk".
//!
//! `ide-vcs` does the work in two steps: `line_hunks` reports the changed blocks of the working
//! file against the index, and `stage_hunks` writes a patch for the chosen ones into the index.
//! This module holds the app-side list of hunks — which one the user is looking at and which are
//! picked — and turns that into those two calls.

use std::path::Path;

use ide_vcs::{LineHunk, Repo};

/// One changed block of a file, as the panel lists it.
#[derive(Clone)]
pub struct Hunk {
    /// The line range in the working file: 1-based start, and how many lines.
    pub start: u32,
    pub lines: u32,
    /// The block's first line, trimmed, so the row says what it is without opening it.
    pub preview: String,
    /// Whether this block is picked for staging.
    pub selected: bool,
}

/// Reads `rel`'s hunks against the index, with every block picked.
///
/// Every block starts picked because the panel opens from a "Stage Hunk" press: the user is
/// there to stage something, and deselecting is the rarer act.
pub fn read(repo: &Repo, rel: &str) -> Result<Vec<Hunk>, String> {
    let path = repo.root().join(rel);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let hunks = repo.line_hunks(&path, &text, false, encoding_rs::UTF_8).map_err(|e| e.to_string())?;
    Ok(hunks
        .into_iter()
        .map(|h| Hunk { start: h.start, lines: h.lines, preview: preview(rel, &h, &text), selected: true })
        .collect())
}

/// The first changed line's text, for the hunk's row.
///
/// A deletion has `lines == 0`, so its content is not in the working file at all; the row says
/// how many lines went rather than showing text that is no longer there.
fn preview(_rel: &str, hunk: &LineHunk, current: &str) -> String {
    if hunk.lines == 0 {
        return format!("{} line{} removed", hunk.old_lines, plural(hunk.old_lines as usize));
    }
    let first = hunk.start.max(1) as usize - 1;
    current.lines().nth(first).unwrap_or("").trim().chars().take(70).collect()
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Stages the picked hunks of `rel`.
///
/// `selected` is in the order `read` returned them, which is the order `stage_hunks` wants.
pub fn stage_picked(repo: &Repo, rel: &str, hunks: &[Hunk]) -> Result<usize, String> {
    let picked: Vec<usize> = hunks.iter().enumerate().filter(|(_, h)| h.selected).map(|(i, _)| i).collect();
    if picked.is_empty() {
        return Ok(0);
    }
    let path = repo.root().join(rel);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    repo.stage_hunks(&path, &text, &picked, encoding_rs::UTF_8).map_err(|e| e.to_string())?;
    Ok(picked.len())
}

/// Whether `rel` has anything to stage in parts, for the menu to decide.
pub fn has_hunks(repo: &Repo, rel: &str) -> bool {
    read(repo, rel).is_ok_and(|h| !h.is_empty())
}

/// The path a hunk belongs to, relative to the repository.
pub fn rel_of(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deletion_previews_its_line_count() {
        // A deletion has nothing in the working file, so the row counts what went.
        let hunk = LineHunk {
            kind: ide_vcs::HunkKind::Deleted,
            start: 5,
            lines: 0,
            old_start: 5,
            old_lines: 2,
            old_text: "gone\nalso gone\n".into(),
        };
        assert_eq!(preview("a.rs", &hunk, "one\ntwo\n"), "2 lines removed");
    }

    #[test]
    fn an_edit_previews_its_first_line() {
        let hunk = LineHunk {
            kind: ide_vcs::HunkKind::Modified,
            start: 2,
            lines: 1,
            old_start: 2,
            old_lines: 1,
            old_text: String::new(),
        };
        assert_eq!(preview("a.rs", &hunk, "one\ntwo changed\nthree\n"), "two changed");
    }

    #[test]
    fn a_long_line_is_clipped_for_the_row() {
        let hunk = LineHunk {
            kind: ide_vcs::HunkKind::Added,
            start: 1,
            lines: 1,
            old_start: 1,
            old_lines: 0,
            old_text: String::new(),
        };
        let long = "x".repeat(200);
        assert_eq!(preview("a.rs", &hunk, &long).chars().count(), 70);
    }

    #[test]
    fn rel_of_strips_the_root_and_normalises_separators() {
        let root = Path::new("/repo");
        assert_eq!(rel_of(root, Path::new("/repo/src/a.rs")), "src/a.rs");
        // A path outside the root is left whole rather than mangled.
        assert_eq!(rel_of(root, Path::new("/other/b.rs")), "/other/b.rs");
    }
}
