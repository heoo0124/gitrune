// @author: yangtaiwei
//! Everything that touches a repository, in one place.
//!
//! The Git work itself is `ide-vcs`'s: this module only reads its results into the shapes the
//! views draw, and calls its mutations on behalf of the UI.

use std::path::{Path, PathBuf};

use ide_vcs::{ChangeKind, FileStatus, Repo};

/// One row of the change list.
#[derive(Clone)]
pub struct Change {
    pub rel: String,
    /// `M`, `A`, `D`, `R`, `?`, `!` — the change kind, as GitRune's change list shows it.
    pub mark: char,
    /// Absolute path, for the mutations.
    pub path: PathBuf,
    /// Whether this row is part of the next commit.
    pub included: bool,
    /// Whether the index holds a change for this file (HEAD↔index).
    pub staged: bool,
    /// Whether the working tree holds a change for this file (index↔worktree).
    pub unstaged: bool,
}

impl Change {
    /// Untracked files and conflicts start out of the commit, as in IDEA.
    fn included_by_default(status: &FileStatus) -> bool {
        !matches!(mark_kind(status), '?' | '!')
    }
}

fn mark_kind(f: &FileStatus) -> char {
    match f.staged.or(f.unstaged) {
        Some(ChangeKind::Added) => 'A',
        Some(ChangeKind::Deleted) => 'D',
        Some(ChangeKind::Renamed) => 'R',
        Some(ChangeKind::Untracked) => '?',
        Some(ChangeKind::Conflicted) => '!',
        _ => 'M',
    }
}

/// An open repository: its root and a handle for mutations.
pub struct Open {
    pub root: PathBuf,
    pub repo: Repo,
}

impl Open {
    pub fn discover(path: &Path) -> Option<Self> {
        let repo = Repo::discover(path).ok().flatten()?;
        let root = repo.root().to_path_buf();
        Some(Self { root, repo })
    }

    /// The working-tree status, sorted by path.
    pub fn changes(&self) -> Vec<Change> {
        let mut status = self.repo.status().unwrap_or_default();
        status.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
        status
            .into_iter()
            .map(|f| Change {
                path: self.root.join(&f.rel_path),
                mark: mark_kind(&f),
                included: Change::included_by_default(&f),
                staged: f.staged.is_some(),
                unstaged: f.unstaged.is_some(),
                rel: f.rel_path,
            })
            .collect()
    }

    /// One file's unified diff, in git's own patch format: index↔worktree, or HEAD↔index when
    /// `staged`.
    pub fn diff_of(&self, change: &Change, staged: bool) -> String {
        self.repo.diff_text(&change.path, staged, encoding_rs::UTF_8).unwrap_or_default()
    }

    /// Stages and commits `changes`, returning the new commit id.
    ///
    /// IDEA's commit takes the files it was given rather than whatever the index holds, so the
    /// index is staged first: `ide-vcs` runs `git commit -- <paths>` over the same list.
    pub fn commit(&self, changes: &[&Change], message: &str, amend: bool) -> Result<String, String> {
        let paths: Vec<PathBuf> = changes.iter().map(|c| c.path.clone()).collect();
        self.repo.stage(&paths).map_err(|e| e.to_string())?;
        self.repo.commit(message, amend, false).map_err(|e| e.to_string())
    }
}

/// The commit message checks IDEA applies before committing.
///
/// Mirrors `messageProblems` in the Tauri front end: a subject that is too long, a body without
/// the blank line after the subject, and over-long body lines.
#[derive(Clone, Copy)]
pub struct MessageRules {
    pub blank_line_after_subject: bool,
    pub limit_subject: bool,
    pub subject_limit: usize,
    pub limit_body: bool,
    pub body_limit: usize,
}

impl Default for MessageRules {
    fn default() -> Self {
        Self {
            blank_line_after_subject: true,
            limit_subject: true,
            subject_limit: 72,
            limit_body: false,
            body_limit: 72,
        }
    }
}

impl MessageRules {
    pub fn problems(&self, message: &str) -> Vec<String> {
        let lines: Vec<&str> = message.split('\n').collect();
        let mut out = Vec::new();
        if self.limit_subject && lines.first().map_or(0, |l| l.chars().count()) > self.subject_limit {
            out.push(format!("Subject line is longer than {} characters", self.subject_limit));
        }
        if self.blank_line_after_subject && lines.len() > 1 && !lines[1].trim().is_empty() {
            out.push(String::from("Missing blank line between subject and body"));
        }
        if self.limit_body
            && let Some(i) = lines.iter().skip(1).position(|l| l.chars().count() > self.body_limit)
        {
            out.push(format!("Body line {} is longer than {} characters", i + 2, self.body_limit));
        }
        out
    }
}
