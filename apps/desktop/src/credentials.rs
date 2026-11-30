// @author: yangtaiwei
//! Credential prompts for HTTPS remotes.
//!
//! `git` (and `ssh`) ask for a password by running the program named in `GIT_ASKPASS`; the Tauri
//! shell passes its own executable there and `ide_ssh::askpass::run_helper` answers from inside
//! it. The same works here — `main` calls `run_helper` first — but a prompt has to reach the UI
//! thread of a running window, so this module keeps the pending question and the server that
//! routes them.
//!
//! The server answers from a worker thread, so a prompt becomes a value the UI reads: `poll`
//! sees it, opens a dialog, and the dialog's answer goes back through `AskpassServer::answer`.

use std::sync::{Arc, Mutex};

use ide_ssh::askpass::{AskpassPrompt, AskpassServer};
use rune::Waker;

/// A question waiting for an answer.
#[derive(Clone)]
pub struct Pending {
    pub id: u64,
    /// The text git wrote, already trimmed: "Password for 'https://…':".
    pub prompt: String,
    /// Whether the prompt asks for a password rather than a user name, so the field masks it.
    pub secret: bool,
}

/// What the shell holds while a remote needs credentials.
pub struct Prompter {
    server: AskpassServer,
    /// The question the UI has not answered yet. Set by the server's callback, cleared by the
    /// dialog.
    current: Arc<Mutex<Option<Pending>>>,
    waker: Waker,
}

impl Prompter {
    /// Starts the server and routes `git`'s prompts to this process.
    ///
    /// `exe` must be the running program: Rune has no separate helper binary, and `git` runs
    /// whatever path the environment names.
    pub fn start(exe: std::path::PathBuf, waker: Waker) -> Option<Self> {
        let current: Arc<Mutex<Option<Pending>>> = Arc::default();
        let seen = Arc::clone(&current);
        let wake = waker.clone();
        let on_prompt = Arc::new(move |p: AskpassPrompt| {
            let pending =
                Pending { id: p.id, secret: p.kind == ide_ssh::askpass::AskpassKind::Secret, prompt: p.prompt.clone() };
            *seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(pending);
            // The window is idle; it has to be told there is a question to draw.
            wake();
        });
        let server = AskpassServer::start(exe, on_prompt).ok()?;
        // `git` children read this environment when they start, so it is installed once.
        ide_vcs::set_askpass_env(server.env());
        Some(Self { server, current, waker })
    }

    /// The question to show, if one is waiting.
    pub fn take(&self) -> Option<Pending> {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Sends the answer back to `git`; `None` cancels, which fails the command.
    pub fn answer(&self, id: u64, answer: Option<String>, remember: bool) {
        self.server.answer(id, answer, remember);
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = None;
        // `git` is blocked on the answer, and the command that follows wakes the window; this
        // only makes sure the dialog's own close draws.
        (self.waker)();
    }
}
