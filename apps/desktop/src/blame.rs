// @author: yangtaiwei
//! Blame: who last touched each line of a file, and which commit did it.
//!
//! IDEA shows this in an editor's left gutter and, for a whole file, as an annotation view. This
//! shell has no editor, so the file's lines are listed with their commit beside them — the same
//! information in the same order, which is what a person reading blame is after.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rune::Waker;

/// One line of a file and the commit that last changed it.
#[derive(Clone)]
pub struct Line {
    /// The line's own text, without its newline.
    pub text: String,
    pub commit: String,
    pub author: String,
    /// The summary of the commit that introduced the line.
    pub summary: String,
    /// The day the commit was made.
    pub day: String,
}

/// Runs blame on a worker: it walks history per line and is slow on a large file.
pub enum State {
    Running,
    Done(Vec<Line>),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Reads the blame of `path`, relative to the repository root.
pub fn run(root: PathBuf, path: String, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match ide_vcs::Repo::discover(&root) {
            Ok(Some(repo)) => {
                let file = root.join(&path);
                let text = std::fs::read_to_string(&file).ok();
                repo.blame(&file, text.as_deref(), None, encoding_rs::UTF_8)
                    .map(|lines| pair(&lines, text.as_deref().unwrap_or_default()))
                    .map_err(|e| e.to_string())
            }
            Ok(None) => Err(String::from("not a git repository")),
            Err(e) => Err(e.to_string()),
        };
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(lines) => State::Done(lines),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

/// Joins the blame entries with the file's own lines.
///
/// `ide-vcs` returns one entry per line, but a line's text is the file's, not the commit's: the
/// blame says who changed it, and reading the text from the file is what keeps the view showing
/// the file as it is rather than as the commit left it.
pub fn pair(blamed: &[ide_vcs::BlameLine], text: &str) -> Vec<Line> {
    blamed
        .iter()
        .enumerate()
        .map(|(i, b)| Line {
            text: text.lines().nth(i).unwrap_or("").to_string(),
            commit: b.commit.clone(),
            author: b.author.clone(),
            summary: b.summary.clone(),
            day: crate::github::day_of(&day_of_ms(b.time_ms)),
        })
        .collect()
}

/// A millisecond stamp as an ISO date, so it reads like every other date in the shell.
fn day_of_ms(ms: f64) -> String {
    if ms <= 0.0 {
        return String::new();
    }
    let secs = (ms / 1000.0) as i64;
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// The runs of consecutive lines sharing one commit.
///
/// A gutter that repeated the same commit on every line is noise; blame is read in blocks, which
/// is why every editor draws it that way.
#[derive(Clone)]
pub struct Run {
    /// The first line of the run, 1-based, and how many lines it covers.
    pub start: u32,
    pub lines: u32,
    pub commit: String,
    pub author: String,
    pub day: String,
}

pub fn runs(lines: &[Line]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let number = i as u32 + 1;
        match out.last_mut() {
            Some(run) if run.commit == line.commit => run.lines += 1,
            _ => out.push(Run {
                start: number,
                lines: 1,
                commit: line.commit.clone(),
                author: line.author.clone(),
                day: line.day.clone(),
            }),
        }
    }
    out
}

impl crate::app::App {
    /// Opens the blame view for the tree's focused file.
    pub fn open_blame(&mut self) {
        let (Some(open), Some(rel)) = (&self.open, self.tree_selected.clone()) else {
            return;
        };
        self.blame_path = Some(rel.clone());
        self.blame_lines = Vec::new();
        if !self.ops.is_idle() {
            return;
        }
        let slot = crate::ops::Slot::Blame(crate::blame::run(open.root.clone(), rel, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::Blame, slot);
        self.say(String::from("Reading blame…"));
    }

    pub fn close_blame(&mut self) {
        self.blame_path = None;
        self.blame_lines.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, commit: &str) -> Line {
        Line {
            text: text.to_string(),
            commit: commit.to_string(),
            author: String::from("a"),
            summary: String::new(),
            day: String::new(),
        }
    }

    /// Consecutive lines from one commit become one run, and a change of commit starts another:
    /// that is what a gutter draws, and repeating the hash per line is noise.
    #[test]
    fn consecutive_lines_of_one_commit_form_a_run() {
        let lines = vec![line("a", "111"), line("b", "111"), line("c", "222"), line("d", "111")];
        let runs = runs(&lines);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0].start, 1);
        assert_eq!(runs[0].lines, 2);
        assert_eq!(runs[1].start, 3);
        assert_eq!(runs[1].lines, 1);
        // The same commit later is a new run: runs are about position, not identity.
        assert_eq!(runs[2].start, 4);
    }

    /// An empty file has no runs, and one line has exactly one.
    #[test]
    fn the_edges_are_empty_and_one() {
        assert!(runs(&[]).is_empty());
        assert_eq!(runs(&[line("x", "1")]).len(), 1);
    }

    /// The line's text comes from the file, not from the blame: the view must show the file as
    /// it is now, which is the whole point of reading blame against the working copy.
    #[test]
    fn the_text_comes_from_the_file() {
        let blamed = vec![
            ide_vcs::BlameLine {
                commit: String::from("1"),
                author: String::from("a"),
                time_ms: 0.0,
                summary: String::from("s"),
            },
            ide_vcs::BlameLine {
                commit: String::from("1"),
                author: String::from("a"),
                time_ms: 0.0,
                summary: String::from("s"),
            },
        ];
        let lines = pair(&blamed, "first\nsecond\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "first");
        assert_eq!(lines[1].text, "second");
    }

    /// A blame entry with no time shows no day rather than 1970.
    #[test]
    fn a_missing_time_shows_no_day() {
        assert_eq!(day_of_ms(0.0), "");
        assert_eq!(day_of_ms(-5.0), "");
    }
}
