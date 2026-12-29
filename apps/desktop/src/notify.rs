//! W8: the notification system (gap G19) — model, store and the message-template table.
//!
//! Spec = the React reference, file by file:
//! * `src/workbench/notificationStore.ts` — the item model (:11-28), groups (:30-41), prefs
//!   (:45-58), `canSuppress` (:60-63), `suppressGroup` (:65-77), `groupOf` (:79-84),
//!   timeouts (:111-124), `notify` (:128-157), `dismissBalloon`/`expire`/`remove`/`clear`/
//!   `clearProjectNotifications`/`markAllNotificationsRead` (:159-193), MAX_HISTORY (:125).
//! * `src/workbench/Notifications.tsx` — MAX_BALLOONS=3 (:18), the HH:MM meta (:20-23),
//!   `notificationActions` + "Don't Show Again" (:43-50), the balloon fade rules (:65-101),
//!   the stack (:104-120), the history list (:128-164), Clear All (:166-178), the unread
//!   badge (:180-182).
//! * `src/ui/Feedback.tsx` + `Feedback.module.css` — the balloon geometry (340px wide,
//!   14/34/14/14 padding, 16px level icon, absolute close button) and level tint.
//! * Templates: `src/features/vcs/*` (ops.ts, changeOps.tsx, branchOps.ts, operations.tsx,
//!   index.ts, CommitView.tsx, confirmations.tsx, historyActions.tsx, clone.tsx,
//!   gitMenuDialogs.tsx), `src/editor/core/view/StatusItems.tsx`,
//!   `src/editor/core/fileAttributes.ts`, `crates/ide-workspace/src/documents.rs`,
//!   `src-tauri/src/windows.rs` — every function below cites its source line.
//!
//! The ICU-lite message syntax the reference uses (`tx\`${n} files committed\``) is rebuilt
//! here as plain Rust formatters (lead ruling 2026-12-26: no icu dependency; plural +
//! interpolation only). The English source text IS the key (`text/en.json` is an identity
//! catalog — v5-lessons / gap note), so these functions return exactly what the reference
//! renders.

use std::collections::BTreeMap;

use crate::engine::Engine;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// The model (notificationStore.ts:11-28)

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }

    /// `role = level === "error" ? "alert" : "status"` (Feedback.tsx:153).
    pub fn a11y_role(self) -> &'static str {
        match self {
            Level::Error => "alert",
            _ => "status",
        }
    }
}

/// One action link of a balloon (NotificationService `actions`, contributions.ts:619-639).
/// The reference carries a closure; the shell carries what it needs to route the same work
/// through its action registry, plus the two IDE-level actions the store itself owns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionRun {
    /// Removes the balloon; a logged item stays in history unread (dismissBalloon).
    Dismiss,
    /// `suppressGroup(group)` (notificationStore.ts:65-77): the group's popups go off,
    /// its notifications stay logged.
    DontShowAgain { group: String },
    /// An action-registry id (the reference's `executeAction(...)` at the call site).
    Action(String),
    /// `cancelRemote()` (ops.ts:138-143): the running git job's Cancel link.
    CancelGit,
    /// `Restore` of the deleted-branch balloon (branchOps.ts:350-357): re-creates the branch
    /// with the tip + upstream the delete returned.
    RestoreBranch(ide_vcs::DeletedBranch),
    /// `Restore` of the deleted-tag balloon (branchOps.ts:401-407).
    RestoreTag(ide_vcs::DeletedTag),
    /// `Delete Tracked Branch` (branchOps.ts:361-371): deletes the branch's upstream on its
    /// remote (`git push <remote> --delete <name>`).
    DeleteTrackedBranch(String),
    /// `Delete on Remote(s)` of the deleted-tag balloon (branchOps.ts:409-419).
    DeleteTagOnRemotes { tag: String, remotes: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub label: String,
    pub run: ActionRun,
}

impl Action {
    /// An action that routes to an action-registry id (the reference's
    /// `executeAction(id)` closure at the call site).
    pub fn runs(label: impl Into<String>, id: impl Into<String>) -> Self {
        Self { label: label.into(), run: ActionRun::Action(id.into()) }
    }
    pub fn dismiss(label: &str) -> Self {
        Self { label: label.to_string(), run: ActionRun::Dismiss }
    }
}

/// `IdeNotification` (notificationStore.ts:11-28). `body` is text in the shell (the reference
/// allows a ReactNode; every Git-side body is a string — NOTE on the updater's progress node).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub key: Option<String>,
    pub level: Level,
    pub title: String,
    pub body: Option<String>,
    pub actions: Vec<Action>,
    /// `Date.now()` — epoch ms (drives the list's HH:MM meta).
    pub time: i64,
    pub read: bool,
    pub verbatim: bool,
    pub balloon: bool,
    pub sticky: bool,
    pub group: String,
    /// Listed in the Notifications tool window (the group's "Show in tool window").
    pub logged: bool,
}

/// `NOTIFICATION_GROUPS` (notificationStore.ts:31-41), ids + visible titles verbatim.
pub const GROUPS: &[(&str, &str)] = &[
    ("system", "System Messages"),
    ("lsp", "Language Servers"),
    ("vcs", "Version Control"),
    ("run", "Run and Debug"),
    ("tools", "External Tools"),
    ("search", "Find in Files"),
    ("plugins", "Plugins"),
    ("updates", "IDE Updates"),
    ("distractionFree", "Distraction Free Mode"),
];

pub fn group_title(id: &str) -> &str {
    GROUPS.iter().find(|(g, _)| *g == id).map(|(_, t)| *t).unwrap_or(id)
}

/// "Don't Show Again" — the literal const (Notifications.tsx:43; zh 不再显示, zh.json:1678).
pub const DONT_SHOW_AGAIN: &str = "Don't Show Again";

// ---------------------------------------------------------------------------
// Timing (notificationStore.ts:111-124)

/// `BALLOON_TIMEOUT` (notificationStore.ts:112): info/warning fade after 10 s; errors are
/// sticky balloons (null).
pub const BALLOON_TIMEOUT_INFO: f64 = 10_000.0;
pub const BALLOON_TIMEOUT_WARNING: f64 = 10_000.0;
/// `STICKY_BALLOON_TIMEOUT = 5 * 60 * 1000` (:118).
pub const STICKY_BALLOON_TIMEOUT: f64 = 5.0 * 60.0 * 1000.0;
/// `MAX_HISTORY` (:125).
pub const MAX_HISTORY: usize = 200;
/// `MAX_BALLOONS` (Notifications.tsx:18).
pub const MAX_BALLOONS: usize = 3;

/// `balloonTimeout(n)` (:121-124): sticky → (logged ? 5 min : never); else the level's
/// timeout, info's as fallback.
pub fn balloon_timeout(level: Level, sticky: bool, logged: bool) -> Option<f64> {
    if sticky {
        return if logged { Some(STICKY_BALLOON_TIMEOUT) } else { None };
    }
    Some(match level {
        Level::Warning => BALLOON_TIMEOUT_WARNING,
        Level::Error => BALLOON_TIMEOUT_INFO,
        Level::Info => BALLOON_TIMEOUT_INFO,
    })
}

/// The shared keys the reference uses so one operation replaces its own progress balloon
/// (ops.ts:179 `key: "vcs.remote"`, :407 `key: "vcs.operation"`).
pub const KEY_REMOTE: &str = "vcs.remote";
pub const KEY_OPERATION: &str = "vcs.operation";
pub const KEY_CONFLICTS: &str = "vcs.conflicts";

/// What a finished engine job reports, built by the templates at the call site
/// (`runOp`'s `opts.success` / the failure branch, ops.ts:80-97).
#[derive(Clone, Debug)]
pub enum JobNotice {
    /// No balloon at all (the reference's `Some("")` suppression for Stage/Unstage, g07).
    None,
    Info {
        title: String,
        body: Option<String>,
        key: Option<String>,
        actions: Vec<Action>,
    },
    Warn {
        title: String,
        body: Option<String>,
        actions: Vec<Action>,
    },
    Error {
        title: String,
        body: String,
        key: Option<String>,
        actions: Vec<Action>,
    },
    /// Several notices from one job (the operation's own outcome plus the disk-conflict
    /// warnings the reference's watcher raises for dirty documents).
    Many(Vec<JobNotice>),
}

impl JobNotice {
    pub fn info(title: impl Into<String>) -> Self {
        JobNotice::Info { title: title.into(), body: None, key: None, actions: Vec::new() }
    }
    /// An operation's success balloon under the shared progress key: replaces the progress
    /// balloon (ops.ts:230-244, 427 — one notification per key).
    pub fn info_key(title: impl Into<String>, key: &str) -> Self {
        JobNotice::Info { title: title.into(), body: None, key: Some(key.to_string()), actions: Vec::new() }
    }
    pub fn warn(title: impl Into<String>) -> Self {
        JobNotice::Warn { title: title.into(), body: None, actions: Vec::new() }
    }
    /// `runOp` / `runRemote` failure (ops.ts:91-97, 258-264): title `{title} failed`, body =
    /// the engine message (the git stderr passthrough, engine.rs `err`).
    pub fn error(title: impl Into<String>, body: impl Into<String>) -> Self {
        JobNotice::Error { title: title.into(), body: body.into(), key: None, actions: Vec::new() }
    }
    pub fn error_key(title: impl Into<String>, body: impl Into<String>, key: &str) -> Self {
        JobNotice::Error { title: title.into(), body: body.into(), key: Some(key.to_string()), actions: Vec::new() }
    }
}

/// `runGitOperation`'s progress shape (ops.ts:385-452): the concurrency guard, the sticky
/// `{progress}…` balloon under `vcs.operation` with its Cancel link, the status-bar
/// task, then the job whose outcome notice the caller builds (success = past tense,
/// failure = `{failure}` + the message, a cancel posts nothing at all).
pub fn op(
    app: &mut crate::app::App,
    progress: &str,
    job: impl Fn(&Engine, &dyn Fn(String)) -> Result<JobNotice, String> + Send + 'static,
) {
    if app.commit_panel.busy || app.commit_remote_busy {
        // ops.ts:390-393: "Another Git operation is in progress" (warning, group vcs).
        crate::app::push_notification(app, Request::vcs(Level::Warning, ANOTHER_GIT_BUSY));
        return;
    }
    crate::app::push_notification(
        app,
        Request::vcs(Level::Info, progress_title(progress))
            .key(KEY_OPERATION)
            .sticky(true)
            .action(Action { label: "Cancel".into(), run: ActionRun::CancelGit }),
    );
    crate::app::push_task(app, progress);
    crate::app::spawn_git_notice(app, progress, job);
}

