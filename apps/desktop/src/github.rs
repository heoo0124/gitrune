// @author: yangtaiwei
//! GitHub pull requests: what `gh` says, in the shapes the views draw.
//!
//! `ide-github` owns every call — it runs the `gh` CLI, so there is no HTTP client here. This
//! module reads that into the app's state, and keeps the parts that do not need the network
//! (the filter, the sorting, the wording of a state) where they can be tested.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ide_github::{GhAvailability, PrListQuery, PrStateFilter, PullRequestSummary, ReviewEvent};

/// What the shell knows about `gh`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ready {
    /// `gh` is not on the PATH, or not logged in: the tool window says which.
    Unavailable(String),
    /// `gh` works here; `login` is who it is signed in as, when it says.
    Available { repo: String, login: Option<String> },
}

/// Which pull requests the list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Open,
    Mine,
    ReviewRequested,
    Closed,
}

impl Filter {
    pub const ALL: [Filter; 4] = [Filter::Open, Filter::Mine, Filter::ReviewRequested, Filter::Closed];

    pub fn label(self) -> &'static str {
        match self {
            Filter::Open => "Open",
            Filter::Mine => "Created by me",
            Filter::ReviewRequested => "Review requested",
            Filter::Closed => "Closed",
        }
    }

    /// The `gh` query this filter means.
    pub fn query(self) -> PrListQuery {
        let mut q = PrListQuery {
            state: PrStateFilter::Open,
            author_me: false,
            review_requested: false,
            assignee_me: false,
            search: String::new(),
            limit: 100,
        };
        match self {
            Filter::Open => {}
            Filter::Mine => q.author_me = true,
            Filter::ReviewRequested => q.review_requested = true,
            Filter::Closed => q.state = PrStateFilter::All,
        }
        q
    }
}

/// One row of the list, as the view draws it.
#[derive(Clone)]
pub struct Row {
    pub number: u32,
    pub title: String,
    pub author: String,
    /// `Open`, `Draft`, `Merged`, `Closed` — the word GitHub shows.
    pub state: &'static str,
    /// `Approved`, `Changes requested`, `Review required`, or nothing.
    pub review: Option<&'static str>,
    pub additions: u32,
    pub deletions: u32,
    pub head: String,
    pub base: String,
    /// Labels, capped: a pull request can carry more than a row can show.
    pub labels: Vec<String>,
    pub url: String,
}

/// Turns a summary into a row.
pub fn row(pr: &PullRequestSummary) -> Row {
    Row {
        number: pr.number,
        title: pr.title.clone(),
        author: pr.author.clone(),
        state: state_of(pr),
        review: pr.review_decision.as_deref().and_then(review_word),
        additions: pr.additions,
        deletions: pr.deletions,
        head: pr.head_ref.clone(),
        base: pr.base_ref.clone(),
        labels: pr.labels.iter().map(|l| l.name.clone()).take(3).collect(),
        url: pr.url.clone(),
    }
}

/// GitHub's word for a pull request's state: a draft is its own word, not "open".
pub fn state_of(pr: &PullRequestSummary) -> &'static str {
    if pr.is_draft {
        return "Draft";
    }
    match pr.state {
        ide_github::PrState::Open => "Open",
        ide_github::PrState::Closed => "Closed",
        ide_github::PrState::Merged => "Merged",
    }
}

/// GitHub's review state, in words.
///
/// Two vocabularies arrive here: `reviewDecision` on the pull request (`APPROVED`,
/// `CHANGES_REQUESTED`, `REVIEW_REQUIRED`) and a timeline entry's `state` (`COMMENTED`,
/// `DISMISSED`). Both are mapped, so a review that is only words says so in the conversation
/// instead of showing an empty label.
fn review_word(decision: &str) -> Option<&'static str> {
    match decision {
        "APPROVED" => Some("Approved"),
        "CHANGES_REQUESTED" => Some("Changes requested"),
        "REVIEW_REQUIRED" => Some("Review required"),
        "COMMENTED" => Some("Commented"),
        _ => None,
    }
}

