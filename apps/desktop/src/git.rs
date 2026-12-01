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
    // A conflict wins over any other kind: git records a conflicted path with no stage 0 entry,
    // and `ide-vcs` reports `unstaged: Conflicted` beside whatever the index holds. Checking the
    // staged side first would let an `Added` hide it, which is how this went wrong once.
    if f.unstaged == Some(ChangeKind::Conflicted) || f.staged == Some(ChangeKind::Conflicted) {
        return '!';
    }
    match f.staged.or(f.unstaged) {
        Some(ChangeKind::Added) => 'A',
        Some(ChangeKind::Deleted) => 'D',
        Some(ChangeKind::Renamed) => 'R',
        Some(ChangeKind::Untracked) => '?',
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> MessageRules {
        // The shell's defaults: a 72-character subject, a blank line after it, no body limit.
        MessageRules::default()
    }

    #[test]
    fn a_plain_subject_has_no_problems() {
        assert!(rules().problems("Add the branch picker").is_empty());
    }

    #[test]
    fn an_empty_message_has_no_problems() {
        // The field's emptiness is the panel's own check, not a rule: IDEA reports it at the
        // field, and `problems` only inspects what is there.
        assert!(rules().problems("").is_empty());
    }

    #[test]
    fn a_subject_at_exactly_the_limit_is_fine() {
        let at_limit = "x".repeat(rules().subject_limit);
        assert!(rules().problems(&at_limit).is_empty());
    }

    #[test]
    fn a_longer_subject_is_reported() {
        let too_long = "x".repeat(rules().subject_limit + 1);
        let problems = rules().problems(&too_long);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("Subject line is longer"));
    }

    /// The limit counts characters, not bytes: a Chinese subject of 72 is not "too long" because
    /// it happens to be 216 bytes.
    #[test]
    fn the_subject_limit_counts_characters() {
        let chinese = "修".repeat(rules().subject_limit);
        assert!(rules().problems(&chinese).is_empty(), "72 characters is at the limit");
        let one_more = "修".repeat(rules().subject_limit + 1);
        assert_eq!(rules().problems(&one_more).len(), 1);
    }

    #[test]
    fn a_body_needs_a_blank_line_after_the_subject() {
        let problems = rules().problems("Subject\nBody straight after");
        assert_eq!(problems, vec![String::from("Missing blank line between subject and body")]);
    }

    #[test]
    fn a_blank_line_is_all_it_needs() {
        assert!(rules().problems("Subject\n\nBody").is_empty());
    }

    /// A line of only spaces counts as the blank line: the rule asks whether the line is empty
    /// after trimming, so an indented spacer is accepted rather than nagged about.
    #[test]
    fn whitespace_counts_as_the_blank_line() {
        assert!(rules().problems("Subject\n   \nBody").is_empty());
    }

    /// A message with only a subject is a complete message; the blank line rule cannot apply.
    #[test]
    fn a_subject_alone_needs_no_blank_line() {
        assert!(rules().problems("Subject only").is_empty());
    }

    #[test]
    fn the_blank_line_rule_can_be_turned_off() {
        let rules = MessageRules { blank_line_after_subject: false, ..MessageRules::default() };
        assert!(rules.problems("Subject\nBody").is_empty());
    }

    #[test]
    fn a_long_body_line_is_reported_with_its_line_number() {
        let rules = MessageRules { limit_body: true, body_limit: 10, ..MessageRules::default() };
        // Line 1 is the subject, line 2 blank, line 3 the body — reported as "Body line 3".
        let problems = rules.problems("Subject\n\nthis body line is too long");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("Body line 3"), "{}", problems[0]);
    }

    #[test]
    fn several_problems_are_all_reported() {
        let rules = MessageRules { limit_body: true, body_limit: 5, ..MessageRules::default() };
        let long_subject = "x".repeat(80);
        let problems = rules.problems(&format!("{long_subject}\nnot blank\nway too long"));
        assert_eq!(problems.len(), 3, "{problems:?}");
    }
}
