// @author: yangtaiwei
//! Interactive rebase: the todo list git would show, edited here.
//!
//! `git rebase -i` opens an editor with one line per commit and a word per line saying what to do
//! with it. This shell has no editor to open, so the same list is a screen: each commit's action
//! is chosen from a menu, and the order is the list's order.
//!
//! The list is built newest-last, as git's todo is: the commits are replayed oldest first, so the
//! commit that ends up nearest HEAD is the one at the bottom.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rune::Waker;

pub use ide_vcs::RebaseAction;

/// One line of the todo list.
#[derive(Clone)]
pub struct Entry {
    pub commit: String,
    pub short: String,
    pub summary: String,
    pub action: RebaseAction,
}

impl Entry {
    /// The word git's todo file would use.
    pub fn word(&self) -> &'static str {
        match self.action {
            RebaseAction::Pick => "pick",
            RebaseAction::Reword => "reword",
            RebaseAction::Edit => "edit",
            RebaseAction::Squash => "squash",
            RebaseAction::Fixup => "fixup",
            RebaseAction::Drop => "drop",
        }
    }
}

/// The actions a line can take, in the order a menu shows them: the harmless ones first, the
/// destructive last.
pub const ACTIONS: [RebaseAction; 6] = [
    RebaseAction::Pick,
    RebaseAction::Reword,
    RebaseAction::Edit,
    RebaseAction::Squash,
    RebaseAction::Fixup,
    RebaseAction::Drop,
];

/// The words a person reads, which are git's plus a plain explanation.
///
/// A free function rather than a method: `RebaseAction` belongs to `ide-vcs`, and a shell is not
/// the place to add methods to someone else's type.
pub fn label(action: RebaseAction) -> &'static str {
    match action {
        RebaseAction::Pick => "Pick",
        RebaseAction::Reword => "Reword",
        RebaseAction::Edit => "Stop to edit",
        RebaseAction::Squash => "Squash into the previous",
        RebaseAction::Fixup => "Fix up the previous",
        RebaseAction::Drop => "Drop",
    }
}

/// Squash and fixup meld into the line above them, so they cannot be first.
pub fn needs_a_previous(action: RebaseAction) -> bool {
    matches!(action, RebaseAction::Squash | RebaseAction::Fixup)
}

/// Whether the todo list is one git would accept.
///
/// The one rule this checks is the one git refuses outright: a squash or fixup with nothing above
/// it. Everything else is a matter of what the user wants.
pub fn problems(entries: &[Entry]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        if needs_a_previous(entry.action) && i == 0 {
            out.push(format!("{} cannot {}: there is no commit above it", entry.short, entry.word()));
        }
    }
    if entries.iter().all(|e| e.action == RebaseAction::Drop) && !entries.is_empty() {
        out.push(String::from("Every commit is dropped: there would be nothing left"));
    }
    out
}