/// One entry in a pull request's conversation.
#[derive(Clone)]
pub struct Comment {
    pub author: String,
    pub body: String,
    /// `Approved`, `Changes requested` or `Commented` for a review, `None` for a plain comment.
    pub review: Option<&'static str>,
    /// The day it was written, as GitHub sent it (`2026-12-01T10:00:00Z`) reduced to its date.
    pub day: String,
}

fn timeline_comment(item: &ide_github::PrTimelineItem) -> Comment {
    Comment {
        author: item.author.clone(),
        body: item.body.clone(),
        review: item.review_state.as_deref().and_then(review_word),
        day: day_of(&item.created_at),
    }
}

/// The date part of a GitHub timestamp. GitHub sends ISO-8601, so the date is what precedes the
/// first `T`; anything else is shown as it came rather than reformatted into something wrong.
pub fn day_of(timestamp: &str) -> String {
    match timestamp.split_once('T') {
        Some((day, _)) => day.to_string(),
        None => timestamp.to_string(),
    }
}

/// A pull request's details, as the pane draws them.
pub struct Details {
    pub number: u32,
    pub title: String,
    pub body: String,
    pub author: String,
    /// GitHub's merge box: `CLEAN`, `BLOCKED`, `DIRTY`, and the rest.
    pub merge_state: String,
    /// Whether the branches can be merged at all.
    pub mergeable: String,
    /// Each check's name and whether it passed.
    pub checks: Vec<(String, bool)>,
    /// The changed files with their counts.
    pub files: Vec<(String, u32, u32)>,
    /// The conversation, oldest first: who said what, and whether it was a comment or a review.
    pub timeline: Vec<Comment>,
    /// The commits the diff compares, and the branch it lands on.
    pub head_oid: String,
    pub base_oid: String,
    pub base_ref: String,
}

/// Reads one pull request's details.
pub fn details(root: &Path, number: u32) -> Result<Details, String> {
    let d = ide_github::view(root, number).map_err(|e| e.message)?;
    Ok(Details {
        number: d.summary.number,
        title: d.summary.title.clone(),
        body: d.body.clone(),
        author: d.summary.author.clone(),
        merge_state: d.merge_state_status.clone(),
        mergeable: d.mergeable.clone(),
        checks: d.checks.iter().map(|c| (c.name.clone(), check_passed(c.status))).collect(),
        files: d.files.iter().map(|f| (f.path.clone(), f.additions, f.deletions)).collect(),
        timeline: d.timeline.iter().map(timeline_comment).collect(),
        head_oid: d.head_oid.clone(),
        base_oid: d.base_oid.clone(),
        base_ref: d.summary.base_ref.clone(),
    })
}

/// Whether a check is green. A check still running is not: a merge waits for it.
fn check_passed(status: ide_github::CheckStatus) -> bool {
    matches!(status, ide_github::CheckStatus::Success)
}

/// One line comment on a pull request's diff.
#[derive(Clone)]
pub struct LineComment {
    pub path: String,
    /// The line in the diff, 1-based; `None` when GitHub considers it outdated.
    pub line: Option<u32>,
    /// `LEFT` for the base side, `RIGHT` for the head side.
    pub side: String,
    pub body: String,
    pub author: String,
}

/// Reads a pull request's line comments.
pub fn line_comments(root: &Path, number: u32) -> Result<Vec<LineComment>, String> {
    let rows = ide_github::review_comments(root, number).map_err(|e| e.message)?;
    Ok(rows
        .into_iter()
        .map(|c| LineComment { path: c.path, line: c.line, side: c.side, body: c.body, author: c.author })
        .collect())
}

/// The GitHub API body that adds one line comment to a pull request's diff.
///
/// `gh pr review --comment` writes a conversation comment; a comment anchored to a diff line is
/// a REST call, which `gh api` carries. The path and line are positional in GitHub's shape.
pub fn line_comment_body(path: &str, line: u32, side: &str, body: &str, commit: &str) -> serde_json::Value {
    serde_json::json!({
        "body": body,
        "commit_id": commit,
        "path": path,
        "line": line,
        "side": side,
    })
}