/// Pushes one job notice through the store (the reference's `notifications().notify` at the
/// runOp site): vcs group, the notice's level, body, key and actions.
pub fn job_notice(app: &mut crate::app::App, notice: &JobNotice) {
    match notice {
        JobNotice::None => {}
        JobNotice::Many(items) => {
            for n in items {
                job_notice(app, n);
            }
        }
        JobNotice::Info { title, body, key, actions } => {
            let mut r = Request::vcs(Level::Info, title.clone()).actions(actions.clone());
            if let Some(b) = body {
                r = r.body(b.clone());
            }
            if let Some(k) = key {
                r = r.key(k);
            }
            crate::app::push_notification(app, r);
        }
        JobNotice::Warn { title, body, actions } => {
            let mut r = Request::vcs(Level::Warning, title.clone()).actions(actions.clone());
            if let Some(b) = body {
                r = r.body(b.clone());
            }
            crate::app::push_notification(app, r);
        }
        JobNotice::Error { title, body, key, actions } => {
            let mut r = Request::vcs(Level::Error, title.clone()).body(body.clone()).actions(actions.clone());
            if let Some(k) = key {
                r = r.key(k);
            }
            crate::app::push_notification(app, r);
        }
    }
}

/// `notificationPrefs(group)` (:53-58) read out of the settings snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub balloons: bool,
    pub sound: bool,
    pub display: Display,
    pub log: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    Balloon,
    Sticky,
    None,
}

pub fn prefs(notifications: &ide_core::settings::NotificationSettings, group: &str) -> Prefs {
    let g = notifications.groups.get(group);
    let display = match g.map(|x| x.display.as_str()) {
        Some("sticky") => Display::Sticky,
        Some("none") => Display::None,
        _ => Display::Balloon,
    };
    Prefs {
        balloons: notifications.balloons,
        sound: notifications.sound,
        display,
        log: g.map(|x| x.log).unwrap_or(true),
    }
}

/// `canSuppress(n)` (:60-63): errors never offer it, and a group already at "No popup"
/// never offers it.
pub fn can_suppress(level: Level, p: Prefs) -> bool {
    level != Level::Error && p.display != Display::None
}

/// `groupOf(n)` (:79-84): explicit group wins; then key prefixes; else system.
pub fn group_of(group: Option<&str>, key: Option<&str>) -> String {
    if let Some(g) = group {
        return g.to_string();
    }
    if let Some(k) = key {
        if k.starts_with("app.update") {
            return "updates".to_string();
        }
        if k.starts_with("lsp") {
            return "lsp".to_string();
        }
    }
    "system".to_string()
}

/// `suppressGroup` writes `{groups}` with the group at display "none", log kept (:69-72);
/// defaults are not stored by the settings page (:530-537) — the same rule here.
pub fn suppress_group_map(
    groups: &BTreeMap<String, ide_core::settings::NotificationGroupSettings>,
    group: &str,
) -> serde_json::Value {
    let mut next: BTreeMap<String, (String, bool)> =
        groups.iter().map(|(k, v)| (k.clone(), (v.display.clone(), v.log))).collect();
    let log = next.get(group).map(|(_, l)| *l).unwrap_or(true);
    next.insert(group.to_string(), ("none".to_string(), log));
    let map: serde_json::Map<String, serde_json::Value> = next
        .into_iter()
        .filter(|(_, (d, l))| !(d == "balloon" && *l))
        .map(|(k, (d, l))| (k, serde_json::json!({ "display": d, "log": l })))
        .collect();
    serde_json::Value::Object(map)
}

// ---------------------------------------------------------------------------
// The store

/// What a feature passes to `notifications().notify` (contributions.ts:619-639).
pub struct Request<'a> {
    pub level: Level,
    pub title: String,
    pub body: Option<String>,
    pub actions: Vec<Action>,
    pub key: Option<&'a str>,
    pub group: Option<&'a str>,
    pub sticky: Option<bool>,
    pub verbatim: bool,
}

impl<'a> Request<'a> {
    pub fn new(level: Level, title: impl Into<String>) -> Self {
        Self {
            level,
            title: title.into(),
            body: None,
            actions: Vec::new(),
            key: None,
            group: None,
            sticky: None,
            verbatim: false,
        }
    }
    pub fn vcs(level: Level, title: impl Into<String>) -> Self {
        Self { group: Some("vcs"), actions: Vec::new(), ..Self::new(level, title) }
    }
    pub fn body(mut self, b: impl Into<String>) -> Self {
        self.body = Some(b.into());
        self
    }
    pub fn maybe_body(mut self, b: Option<String>) -> Self {
        self.body = b;
        self
    }
    pub fn key(mut self, k: &'a str) -> Self {
        self.key = Some(k);
        self
    }
    pub fn group(mut self, g: &'a str) -> Self {
        self.group = Some(g);
        self
    }
    pub fn sticky(mut self, on: bool) -> Self {
        self.sticky = Some(on);
        self
    }
    pub fn verbatim(mut self, on: bool) -> Self {
        self.verbatim = on;
        self
    }
    pub fn actions(mut self, a: Vec<Action>) -> Self {
        self.actions = a;
        self
    }
    pub fn action(mut self, a: Action) -> Self {
        self.actions.push(a);
        self
    }
}

/// The store (`useNotifications`): items are ALWAYS newest-first (notify unshifts before the
/// slice to 200, notificationStore.ts:151-153).
#[derive(Default)]
pub struct Store {
    pub items: Vec<Item>,
    seq: u64,
}

impl Store {
    /// `notify` (notificationStore.ts:128-157). Returns the item id, or `None` when the
    /// notification was dropped entirely (neither ballooned nor logged, :132-135) — the
    /// reference returns the id but stores nothing; the shell's None is the same observable
    /// state (NOTE: NotificationService.notify returns void, so no caller depends on it).
    pub fn notify(
        &mut self,
        notifications: &ide_core::settings::NotificationSettings,
        req: Request<'_>,
    ) -> Option<u64> {
        let id = {
            self.seq += 1;
            self.seq
        };
        let group = group_of(req.group, req.key);
        let p = prefs(notifications, &group);
        let balloon = p.balloons && p.display != Display::None;
        // sticky = group setting wins, else the explicit flag, else errors default (:133).
        let sticky = p.display == Display::Sticky || req.sticky.unwrap_or(req.level == Level::Error);
        if !balloon && !p.log {
            return None;
        }
        let item = Item {
            id,
            key: req.key.map(str::to_string),
            level: req.level,
            title: req.title,
            body: req.body,
            actions: req.actions,
            time: epoch_ms(),
            read: false,
            verbatim: req.verbatim,
            balloon,
            sticky,
            group,
            logged: p.log,
        };
        // One notification per key: older ones with the same key are removed (:151-154).
        if let Some(k) = &item.key {
            self.items.retain(|x| x.key.as_deref() != Some(k.as_str()));
        }
        self.items.insert(0, item);
        self.items.truncate(MAX_HISTORY);
        Some(id)
    }

    /// `dismissBalloon(id)` (:159-164): a logged item stays in history unread; an unlogged
    /// one only existed for its balloon and is removed.
    pub fn dismiss_balloon(&mut self, id: u64) {
        self.retain_map(&|x| {
            if x.id != id {
                return Some(x.clone());
            }
            if x.logged {
                let mut c = x.clone();
                c.balloon = false;
                Some(c)
            } else {
                None
            }
        });
    }

    /// `expireNotification(key)` (:167-171): hides the balloon of every item with `key`.
    pub fn expire(&mut self, key: &str) {
        self.retain_map(&|x| {
            if x.key.as_deref() != Some(key) || !x.balloon {
                return Some(x.clone());
            }
            if x.logged {
                let mut c = x.clone();
                c.balloon = false;
                Some(c)
            } else {
                None
            }
        });
    }

    /// `removeNotification(id)` (:173-175): hard removal (the history row's close button).
    pub fn remove(&mut self, id: u64) {
        self.items.retain(|x| x.id != id);
    }

    /// `clearNotifications()` (:177-179).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// `clearProjectNotifications()` (:181-184): a project switch keeps group "updates".
    pub fn clear_project(&mut self) {
        self.items.retain(|x| x.group == "updates");
    }

    /// `markAllNotificationsRead()` (:186-193): keeps only logged items, marks them read
    /// and un-balloons them.
    pub fn mark_all_read(&mut self) {
        let mut out = Vec::with_capacity(self.items.len());
        for x in &self.items {
            if x.logged {
                out.push(Item { read: true, balloon: false, ..x.clone() });
            }
        }
        self.items = out;
    }

    /// `suppressGroup` retires that group's balloons now (:74-76).
    pub fn suppress_group(&mut self, group: &str) {
        self.retain_map(&|x| {
            if x.group != group || !x.balloon {
                return Some(x.clone());
            }
            if x.logged { Some(Item { balloon: false, ..x.clone() }) } else { None }
        });
    }

    fn retain_map(&mut self, f: &dyn Fn(&Item) -> Option<Item>) {
        let mut out = Vec::with_capacity(self.items.len());
        for x in &self.items {
            if let Some(n) = f(x) {
                out.push(n);
            }
        }
        self.items = out;
    }

    /// `useUnreadNotifications()` (Notifications.tsx:181-182): unread AND logged.
    pub fn unread(&self) -> usize {
        self.items.iter().filter(|n| !n.read && n.logged).count()
    }

    /// The balloons to render, newest-first and sliced to MAX_BALLOONS
    /// (Notifications.tsx:108-111; the view reverses so the NEWEST sits at the bottom).
    pub fn balloons(&self) -> Vec<&Item> {
        self.items.iter().filter(|n| n.balloon).take(MAX_BALLOONS).collect()
    }

    /// History rows: the logged items, newest first (:132).
    pub fn logged(&self) -> Vec<&Item> {
        self.items.iter().filter(|n| n.logged).collect()
    }

    /// `disabled={!count}` for Clear All (:167,174).
    pub fn logged_count(&self) -> usize {
        self.items.iter().filter(|n| n.logged).count()
    }

    /// `timeLabel(n.time)` (Notifications.tsx:20-23): `HH:MM`, 24-hour zero-padded.
    /// Hotfix 11: the reference reads the LOCAL zone (`new Date(...).getHours()`); the
    /// shell used to hardcode +08:00 here (old deviation D-3, clock_hhmm V4 S6-1). Now
    /// routed through the single hf10 lane — `log::clock_at(ms, log::local_offset_secs())`
    /// — so history times follow the machine's zone like the log columns do.
    pub fn time_label(ms: i64) -> String {
        Store::time_label_at(ms, crate::log::local_offset_secs())
    }

    /// Offset-injected core (pure; the injection seam for tests — offset 0 = the old
    /// UTC-frame fixtures). Reuses `log::clock_at` so the minute-floor math lives once.
    pub fn time_label_at(ms: i64, offset_secs: i64) -> String {
        crate::log::clock_at(ms as f64, offset_secs)
    }
}

fn epoch_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// History persistence (DEVIATION D-2)
//
// The reference keeps history in a zustand store ONLY — in-memory, gone with the window
// (notificationStore.ts:109). The slice brief asks for history persistence in the recents
// dir; the shell therefore persists the same store shape as a JSON blob next to the other
// shell blobs (lessons §4.13: never the reference's directory). Read/unballoon semantics
// carry across runs exactly as within a session.

pub fn history_path(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("notifications.json")
}

pub fn load_history(dir: &std::path::Path) -> Store {
    let text = match std::fs::read(history_path(dir)) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(_) => return Store::default(),
    };
    #[derive(Deserialize)]
    struct File {
        items: Vec<Item>,
    }
    let mut parsed: File = serde_json::from_str(&text).unwrap_or(File { items: Vec::new() });
    // D-2's own rule: restored items are HISTORY ONLY. The reference survives no restart at
    // all (in-memory store), so "balloon": true from the last session must NOT pop hours-old
    // toasts on the next launch - mark them ballooning=false on restore.
    for it in &mut parsed.items {
        it.balloon = false;
    }
    let seq = parsed.items.iter().map(|i| i.id).max().unwrap_or(0);
    Store { items: parsed.items, seq }
}