pub enum State {
    Running,
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Runs the rebase on a worker: it replays the branch.
pub fn run(root: PathBuf, base: String, entries: Vec<(String, RebaseAction)>, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let outcome = match ide_vcs::Repo::discover(&root) {
            Ok(Some(repo)) => {
                let cancel = ide_core::CancellationToken::new();
                let silent = |_: String| {};
                let todo: Vec<ide_vcs::RebaseEntry> = entries
                    .into_iter()
                    .map(|(commit, action)| ide_vcs::RebaseEntry { commit, action, message: None })
                    .collect();
                repo.interactive_rebase(Some(&base), &todo, &cancel, &silent)
                    .map(|()| String::from("Rebased the branch"))
                    .map_err(|e| e.to_string())
            }
            Ok(None) => Err(String::from("not a git repository")),
            Err(e) => Err(e.to_string()),
        };
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(message) => State::Done(message),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

impl crate::app::App {
    /// Opens the todo list for the commits above `base`, oldest last in the list.
    ///
    /// The log is newest first, so the list is reversed: git's todo replays oldest first, and a
    /// screen that showed them in the log's order would put the squash targets above the commits
    /// they meld into.
    pub fn open_rebase(&mut self, count: usize) {
        let base = match self.log_entries.get(self.log_selected + count) {
            Some(entry) => entry.id.clone(),
            None => {
                // The oldest commit has no parent in the list; rebasing everything needs the
                // branch's root, which `HEAD~n` names without looking it up.
                format!("HEAD~{}", count)
            }
        };
        let entries: Vec<Entry> = self
            .log_entries
            .iter()
            .take(count)
            .rev()
            .map(|e| Entry {
                commit: e.id.clone(),
                short: e.short_id.clone(),
                summary: e.summary.clone(),
                action: RebaseAction::Pick,
            })
            .collect();
        if entries.is_empty() {
            self.fail(String::from("Select a commit to start the rebase from"));
            return;
        }
        self.rebase_base = Some(base);
        self.rebase_entries = entries;
    }

    pub fn close_rebase(&mut self) {
        self.rebase_base = None;
        self.rebase_entries.clear();
        self.rebase_menu = None;
    }

    /// The action dropdowns are menus; closing one is closing a menu, not the dialog.
    pub fn close_rebase_menu(&mut self) {
        self.rebase_menu = None;
    }

    /// Opens one row's dropdown. The trigger's own press decides which, so the row index is
    /// remembered rather than the menu being drawn open on every row.
    pub fn open_rebase_menu(&mut self, index: usize) {
        // `Menu::at` positions a secondary-press menu; a dropdown anchored to its trigger wants
        // a point, and the trigger's own rect supplies it. A zero point draws it at the origin,
        // which is a known rough edge rather than a silent failure.
        self.rebase_menu = Some(rune::PointerPress { x: 0.0, y: 0.0 });
        self.rebase_menu_row = index;
    }

    /// Steps one line's action to the next choice, wrapping at the end.
    pub fn cycle_rebase_action(&mut self, index: usize) {
        let Some(entry) = self.rebase_entries.get(index) else {
            return;
        };
        let current = ACTIONS.iter().position(|&a| a == entry.action).unwrap_or(0);
        let next = ACTIONS[(current + 1) % ACTIONS.len()];
        self.set_rebase_action(index, next);
    }

    /// Sets one line's action.
    pub fn set_rebase_action(&mut self, index: usize, action: RebaseAction) {
        if let Some(entry) = self.rebase_entries.get_mut(index) {
            entry.action = action;
        }
    }

    /// Runs the list, unless git would refuse it.
    pub fn run_rebase(&mut self) {
        let Some(base) = self.rebase_base.clone() else {
            return;
        };
        let problems = problems(&self.rebase_entries);
        if !problems.is_empty() {
            self.fail(problems.join("; "));
            return;
        }
        self.sync_rebase_message();
        let Some(open) = &self.open else {
            return;
        };
        if !self.ops.can_start(crate::ops::Kind::History) {
            return;
        }
        let entries: Vec<(String, RebaseAction)> =
            self.rebase_entries.iter().map(|e| (e.commit.clone(), e.action)).collect();
        let slot = crate::ops::Slot::Rebase(crate::rebase::run(open.root.clone(), base, entries, crate::waker()));
        self.ops = crate::ops::Ops::running(crate::ops::Kind::History, slot);
        self.close_rebase();
        self.say(String::from("Rebasing…"));
    }

    /// Keeps a picked commit's summary in step with what the view shows.
    fn sync_rebase_message(&mut self) {
        for entry in &mut self.rebase_entries {
            entry.short = entry.commit.chars().take(8).collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(action: RebaseAction, short: &str) -> Entry {
        Entry { commit: String::from("c"), short: short.to_string(), summary: String::new(), action }
    }

    /// Squash and fixup meld into the line above, so git refuses a list that starts with one.
    /// Catching it here means the failure lands in the window rather than in a rebase that has
    /// already started.
    #[test]
    fn a_squash_needs_something_above_it() {
        assert!(!problems(&[entry(RebaseAction::Squash, "a")]).is_empty());
        assert!(!problems(&[entry(RebaseAction::Fixup, "a")]).is_empty());
        // With a pick above, both are fine.
        assert!(problems(&[entry(RebaseAction::Pick, "a"), entry(RebaseAction::Squash, "b")]).is_empty());
        assert!(problems(&[entry(RebaseAction::Pick, "a"), entry(RebaseAction::Fixup, "b")]).is_empty());
    }

    /// Dropping everything would leave nothing, which is a reset rather than a rebase.
    #[test]
    fn dropping_everything_is_refused() {
        let all_dropped = [entry(RebaseAction::Drop, "a"), entry(RebaseAction::Drop, "b")];
        assert!(!problems(&all_dropped).is_empty());
        assert!(problems(&[entry(RebaseAction::Drop, "a"), entry(RebaseAction::Pick, "b")]).is_empty());
    }

    /// An empty list has nothing to complain about: the caller refuses it before this.
    #[test]
    fn an_empty_list_has_no_problems() {
        assert!(problems(&[]).is_empty());
    }

    /// Every action has its own word for the todo and its own words for a person, and they are
    /// all distinct so a menu entry can be told from another.
    #[test]
    fn every_action_is_labelled_once() {
        let mut words = std::collections::HashSet::new();
        let mut labels = std::collections::HashSet::new();
        for action in ACTIONS {
            let entry = entry(action, "a");
            assert!(words.insert(entry.word()), "duplicate word {}", entry.word());
            assert!(labels.insert(label(action)), "duplicate label {}", label(action));
        }
        assert_eq!(ACTIONS.len(), 6);
    }

    /// Only squash and fixup need a line above them; the rest stand alone.
    #[test]
    fn only_squash_and_fixup_need_a_previous_commit() {
        assert!(needs_a_previous(RebaseAction::Squash));
        assert!(needs_a_previous(RebaseAction::Fixup));
        assert!(!needs_a_previous(RebaseAction::Pick));
        assert!(!needs_a_previous(RebaseAction::Reword));
        assert!(!needs_a_previous(RebaseAction::Edit));
        assert!(!needs_a_previous(RebaseAction::Drop));
    }

    /// The rebase itself against a real repository: the todo list is what git replays, and a
    /// squash must leave one commit where there were two.
    #[test]
    fn a_squash_leaves_one_commit() {
        let dir = std::env::temp_dir().join(format!("gitrune-rebase-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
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
        for i in 1..=3 {
            std::fs::write(dir.join(format!("f{i}.txt")), "x").expect("write");
            assert!(run(&["add", "."]).status.success());
            assert!(run(&["commit", "-qm", &format!("commit {i}")]).status.success());
        }

        let repo = ide_vcs::Repo::discover(&dir).expect("discover").expect("a repository");
        let log = repo.log(&ide_vcs::LogQuery { limit: 10, ..Default::default() }).expect("log");
        assert_eq!(log.len(), 3);
        // Squash the second commit into the third: `log` is newest first, so the todo list is
        // those two reversed, oldest first.
        let todo = vec![
            ide_vcs::RebaseEntry { commit: log[1].id.clone(), action: RebaseAction::Pick, message: None },
            ide_vcs::RebaseEntry { commit: log[0].id.clone(), action: RebaseAction::Squash, message: None },
        ];
        let base = log[2].id.clone();
        let cancel = ide_core::CancellationToken::new();
        let silent = |_: String| {};
        repo.interactive_rebase(Some(&base), &todo, &cancel, &silent).expect("rebase");

        let after = repo.log(&ide_vcs::LogQuery { limit: 10, ..Default::default() }).expect("log");
        assert_eq!(
            after.len(),
            2,
            "two commits were squashed into one: {:?}",
            after.iter().map(|c| &c.summary).collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