/// Adds one line comment through `gh api`.
pub fn add_line_comment(
    root: &Path,
    number: u32,
    path: &str,
    line: u32,
    side: &str,
    commit: &str,
    body: &str,
) -> Result<(), String> {
    if body.trim().is_empty() {
        return Err(String::from("The comment is empty"));
    }
    let req = ide_github::GhApiRequest {
        method: String::from("POST"),
        endpoint: format!("repos/{{owner}}/{{repo}}/pulls/{number}/comments"),
        body: Some(
            serde_json::to_string(&line_comment_body(path, line, side, body, commit)).map_err(|e| e.to_string())?,
        ),
        paginate: false,
    };
    ide_github::api(root, &req).map(drop).map_err(|e| e.message)
}

/// The check status of the pull request whose head is `branch`, if there is one.
///
/// `gh pr list --search head:<branch>` is how a branch's pull request is found; an empty list
/// means the branch has none, which is not an error and must not read as one.
pub fn branch_checks(root: &Path, branch: &str) -> Option<(u32, usize, usize)> {
    if branch.trim().is_empty() {
        return None;
    }
    let query = PrListQuery {
        state: PrStateFilter::All,
        author_me: false,
        review_requested: false,
        assignee_me: false,
        search: format!("head:{}", branch.trim()),
        limit: 1,
    };
    let prs = ide_github::list(root, &query).ok()?;
    let pr = prs.first()?;
    let details = ide_github::view(root, pr.number).ok()?;
    let total = details.checks.len();
    let passing = details.checks.iter().filter(|c| matches!(c.status, ide_github::CheckStatus::Success)).count();
    Some((pr.number, passing, total))
}

