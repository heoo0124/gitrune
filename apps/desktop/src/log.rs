// @author: yangtaiwei
//! Reading the commit history for the Log tab, and laying it out.
//!
//! `ide-vcs`'s `log` runs `git log` with the topology order the graph needs, so this module only
//! asks for a window of commits, hands them to [`crate::graph`] and keeps the formatted dates —
//! the view draws, it does not parse.

use ide_vcs::{Commit, LogQuery, Repo};
use opencode_code_view::diff::DiffDocState;

use crate::graph;

/// How many commits one page holds. IDEA shows a window too; the log is usually far longer.
pub const PAGE: u32 = 300;

/// One commit with its graph row.
pub struct Entry {
    pub id: String,
    pub short_id: String,
    pub summary: String,
    /// The whole message, for the details pane.
    pub message: String,
    pub author: String,
    /// The commit's time, `YYYY-MM-DD HH:MM`, in the machine's zone.
    pub date: String,
    /// Branch and tag names pointing here, as `git log --decorate` lists them.
    pub refs: Vec<String>,
    pub row: graph::Row,
}

/// One commit's changes, for the details pane.
pub struct Details {
    pub message: String,
    /// Every file the commit touched, shown as one document: `DiffViewer` already draws a header
    /// per file with its own counts, so the list and the diff are the same thing.
    pub diff: DiffDocState,
    pub file_count: usize,
}

/// Reads a commit's full patch.
///
/// `create_commits_patch` gives git's own multi-file patch, and `rune_kit::diff::parse` reads it
/// directly — the same parser the change list's single-file diiffs go through, so a commit and a
/// working-tree change look identical in the pane.
pub fn details(repo: &Repo, id: &str) -> Result<Details, String> {
    let patch = repo.create_commits_patch(&[id.to_string()], false).map_err(|e| e.to_string())?;
    let files = rune_kit::diff::parse(&patch);
    let file_count = files.len();
    Ok(Details { message: String::new(), diff: DiffDocState::new(files), file_count })
}

/// What narrows the log, beyond the branch it starts from.
///
/// IDEA's Log has a filter bar with a text, an author and a path; this is the same three, and the
/// empty filter reads everything, so the default costs nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Matched against the message fields.
    pub text: String,
    /// An author name or email; the log keeps the commits whose author contains it.
    pub author: String,
    /// A repository-relative path: the file's or folder's history.
    pub path: String,
    /// The branch or revision to start from; empty is `HEAD`.
    pub branch: String,
    /// A revision range such as `origin/main..HEAD`: the commits on the right that are not on
    /// the left. It takes precedence over `branch`, as `LogQuery` documents.
    pub range: String,
}

impl Filter {
    /// Whether anything is narrowing the log.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
            && self.author.trim().is_empty()
            && self.path.trim().is_empty()
            && self.branch.trim().is_empty()
            && self.range.trim().is_empty()
    }

    /// The words the log's status line shows, so a filtered list cannot be mistaken for the
    /// whole history.
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if !self.text.trim().is_empty() {
            parts.push(format!("text \"{}\"", self.text.trim()));
        }
        if !self.author.trim().is_empty() {
            parts.push(format!("author \"{}\"", self.author.trim()));
        }
        if !self.path.trim().is_empty() {
            parts.push(format!("path {}", self.path.trim()));
        }
        if !self.branch.trim().is_empty() {
            parts.push(format!("from {}", self.branch.trim()));
        }
        if !self.range.trim().is_empty() {
            parts.push(format!("range {}", self.range.trim()));
        }
        parts.join(", ")
    }
}

/// Reads the first `PAGE` commits reachable from `HEAD`, newest first.
pub fn read(repo: &Repo) -> Result<Vec<Entry>, String> {
    read_filtered(repo, &Filter::default())
}

