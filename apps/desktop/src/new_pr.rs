// @author: yangtaiwei
//! Creating a pull request: the dialog's state, and the worker that runs `gh pr create`.
//!
//! `gh pr create` streams and can push the branch first, so it runs off the UI thread like the
//! other operations that touch the network. What it needs from the shell is small — a title, a
//! body, a base branch and two switches — and what it gives back is the pull request's URL.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rune::Waker;

/// The dialog's fields.
pub struct Draft {
    pub title: String,
    pub body: String,
    /// The branch the pull request lands on.
    pub base: String,
    /// Open it as a draft.
    pub draft: bool,
    /// Push the current branch (recording its upstream) before creating.
    pub push: bool,
    /// Why the last attempt failed, shown under the fields.
    pub error: Option<String>,
}

impl Draft {
    /// A draft for `base`, with the push switch on: the branch usually needs it.
    pub fn new(base: String) -> Self {
        Self { title: String::new(), body: String::new(), base, draft: false, push: true, error: None }
    }

    /// What `gh` is missing, if anything. Checked before the worker starts so the message lands
    /// beside the field the user is looking at.
    pub fn problems(&self) -> Option<String> {
        if self.title.trim().is_empty() {
            return Some(String::from("Give the pull request a title"));
        }
        if self.base.trim().is_empty() || self.base.trim().starts_with('-') {
            return Some(String::from("Choose a base branch"));
        }
        None
    }
}

pub enum State {
    Running,
    /// The pull request's URL.
    Done(String),
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

/// Creates the pull request on a worker.
pub fn start(root: PathBuf, draft: DraftRequest, waker: Waker) -> Shared {
    let shared: Shared = Arc::new(Mutex::new(State::Running));
    let state = Arc::clone(&shared);
    std::thread::spawn(move || {
        let cancel = ide_core::CancellationToken::new();
        let lines = Mutex::new(Vec::<String>::new());
        let request = ide_github::CreatePullRequest {
            title: draft.title,
            body: draft.body,
            base: draft.base,
            draft: draft.draft,
            push: draft.push,
        };
        let outcome = ide_github::create(&root, &request, &cancel, &|line| {
            lines.lock().unwrap_or_else(|p| p.into_inner()).push(line);
        })
        .map_err(|e| e.message);
        let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
        *guard = match outcome {
            Ok(url) => State::Done(url),
            Err(e) => State::Failed(e),
        };
        drop(guard);
        waker();
    });
    shared
}

/// What the worker needs, owned so it can cross the thread.
pub struct DraftRequest {
    pub title: String,
    pub body: String,
    pub base: String,
    pub draft: bool,
    pub push: bool,
}

impl From<&Draft> for DraftRequest {
    fn from(d: &Draft) -> Self {
        Self {
            title: d.title.trim().to_string(),
            body: d.body.clone(),
            base: d.base.trim().to_string(),
            draft: d.draft,
            push: d.push,
        }
    }
}

/// The base branches a repository offers, most likely first: the remote's default, then the
/// local branches the shell already knows.
pub fn base_branches(default: Option<String>, locals: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(default) = default {
        out.push(default);
    }
    for name in locals {
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A title is required and a base is required; the body is not, which is GitHub's rule too.
    #[test]
    fn what_a_draft_is_missing() {
        let mut draft = Draft::new(String::from("main"));
        assert!(draft.problems().is_some(), "a title is needed");

        draft.title = String::from("Add the picker");
        assert!(draft.problems().is_none(), "a title and a base are enough");

        draft.base = String::from("  ");
        assert!(draft.problems().is_some(), "a blank base is not a base");

        draft.base = String::from("-x");
        assert!(draft.problems().is_some(), "a base that starts with a dash is an argument");
    }

    /// The push switch starts on: a branch that is only local cannot be a pull request.
    #[test]
    fn the_push_switch_starts_on() {
        assert!(Draft::new(String::from("main")).push);
        assert!(!Draft::new(String::from("main")).draft);
    }

    /// The default branch comes first and appears once, even when it is also a local one.
    #[test]
    fn the_base_list_leads_with_the_default() {
        let locals = vec![String::from("feature"), String::from("main")];
        let bases = base_branches(Some(String::from("main")), &locals);
        assert_eq!(bases, vec!["main", "feature"]);
    }

    /// With no default the locals stand alone, in their own order.
    #[test]
    fn with_no_default_the_locals_stand_alone() {
        let locals = vec![String::from("a"), String::from("b")];
        assert_eq!(base_branches(None, &locals), vec!["a", "b"]);
    }

    /// The request trims what it carries: a title of spaces never reaches `gh`.
    #[test]
    fn the_request_is_trimmed() {
        let mut draft = Draft::new(String::from(" main "));
        draft.title = String::from("  Add the picker  ");
        let request = DraftRequest::from(&draft);
        assert_eq!(request.title, "Add the picker");
        assert_eq!(request.base, "main");
    }
}