/// Checks a pull request out onto a local branch, on a worker: `gh pr checkout` fetches and
/// switches the working tree.
pub fn checkout(root: PathBuf, number: u32, waker: rune::Waker) -> CheckoutShared {
    let shared: CheckoutShared = Arc::new(Mutex::new(CheckoutState::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let cancel = ide_core::CancellationToken::new();
        let silent = |_: String| {};
        let outcome = ide_github::checkout(&root, number, &cancel, &silent)
            .map(|()| format!("Checked out #{number}"))
            .map_err(|e| e.message);
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(message) => CheckoutState::Done(message),
            Err(e) => CheckoutState::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

/// The check status read for the log's branch, on a worker: it calls gh twice.
pub enum BranchChecksState {
    Running,
    Done(Option<(u32, usize, usize)>),
    Failed(String),
}

pub type BranchChecksShared = Arc<Mutex<BranchChecksState>>;

pub fn start_branch_checks(root: PathBuf, branch: String, waker: rune::Waker) -> BranchChecksShared {
    let shared: BranchChecksShared = Arc::new(Mutex::new(BranchChecksState::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = branch_checks(&root, &branch);
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = BranchChecksState::Done(outcome);
        drop(guard);
        waker();
    });
    shared
}

pub enum CheckoutState {
    Running,
    Done(String),
    Failed(String),
}

pub type CheckoutShared = Arc<Mutex<CheckoutState>>;

/// A pull request's diff: every changed file's patch, ready for `DiffViewer`.
///
/// `prepare_diff` fetches the pull request's refs when they are not local and finds the merge
/// base, so this matches GitHub's "Files changed". The patches are built here from the two
/// revisions' contents rather than shelled out for, so the same `ide-vcs` calls serve it.
pub fn diff(
    root: &Path,
    number: u32,
    head_oid: &str,
    base_oid: &str,
    base_ref: &str,
    repo_name: &str,
) -> Result<String, String> {
    let cancel = ide_core::CancellationToken::new();
    let lines = std::sync::Mutex::new(Vec::<String>::new());
    let revisions = ide_github::prepare_diff(root, number, head_oid, base_oid, base_ref, repo_name, &cancel, &|line| {
        lines.lock().unwrap_or_else(|p| p.into_inner()).push(line);
    })
    .map_err(|e| e.message)?;

    let repo = ide_vcs::Repo::discover(root)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("not a git repository"))?;
    let mut patch = String::new();
    for file in &revisions.files {
        let path = root.join(&file.path);
        let before = repo.file_at(&path, Some(&revisions.base), encoding_rs::UTF_8).ok().flatten();
        let after = repo.file_at(&path, Some(&revisions.head), encoding_rs::UTF_8).ok().flatten();
        let (old, new) = (before.unwrap_or_default(), after.unwrap_or_default());
        // A binary or absent pair has no line diff; the file list already says it changed.
        if old.is_empty() && new.is_empty() {
            continue;
        }
        patch.push_str(&ide_vcs::build_partial_patch(&file.path, &old, &new, &all_hunks(&old, &new)));
    }
    Ok(patch)
}

/// Every hunk index of `old` → `new`, which is what a whole-file patch selects.
fn all_hunks(old: &str, new: &str) -> Vec<usize> {
    (0..ide_vcs::diff_hunks(old, new).len()).collect()
}

/// Checks whether `gh` can serve `root`, for the window's empty state.
pub fn ready(root: &Path) -> Ready {
    match ide_github::availability(root) {
        GhAvailability::Ready { repo, login } => Ready::Available { repo: repo.name_with_owner, login },
        GhAvailability::NotInstalled => Ready::Unavailable(String::from(
            "GitHub needs the gh CLI. Install it from cli.github.com, then run `gh auth login`.",
        )),
        GhAvailability::NotLoggedIn { message } => {
            Ready::Unavailable(format!("Sign in to GitHub with `gh auth login`. gh said: {message}"))
        }
        GhAvailability::NotGitHub { message } => {
            Ready::Unavailable(format!("This repository has no GitHub remote. gh said: {message}"))
        }
        GhAvailability::Error { message } => Ready::Unavailable(format!("gh failed: {message}")),
    }
}

/// Reads the pull requests a filter selects.
pub fn list(root: &Path, filter: Filter) -> Result<Vec<Row>, String> {
    let prs = ide_github::list(root, &filter.query()).map_err(|e| e.message)?;
    Ok(prs.iter().map(row).collect())
}

/// The three reviews GitHub accepts, in the app's own vocabulary so the view need not know
/// `ide-github`'s enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewKind {
    Approve,
    RequestChanges,
    Comment,
}

impl ReviewKind {
    pub fn label(self) -> &'static str {
        match self {
            ReviewKind::Approve => "Approve",
            ReviewKind::RequestChanges => "Request changes",
            ReviewKind::Comment => "Comment",
        }
    }

    /// Whether GitHub accepts this review with no words. Only an approval does.
    pub fn allows_empty(self) -> bool {
        self == ReviewKind::Approve
    }

    fn event(self) -> ReviewEvent {
        match self {
            ReviewKind::Approve => ReviewEvent::Approve,
            ReviewKind::RequestChanges => ReviewEvent::RequestChanges,
            ReviewKind::Comment => ReviewEvent::Comment,
        }
    }
}

/// The words the review buttons use, and the event each means.
pub const REVIEW_ACTIONS: [(ReviewEvent, &str); 3] = [
    (ReviewEvent::Approve, "Approve"),
    (ReviewEvent::RequestChanges, "Request changes"),
    (ReviewEvent::Comment, "Comment"),
];

/// Submits a review on a pull request.
pub fn review(root: &Path, number: u32, kind: ReviewKind, body: &str) -> Result<(), String> {
    ide_github::submit_review(root, number, kind.event(), body).map_err(|e| e.message)
}

/// Adds a conversation comment to a pull request.
pub fn comment(root: &Path, number: u32, body: &str) -> Result<(), String> {
    ide_github::add_comment(root, number, body).map_err(|e| e.message)
}