pub fn save_history(dir: &std::path::Path, store: &Store) {
    #[derive(Serialize)]
    struct File<'a> {
        v: u32,
        items: &'a [Item],
    }
    let f = File { v: 1, items: &store.items };
    if let Ok(text) = serde_json::to_string(&f) {
        let _ = std::fs::write(history_path(dir), text);
    }
}

// ---------------------------------------------------------------------------
// The template table
//
// Each entry mirrors one notify()/runOp() call site; the doc-comment IS the spec line.
// `plural(n, "file")`-style helpers exist because the reference composes each variant as its
// own source text ("{n} file" vs "{n} files", ops.ts:311-312).

/// `filesText` (ops.ts:311).
pub fn files_text(n: usize) -> String {
    if n == 1 { "1 file".to_string() } else { format!("{n} files") }
}

/// `commitsText` (ops.ts:312).
pub fn commits_text(n: usize) -> String {
    if n == 1 { "1 commit".to_string() } else { format!("{n} commits") }
}

/// `firstLine` (changeOps.tsx:20-27): the first non-blank line, trimmed.
pub fn first_line(message: &str) -> String {
    message.lines().find(|l| !l.trim().is_empty()).map(str::trim).unwrap_or_default().to_string()
}

/// The commit / amend success balloon (changeOps.tsx:84-104). `repos` counts the
/// repositories the plan committed in; the `: summary` suffix appears whenever the message
/// has a first line.
pub fn commit_success(n: usize, message: &str, amend: bool, repos: usize) -> String {
    let summary = first_line(message);
    let done = if repos > 1 {
        if amend {
            if n == 1 {
                format!("1 file amended in {repos} repositories")
            } else {
                format!("{n} files amended in {repos} repositories")
            }
        } else if n == 1 {
            format!("1 file committed in {repos} repositories")
        } else {
            format!("{n} files committed in {repos} repositories")
        }
    } else if amend {
        if n == 1 { "1 file amended".to_string() } else { format!("{n} files amended") }
    } else if n == 1 {
        "1 file committed".to_string()
    } else {
        format!("{n} files committed")
    };
    if summary.is_empty() { done } else { format!("{done}: {summary}") }
}

/// The `runOp` failure title (ops.ts:94): the template key "{title} failed".
pub fn op_failed(title: &str) -> String {
    format!("{title} failed")
}

/// `REMOTE_TITLE` pairs (ops.ts:117-128): [running, done] per RemoteOp.
pub fn remote_titles(op: &str) -> (&'static str, &'static str) {
    match op {
        "fetch" => ("Fetching", "Fetch"),
        "pull" => ("Updating project", "Update"),
        "resetToUpstream" => ("Updating project", "Update"),
        "pullFrom" => ("Pulling", "Pull"),
        "push" => ("Pushing", "Push"),
        "deleteBranch" => ("Deleting remote branch", "Delete remote branch"),
        "pushBranch" => ("Pushing", "Push"),
        "updateBranch" => ("Updating branch", "Update"),
        "pushTag" => ("Pushing", "Push"),
        "deleteRemoteTag" => ("Deleting remote tag", "Delete remote tag"),
        _ => ("Fetching", "Fetch"),
    }
}

/// The progress balloon title (ops.ts:180): `${progressTitle}…`.
pub fn progress_title(progress: &str) -> String {
    format!("{progress}\u{2026}")
}

/// `pushedTitle` (ops.ts:315-316).
pub fn pushed_title(n: usize, to: &str) -> String {
    if n == 1 { format!("Pushed {n} commit to {to}") } else { format!("Pushed {n} commits to {to}") }
}

/// `Pushed tag ${tag} to ${remote}` (ops.ts:239).
pub fn pushed_tag(tag: &str, remote: &str) -> String {
    format!("Pushed tag {tag} to {remote}")
}

/// The non-update remote success fallback (ops.ts:242).
pub fn remote_success_generic(done: &str) -> String {
    format!("{done} successful")
}

/// W9 (g12 [dynamic-label]): the console COMMAND line a remote op logs (ops.ts:185):
/// ``git ${op.op}${detail ? ` (${detail})` : ""}`` — the RAW operation key (fetch/push/…),
/// not the translated title.
pub fn remote_command(op: &str, detail: Option<&str>) -> String {
    match detail {
        Some(d) if !d.is_empty() => format!("git {op} ({d})"),
        _ => format!("git {op}"),
    }
}

/// W9 (g12 [behavior]): a cancelled remote's info line (ops.ts:250): `${doneTitle} cancelled`.
pub fn remote_cancelled(done: &str) -> String {
    format!("{done} cancelled")
}

/// "All files are up-to-date" (ops.ts:321).
pub const ALL_UP_TO_DATE: &str = "All files are up-to-date";

/// `notifyUpdated` title (ops.ts:350): `${filesText} updated in ${commitsText}`.
pub fn update_result(files: usize, commits: usize) -> String {
    format!("{} updated in {}", files_text(files), commits_text(commits))
}

/// The concurrency guards (ops.ts:163, 391).
pub const ANOTHER_REMOTE_BUSY: &str = "Another remote operation is in progress";
pub const ANOTHER_GIT_BUSY: &str = "Another Git operation is in progress";

/// `progressFraction` (model.ts:125-130): `/(\d{1,3})%/` — the first run of at most three
/// digits immediately followed by `%`, mapped to 0..=1; anything else is null.
pub fn progress_fraction(line: &str) -> Option<f64> {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        // {1,3} greedy from `start`: the window is min(j, start+3).
        let win = j.min(start + 3);
        if b.get(win).copied() == Some(b'%') {
            let n: u32 = line[start..win].parse().ok()?;
            if n <= 100 {
                return Some(f64::from(n) / 100.0);
            }
        }
        i = j;
    }
    None
}

/// `checkoutBranch` success (branchOps.ts:152 via :93): `Checked out {branch}`.
pub fn checked_out(branch: &str) -> String {
    format!("Checked out {branch}")
}

/// `checkoutDetached` success (branchOps.ts:141).
pub fn checked_out_detached(label: &str) -> String {
    format!("Checked out {label} (detached HEAD)")
}

/// The conflicts variant (branchOps.ts:99): `${success()}, with conflicts`.
pub fn checked_out_with_conflicts(success: &str) -> String {
    format!("{success}, with conflicts")
}

/// Untracked-files-blocks-checkout error title (branchOps.ts:110).
pub const UNTRACKED_PREVENT_CHECKOUT: &str = "Untracked files prevent checkout";

/// Its body (branchOps.ts:111): the file list between two fixed sentences.
pub fn untracked_prevent_checkout_body(files: &[String]) -> String {
    format!(
        "The following untracked working tree files would be overwritten by checkout:\n{}\nPlease move or remove them before you switch branches.",
        files.join("\n")
    )
}

/// `newBranch` success (branchOps.ts:191).
pub fn created_branch(name: &str, checked_out: bool) -> String {
    if checked_out { format!("Created and checked out {name}") } else { format!("Created branch {name}") }
}

/// `renameBranch` success (branchOps.ts:272).
pub fn renamed_branch(from: &str, to: &str) -> String {
    format!("Renamed branch {from} to {to}")
}

/// `mergeIntoCurrent` success (branchOps.ts:241).
pub fn merged_into(branch: &str, current: &str) -> String {
    format!("Merged {branch} into {current}")
}

/// `rebaseOnto` success (branchOps.ts:252).
pub fn rebased_onto(current: &str, branch: &str) -> String {
    format!("Rebased {current} onto {branch}")
}

/// The delete-branch balloon (branchOps.ts:346-347) + its key (:340).
pub fn deleted_branch(name: &str) -> String {
    format!("Deleted branch {name}")
}
pub fn deleted_branch_key(name: &str) -> String {
    format!("vcs.deleted.{name}")
}
pub const UNMERGED_DISCARDED: &str = "Unmerged commits were discarded";

/// The delete-tag balloon (branchOps.ts:398, 392).
pub fn deleted_tag(name: &str) -> String {
    format!("Deleted tag {name}")
}
pub fn deleted_tag_key(name: &str) -> String {
    format!("vcs.deletedTag.{name}")
}

/// `inRepos` (branchOps.ts:511-513) and the eachRepo summary title (:569).
pub fn in_repos(done: usize, total: usize) -> String {
    if done == total { format!("in {total} repositories") } else { format!("in {done} of {total} repositories") }
}
pub fn repos_summary(title: &str, done: usize, total: usize) -> String {
    format!("{title} {}", in_repos(done, total))
}

/// `Branch '${name}' has no tracked branch` (branchOps.ts:502).
pub fn no_tracked_branch(name: &str) -> String {
    format!("Branch '{name}' has no tracked branch")
}

/// Staging runOp titles (CommitView.tsx:234,240): `Stage ${count} files` /
/// `Unstage ${count} files`. Staging has NO success balloon (the shell passes Some("")).
pub fn stage_files(n: usize) -> String {
    format!("Stage {n} files")
}
pub fn unstage_files(n: usize) -> String {
    format!("Unstage {n} files")
}

/// `addToVcs` (changeOps.tsx:300, 304): the nothing-to-add info + the Add titles.
pub const NOTHING_TO_ADD: &str = "Nothing to add: the files are already under version control";
pub fn add_files(n: usize) -> String {
    if n == 1 { "Add 1 file to Git".to_string() } else { format!("Add {n} files to Git") }
}

/// Rollback (changeOps.tsx:201, 224).
pub const NOTHING_TO_ROLLBACK: &str = "No changes to roll back";
pub fn rolled_back(n: usize) -> String {
    if n == 1 { "Rolled back 1 file".to_string() } else { format!("Rolled back {n} files") }
}

/// Commit validation warnings (changeOps.tsx:33, 42, 47-52).
pub const COMMIT_MESSAGE_EMPTY: &str = "Commit message is empty";
pub const NO_CHANGES_SELECTED: &str = "No changes selected for commit";
pub const RESOLVE_BEFORE_COMMIT: &str = "Resolve merge conflicts before committing";

/// Stash (changeOps.tsx:318-322): runOp title + success.
pub const STASH_TITLE: &str = "Stash changes";
pub const STASH_SUCCESS: &str = "Changes stashed";

/// `unstashTitles` (changeOps.tsx:389-396): (title, success).
pub fn unstash_titles(index: usize, pop: bool, branch: Option<&str>) -> (String, String) {
    let st = format!("stash@{{{index}}}");
    if let Some(b) = branch {
        return (format!("Unstash {st} as branch {b}"), format!("Unstashed {st} on branch {b}"));
    }
    if pop {
        (format!("Pop {st}"), format!("Unstashed {st}"))
    } else {
        (format!("Apply {st}"), format!("Applied {st}"))
    }
}

/// `dropStash` (changeOps.tsx:502-503).
pub fn drop_stash(index: usize) -> (String, String) {
    let st = format!("stash@{{{index}}}");
    (format!("Drop {st}"), format!("Dropped {st}"))
}