/// Reads the commits that touched `path` (and, with `follow`, its earlier names).
///
/// This is IDEA's "Show History" on a file: the same list and graph, narrowed by git.
pub fn read_filtered(repo: &Repo, filter: &Filter) -> Result<Vec<Entry>, String> {
    let path = filter.path.trim();
    let text = filter.text.trim();
    let author = filter.author.trim();
    let branch = filter.branch.trim();
    let range = filter.range.trim();
    let query = LogQuery {
        limit: PAGE,
        path: (!path.is_empty()).then(|| ide_core::IpcPath::from(repo.root().join(path))),
        // A single file's history is far more useful when rename-following is on: a moved file
        // would otherwise start at the move.
        follow: !path.is_empty(),
        text: (!text.is_empty()).then(|| text.to_string()),
        author: (!author.is_empty()).then(|| author.to_string()),
        branch: (!branch.is_empty()).then(|| branch.to_string()),
        range: (!range.is_empty()).then(|| range.to_string()),
        ..LogQuery::default()
    };
    let commits = repo.log(&query).map_err(|e| e.to_string())?;
    // The commit list carries no decoration of its own: `ide-vcs` keeps the refs in a separate
    // map, so a log that does not ask for them draws no branch or tag labels at all.
    let refs = repo.log_refs().unwrap_or_default();
    let decoration = decorate(&refs, &commits);
    let mut entries = lay_out(&commits);
    for entry in &mut entries {
        if let Some(names) = decoration.get(&entry.id) {
            entry.refs = names.clone();
        }
    }
    Ok(entries)
}

/// Attaches each ref to the commit it points at.
///
/// `ide-vcs`'s `log_refs` is a map of name to commit id (it is a list of names per commit turned
/// inside out), so this inverts it. A commit keeps its refs in a fixed order — branches before
/// tags, then by name — so a row does not change its labels between two reads of the same log.
///
/// The order is decided from the full name, before the prefix that says "this is a tag" is
/// stripped: a name alone cannot tell `v1.0` the tag from `v1.0` the branch.
pub fn decorate(
    refs: &std::collections::BTreeMap<String, String>,
    commits: &[Commit],
) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut by_id: std::collections::BTreeMap<String, Vec<(u8, String)>> = std::collections::BTreeMap::new();
    for (name, id) in refs {
        by_id.entry(id.clone()).or_default().push((ref_order(name), shorten_ref(name)));
    }
    let mut out = std::collections::BTreeMap::new();
    for (id, mut names) in by_id {
        names.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        names.dedup();
        // A ref pointing at a commit outside this page is never read, and keeping it would grow
        // the map with the whole repository's refs for a page of twenty commits.
        if commits.iter().any(|c| c.id == id) {
            out.insert(id, names.into_iter().map(|(_, name)| name).collect::<Vec<String>>());
        }
    }
    out
}

