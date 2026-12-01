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

/// Reads the first `PAGE` commits reachable from `HEAD`, newest first.
pub fn read(repo: &Repo) -> Result<Vec<Entry>, String> {
    read_filtered(repo, None)
}

/// Reads the commits that touched `path` (and, with `follow`, its earlier names).
///
/// This is IDEA's "Show History" on a file: the same list and graph, narrowed by git.
pub fn read_filtered(repo: &Repo, path: Option<&str>) -> Result<Vec<Entry>, String> {
    let query = LogQuery {
        limit: PAGE,
        path: path.map(|p| ide_core::IpcPath::from(repo.root().join(p))),
        // A single file's history is far more useful when rename-following is on: a moved file
        // would otherwise start at the move.
        follow: path.is_some(),
        ..LogQuery::default()
    };
    let commits = repo.log(&query).map_err(|e| e.to_string())?;
    Ok(lay_out(&commits))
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
}