/// Conflicts appear (index.ts:148-153, 180-190): key "vcs.conflicts", sticky warning.
pub const VCS_CONFLICTS_KEY: &str = "vcs.conflicts";
pub const MERGE_CONFLICTS: &str = "Merge conflicts";
pub fn conflicts_body(names: &[String]) -> String {
    let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let suffix = if names.len() > 3 { "\u{2026}" } else { "" };
    let list = format!("{shown}{suffix}");
    if names.len() == 1 {
        format!("1 file has conflicts: {list}")
    } else {
        format!("{} files have conflicts: {list}", names.len())
    }
}

/// Conflicts cleared (index.ts:201-214): sticky info + Continue/Abort (merge → "Commit…").
pub const ALL_CONFLICTS_RESOLVED: &str = "All conflicts resolved";

/// `controlLabel` (operations.tsx:81-84).
pub fn control_label(op: &str, control: &str) -> String {
    if control == "skip" {
        return "Skip Commit".to_string();
    }
    let noun = match op {
        "rebase" => "Rebase",
        "merge" => "Merge",
        "cherry-pick" => "Cherry-Pick",
        "revert" => "Revert",
        "am" => "Patch Application",
        _ => "Merge",
    };
    format!("{} {noun}", if control == "continue" { "Continue" } else { "Abort" })
}

/// The per-operation progress/success pairs (operations.tsx:165-198).
pub fn control_progress(op: &str, control: &str) -> &'static str {
    match (op, control) {
        ("rebase", "continue") => "Continuing rebase",
        ("merge", "continue") => "Continuing merge",
        ("cherry-pick", "continue") => "Continuing cherry-pick",
        ("revert", "continue") => "Continuing revert",
        ("am", "continue") => "Continuing patch application",
        (_, "skip") => "Skipping commit",
        ("rebase", "abort") => "Aborting rebase",
        ("merge", "abort") => "Aborting merge",
        ("cherry-pick", "abort") => "Aborting cherry-pick",
        ("revert", "abort") => "Aborting revert",
        ("am", "abort") => "Aborting patch application",
        _ => "Continuing",
    }
}

pub fn control_success(op: &str, control: &str) -> &'static str {
    match (op, control) {
        ("rebase", "continue") => "Rebase continued",
        ("merge", "continue") => "Merge continued",
        ("cherry-pick", "continue") => "Cherry-pick continued",
        ("revert", "continue") => "Revert continued",
        ("am", "continue") => "Patch application continued",
        (_, "skip") => "Commit skipped",
        ("rebase", "abort") => "Rebase aborted",
        ("merge", "abort") => "Merge aborted",
        ("cherry-pick", "abort") => "Cherry-pick aborted",
        ("revert", "abort") => "Revert aborted",
        ("am", "abort") => "Patch application aborted",
        _ => "Done",
    }
}

/// The guard balloons (operations.tsx:126-147).
pub fn none_in_progress(op: Option<&str>) -> String {
    match op {
        Some("rebase") => "No rebase in progress".to_string(),
        Some("merge") => "No merge in progress".to_string(),
        Some("cherry-pick") => "No cherry-pick in progress".to_string(),
        Some("revert") => "No revert in progress".to_string(),
        Some("am") => "No patch application in progress".to_string(),
        _ => "No merge, rebase, cherry-pick or revert in progress".to_string(),
    }
}

/// `Resolve all conflicts before continuing` (operations.tsx:161).
pub const RESOLVE_BEFORE_CONTINUE: &str = "Resolve all conflicts before continuing";

/// `IN_PROGRESS` banner labels (operations.tsx:43-49).
pub fn in_progress_label(op: &str) -> &'static str {
    match op {
        "rebase" => "Rebase in progress",
        "merge" => "Merge in progress",
        "cherry-pick" => "Cherry-pick in progress",
        "revert" => "Revert in progress",
        "am" => "Patch application in progress",
        _ => "Merge conflicts",
    }
}

/// `operationTitle` (operations.tsx:56-72) with and without a head name.
pub fn operation_title(op: &str, head: Option<&str>) -> String {
    match head.filter(|h| !h.is_empty()) {
        None => match op {
            "rebase" => "Rebasing".to_string(),
            "merge" => "Merging".to_string(),
            "cherry-pick" => "Cherry-picking".to_string(),
            "revert" => "Reverting".to_string(),
            _ => "Applying patches".to_string(),
        },
        Some(h) => match op {
            "rebase" => format!("Rebasing {h}"),
            "merge" => format!("Merging {h}"),
            "cherry-pick" => format!("Cherry-picking {h}"),
            "revert" => format!("Reverting {h}"),
            _ => format!("Applying patches to {h}"),
        },
    }
}

/// cherry-pick / revert labels + templates (operations.tsx:271-311): `short(id) “summary”`
/// for one commit (IDEEA curly quotes), `${n} commits` for several.
pub fn commit_label(short: &str, summary: &str) -> String {
    format!("{short} \u{201c}{summary}\u{201d}")
}

pub fn cherry_pick_label(count: usize, short: &str, summary: &str) -> String {
    if count == 1 { commit_label(short, summary) } else { format!("{count} commits") }
}

/// `showResetDialog` success (operations.tsx:346).
pub fn reset_success(head: &str, rev: &str, mode: &str) -> String {
    format!("Reset {head} to {rev} ({mode})")
}

/// New Tag (operations.tsx:427, 456).
pub fn created_tag(name: &str, on: Option<&str>) -> String {
    match on {
        Some(s) => format!("Created tag {name} on {s}"),
        None => format!("Created tag {name}"),
    }
}

/// Worktree (gitMenuDialogs.tsx:789).
pub fn created_worktree(path: &str) -> String {
    format!("Created worktree at {path}")
}

// ---------------------------------------------------------------------------
// W10 (G13) worktree confirmations (gitMenuDialogs.tsx:661-686)

/// Confirmation #1 message: `Remove the worktree at ${path}? Its folder is deleted.`
/// (:665, the tx template placeholder is `{path}`).
pub fn remove_worktree_message(path: &str) -> String {
    format!("Remove the worktree at {path}? Its folder is deleted.")
}

/// Confirmation #2 (force) message: `${git error}\n\nRemove it anyway, discarding its
/// changes?` (:675). The error arrives verbatim from git (errorMessage = Error.message,
/// ops.ts:54-56), e.g. `fatal: 'E:/x/wt' contains modified or untracked files`.
pub fn force_remove_worktree_message(error: &str) -> String {
    format!("{error}\n\nRemove it anyway, discarding its changes?")
}

/// The ide-host remove guard's message, identical to the toolbar tooltip
/// (crates/ide-host/src/ops/vcs.rs:57; gitMenuDialogs.tsx:700).
pub const CANNOT_REMOVE_CONTAINING_PROJECT: &str = "Cannot remove a worktree containing the open project.";

// ---------------------------------------------------------------------------
// W13 D-73 (hotfix-6): the three delete-confirm texts that had lanes but no cards.
// All verbatim from branchOps.ts; the plural arms mirror :452-469 + :668-686.

/// `shortRemoteName` (branches.ts:601-604): everything after the first '/'.
pub fn short_remote_name(name: &str) -> &str {
    match name.find('/') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

/// `deleteRemoteBranch` confirm (branchOps.ts:436-442): title "Delete Remote Branch",
/// ok "Delete" (danger). `name` is the full remote-tracking name (`origin/feature`).
pub fn delete_remote_branch_message(name: &str) -> String {
    format!(
        "Delete branch '{}' on the remote? The remote-tracking branch '{name}' is removed as well.",
        short_remote_name(name)
    )
}

/// `confirmRemoteBranches` plural arm (branchOps.ts:462-468): title "Delete Remote
/// Branches" — the N-branches wording, kept builder-honest for the W14 multi-select menu.
pub fn delete_remote_branches_message(names: &[String]) -> String {
    let joined = names.iter().map(|n| format!("'{}'", short_remote_name(n))).collect::<Vec<_>>().join(", ");
    format!(
        "Delete the {} branches {joined} on the remote? The remote-tracking branches are removed as well.",
        names.len()
    )
}

/// `deleteHoldingWorktree` confirm #1 (branchOps.ts:301-306): title "Delete Branch",
/// ok "Delete" (danger), message spans two lines (worktree path line break).
pub fn branch_held_worktree_message(name: &str, path: &str) -> String {
    format!("Branch '{name}' is checked out in the worktree at {path}.\nDelete the worktree and the branch? Its folder is deleted.")
}

/// `deleteInRepos` N-repositories confirm (branchOps.ts:670-675): title "Delete Branch",
/// ok "Delete" (danger). Single-window shell: n is always 1 today (one root per window,
/// D-19 lineage) — the plural form is pinned so the W14 multi-root batch reuses it verbatim.
pub fn delete_in_repos_message(name: &str, n: usize) -> String {
    format!("Delete branch '{name}' in {n} repositories? Unmerged commits are discarded.")
}

// ---------------------------------------------------------------------------
// W10 (G14) conflicts: dialog texts (conflictsUi.tsx, operations.tsx, MergeToolbar.tsx)

/// The `vcs.resolveConflicts` gate: no conflicted files ⇒ info balloon, dialog does not
/// open (conflictsUi.tsx:34-40).
pub const NO_MERGE_CONFLICTS: &str = "No merge conflicts";

/// Whole-file accept runOp titles (conflictsUi.tsx:50): lower-case y/t in the source.
pub fn accept_yours_for(base: &str) -> String {
    format!("Accept yours for {base}")
}

pub fn accept_theirs_for(base: &str) -> String {
    format!("Accept theirs for {base}")
}

/// The accept success balloon (conflictsUi.tsx:62): `${baseName} resolved`.
pub fn file_resolved(base: &str) -> String {
    format!("{base} resolved")
}

/// The merge editor's writeResolved runOp title + success (MergeEditor.tsx:262-279):
/// `Resolve ${base}` / `${base}: conflicts resolved`.
pub fn resolve_file(base: &str) -> String {
    format!("Resolve {base}")
}

pub fn resolved_staged(base: &str) -> String {
    format!("{base}: conflicts resolved")
}

/// Dialog body header (conflictsUi.tsx:131-136): plurals are separate texts, never an
/// ICU block. Zero ⇒ `All conflicts resolved` (also the cleared-conflicts balloon title).
pub fn conflict_files_header(n: usize) -> String {
    match n {
        0 => ALL_CONFLICTS_RESOLVED.to_string(),
        1 => "1 file with conflicts".to_string(),
        _ => format!("{n} files with conflicts"),
    }
}

/// Banner suffix (operations.tsx:221,227): ` · N conflict(s)` — U+00B7 with spaces,
/// concatenated OUTSIDE the tx call; ` · commit to conclude` for a conflict-free merge.
pub fn banner_conflict_suffix(n: usize) -> String {
    if n == 1 { format!(" \u{00b7} {n} conflict") } else { format!(" \u{00b7} {n} conflicts") }
}

pub const COMMIT_TO_CONCLUDE_SUFFIX: &str = " \u{00b7} commit to conclude";

/// The editor conflict banner (conflictBanner.ts:23,25): contribution id `vcs.conflict`,
/// level warning, one link.
pub const FILE_HAS_CONFLICTS: &str = "File has unresolved merge conflicts";
pub const RESOLVE_CONFLICTS_ELL: &str = "Resolve conflicts\u{2026}";

/// The in-editor caret resolver's miss (conflictsUi.tsx:180).
pub const CARET_NOT_IN_CONFLICT: &str = "The caret is not inside a conflict";

/// Apply with unresolved changes (MergeEditor.tsx:281-299): `${n} change is unresolved
/// and keeps the base text. …` / plural; okLabel "Mark Resolved".
pub fn unresolved_apply_message(n: usize) -> String {
    if n == 1 {
        "1 change is unresolved and keeps the base text. Save and mark the file as resolved anyway?".to_string()
    } else {
        format!("{n} changes are unresolved and keep the base text. Save and mark the file as resolved anyway?")
    }
}

/// Accept-Yours/Theirs overwrite confirm (MergeEditor.tsx:307-321) — same message for
/// both sides; only shown when the result has undo history.
pub const RESULT_CHANGED_DISCARD: &str = "The result was changed. Discard the changes and take this version as it is?";
pub const DISCARD_CHANGES: &str = "Discard Changes";

/// Cancel confirm (MergeEditor.tsx:323-335): title "Cancel Merge", okLabel "Exit".
pub const CANCEL_MERGE_MESSAGE: &str = "Exit without applying the changes made in the result?";

/// Resolved placeholder (MergeEditor.tsx:559-576): `${base} has been resolved and staged.`
pub fn resolved_and_staged(base: &str) -> String {
    format!("{base} has been resolved and staged.")
}

/// Merge toolbar status text (MergeToolbar.tsx:13-18): `All changes processed` when the
/// model is empty of pending changes, else `N change(s) left` + `, N conflict(s)`.
pub fn merge_status_text(pending: usize, conflicts: usize) -> String {
    if pending == 0 {
        return "All changes processed".to_string();
    }
    let left = if pending == 1 { format!("{pending} change left") } else { format!("{pending} changes left") };
    if conflicts == 0 {
        return left;
    }
    let cs = if conflicts == 1 { format!("{conflicts} conflict") } else { format!("{conflicts} conflicts") };
    format!("{left}, {cs}")
}

/// Merge-editor confirm titles/labels (MergeEditor.tsx:281-335, verbatim).
pub const UNRESOLVED_CHANGES_TITLE: &str = "Unresolved Changes";
pub const MARK_RESOLVED: &str = "Mark Resolved";
pub const ACCEPT_YOURS_TITLE: &str = "Accept Yours";
pub const ACCEPT_THEIRS_TITLE: &str = "Accept Theirs";
pub const CANCEL_MERGE_TITLE: &str = "Cancel Merge";
pub const EXIT: &str = "Exit";

/// The banner's no-operation title (operations.tsx:226 else-branch).
pub const UNRESOLVED_MERGE_CONFLICTS: &str = "Unresolved merge conflicts";

/// Status-item error titles (StatusItems.tsx:229, 280; fileAttributes.ts:28).
pub const CANNOT_CHANGE_LINE_SEPARATORS: &str = "Cannot change line separators";
pub fn cannot_reload_or_convert(reload: bool) -> &'static str {
    if reload { "Cannot reload with encoding" } else { "Cannot convert encoding" }
}
pub fn cannot_make_writable(file: &str, writable: bool) -> String {
    format!("Cannot make {file} {}", if writable { "writable" } else { "read-only" })
}