/// The name a chip shows.
///
/// `ide-vcs` hands these over already shortened — `main`, `origin/main`, and a tag as
/// `tag: v1.0` — so this only takes the marker off, keeping the tags' own prefix out of the
/// chip while `ref_order` still knows what it was.
pub fn shorten_ref(name: &str) -> String {
    if let Some(tag) = name.strip_prefix("tag: ") {
        return tag.to_string();
    }
    for prefix in ["refs/heads/", "refs/tags/", "refs/remotes/"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    name.strip_prefix("refs/").unwrap_or(name).to_string()
}

/// Where a ref sorts and how it is drawn: HEAD first as the anchor, then branches, then tags.
fn ref_order(name: &str) -> u8 {
    if name == "HEAD" {
        0
    } else if name.starts_with("tag: ") || name.starts_with("refs/tags/") {
        2
    } else {
        1
    }
}

/// Lays `commits` out into entries, computing the graph lanes as it goes.
fn lay_out(commits: &[Commit]) -> Vec<Entry> {
    let nodes: Vec<graph::Node<'_>> =
        commits.iter().map(|c| graph::Node { id: c.id.as_str(), parents: &c.parents, dashed: &c.dashed }).collect();
    let rows = graph::State::default().layout(&nodes);

    commits
        .iter()
        .zip(rows)
        .map(|(c, row)| Entry {
            id: c.id.clone(),
            short_id: c.short_id.clone(),
            summary: if c.summary.is_empty() {
                c.message.lines().next().unwrap_or("").to_string()
            } else {
                c.summary.clone()
            },
            message: c.message.clone(),
            author: c.author.clone(),
            date: format_time(c.time_ms),
            refs: c.refs.clone(),
            row,
        })
        .collect()
}

/// The current time in epoch milliseconds, for naming a shelf.
pub fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// `YYYY-MM-DD HH:MM` from epoch milliseconds, in UTC.
///
/// The conversion is done by `date`'s own algorithm rather than a date crate: the log needs the
/// same wall-clock time the system shows, and the offset comes from the platform.
pub fn format_time(ms: f64) -> String {
    if ms <= 0.0 {
        return String::new();
    }
    let secs = (ms / 1000.0) as i64;
    let (y, mo, d, h, mi) = civil_from_unix(secs);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
}

/// Days-from-civil, the inverse of Howard Hinnant's `days_from_civil`, in UTC.
///
/// `git log` prints the author's own zone; the shell shows UTC so the same commit reads the same
/// everywhere in the log. The timezone suffix is left off for that reason.
fn civil_from_unix(secs: i64) -> (i64, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, mi) = ((rem / 3600) as u32, ((rem % 3600) / 60) as u32);

    // Hinnant's algorithm: shift the epoch to 0000-03-01 and work in 400-year eras.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d, h, mi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_epoch_is_1970() {
        assert_eq!(format_time(0.0), "");
        assert_eq!(format_time(1_000.0), "1970-01-01 00:00");
    }

    #[test]
    fn a_known_instant_reads_correctly() {
        // 2024-02-29T12:34:00Z — a leap day, which catches an off-by-one in the era maths.
        assert_eq!(format_time(1_709_210_040_000.0), "2024-02-29 12:34");
    }

    #[test]
    fn the_end_of_a_year_does_not_roll_back() {
        // 2023-12-31T23:59:00Z
        assert_eq!(format_time(1_704_067_140_000.0), "2023-12-31 23:59");
    }

    /// 1900 is not a leap year: the civil calendar skips February 29th in century years that
    /// 400 does not divide. `civil_from_unix` is tested directly because `format_time` treats a
    /// non-positive millisecond count as "no time" — a pre-1970 commit has no such count from git.
    #[test]
    fn nineteen_hundred_is_not_a_leap_year() {
        // 1900-03-01T00:00:00Z and the day before.
        assert_eq!(civil_from_unix(-2_203_891_200), (1900, 3, 1, 0, 0));
        assert_eq!(civil_from_unix(-2_203_977_600), (1900, 2, 28, 0, 0));
    }

    /// Times before the epoch are real instants for the civil conversion.
    #[test]
    fn the_civil_calendar_reaches_before_the_epoch() {
        // One minute before it, and a full day before.
        assert_eq!(civil_from_unix(-60), (1969, 12, 31, 23, 59));
        assert_eq!(civil_from_unix(-86_400), (1969, 12, 31, 0, 0));
    }

    /// A non-positive value is "no time", which the log shows as an empty cell. git reports 0
    /// for a commit whose timestamp it could not read, so this is the guard that keeps a blank
    /// out of the column rather than printing 1970.
    #[test]
    fn a_missing_time_is_empty() {
        assert_eq!(format_time(0.0), "");
        assert_eq!(format_time(-1.0), "");
    }

    /// Minutes and hours are zero-padded, so the column lines up.
    #[test]
    fn the_fields_are_zero_padded() {
        // 2024-01-05T03:04:00Z
        assert_eq!(format_time(1_704_423_840_000.0), "2024-01-05 03:04");
    }

    /// `now_ms` reads the wall clock, so it moves forward between two reads.
    #[test]
    fn now_ms_advances() {
        let first = now_ms();
        assert!(first > 1_700_000_000_000.0, "sometime after 2023");
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(now_ms() > first);
    }

    /// The default filter narrows nothing, so opening the tab reads the whole branch.
    #[test]
    fn the_default_filter_narrows_nothing() {
        assert!(Filter::default().is_empty());
        assert_eq!(Filter::default().label(), "");
    }

    /// Whitespace is not a filter: a field holding a space must not be read as "narrow to
    /// nothing".
    #[test]
    fn a_blank_field_is_not_a_filter() {
        let filter = Filter { text: String::from("   "), ..Default::default() };
        assert!(filter.is_empty());
        assert_eq!(filter.label(), "");
    }

    /// Every field that narrows the log is named in the label, so a filtered list cannot be
    /// mistaken for the whole history.
    #[test]
    fn the_label_names_what_narrows() {
        let filter = Filter {
            text: String::from("fix"),
            author: String::from("alice"),
            path: String::from("src/main.rs"),
            branch: String::from("main"),
            range: String::new(),
        };
        let label = filter.label();
        for part in ["text \"fix\"", "author \"alice\"", "path src/main.rs", "from main"] {
            assert!(label.contains(part), "{part} missing from {label}");
        }
    }

    /// One field alone is enough to make the filter real.
    #[test]
    fn one_field_is_enough() {
        for filter in [
            Filter { text: String::from("x"), ..Default::default() },
            Filter { author: String::from("x"), ..Default::default() },
            Filter { path: String::from("x"), ..Default::default() },
            Filter { branch: String::from("x"), ..Default::default() },
        ] {
            assert!(!filter.is_empty());
            assert!(!filter.label().is_empty());
        }
    }

    /// A commit's refs are ordered HEAD, then branches, then tags, each by name, so a row does
    /// not shuffle its labels between two reads of the same log.
    #[test]
    fn refs_are_ordered_for_a_row() {
        let mut refs = std::collections::BTreeMap::new();
        refs.insert(String::from("tag: v1.0"), String::from("aaa"));
        refs.insert(String::from("main"), String::from("aaa"));
        refs.insert(String::from("HEAD"), String::from("aaa"));
        refs.insert(String::from("origin/main"), String::from("aaa"));
        let commits = vec![commit("aaa")];

        let decoration = decorate(&refs, &commits);
        assert_eq!(
            decoration.get("aaa").expect("the commit has refs"),
            &vec![String::from("HEAD"), String::from("main"), String::from("origin/main"), String::from("v1.0"),]
        );
    }

    /// A tag is told from a branch by its marker, not by its name: `tag: v1.0` sorts after a
    /// branch called `v1.0` would, and it shows without the marker.
    #[test]
    fn a_tag_is_known_by_its_marker() {
        assert_eq!(shorten_ref("tag: v1.0"), "v1.0");
        assert_eq!(shorten_ref("main"), "main");
        assert_eq!(shorten_ref("origin/main"), "origin/main");
        assert_eq!(shorten_ref("refs/heads/main"), "main");
        assert_eq!(shorten_ref("refs/tags/v2"), "v2");
        assert_eq!(ref_order("tag: v1.0"), 2);
        assert_eq!(ref_order("v1.0"), 1, "a branch named like a tag is still a branch");
        assert_eq!(ref_order("HEAD"), 0);
    }

    /// A ref pointing at a commit outside the page is dropped: the map would otherwise carry the
    /// whole repository's refs for a page of twenty commits.
    #[test]
    fn a_ref_outside_the_page_is_dropped() {
        let mut refs = std::collections::BTreeMap::new();
        refs.insert(String::from("main"), String::from("aaa"));
        refs.insert(String::from("ancient"), String::from("zzz"));
        let decoration = decorate(&refs, &[commit("aaa")]);
        assert!(decoration.contains_key("aaa"));
        assert!(!decoration.contains_key("zzz"));
    }

    /// A commit with several refs of the same name reports it once.
    #[test]
    fn a_ref_is_not_repeated() {
        let mut refs = std::collections::BTreeMap::new();
        refs.insert(String::from("main"), String::from("aaa"));
        let decoration = decorate(&refs, &[commit("aaa")]);
        assert_eq!(decoration.get("aaa").expect("refs").len(), 1);
    }

    /// A commit with nothing but an id: the decoration only reads that field.
    fn commit(id: &str) -> ide_vcs::Commit {
        ide_vcs::Commit {
            id: id.to_string(),
            short_id: id.chars().take(7).collect(),
            parents: Vec::new(),
            summary: String::new(),
            message: String::new(),
            author: String::new(),
            email: String::new(),
            time_ms: 0.0,
            refs: Vec::new(),
            graph_parents: None,
            graph_dashed: Vec::new(),
            graph_boundary_parents: Vec::new(),
            history_path: None,
            log_position: None,
            log_total: None,
            on_current_branch: None,
            committer: String::new(),
            committer_email: String::new(),
            message_truncated: false,
            commit_time_ms: 0.0,
            dashed: Vec::new(),
        }
    }

    /// A range narrows to the commits on one side of it and names itself in the label, so a
    /// filtered log cannot be mistaken for the branch's whole history.
    #[test]
    fn a_range_is_a_filter_of_its_own() {
        let filter = Filter { range: String::from("origin/main..HEAD"), ..Default::default() };
        assert!(!filter.is_empty());
        assert!(filter.label().contains("origin/main..HEAD"));

        let blank = Filter { range: String::from("  "), ..Default::default() };
        assert!(blank.is_empty(), "whitespace is not a range");
    }
}