/// The repository root a worker needs, cloned for the thread.
pub fn root_of(root: &Path) -> PathBuf {
    root.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ide_github::{PrLabel, PrState};

    fn summary(draft: bool, state: PrState, review: Option<&str>) -> PullRequestSummary {
        PullRequestSummary {
            number: 7,
            title: String::from("Add the branch picker"),
            author: String::from("alice"),
            state,
            is_draft: draft,
            head_ref: String::from("feature/picker"),
            base_ref: String::from("main"),
            created_at: String::new(),
            updated_at: String::new(),
            labels: vec![PrLabel { name: String::from("ready"), color: String::new() }],
            review_decision: review.map(str::to_string),
            url: String::from("https://github.com/o/r/pull/7"),
            additions: 40,
            deletions: 3,
        }
    }

    /// A draft is its own state word: GitHub does not call it open, and a row that did would
    /// say a draft is ready for review.
    #[test]
    fn a_draft_is_not_open() {
        assert_eq!(state_of(&summary(true, PrState::Open, None)), "Draft");
        assert_eq!(state_of(&summary(false, PrState::Open, None)), "Open");
        assert_eq!(state_of(&summary(false, PrState::Merged, None)), "Merged");
        assert_eq!(state_of(&summary(false, PrState::Closed, None)), "Closed");
    }

    /// Only the three decisions GitHub sends become words; anything else (a null, a new value)
    /// shows nothing rather than a guessed label.
    #[test]
    fn review_decisions_become_words() {
        assert_eq!(review_word("APPROVED"), Some("Approved"));
        assert_eq!(review_word("CHANGES_REQUESTED"), Some("Changes requested"));
        assert_eq!(review_word("REVIEW_REQUIRED"), Some("Review required"));
        assert_eq!(review_word("SOMETHING_NEW"), None);
    }

    /// A row caps its labels: three fit beside a title, and a pull request can carry ten.
    #[test]
    fn labels_are_capped() {
        let mut pr = summary(false, PrState::Open, None);
        pr.labels = (0..10).map(|i| PrLabel { name: format!("l{i}"), color: String::new() }).collect();
        assert_eq!(row(&pr).labels.len(), 3);
    }

    /// Each filter maps to the query `gh` expects: only "closed" widens the state, and the two
    /// "me" filters are the qualifiers GitHub itself uses.
    #[test]
    fn filters_map_to_queries() {
        assert_eq!(Filter::Open.query().state, PrStateFilter::Open);
        assert!(!Filter::Open.query().author_me);

        assert!(Filter::Mine.query().author_me);
        assert_eq!(Filter::Mine.query().state, PrStateFilter::Open, "mine still means open");

        assert!(Filter::ReviewRequested.query().review_requested);

        assert_eq!(Filter::Closed.query().state, PrStateFilter::All);
        assert!(!Filter::Closed.query().author_me);
    }

    /// Every filter has a label, and they are distinct: the tabs are the only way to tell them
    /// apart.
    #[test]
    fn every_filter_is_labelled_once() {
        let mut seen = std::collections::HashSet::new();
        for f in Filter::ALL {
            assert!(seen.insert(f.label()), "duplicate label {}", f.label());
            assert!(!f.label().trim().is_empty());
        }
    }

    /// The review buttons cover the three events GitHub accepts.
    #[test]
    fn the_review_actions_are_the_three_events() {
        assert_eq!(REVIEW_ACTIONS.len(), 3);
        let labels: Vec<&str> = REVIEW_ACTIONS.iter().map(|(_, l)| *l).collect();
        assert_eq!(labels, vec!["Approve", "Request changes", "Comment"]);
    }

    /// A review state becomes the word a reader looks for; an unknown one shows nothing rather
    /// than a guessed label. `COMMENTED` is what GitHub sends for a review that is only words.
    #[test]
    fn a_review_state_becomes_a_word() {
        assert_eq!(review_word("APPROVED"), Some("Approved"));
        assert_eq!(review_word("CHANGES_REQUESTED"), Some("Changes requested"));
        assert_eq!(review_word("COMMENTED"), Some("Commented"));
        assert_eq!(review_word("DISMISSED"), None);
    }

    /// The date is taken from the timestamp and nothing else; a string that is not ISO-8601 is
    /// left as it is rather than cut into something misleading.
    #[test]
    fn a_timestamp_keeps_its_date() {
        assert_eq!(day_of("2026-12-01T10:00:00Z"), "2026-12-01");
        assert_eq!(day_of("2026-12-01"), "2026-12-01");
        assert_eq!(day_of("not a date"), "not a date");
    }
}