/// The read-only confirm dialog (fileAttributes.ts:13-17).
pub struct ReadOnlyQuestion {
    pub title: &'static str,
    pub message: String,
    pub confirm: &'static str,
}
pub fn read_only_question(name: &str, read_only: bool) -> ReadOnlyQuestion {
    if read_only {
        ReadOnlyQuestion {
            title: "Make File Writable",
            message: format!("'{name}' is read-only. Make it writable?"),
            confirm: "Make Writable",
        }
    } else {
        ReadOnlyQuestion {
            title: "Make File Read-only",
            message: format!("Make '{name}' read-only?"),
            confirm: "Make Read-only",
        }
    }
}

/// Backend emitters (crates/ide-workspace/src/documents.rs:929-937).
pub fn changed_on_disk(name: &str) -> String {
    format!("{name} changed on disk")
}
pub fn changed_on_disk_body(path: &str) -> String {
    format!(
        "{path} was modified externally but has unsaved changes in the editor. Saving will overwrite the external changes."
    )
}

/// src-tauri/src/windows.rs:947-956 (outside open with a missing path).
pub const CANNOT_OPEN_PATH: &str = "Cannot open path";

/// remoteUi.tsx:866-876: a REJECTED push (the remote moved first) gets its own title instead
/// of "Push failed", with git's raw error as the body.
pub const PUSH_REJECTED: &str = "Push rejected";

/// The rejection signatures git prints on stderr ([rejected] / non-fast-forward / fetch
/// first). Everything else about a failed push keeps the generic "{done} failed" title.
pub fn push_rejected_message(e: &str) -> bool {
    let l = e.to_ascii_lowercase();
    l.contains("[rejected]")
        || l.contains("non-fast-forward")
        || l.contains("fetch first")
        || l.contains("forced update")
}

pub fn cannot_open_path_body(paths: &str) -> String {
    format!("The path does not exist:\n{paths}")
}

/// The balloon stack geometry (Notifications.module.css:1-13 + tokens.css).
/// right: 78px (clear of the right stripe), bottom: --h-statusbar + 16, gap 8.
pub const STACK_RIGHT: f32 = 78.0;
pub const STACK_BOTTOM_OFFSET: f32 = 16.0;
pub const STACK_GAP: f32 = 8.0;
/// .toast (Feedback.module.css:117-130): 340 wide, 14/34/14/14 padding, gap 10.
pub const TOAST_WIDTH: f32 = 340.0;
pub const TOAST_PAD_L: f32 = 14.0;
pub const TOAST_PAD_R: f32 = 34.0;
pub const TOAST_GAP: f32 = 10.0;
pub const TOAST_ICON: f32 = 16.0;
/// The close button offset (Feedback.module.css:194-198).
pub const TOAST_CLOSE_TOP: f32 = 8.0;
pub const TOAST_CLOSE_RIGHT: f32 = 8.0;

/// The badge text a stripe shows: 0 renders nothing, >99 shows "99+"
/// (ToolWindows.tsx:377-383).
pub fn badge_text(n: usize) -> Option<String> {
    match n {
        0 => None,
        _ if n > 99 => Some("99+".to_string()),
        _ => Some(n.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Actions as shown (Notifications.tsx:43-63) + the background-task model
// (src/workbench/tasks.ts) that feeds the status bar's progress item.

/// `notificationActions(n)` (Notifications.tsx:46-50): the item's own actions, then
/// "Don't Show Again" when `canSuppress` — always translated, even for verbatim items (:60).
pub fn shown_actions(item: &Item, notifications: &ide_core::settings::NotificationSettings) -> Vec<Action> {
    let mut own = item.actions.clone();
    if !can_suppress(item.level, prefs(notifications, &item.group)) {
        return own;
    }
    own.push(Action {
        label: DONT_SHOW_AGAIN.to_string(),
        run: ActionRun::DontShowAgain { group: item.group.clone() },
    });
    own
}

/// `BackgroundTask` (tasks.ts:6-22).
#[derive(Clone, Debug)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub message: Option<String>,
    /// 0..=1, or None when indeterminate (:10-11).
    pub fraction: Option<f64>,
    pub done: bool,
    pub started_at: i64,
    /// Why the task can't be stopped (`uncancellable`, :16-17).
    pub uncancellable: Option<String>,
    /// Cancel requested: "Cancelling…" until the producer ends it (:18-19).
    pub cancelling: bool,
}

/// `useTasks` (:29): the running/queued list the status bar shows.
#[derive(Default)]
pub struct Tasks {
    pub list: Vec<Task>,
}

/// `DONE_LINGER_MS` (:31): a finished task leaves the bar 600 ms later.
pub const DONE_LINGER_MS: f64 = 600.0;

impl Tasks {
    /// `upsertTask` (:38-56): a known id updates in place (progress after a Cancel keeps
    /// saying "Cancelling…"); a new id is appended while running; a finished unknown task
    /// stores nothing.
    pub fn upsert(
        &mut self,
        id: &str,
        title: &str,
        message: Option<String>,
        fraction: Option<f64>,
        done: bool,
        now: f64,
    ) {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            if t.cancelling {
                t.done = done;
                t.fraction = fraction;
                return;
            }
            t.title = title.to_string();
            t.message = message;
            t.fraction = fraction;
            t.done = done;
            return;
        }
        if done {
            return;
        }
        self.list.push(Task {
            id: id.to_string(),
            title: title.to_string(),
            message,
            fraction,
            done: false,
            started_at: (now * 1000.0) as i64,
            uncancellable: None,
            cancelling: false,
        });
    }

    pub fn remove(&mut self, id: &str) {
        self.list.retain(|t| t.id != id);
    }

    /// `canCancel(t)` (tasks.ts:63-65): the shell's tasks are always cancellable while
    /// running, so `cancel` is implicit.
    pub fn can_cancel(&self, t: &Task) -> bool {
        !t.done && !t.cancelling
    }

    /// `cancelTask(id)` (:68-75): mark cancelling, message becomes "Cancelling…".
    pub fn cancel(&mut self, id: &str) -> bool {
        let Some(idx) = self.list.iter().position(|t| t.id == id) else { return false };
        if self.list[idx].done || self.list[idx].cancelling {
            return false;
        }
        self.list[idx].cancelling = true;
        self.list[idx].message = Some("Cancelling\u{2026}".to_string());
        true
    }

    /// `TaskStatus`'s current pick (StatusBar.tsx:96): the LAST task that is not done and not
    /// queued/cancelling, else the last running task, else the last task overall (a finished
    /// one still lingers 600 ms before `removeTask`).
    pub fn current(&self) -> Option<&Task> {
        let running: Vec<&Task> = self.list.iter().filter(|t| !t.done).collect();
        running.iter().rev().find(|t| !t.cancelling).copied().or_else(|| running.last().copied()).or(self.list.last())
    }

    /// The "+N" overflow (StatusBar.tsx:98,117): running tasks minus the shown one.
    pub fn more(&self) -> usize {
        self.list.iter().filter(|t| !t.done).count().saturating_sub(1)
    }
}

/// The Cancel link's tooltip (StatusBar.tsx:78): `tx\`Cancel ${t.title}\``.
pub fn cancel_task_tooltip(title: &str) -> String {
    format!("Cancel {title}")
}

/// The task button's aria-label (StatusBar.tsx:104): `tx\`Background tasks: ${title}\``.
pub fn tasks_aria_label(title: &str) -> String {
    format!("Background tasks: {title}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ns() -> ide_core::settings::NotificationSettings {
        ide_core::settings::NotificationSettings::default()
    }

    #[test]
    fn w8_push_rejected_classification() {
        // remoteUi.tsx:866-876: a rejected push titles "Push rejected" with git's raw body;
        // other push failures keep "Push failed" (ops.ts:258 "{done} failed").
        assert!(push_rejected_message("remote rejected main -> main [rejected] (non-fast-forward)"));
        assert!(push_rejected_message("error: failed to push some refs ... fetch first"));
        assert!(push_rejected_message("! [rejected] tag v1 -> v1 (already exists)"));
        assert!(!push_rejected_message("fatal: unable to access 'https://x/'"));
        assert!(!push_rejected_message("error: RPC failed; curl 56"));
        assert_eq!(PUSH_REJECTED, "Push rejected");
        assert_eq!(op_failed("Push"), "Push failed");
    }

    #[test]
    fn w8_commit_templates_plural_and_summary() {
        // changeOps.tsx:88-103 verbatim, including the ": first line" suffix (firstLine is
        // the whole first non-blank line, changeOps.tsx:20-27 - it does NOT split on ":").
        assert_eq!(commit_success(1, "proof: first\n\nbody", false, 1), "1 file committed: proof: first");
        assert_eq!(commit_success(2, "proof: first commit", false, 1), "2 files committed: proof: first commit");
        assert_eq!(commit_success(1, "one", true, 1), "1 file amended: one");
        assert_eq!(commit_success(3, "three", true, 1), "3 files amended: three");
        // The `: summary` suffix applies to every branch, multi-repo included
        // (changeOps.tsx:103 `summary ? \`${done}: ${summary}\` : done`).
        assert_eq!(commit_success(1, "x", false, 2), "1 file committed in 2 repositories: x");
        assert_eq!(commit_success(4, "x", true, 2), "4 files amended in 2 repositories: x");
        // firstLine skips blank lines (changeOps.tsx:20-27).
        assert_eq!(commit_success(1, "\n\n   spaced  \n rest", false, 1), "1 file committed: spaced");
        // A message that is only whitespace has no ": summary" part.
        assert_eq!(commit_success(5, "   \n  ", false, 1), "5 files committed");
        assert_eq!(first_line("a\nb"), "a");
        assert_eq!(files_text(1), "1 file");
        assert_eq!(files_text(0), "0 files");
        assert_eq!(commits_text(1), "1 commit");
        assert_eq!(commits_text(7), "7 commits");
    }

    #[test]
    fn w8_remote_title_pairs_and_templates() {
        // ops.ts:117-128.
        assert_eq!(remote_titles("fetch"), ("Fetching", "Fetch"));
        assert_eq!(remote_titles("pull"), ("Updating project", "Update"));
        assert_eq!(remote_titles("resetToUpstream"), ("Updating project", "Update"));
        assert_eq!(remote_titles("pullFrom"), ("Pulling", "Pull"));
        assert_eq!(remote_titles("push"), ("Pushing", "Push"));
        assert_eq!(remote_titles("deleteBranch"), ("Deleting remote branch", "Delete remote branch"));
        assert_eq!(remote_titles("updateBranch"), ("Updating branch", "Update"));
        assert_eq!(remote_titles("deleteRemoteTag"), ("Deleting remote tag", "Delete remote tag"));
        // ops.ts:180 / 239 / 242 / 262 / 315-316 / 350 / 321.
        assert_eq!(progress_title("Fetching"), "Fetching\u{2026}");
        assert_eq!(pushed_tag("v1.0", "origin"), "Pushed tag v1.0 to origin");
        assert_eq!(pushed_title(1, "origin/main"), "Pushed 1 commit to origin/main");
        assert_eq!(pushed_title(3, "origin/main"), "Pushed 3 commits to origin/main");
        assert_eq!(remote_success_generic("Fetch"), "Fetch successful");
        assert_eq!(op_failed("Commit"), "Commit failed");
        assert_eq!(op_failed("Checkout feature"), "Checkout feature failed");
        assert_eq!(update_result(1, 1), "1 file updated in 1 commit");
        assert_eq!(update_result(4, 2), "4 files updated in 2 commits");
        assert_eq!(ALL_UP_TO_DATE, "All files are up-to-date");
        assert_eq!(ANOTHER_REMOTE_BUSY, "Another remote operation is in progress");
        assert_eq!(ANOTHER_GIT_BUSY, "Another Git operation is in progress");
    }

    #[test]
    fn w8_branch_operation_templates() {
        // branchOps.ts:152,141,99,191,272,241,252,346,398,502,511-513,569.
        assert_eq!(checked_out("main"), "Checked out main");
        assert_eq!(checked_out_detached("abc123"), "Checked out abc123 (detached HEAD)");
        assert_eq!(checked_out_with_conflicts("Checked out x"), "Checked out x, with conflicts");
        assert_eq!(created_branch("hot", true), "Created and checked out hot");
        assert_eq!(created_branch("hot", false), "Created branch hot");
        assert_eq!(renamed_branch("a", "b"), "Renamed branch a to b");
        assert_eq!(merged_into("feature", "main"), "Merged feature into main");
        assert_eq!(rebased_onto("main", "feature"), "Rebased main onto feature");
        assert_eq!(deleted_branch("old"), "Deleted branch old");
        assert_eq!(deleted_branch_key("old"), "vcs.deleted.old");
        assert_eq!(deleted_tag("v1"), "Deleted tag v1");
        assert_eq!(deleted_tag_key("v1"), "vcs.deletedTag.v1");
        assert_eq!(UNMERGED_DISCARDED, "Unmerged commits were discarded");
        assert_eq!(no_tracked_branch("x"), "Branch 'x' has no tracked branch");
        assert_eq!(in_repos(3, 3), "in 3 repositories");
        assert_eq!(in_repos(2, 3), "in 2 of 3 repositories");
        assert_eq!(repos_summary("Checked out main", 1, 3), "Checked out main in 1 of 3 repositories");
        // branchOps.ts:110-111.
        assert_eq!(UNTRACKED_PREVENT_CHECKOUT, "Untracked files prevent checkout");
        assert_eq!(
            untracked_prevent_checkout_body(&["a.txt".into(), "b.txt".into()]),
            "The following untracked working tree files would be overwritten by checkout:\na.txt\nb.txt\nPlease move or remove them before you switch branches."
        );
    }

    #[test]
    fn w8_change_ops_templates() {
        // CommitView.tsx:234,240 / changeOps.tsx:300,304,201,224,33,42,50.
        assert_eq!(stage_files(3), "Stage 3 files");
        assert_eq!(unstage_files(1), "Unstage 1 files");
        assert_eq!(op_failed(&stage_files(3)), "Stage 3 files failed");
        assert_eq!(add_files(1), "Add 1 file to Git");
        assert_eq!(add_files(2), "Add 2 files to Git");
        assert_eq!(rolled_back(1), "Rolled back 1 file");
        assert_eq!(rolled_back(9), "Rolled back 9 files");
        assert_eq!(NOTHING_TO_ROLLBACK, "No changes to roll back");
        assert_eq!(NOTHING_TO_ADD, "Nothing to add: the files are already under version control");
        assert_eq!(COMMIT_MESSAGE_EMPTY, "Commit message is empty");
        assert_eq!(NO_CHANGES_SELECTED, "No changes selected for commit");
        assert_eq!(RESOLVE_BEFORE_COMMIT, "Resolve merge conflicts before committing");
        // changeOps.tsx:318-322, 389-396, 502-503 (stash family).
        assert_eq!(STASH_SUCCESS, "Changes stashed");
        assert_eq!(unstash_titles(0, false, None), ("Apply stash@{0}".into(), "Applied stash@{0}".into()));
        assert_eq!(unstash_titles(2, true, None), ("Pop stash@{2}".into(), "Unstashed stash@{2}".into()));
        assert_eq!(
            unstash_titles(1, false, Some("nb")),
            ("Unstash stash@{1} as branch nb".into(), "Unstashed stash@{1} on branch nb".into())
        );
        assert_eq!(drop_stash(1), ("Drop stash@{1}".into(), "Dropped stash@{1}".into()));
    }

    #[test]
    fn w8_operations_templates() {
        // operations.tsx:35-49, 81-84, 126-147, 161, 165-198.
        assert_eq!(control_label("rebase", "continue"), "Continue Rebase");
        assert_eq!(control_label("cherry-pick", "abort"), "Abort Cherry-Pick");
        assert_eq!(control_label("am", "abort"), "Abort Patch Application");
        assert_eq!(control_label("merge", "skip"), "Skip Commit");
        assert_eq!(control_progress("rebase", "continue"), "Continuing rebase");
        assert_eq!(control_progress("am", "abort"), "Aborting patch application");
        assert_eq!(control_success("cherry-pick", "continue"), "Cherry-pick continued");
        assert_eq!(control_success("merge", "abort"), "Merge aborted");
        assert_eq!(control_success("rebase", "skip"), "Commit skipped");
        assert_eq!(none_in_progress(Some("rebase")), "No rebase in progress");
        assert_eq!(none_in_progress(Some("am")), "No patch application in progress");
        assert_eq!(none_in_progress(None), "No merge, rebase, cherry-pick or revert in progress");
        assert_eq!(RESOLVE_BEFORE_CONTINUE, "Resolve all conflicts before continuing");
        assert_eq!(in_progress_label("cherry-pick"), "Cherry-pick in progress");
        assert_eq!(operation_title("rebase", None), "Rebasing");
        assert_eq!(operation_title("merge", Some("feature")), "Merging feature");
        assert_eq!(operation_title("am", Some("main")), "Applying patches to main");
        // operations.tsx:271-311 (cherry-pick / revert labels use IDEA's curly quotes).
        assert_eq!(commit_label("1a2b3c4d", "Fix it"), "1a2b3c4d \u{201c}Fix it\u{201d}");
        assert_eq!(cherry_pick_label(3, "x", "y"), "3 commits");
        // operations.tsx:346, 427/456; gitMenuDialogs.tsx:789.
        assert_eq!(reset_success("main", "abc12345", "mixed"), "Reset main to abc12345 (mixed)");
        assert_eq!(created_tag("v2", None), "Created tag v2");
        assert_eq!(created_tag("v2", Some("1a2b3c4d")), "Created tag v2 on 1a2b3c4d");
        assert_eq!(created_worktree("/tmp/wt"), "Created worktree at /tmp/wt");
    }

    #[test]
    fn w8_conflicts_templates() {
        // index.ts:148-153, 180-215.
        assert_eq!(conflicts_body(&["a.rs".to_string()]), "1 file has conflicts: a.rs");
        assert_eq!(conflicts_body(&["a".to_string(), "b".to_string()]), "2 files have conflicts: a, b");
        assert_eq!(
            conflicts_body(&(0..5).map(|i| format!("f{i}")).collect::<Vec<_>>()),
            "5 files have conflicts: f0, f1, f2\u{2026}"
        );
        assert_eq!(VCS_CONFLICTS_KEY, "vcs.conflicts");
        assert_eq!(MERGE_CONFLICTS, "Merge conflicts");
        assert_eq!(ALL_CONFLICTS_RESOLVED, "All conflicts resolved");
    }

    #[test]
    fn w8_editor_and_backend_templates() {
        // StatusItems.tsx:229, 278-281; fileAttributes.ts:13-17, 28.
        assert_eq!(CANNOT_CHANGE_LINE_SEPARATORS, "Cannot change line separators");
        assert_eq!(cannot_reload_or_convert(true), "Cannot reload with encoding");
        assert_eq!(cannot_reload_or_convert(false), "Cannot convert encoding");
        assert_eq!(cannot_make_writable("a.rs", true), "Cannot make a.rs writable");
        assert_eq!(cannot_make_writable("a.rs", false), "Cannot make a.rs read-only");
        let q = read_only_question("a.rs", true);
        assert_eq!(
            (q.title, q.message.as_str(), q.confirm),
            ("Make File Writable", "'a.rs' is read-only. Make it writable?", "Make Writable")
        );
        let q = read_only_question("b.rs", false);
        assert_eq!(
            (q.title, q.message.as_str(), q.confirm),
            ("Make File Read-only", "Make 'b.rs' read-only?", "Make Read-only")
        );
        // documents.rs:929-937 and windows.rs:947-956 (backend emitters).
        assert_eq!(changed_on_disk("main.rs"), "main.rs changed on disk");
        assert_eq!(
            changed_on_disk_body("E:/r/main.rs"),
            "E:/r/main.rs was modified externally but has unsaved changes in the editor. Saving will overwrite the external changes."
        );
        assert_eq!(CANNOT_OPEN_PATH, "Cannot open path");
        assert_eq!(cannot_open_path_body("a\nb"), "The path does not exist:\na\nb");
    }

    #[test]
    fn w8_progress_fraction_parses_git_percent() {
        // model.ts:125-130: /(\d{1,3})%/ ; out-of-range and absent → null.
        assert_eq!(progress_fraction("Receiving objects:  45% (9/20)"), Some(0.45));
        assert_eq!(progress_fraction("Resolving deltas: 100% (5/5)"), Some(1.0));
        assert_eq!(progress_fraction("Receiving objects: 4% (1/20)"), Some(0.04));
        assert_eq!(progress_fraction("Counting objects: 1234%"), None);
        assert_eq!(progress_fraction("no percent here"), None);
        assert_eq!(progress_fraction(""), None);
    }

    #[test]
    fn w8_badge_and_stack_constants() {
        // ToolWindows.tsx:377-383 badge rule; Notifications.module.css geometry.
        assert_eq!(badge_text(0), None);
        assert_eq!(badge_text(1), Some("1".to_string()));
        assert_eq!(badge_text(99), Some("99".to_string()));
        assert_eq!(badge_text(100), Some("99+".to_string()));
        assert_eq!((MAX_BALLOONS, MAX_HISTORY), (3, 200));
        assert_eq!(STACK_RIGHT, 78.0);
        assert_eq!(STACK_BOTTOM_OFFSET, 16.0);
        assert_eq!(TOAST_WIDTH, 340.0);
        assert_eq!((TOAST_PAD_L, TOAST_PAD_R, TOAST_GAP, TOAST_ICON), (14.0, 34.0, 10.0, 16.0));
        assert_eq!(DONT_SHOW_AGAIN, "Don't Show Again");
        // notificationStore.ts:112 + :118.
        assert_eq!(
            (BALLOON_TIMEOUT_INFO, BALLOON_TIMEOUT_WARNING, STICKY_BALLOON_TIMEOUT),
            (10000.0, 10000.0, 300000.0)
        );
        // Groups verbatim (:31-41).
        assert_eq!(GROUPS.len(), 9);
        assert_eq!(GROUPS[2], ("vcs", "Version Control"));
        assert_eq!(GROUPS[8], ("distractionFree", "Distraction Free Mode"));
        assert_eq!(group_title("updates"), "IDE Updates");
        assert_eq!(group_title("custom.plugin"), "custom.plugin");
    }

    #[test]
    fn w8_balloon_timeout_matrix() {
        // :121-124: non-sticky per level (error falls back to info's 10s here because a
        // plain error is sticky by default at notify() time); sticky+logged = 5 min;
        // sticky + unlogged = never.
        assert_eq!(balloon_timeout(Level::Info, false, true), Some(10000.0));
        assert_eq!(balloon_timeout(Level::Warning, false, false), Some(10000.0));
        assert_eq!(balloon_timeout(Level::Error, false, true), Some(10000.0));
        assert_eq!(balloon_timeout(Level::Error, true, true), Some(300000.0));
        assert_eq!(balloon_timeout(Level::Error, true, false), None);
    }

    #[test]
    fn w8_group_of_and_suppress_rules() {
        // :79-84.
        assert_eq!(group_of(Some("vcs"), None), "vcs");
        assert_eq!(group_of(None, Some("app.update.check")), "updates");
        assert_eq!(group_of(None, Some("lsp:rust-analyzer")), "lsp");
        assert_eq!(group_of(None, Some("vcs.remote")), "system");
        assert_eq!(group_of(None, None), "system");
        // :60-63: errors never offer Don't Show Again; a "none" group never offers it.
        let mut n = ns();
        assert!(can_suppress(Level::Info, prefs(&n, "vcs")));
        assert!(!can_suppress(Level::Error, prefs(&n, "vcs")));
        n.groups
            .insert("vcs".into(), ide_core::settings::NotificationGroupSettings { display: "none".into(), log: true });
        assert!(!can_suppress(Level::Info, prefs(&n, "vcs")));
        assert_eq!(prefs(&n, "vcs").display, Display::None);
        assert!(prefs(&n, "vcs").log);
        // balloons=false → no popups anywhere.
        let mut off = ns();
        off.balloons = false;
        let p = prefs(&off, "system");
        assert!(!p.balloons && p.log && p.display == Display::Balloon);
        // :116 sticky display.
        let mut st = ns();
        st.groups.insert(
            "tools".into(),
            ide_core::settings::NotificationGroupSettings { display: "sticky".into(), log: false },
        );
        assert_eq!(prefs(&st, "tools").display, Display::Sticky);
        assert!(!prefs(&st, "tools").log);
    }

    #[test]
    fn w8_notify_store_rules() {
        let mut st = Store::default();
        let n = ns();
        // read starts false, balloon true, group inferred (:133-149).
        let a = st.notify(&n, Request::vcs(Level::Info, "1 file committed: x")).unwrap();
        assert_eq!(a, 1);
        assert_eq!(st.items.len(), 1);
        assert!(!st.items[0].read && st.items[0].balloon && st.items[0].logged);
        assert_eq!(st.items[0].group, "vcs");
        assert_eq!(st.unread(), 1);
        // Errors are sticky by default (:133) and stay until dismissed (:112).
        let b = st.notify(&n, Request::vcs(Level::Error, "Fetch failed").body("fatal: boom")).unwrap();
        assert!(st.items[0].sticky);
        assert_eq!(st.balloons()[0].id, b, "newest first");
        assert_eq!(balloon_timeout(st.items[0].level, st.items[0].sticky, st.items[0].logged), Some(300000.0));
        // Same key replaces the older item (:151-154).
        let c = st.notify(&n, Request::vcs(Level::Info, "Fetching\u{2026}").key("vcs.remote").sticky(true)).unwrap();
        st.notify(&n, Request::vcs(Level::Info, "Fetch successful").key("vcs.remote")).unwrap();
        assert_eq!(st.items.iter().filter(|x| x.key.as_deref() == Some("vcs.remote")).count(), 1);
        assert_eq!(st.items[0].id, c + 1);
        assert_eq!(st.items.iter().filter(|x| x.id == c).count(), 0);
        assert_eq!(st.items.len(), 3, "info a + error b + remote success");
        // MAX_HISTORY: the oldest drop off (:125,153).
        for i in 0..250 {
            st.notify(&n, Request::new(Level::Info, format!("m{i}")));
        }
        assert_eq!(st.items.len(), MAX_HISTORY);
        assert_eq!(st.items[0].title, "m249");
    }

    #[test]
    fn w8_dismiss_expire_and_drop_paths() {
        let mut st = Store::default();
        // Not ballooned but logged → the item exists with balloon=false (:132).
        let mut off = ns();
        off.balloons = false;
        let id = st.notify(&off, Request::vcs(Level::Info, "logged only")).unwrap();
        assert_eq!(st.items.len(), 1);
        assert!(!st.items[0].balloon && st.items[0].logged);
        assert_eq!(st.balloons().len(), 0);
        // Neither shown nor listed → dropped entirely (:132-135).
        let mut none = ns();
        none.groups
            .insert("vcs".into(), ide_core::settings::NotificationGroupSettings { display: "none".into(), log: false });
        assert_eq!(st.notify(&none, Request::vcs(Level::Info, "gone")), None);
        assert_eq!(st.items.len(), 1);
        // dismissBalloon: logged → stays unread (:159-164).
        st.dismiss_balloon(id);
        assert_eq!(st.items.len(), 1);
        assert!(!st.items[0].balloon && !st.items[0].read);
        // unlogged → removed
        let mut st2 = Store::default();
        let id2 = st2.notify(&ns(), Request::new(Level::Info, "balloon only")).unwrap();
        let mut only_balloon = ns();
        only_balloon.groups.insert(
            "system".into(),
            ide_core::settings::NotificationGroupSettings { display: "balloon".into(), log: false },
        );
        st2.items[0].logged = false;
        st2.dismiss_balloon(id2);
        assert!(st2.items.is_empty());
        // expire(key) hides the balloon only; the item stays unread in history.
        let mut st3 = Store::default();
        let id3 = st3.notify(&ns(), Request::vcs(Level::Info, "x").key("vcs.remote")).unwrap();
        st3.expire("vcs.remote");
        assert_eq!(st3.items.len(), 1);
        assert!(!st3.items[0].balloon && !st3.items[0].read);
        assert_eq!(st3.items[0].id, id3);
        // mark_all_read drops the unlogged items and clears the badge (:186-193).
        let mut st4 = Store::default();
        st4.notify(&ns(), Request::vcs(Level::Info, "one")).unwrap();
        st4.notify(&off, Request::vcs(Level::Info, "logged")).unwrap();
        st4.mark_all_read();
        assert_eq!(st4.items.len(), 2);
        assert!(st4.items.iter().all(|x| x.read && !x.balloon));
        assert_eq!(st4.unread(), 0);
        // clear_project keeps only "updates" (:181-184).
        let mut st5 = Store::default();
        st5.notify(&ns(), Request::new(Level::Info, "sys")).unwrap();
        st5.notify(&ns(), Request::new(Level::Info, "upd").key("app.update.available")).unwrap();
        st5.clear_project();
        assert_eq!(st5.items.len(), 1);
        assert_eq!(st5.items[0].group, "updates");
        // remove/clear (:173-179).
        let id = st5.items[0].id;
        st5.remove(id);
        assert!(st5.items.is_empty());
    }

    #[test]
    fn w8_suppress_group_persists_and_retires_balloons() {
        // suppressGroup (:65-77) + the settings page's "defaults are not stored" rule
        // (behavior.tsx:530-537).
        let mut groups = BTreeMap::new();
        groups.insert(
            "tools".to_string(),
            ide_core::settings::NotificationGroupSettings { display: "balloon".into(), log: true },
        );
        let v = suppress_group_map(&groups, "vcs");
        assert_eq!(v, serde_json::json!({ "vcs": { "display": "none", "log": true } }), "default entries pruned");
        groups.insert(
            "lsp".to_string(),
            ide_core::settings::NotificationGroupSettings { display: "none".into(), log: false },
        );
        let v = suppress_group_map(&groups, "vcs");
        assert_eq!(
            v,
            serde_json::json!({ "lsp": { "display": "none", "log": false }, "vcs": { "display": "none", "log": true } })
        );
        // The store side: that group's balloons retire, other groups keep theirs.
        let mut st = Store::default();
        let a = st.notify(&ns(), Request::vcs(Level::Info, "vcs one")).unwrap();
        st.notify(&ns(), Request::new(Level::Info, "system one")).unwrap();
        st.suppress_group("vcs");
        assert_eq!(st.items.len(), 2);
        assert!(!st.items.iter().find(|x| x.id == a).unwrap().balloon);
        assert!(st.items.iter().find(|x| x.group == "system").unwrap().balloon);
        // With popups off for the group, the next notify is logged-but-not-ballooned.
        let mut n = ns();
        n.groups
            .insert("vcs".into(), ide_core::settings::NotificationGroupSettings { display: "none".into(), log: true });
        let id = st.notify(&n, Request::vcs(Level::Info, "silent")).unwrap();
        assert_eq!(st.balloons().iter().filter(|b| b.id == id).count(), 0);
        assert_eq!(st.logged().iter().filter(|b| b.id == id).count(), 1);
    }

    #[test]
    fn w8_dont_show_again_action_shape() {
        // notificationActions (Notifications.tsx:46-50): own actions first, then DSA —
        // and NEVER for an error.
        let own = vec![Action::runs("Restore", "vcs.restore")];
        let mut st = Store::default();
        st.notify(&ns(), Request::vcs(Level::Info, "Deleted branch old").actions(own.clone())).unwrap();
        let item = &st.items[0];
        assert!(can_suppress(item.level, prefs(&ns(), &item.group)), "an info vcs item offers it");
        let shown = shown_actions(item, &ns());
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0].label, "Restore");
        assert_eq!(shown[1].label, DONT_SHOW_AGAIN);
        assert_eq!(shown[1].run, ActionRun::DontShowAgain { group: "vcs".into() });
        // errors: own actions only (:48 + the rule in notificationStore.ts:60-63)
        let mut e = Store::default();
        e.notify(&ns(), Request::vcs(Level::Error, "Fetch failed").body("boom").action(Action::dismiss("Retry")))
            .unwrap();
        let shown = shown_actions(&e.items[0], &ns());
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].label, "Retry");
    }

    #[test]
    fn w8_history_persists_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut st = Store::default();
        st.notify(&ns(), Request::vcs(Level::Info, "2 files committed: x")).unwrap();
        st.notify(&ns(), Request::vcs(Level::Error, "Push failed").body("fatal: bad remote").key(KEY_REMOTE)).unwrap();
        save_history(dir.path(), &st);
        let back = load_history(dir.path());
        assert_eq!(back.items.len(), 2);
        assert_eq!(back.items[0].title, "Push failed");
        assert_eq!(back.items[0].level, Level::Error);
        assert_eq!(back.items[0].body.as_deref(), Some("fatal: bad remote"));
        assert_eq!(back.items[0].key.as_deref(), Some("vcs.remote"));
        assert!(back.items[0].sticky && !back.items[0].read);
        // The sequence keeps counting after a reload.
        let mut back = back;
        let id = back.notify(&ns(), Request::new(Level::Info, "after reload")).unwrap();
        assert!(id > 2);
        // A corrupt/absent file yields an empty store, never a panic.
        assert_eq!(load_history(std::path::Path::new("Z:\\definitely-not-here")).items.len(), 0);
    }

    #[test]
    fn w8_time_label_is_hhmm_24h() {
        // Notifications.tsx:20-23 (local 24h zero-padded). Hotfix 11: seam-injected offset
        // (single source `log::clock_at`); the old hardcoded +08:00 basis now lives as the
        // explicit 28 800 case — verbatim literals kept, so the assertion still has teeth.
        assert_eq!(Store::time_label_at(0, 28_800), "08:00");
        assert_eq!(Store::time_label_at(8 * 3600 * 1000, 28_800), "16:00");
        assert_eq!(Store::time_label_at((16 * 3600 + 5 * 60) * 1000, 28_800), "00:05");
        // UTC-frame anchor: the same instants at offset 0 read the raw UTC HH:MM.
        assert_eq!(Store::time_label_at(8 * 3600 * 1000, 0), "08:00");
        assert_eq!(Store::time_label_at((16 * 3600 + 5 * 60) * 1000, 0), "16:05");
        // The live wrapper equals the seam at the machine's offset (zone-agnostic: no flake
        // on the runner's own zone, per lessons §4-16).
        let ms = 1_700_000_123_456;
        let live = Store::time_label(ms);
        assert_eq!(live, Store::time_label_at(ms, crate::log::local_offset_secs()));
        assert!(live.len() == 5 && live.as_bytes()[2] == b':', "meta HH:MM: {live}");
    }

    /// hf11 seam: negative/next-day wraps on the shared `clock_at` floor.
    #[test]
    fn h11_time_label_at_wraps_across_utc_days() {
        assert_eq!(Store::time_label_at(0, 0), "00:00");
        assert_eq!(Store::time_label_at(0, -2 * 3600), "22:00"); // previous UTC day, still HH:MM
        // 20:59:30 UTC + 08:00 = 04:59:30 next day (seconds dropped with the minute floor).
        assert_eq!(Store::time_label_at((20 * 3600 + 59 * 60 + 30) * 1000, 28_800), "04:59");
    }

    #[test]
    fn w8_stack_orders_newest_last_and_caps_at_three() {
        // Notifications.tsx:108-111: newest-first, slice(0,3), .reverse() → newest at the
        // BOTTOM of the stack; the 4th balloon is not shown but stays in history.
        let mut st = Store::default();
        for i in 0..4 {
            st.notify(&ns(), Request::new(Level::Info, format!("n{i}"))).unwrap();
        }
        let b = st.balloons();
        assert_eq!(b.len(), MAX_BALLOONS);
        assert_eq!(b[0].title, "n3");
        assert_eq!(b[2].title, "n1");
        assert_eq!(st.logged().len(), 4, "the hidden one is still history");
    }

    #[test]
    fn w8_level_a11y_and_serde_shape() {
        assert_eq!(Level::Error.a11y_role(), "alert");
        assert_eq!(Level::Info.a11y_role(), "status");
        assert_eq!(serde_json::to_value(Level::Warning).unwrap(), serde_json::json!("warning"));
        assert_eq!(serde_json::from_str::<Level>("\"info\"").unwrap(), Level::Info);
        let a = Action { label: DONT_SHOW_AGAIN.into(), run: ActionRun::DontShowAgain { group: "vcs".into() } };
        let j = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Action>(&j).unwrap(), a);
    }

    /// W10 (G13): the two remove confirmations + the guard text, verbatim.
    #[test]
    fn w10_worktree_confirm_templates() {
        assert_eq!(remove_worktree_message("E:/r/wt-x"), "Remove the worktree at E:/r/wt-x? Its folder is deleted.");
        assert_eq!(
            force_remove_worktree_message("fatal: 'E:/r/wt-x' contains modified or untracked files"),
            "fatal: 'E:/r/wt-x' contains modified or untracked files\n\nRemove it anyway, discarding its changes?"
        );
        assert_eq!(CANNOT_REMOVE_CONTAINING_PROJECT, "Cannot remove a worktree containing the open project.");
        assert_eq!(created_worktree("E:/r/wt-x"), "Created worktree at E:/r/wt-x");
    }

    /// W10 (G14): the conflict banner suffix is the U+00B7 form built OUTSIDE the tx call;
    /// plurals are separate texts; the merge editor's confirm/placeholder texts verbatim.
    #[test]
    fn w10_conflict_templates() {
        assert_eq!(NO_MERGE_CONFLICTS, "No merge conflicts");
        assert_eq!(accept_yours_for("a.txt"), "Accept yours for a.txt");
        assert_eq!(accept_theirs_for("a.txt"), "Accept theirs for a.txt");
        assert_eq!(file_resolved("a.txt"), "a.txt resolved");
        assert_eq!(resolve_file("a.txt"), "Resolve a.txt");
        assert_eq!(resolved_staged("a.txt"), "a.txt: conflicts resolved");
        assert_eq!(conflict_files_header(0), "All conflicts resolved");
        assert_eq!(conflict_files_header(1), "1 file with conflicts");
        assert_eq!(conflict_files_header(3), "3 files with conflicts");
        assert_eq!(banner_conflict_suffix(1), " \u{00b7} 1 conflict");
        assert_eq!(banner_conflict_suffix(4), " \u{00b7} 4 conflicts");
        assert_eq!(COMMIT_TO_CONCLUDE_SUFFIX, " \u{00b7} commit to conclude");
        assert_eq!(merge_status_text(0, 0), "All changes processed");
        assert_eq!(merge_status_text(1, 0), "1 change left");
        assert_eq!(merge_status_text(3, 0), "3 changes left");
        assert_eq!(merge_status_text(1, 1), "1 change left, 1 conflict");
        assert_eq!(merge_status_text(2, 3), "2 changes left, 3 conflicts");
        assert_eq!(
            unresolved_apply_message(1),
            "1 change is unresolved and keeps the base text. Save and mark the file as resolved anyway?"
        );
        assert_eq!(
            unresolved_apply_message(2),
            "2 changes are unresolved and keep the base text. Save and mark the file as resolved anyway?"
        );
        assert_eq!(
            RESULT_CHANGED_DISCARD,
            "The result was changed. Discard the changes and take this version as it is?"
        );
        assert_eq!(CANCEL_MERGE_MESSAGE, "Exit without applying the changes made in the result?");
        assert_eq!(resolved_and_staged("a.txt"), "a.txt has been resolved and staged.");
        assert_eq!(FILE_HAS_CONFLICTS, "File has unresolved merge conflicts");
        assert_eq!(RESOLVE_CONFLICTS_ELL, "Resolve conflicts\u{2026}");
        assert_eq!(CARET_NOT_IN_CONFLICT, "The caret is not inside a conflict");
        assert_eq!(DISCARD_CHANGES, "Discard Changes");
    }

    /// hotfix-6 (D-73): the three delete-confirm texts, verbatim from branchOps.ts.
    #[test]
    fn h6_delete_confirm_templates() {
        assert_eq!(short_remote_name("origin/feature"), "feature");
        assert_eq!(short_remote_name("feature"), "feature");
        assert_eq!(
            delete_remote_branch_message("origin/feature"),
            "Delete branch 'feature' on the remote? The remote-tracking branch 'origin/feature' is removed as well."
        );
        assert_eq!(
            delete_remote_branches_message(&["origin/a".to_string(), "origin/b".to_string(), "origin/c".to_string()]),
            "Delete the 3 branches 'a', 'b', 'c' on the remote? The remote-tracking branches are removed as well."
        );
        assert_eq!(
            branch_held_worktree_message("topic", "E:/r/shop-wt/topic"),
            "Branch 'topic' is checked out in the worktree at E:/r/shop-wt/topic.\nDelete the worktree and the branch? Its folder is deleted."
        );
        assert_eq!(
            delete_in_repos_message("topic", 3),
            "Delete branch 'topic' in 3 repositories? Unmerged commits are discarded."
        );
        assert_eq!(delete_in_repos_message("topic", 1), "Delete branch 'topic' in 1 repositories? Unmerged commits are discarded.");
    }
}
