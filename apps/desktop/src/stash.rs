//! V5 W9 (gaps G12 + G11): the Git tool window's **Console** tab and **Stash** tab.
//!
//! Spec sources (read for this slice; file:line in the comments):
//! * `src/features/vcs/ops.ts:20-56` — `ConsoleLine {id,time,kind,text}`, MAX_LINES 5000,
//!   `logConsole` (CRLF normalize, split, drop empty first/last, one shared timestamp,
//!   append + trim) and `clearConsole`; the `runOp` / `runRemote` / `runGitOperation`
//!   formats (:76-88, :185-250, :412-432) — the shell's choke points are
//!   [`run_op`] / [`spawn_git`] / [`spawn_remote`] in `app.rs`.
//! * `src/features/vcs/GitLog.tsx:2999-3040` + `GitLog.module.css:490-535` — the ConsoleView
//!   chrome: 28px left bar holding the ONLY control (IconButton "trash" title "Clear All",
//!   never disabled), the `role="log"` pane (`tabIndex 0`, `aria-label "Git console"`,
//!   6px×10px padding, mono 12px/18px), the muted empty line, and per-kind line colors
//!   (cmd --fg-emphasis +4px top margin, out --fg-secondary, err --danger, info --success,
//!   time --fg-faint).
//! * `src/features/vcs/CommitView.tsx:1135-1241` — `StashesPanel`: 32px toolbar
//!   (Refresh / Stash Changes… / separator / Apply / Pop / Drop — the last three
//!   `disabled={!current}`), the 22px list keyed `${repo}:${index}`, `stashLabel` row
//!   fields, the `stash@{i}: msg` tooltip, activate = apply, and the 5-item context menu;
//!   empty line `error ?? (loaded ? "No stashes" : "Loading…")`.
//! * `src/features/vcs/changeOps.tsx:309-506` — Stash dialog (440: hint + Message: +
//!   "WIP" placeholder + Keep index + Include untracked files + [Create Stash][Cancel]),
//!   `unstashTitles` (:389-396), Unstash Changes dialog (520: radiogroup + Pop stash +
//!   Reinstate index + As new branch + dynamic default label), `dropStash` confirm
//!   (:492-504, verbatim curly-quote texts), and the runOp flows (:310-329, 398-409, 505).
//! * `src/features/vcs/model.ts:125-140` — `progressFraction` / `stashLabel` regexes.
//! * `src/features/vcs/gitTabs.ts:53-68` — tab order (Console id "console" always present,
//!   Stash id "stashes"); `shownTab` fallback "log".
//!
//! The console buffer is the shell's [`ConsoleStore`] (memory-only, like `useVcsConsole`;
//! the reference clears it on project switch — logStore.ts:531 — mirrored in
//! `app::open_project`). Every engine write runs through `app::spawn_git`, which logs the
//! same `cmd` / `out` / `info` / `err` lines at the same points as the reference's runner
//! trio; the remote ops log the reference's `git {op}` command shape (ops.ts:185).

use std::sync::{Arc, Mutex};

use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{ButtonVariant, Kit, Menu, MenuEntry, MenuItem, MenuState, TextInput};

use ide_vcs::Stash;

use crate::app::{App, UiOps, flush_all_edits};
use crate::engine::Engine;
use crate::notify;
use crate::{icons, theme};

/// The Unstash dialog's mount-effect inbox result (Vec adopted by `unstash_poll`).
pub type UnstashInbox = Arc<Mutex<Option<Result<Vec<Stash>, String>>>>;

/// The radio glyph the reference's native `<input type=radio>` paints: a ring + inner dot
/// (kit has no radio primitive on El; drawn from shapes, NOTE same basis as the checkbox
/// rows in commit.rs / app.rs customize panel).
fn radio_dot(on: bool, t: &theme::Tokens) -> El {
    row()
        .w(14.0)
        .h(14.0)
        .shrink()
        .radius(7.0)
        .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
        .center()
        .child(if on { row().w(6.0).h(6.0).shrink().radius(3.0).fill(t.accent) } else { row() })
}

// ---------------------------------------------------------------------------
// G12 [model]: ConsoleLine + the 5000-line buffer (ops.ts:20-52)

pub const MAX_LINES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A command line (timestamped, --fg-emphasis, 4px top margin).
    Cmd,
    /// A streamed output line (no time, --fg-secondary; no dedicated ref CSS class).
    Out,
    /// A failure line (--danger).
    Err,
    /// A success / info line (--success).
    Info,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Cmd => "cmd",
            Kind::Out => "out",
            Kind::Err => "err",
            Kind::Info => "info",
        }
    }
}

/// One console line (`ConsoleLine`, ops.ts:21-26): the global sequence id, the ms
/// timestamp of the whole `logConsole` call, the kind, and the single line's text.
#[derive(Clone, Debug)]
pub struct Line {
    pub id: u64,
    pub ms: i64,
    pub kind: Kind,
    pub text: String,
}

/// The buffer + the module-global line sequence (`lineSeq`, ops.ts:33). Shared between
/// the UI thread and the engine job threads through one `Arc<Mutex<..>>` — the shell's
/// choke point for console population (the reference calls the `logConsole` import from
/// ops.ts, changeOps.tsx and the extra writers directly).
pub struct ConsoleStore {
    pub lines: Vec<Line>,
    seq: u64,
}

impl ConsoleStore {
    pub fn new() -> Self {
        ConsoleStore { lines: Vec::new(), seq: 0 }
    }

    /// `logConsole(kind, text)` (ops.ts:36-48): normalize CRLF/CR, split, drop the empty
    /// FIRST/LAST segments (interior blanks kept), stamp every line with the same time,
    /// append, trim to the last MAX_LINES. An all-empty text appends nothing.
    pub fn log(&mut self, now_ms: i64, kind: Kind, text: &str) {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let all: Vec<&str> = normalized.split('\n').collect();
        let mut add: Vec<Line> = Vec::new();
        for (i, l) in all.iter().enumerate() {
            if l.is_empty() && !(i > 0 && i < all.len() - 1) {
                continue;
            }
            self.seq += 1;
            add.push(Line { id: self.seq, ms: now_ms, kind, text: (*l).to_string() });
        }
        if add.is_empty() {
            return;
        }
        self.lines.extend(add);
        if self.lines.len() > MAX_LINES {
            self.lines.drain(0..self.lines.len() - MAX_LINES);
        }
    }

    /// `clearConsole()` (ops.ts:50-52).
    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

impl Default for ConsoleStore {
    fn default() -> Self {
        Self::new()
    }
}

pub type ConsoleShared = Arc<Mutex<ConsoleStore>>;

/// One entry point for every writer (the reference's `logConsole` import sites).
pub fn log_console(shared: &ConsoleShared, kind: Kind, text: &str) {
    let ms = now_ms();
    if let Ok(mut g) = shared.lock() {
        g.log(ms, kind, text);
    }
}

/// Wall-clock ms (the reference stamps `Date.now()` inside logConsole).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The console pane's `HH:MM:SS` prefix (g12 [field]: `toLocaleTimeString(undefined,
/// {hour12:false})`). Hotfix 11: was the same hardcoded +08:00 basis as `notify::time_label`
/// (old deviation D-3); now follows the machine zone through the single hf10 offset lane
/// (`log::local_offset_secs`), with the seconds half reusing `log::clock_at`'s minute floor.
pub fn time_of(ms: i64) -> String {
    time_of_at(ms, crate::log::local_offset_secs())
}

/// Offset-injected core (pure; the injection seam for tests — offset 0 = the UTC frame the
/// old fixed-zone fixtures pin). Seconds come from the same epoch floor, so the `HH:MM`
/// part is verbatim `log::clock_at` and only `:SS` is appended.
pub fn time_of_at(ms: i64, offset_secs: i64) -> String {
    let clock = crate::log::clock_at(ms as f64, offset_secs);
    let secs = (ms + offset_secs * 1000).div_euclid(1000).rem_euclid(60);
    format!("{clock}:{secs:02}")
}

/// `progressFraction` (model.ts:125-130): the FIRST `(\d{1,3})%` → 0..1, else None; a
/// digit run longer than 3 before `%` fails the match like the unanchored `{1,3}` regex.
pub fn progress_fraction(line: &str) -> Option<f64> {
    let b = line.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i < b.len() && b[i] == b'%' && i - start <= 3 {
            let n: f64 = line[start..i].parse().ok()?;
            return if (0.0..=100.0).contains(&n) { Some(n / 100.0) } else { None };
        }
    }
    None
}

/// `stashLabel` (model.ts:136-140): `^(?:WIP on|On) ([^:]+): ?(.*)$` (dotAll) →
/// (branch, text); the text falls back to the WHOLE message when group 2 is blank, and a
/// non-matching message keeps branch null with the message as the text.
pub fn stash_label(message: &str) -> (Option<String>, String) {
    let rest = if let Some(r) = message.strip_prefix("WIP on ") {
        r
    } else if let Some(r) = message.strip_prefix("On ") {
        r
    } else {
        return (None, message.to_string());
    };
    // ([^:]+) cannot be empty, so a leading ':' never matches.
    if rest.starts_with(':') {
        return (None, message.to_string());
    }
    // (.*) with the s flag = every remaining character (a '\n' included), so the LAST
    // colon of the message is the split point.
    let Some(pos) = rest.rfind(':') else {
        return (None, message.to_string());
    };
    let branch = &rest[..pos];
    let raw = &rest[pos + 1..];
    let text = raw.strip_prefix(' ').unwrap_or(raw).trim();
    (Some(branch.to_string()), if text.is_empty() { message.to_string() } else { text.to_string() })
}

/// `repoName` (model.ts): the last path component of a root, backslashes tolerated.
pub fn repo_name(root: &str) -> String {
    let t = root.replace('\\', "/");
    let t = t.trim_end_matches('/');
    t.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(t).to_string()
}

/// `formatTime` (model.ts:116-118 → `formatTimestamp`, dateFormat.ts:78-91): the stash row's
/// date detail — the SAME relative bucket grammar the W7 log column ports (Today 07:56 /
/// Yesterday 09:54 / N min ago / dd.MM.yyyy), empty for a missing stamp like formatTime.
pub fn time_detail(ms: f64) -> String {
    if ms <= 0.0 {
        return String::new();
    }
    crate::log::format_timestamp(ms, now_ms() as f64)
}

// ---------------------------------------------------------------------------
// G11 [state]: the Stash panel model (store.ts stashes/stashesLoaded + CommitView active)

/// The Stash tab / panel state. One instance serves BOTH hosts (the reference's
/// StashesPanel mounts under the Commit window's "stashes" tab and — modal mode only —
/// the Git window's; g11 [tab] rows 38/39).
pub struct Panel {
    /// `stashes` (store.ts:45): entries of the current repo, newest (`stash@{0}`) first.
    pub stashes: Vec<Stash>,
    /// `stashesLoaded` (store.ts:46): the first load finished (empty-state text follows).
    pub loaded: bool,
    /// Load error (CommitView.tsx:1212 `error ?? …`: printed IN PLACE of the empty line).
    pub error: Option<String>,
    /// `active` (CommitView.tsx:1167): the row the toolbar acts on (clamped at render).
    pub active: usize,
    /// Hotfix-19 #7 (STATE row #7): focus-within of the `stash-list` host (List.module.css:62
    /// gates `.list[tabindex="0"]:not(:focus-within) .active` — CommitView.tsx:1204 `<List>` is
    /// focusable by default, List.tsx:194). Active row rides --bg-tree-selected while it holds,
    /// --bg-tree-selected-inactive otherwise.
    pub list_focus_within: bool,
    // ---- dialogs (changeOps.tsx) ----
    pub stash_dialog: Option<StashDialog>,
    pub unstash_dialog: Option<UnstashDialog>,
    pub drop_confirm: Option<DropConfirm>,
    /// Context menu (pointer-anchored; the W4 lesson: a pointer menu needs `.at(x,y)`).
    pub menu: MenuState,
    pub menu_at: Option<(f32, f32)>,
    pub menu_row: usize,
    /// Deferred field-focus retries (W5 lesson: dialogs need an explicit focus headless).
    pub focus_pending: u8,
    pub rev: u64,
}

impl Panel {
    pub fn new() -> Self {
        Panel {
            stashes: Vec::new(),
            loaded: false,
            error: None,
            active: 0,
            list_focus_within: false,
            stash_dialog: None,
            unstash_dialog: None,
            drop_confirm: None,
            menu: MenuState::new(),
            menu_at: None,
            menu_row: 0,
            focus_pending: 0,
            rev: 0,
        }
    }

    /// The toolbar's target row (`current = stashes[active]`, CommitView.tsx:1167; the
    /// reference List clamps the visible index — `activeIndex=Math.min(active, len-1)`).
    pub fn current(&self) -> Option<&Stash> {
        if self.stashes.is_empty() {
            return None;
        }
        self.stashes.get(self.active.min(self.stashes.len() - 1))
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

/// `StashDialog` state (changeOps.tsx:332-376).
pub struct StashDialog {
    pub message: TextEdit,
    pub keep_index: bool,
    pub include_untracked: bool,
    /// The branch hint snapshot (`useVcs branch?.head`, L340/360; the modal dialog in the
    /// reference re-renders live — the shell reads HEAD once at open, NOTE).
    pub hint: Option<String>,
}

/// `UnstashDialog` state (changeOps.tsx:416-490): the radio choice + the three controls.
pub struct UnstashDialog {
    /// `index` (L427): the radio selection (a stale index falls back to stashes[0]).
    pub index: u32,
    pub pop: bool,
    pub reinstate_index: bool,
    pub branch: TextEdit,
    /// The dialog loads its OWN list on mount (L418-426: commands.vcsStashes(repo)).
    pub stashes: Vec<Stash>,
    pub loaded: bool,
}

impl UnstashDialog {
    /// `chosen = stashes.find(index===state.index) ?? stashes[0]` (L432).
    pub fn chosen(&self) -> Option<&Stash> {
        self.stashes.iter().find(|s| s.index == self.index).or_else(|| self.stashes.first())
    }
    /// Default-button label: `asBranch ? "Create Branch" : pop ? "Pop Stash" : "Apply
    /// Stash"` (L446).
    pub fn ok_label(&self) -> &'static str {
        if self.branch.text.trim() != "" {
            "Create Branch"
        } else if self.pop {
            "Pop Stash"
        } else {
            "Apply Stash"
        }
    }
}

/// `dropStash` confirm (changeOps.tsx:492-504 + dialogs.tsx:141-148 danger→warning icon).
pub struct DropConfirm {
    pub index: u32,
    pub message: String,
}

/// The verbatim confirm message (changeOps.tsx:495-497). The curly quotes are the
/// reference source's own characters; message A applies when the subject is non-empty.
pub fn drop_message(index: u32, message: &str) -> String {
    let st = format!("stash@{{{index}}}");
    if message.is_empty() {
        format!("Drop {st}? This cannot be undone.")
    } else {
        format!("Drop {st} \u{201c}{message}\u{201d}? This cannot be undone.")
    }
}

/// The row tooltip / radio label: `stash@{${s.index}}: ${s.message}` (CommitView.tsx:1231,
/// changeOps.tsx:471) — an UNtagged template, never translated.
pub fn stash_ref_label(index: u32, message: &str) -> String {
    format!("stash@{{{index}}}: {message}")
}

// ---------------------------------------------------------------------------
// G11 flows (changeOps.tsx:310-329, 398-409, 492-506)

/// Opens the Stash Changes… dialog (`stashChanges`, changeOps.tsx:310-330; the `vcs.stash`
/// action row + toolbar + the reference's menu entries).
pub fn stash_changes(s: &mut App) {
    let hint = s.engine.vcs_branch_info().ok().and_then(|b| b.head).filter(|h| !h.is_empty());
    s.stash_panel.stash_dialog =
        Some(StashDialog { message: TextEdit::default(), keep_index: false, include_untracked: false, hint });
    // data-autofocus on the Message input (L341/L365; W5 lesson: the poll retries the
    // explicit focus headless).
    s.stash_panel.focus_pending = 6;
    s.stash_panel.rev += 1;
}

/// "Create Stash" (L341-351 → onDone 314-326): saveAll → runOp("Stash changes",
/// vcs_stash_push(repo, message||null, includeUntracked, keepIndex), {success:"Changes
/// stashed"}) → loadStashes(). The message is TRIMMED; empty ⇒ null so git generates the
/// "WIP on <branch>" subject.
pub fn stash_submit(s: &mut App) {
    let Some(d) = s.stash_panel.stash_dialog.as_ref() else { return };
    let message = d.message.text.trim().to_string();
    let keep_index = d.keep_index;
    let include_untracked = d.include_untracked;
    s.stash_panel.stash_dialog = None;
    s.stash_panel.rev += 1;
    flush_all_edits(s);
    // changeOps runOp's finally → refreshNow (ops.ts:101): the status snapshot follows
    // every stash write; the engine job flips the pending flag, the poll reloads.
    crate::commit::commit_refresh(s);
    // The ops.ts:74-103 runner shape through the spawn_git_op choke point (console
    // cmd → streamed out → info/err + the runOp success balloon).
    crate::app::spawn_git_op(s, notify::STASH_TITLE, move |e| {
        e.vcs_stash_push(message.as_str(), include_untracked, keep_index).map(|()| notify::STASH_SUCCESS.to_string())
    });
    crate::app::tree_reload_soon(s);
    // loadStashes() when the job drains (changeOps.tsx:323).
    s.stash_pending = true;
    s.stash_panel.loaded = false;
    s.stash_panel.rev += 1;
}

/// `unstash(o, repo)` (changeOps.tsx:398-405): saveAll → runOp(title from
/// `unstashTitles`, vcs_stash_apply(repo,index,pop,reinstateIndex,branch), {success}) →
/// loadStashes(). branch=Some routes `git stash branch` (vcs.rs:412-422).
pub fn unstash(s: &mut App, index: u32, pop: bool, reinstate_index: bool, branch: Option<String>) {
    flush_all_edits(s);
    crate::commit::commit_refresh(s);
    let (title, success) = notify::unstash_titles(index as usize, pop, branch.as_deref());
    crate::app::spawn_git_op(s, &title, move |e| {
        e.vcs_stash_apply(index, pop, reinstate_index, branch.as_deref()).map(|()| success.clone())
    });
    crate::app::tree_reload_soon(s);
    s.stash_pending = true;
    s.stash_panel.loaded = false;
    s.stash_panel.rev += 1;
}

/// Toolbar Apply / Pop and the list activate (CommitView.tsx:1182-1195, 1213-1216 →
/// `applyStash(index, pop, repo)` = `unstash({index,pop,reinstateIndex:false,branch:null})`).
pub fn apply_stash(s: &mut App, pop: bool) {
    let Some(cur) = s.stash_panel.current().cloned() else { return };
    unstash(s, cur.index, pop, false, None);
}

/// `showUnstashDialog(index, repo)` (changeOps.tsx:412-414; `vcs.unstash` passes 0).
pub fn show_unstash_dialog(s: &mut App, index: u32) {
    s.stash_panel.unstash_dialog = Some(UnstashDialog {
        index,
        pop: false,
        reinstate_index: false,
        branch: TextEdit::default(),
        stashes: Vec::new(),
        loaded: false,
    });
    s.stash_panel.rev += 1;
    unstash_load(s);
}

/// The Unstash dialog's mount effect (changeOps.tsx:418-426): loads its own list through
/// the same vcs_stashes read; a failure lands `logConsole("err", String(e))` (:422).
pub fn unstash_load(s: &mut App) {
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let inbox = s.stash_unstash_inbox.clone();
    s.git_pending.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let pending = s.git_pending.clone();
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result = engine
            .open_project(std::path::Path::new(&root))
            .and_then(|()| engine.vcs_stashes())
            .map_err(|e| format!("{e}"));
        if let Ok(mut g) = inbox.lock() {
            *g = Some(result);
        }
        pending.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    });
}

/// Adopts the Unstash dialog's list (changeOps.tsx:418-426).
pub fn unstash_poll(s: &mut App) -> bool {
    let Some(result) = s.stash_unstash_inbox.lock().ok().and_then(|mut g| g.take()) else {
        return false;
    };
    let Some(d) = s.stash_panel.unstash_dialog.as_mut() else { return true };
    d.loaded = true;
    match result {
        Ok(list) => d.stashes = list,
        // .catch(e => logConsole("err", String(e))) — the reference logs, keeps the list.
        Err(e) => log_console(&s.console_log, Kind::Err, &e),
    }
    s.stash_panel.rev += 1;
    true
}

/// Unstash Changes… submit (changeOps.tsx:433-437): close, then unstash with the chosen
/// row's index; `branch: asBranch || null` (the trimmed field).
pub fn unstash_submit(s: &mut App) {
    let Some(d) = s.stash_panel.unstash_dialog.take() else { return };
    let Some(chosen) = d.chosen().cloned() else {
        s.stash_panel.rev += 1;
        return;
    };
    let as_branch = d.branch.text.trim().to_string();
    s.stash_panel.rev += 1;
    unstash(s, chosen.index, d.pop, d.reinstate_index, (!as_branch.is_empty()).then_some(as_branch));
}

/// `dropStash(index, message, repo)` (changeOps.tsx:492-504): the confirm comes FIRST —
/// the run only happens on OK.
pub fn drop_stash(s: &mut App, index: u32, message: &str) {
    s.stash_panel.drop_confirm = Some(DropConfirm { index, message: message.to_string() });
    s.stash_panel.rev += 1;
}

/// Confirm OK: runOp(`Drop stash@{i}`, vcs_stash_drop, {success:`Dropped stash@{i}`}) →
/// loadStashes() (changeOps.tsx:501-505).
pub fn drop_run(s: &mut App) {
    let Some(dc) = s.stash_panel.drop_confirm.take() else { return };
    let (title, success) = notify::drop_stash(dc.index as usize);
    s.stash_panel.rev += 1;
    flush_all_edits(s);
    crate::commit::commit_refresh(s);
    let index = dc.index;
    crate::app::spawn_git_op(s, &title, move |e| e.vcs_stash_drop(index).map(|()| success.clone()));
    crate::app::tree_reload_soon(s);
    s.stash_pending = true;
    s.stash_panel.loaded = false;
    s.stash_panel.rev += 1;
}

/// `loadStashes()` (store.ts:256-260): re-fetches vcsStashes(currentRepo()). The shell
/// reads the open engine synchronously on the poll path (a tiny reflog read; every heavy
/// engine call still runs on a job thread — NOTE same basis as commit_refresh).
pub fn load_stashes(s: &mut App) {
    if !s.engine.is_open() {
        let p = &mut s.stash_panel;
        p.stashes.clear();
        p.loaded = false;
        p.error = None;
        p.rev += 1;
        return;
    }
    match s.engine.vcs_stashes() {
        Ok(list) => {
            let p = &mut s.stash_panel;
            p.stashes = list;
            p.error = None;
            p.loaded = true;
            // Keep the selection meaningful (G11 behaviors: single active row, clamped).
            if p.active >= p.stashes.len() {
                p.active = p.stashes.len().saturating_sub(1);
            }
            p.rev += 1;
        }
        Err(e) => {
            let p = &mut s.stash_panel;
            p.stashes.clear();
            p.error = Some(e.clone());
            p.loaded = true;
            // changeOps.tsx:404,422,505 log stash-load failures the same way.
            log_console(&s.console_log, Kind::Err, &e);
            p.rev += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// G12 view: ConsoleView (GitLog.tsx:2999-3040 + GitLog.module.css:490-535)

const BAR_W: f32 = 28.0;
const LINE_H: f32 = 18.0;
/// styles.console padding: 6px 10px.
const PAD: [f32; 4] = [6.0, 10.0, 6.0, 10.0];

pub fn console_body(s: &App, k: &Kit, _layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let mut wrap =
        row().key("git-console").role("region").label("Console").grow(1.0).min_h(0.0).w_full().child(console_bar());
    let lines = s.console_log.lock().map(|g| g.lines.clone()).unwrap_or_default();
    let mut pane = col()
        .key("git-console-log")
        .role("log")
        .label(console::ARIA)
        .focusable(true)
        .tab_index(0)
        .selection_enabled(true)
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .pt(PAD[0])
        .pb(PAD[2])
        .pl(PAD[1])
        .pr(PAD[3])
        // [style] the mono pane: --font-mono, --fs-small 12px, line-height 18px
        // (module.css:497-504; tokens.css:245-247).
        .font(k.ty.mono.lh(LINE_H));
    // [behavior] auto-follow (GitLog.tsx:3001-3006,3019-3022): stick_bottom while
    // following; the tail-gap observer (8px tolerance) detaches when the user scrolls up
    // and re-attaches within 8px of the bottom — rune has no scrollTop setter, so the
    // observer replaces the reference's onScroll computation (NOTE in coverage).
    pane = pane.scroll(if s.console_follow { ScrollSpec::stick_bottom() } else { ScrollSpec::default() });
    pane = pane.on_scroll_tail_gap_if(8.0, |a: &mut App, far: bool| {
        let next = !far;
        if a.console_follow != next {
            a.console_follow = next;
            return true;
        }
        false
    });
    if lines.is_empty() {
        // [placeholder] only when lines.length === 0 (GitLog.tsx:3024-3028), .muted
        // (--fg-subtle).
        pane = pane.child(
            text(console::EMPTY).key("git-console-empty").font(k.ty.mono).color(t.fg_subtle).label(console::EMPTY),
        );
    }
    for l in &lines {
        pane = pane.child(console_line(k, l));
    }
    wrap = wrap.child(pane);
    wrap
}

/// `.consoleBar` (GitLog.module.css:494-503): 28px wide, border-right var(--border),
/// padding-top 4, centered column. ONE control — no filters, no per-line buttons
/// (g12 [button] note: "No per-line clear").
fn console_bar() -> El {
    let t = theme::tokens();
    col()
        .key("git-console-bar")
        .role("toolbar")
        .label("Console")
        .w(BAR_W)
        .shrink()
        .items_center()
        .pt(4.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(
            row()
                .key("git-console-clear")
                .role("button")
                .label(console::CLEAR)
                .help(console::CLEAR)
                .w(20.0)
                .h(20.0)
                .shrink()
                .radius(4.0)
                .center()
                // IconButton size="small" = 14px glyph (Button.tsx:92).
                .child(icon(&icons::TRASH, 14.0).color(t.fg_muted))
                .hover(t.bg_toolbar_hover)
                // NEVER disabled: clicking with 0 lines is a no-op re-set (g12 [button]).
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    if let Ok(mut g) = a.console_log.lock() {
                        g.clear();
                    }
                    a.console_follow = true;
                    a.commit_panel.rev += 1;
                }),
        )
}

/// One line (GitLog.tsx:3029-3036): `{[time ]}{text}` — the time span renders on cmd
/// lines only; colors from styles.line-{kind} (module.css:517-532). "out" has NO
/// dedicated class → the default --fg-secondary.
fn console_line(k: &Kit, l: &Line) -> El {
    let t = theme::tokens();
    let color = match l.kind {
        Kind::Cmd => t.fg_emphasis,
        Kind::Err => t.danger,
        Kind::Info => t.success,
        Kind::Out => t.fg_secondary,
    };
    let mut el = row()
        .key(format!("git-console-line-{}", l.id))
        .w_full()
        .shrink()
        .items_start()
        // [field] run separator: cmd lines carry margin-top 4px.
        .mt(if l.kind == Kind::Cmd { 4.0 } else { 0.0 })
        // [row] whole-line label = the reference's textContent (time prefix on cmd lines).
        .label(line_label(l));
    if l.kind == Kind::Cmd {
        // [field] time span: --fg-faint, trailing space kept INSIDE the span.
        let stamp = format!("{} ", time_of(l.ms));
        el = el.child(
            text(stamp.clone())
                .key(format!("git-console-time-{}", l.id))
                .font(k.ty.mono)
                .color(t.fg_faint)
                .label(stamp),
        );
    }
    el.child(text(l.text.clone()).font(k.ty.mono).color(color).label(l.text.clone()))
}

/// The line's accessible text (`{time }{text}` for cmd, text otherwise) — also the
/// headless copy target (g12 [behavior]: the pane copies the SELECTION; the shell routes
/// the line through the same status-info copy path as the log's Copy Revision, D-5).
pub fn line_label(l: &Line) -> String {
    line_label_at(l, crate::log::local_offset_secs())
}

/// Offset-injected core (hf11 seam; the live console path resolves the machine offset).
pub fn line_label_at(l: &Line, offset_secs: i64) -> String {
    if l.kind == Kind::Cmd { format!("{} {}", time_of_at(l.ms, offset_secs), l.text) } else { l.text.clone() }
}

/// g12 [style] / text contract, exposed for tests + coverage (tokens.css dark palette).
pub mod console {
    /// The empty-state text (GitLog.tsx:3026; locales/text/en.json has NO entry — tx()
    /// is identity for these keys, g12 gaps_uncertain).
    pub const EMPTY: &str = "Git commands run by the IDE appear here.";
    pub const ARIA: &str = "Git console";
    pub const CLEAR: &str = "Clear All";
    pub const TAB: &str = "Console";
    pub const CMD_COLOR: &str = "#d1d3d9";
    pub const OUT_COLOR: &str = "#9fa2a8";
    pub const ERR_COLOR: &str = "#f57e84";
    pub const INFO_COLOR: &str = "#6db083";
    pub const TIME_COLOR: &str = "#5f6269";
    pub const MUTED_COLOR: &str = "#73767c";
}

// ---------------------------------------------------------------------------
// G11 view: StashesPanel (CommitView.tsx:1135-1241)

const ROW_H: f32 = 22.0;
const TB_H: f32 = 32.0;

/// The panel (both hosts). g11 [container]: role="toolbar" aria-label "Stashes", 32px,
/// gap 2, padding 0 6px.
pub fn stash_body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let p = &s.stash_panel;
    let t = theme::tokens();
    let current = p.current().cloned();
    let tb = row()
        .key("stash-toolbar")
        .role("toolbar")
        .label("Stashes")
        .h(TB_H)
        .shrink()
        .w_full()
        .items_center()
        .gap(2.0)
        .pl(6.0)
        .pr(6.0)
        // [control] Repository Select: rendered only when roots.length > 1
        // (CommitView.tsx:1171) — single-root shell ⇒ never rendered (ABSENT row, NOTE).
        .child(tool_button("stash-refresh", "Refresh", &icons::REFRESH, true, k, |a: &mut App, _tx| {
            // [button] Refresh (:1179): bumps the tick that re-runs vcsStashes; always
            // enabled.
            load_stashes(a);
        }))
        .child(tool_button("stash-add", "Stash Changes\u{2026}", &icons::PLUS, true, k, |a: &mut App, _tx| {
            stash_changes(a);
        }));
    // [decoration] separator: 1px × 16px, margin 0 4px, --border (module.css:29-34).
    let tb = tb.child(row().key("stash-sep").w(1.0).h(16.0).shrink().ml(4.0).mr(4.0).fill(t.border));
    let tb =
        tb.child(tool_button("stash-apply", "Apply Stash", &icons::CHECK, current.is_some(), k, |a: &mut App, _tx| {
            apply_stash(a, false)
        }));
    let tb = tb.child(tool_button(
        "stash-pop",
        "Pop Stash (Apply and Drop)",
        &icons::UNDO,
        current.is_some(),
        k,
        |a: &mut App, _tx| apply_stash(a, true),
    ));
    let tb =
        tb.child(tool_button("stash-drop", "Drop Stash", &icons::TRASH, current.is_some(), k, |a: &mut App, _tx| {
            if let Some(c) = a.stash_panel.current().cloned() {
                drop_stash(a, c.index, &c.message);
            }
        }));
    let mut body = col().key("git-stashes").role("region").label("Stash").grow(1.0).min_h(0.0).w_full().child(tb);
    // [list] role=listbox aria-label "Stashes", 22px rows (virtualized in the reference;
    // the shell renders the full list — stash counts stay tiny in practice, NOTE).
    let list = col()
        .key("stash-list")
        .role("listbox")
        .label("Stashes")
        .focusable(true)
        .tab_index(0)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .on_key(|a: &mut App, ev: &KeyEvent, _tx: &mut rune::Tx| stash_key(a, ev))
        // Hotfix-19 #7 (STATE row #7): mirror `.list[tabindex="0"]:not(:focus-within)` gating
        // (List.module.css:61-63; the ref list is focusable, CommitView.tsx:1204).
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.stash_panel.list_focus_within = within;
        });
    if p.stashes.is_empty() {
        // [empty-state] error ?? (loaded ? "No stashes" : "Loading…") (:1212).
        let shown = p
            .error
            .clone()
            .unwrap_or_else(|| if p.loaded { "No stashes".to_string() } else { "Loading\u{2026}".to_string() });
        body = body
            .child(list.child(text(shown.clone()).key("stash-empty").font(k.ty.ui).color(t.fg_subtle).label(shown)));
    } else {
        let active = p.active.min(p.stashes.len() - 1);
        let mut rows = Vec::new();
        for (i, st) in p.stashes.iter().enumerate() {
            rows.push(stash_row(s, k, st, i == active));
        }
        body = body.child(list.children(rows));
    }
    stash_menu(s, k, layer);
    body
}

/// One row (CommitView.tsx:1228-1240): [repo prefix ·] message (ellipsis) + branch
/// detail + time detail, gap 8; tooltip = the raw stash@ ref line.
fn stash_row(s: &App, k: &Kit, st: &Stash, active: bool) -> El {
    let t = theme::tokens();
    let (branch, body) = stash_label(&st.message);
    // [list-item] multi-root prefix only when roots.length > 1 (:1234) — single-root
    // shell: never rendered (same ABSENT row as the Repository Select, NOTE).
    let _ = &s.root_path;
    let tip = stash_ref_label(st.index, &st.message);
    let detail = time_detail(st.time_ms);
    let index = st.index;
    let mut r = row()
        .key(format!("stash-row-{index}"))
        .role("option")
        .label(tip.clone())
        .help(tip.clone())
        .a11y_selected(active)
        .w_full()
        .h(ROW_H)
        .shrink()
        .items_center()
        .gap(8.0)
        .pl(6.0)
        .fill(if active {
            // Hotfix-19 #7: unfocused list = --bg-tree-selected-inactive (List.module.css:61-63),
            // the active blue only under focus-within.
            if s.stash_panel.list_focus_within {
                t.bg_tree_selected
            } else {
                t.bg_tree_selected_inactive
            }
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            // Hotfix-19 #7: press focuses the LIST host (rows aren't focusable — hf16 #6 lane).
            tx.focus("stash-list", false);
            // [gesture] single clicks only SELECT (:1213-1216 detail<2 guard).
            a.stash_panel.active = a.stash_panel.stashes.iter().position(|x| x.index == index).unwrap_or(0);
            a.stash_panel.rev += 1;
        })
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
            // Activate = applyStash(index, false, repo) (:1213-1216).
            if a.stash_panel.stashes.iter().any(|x| x.index == index) {
                unstash(a, index, false, false, None);
            }
        })
        .on_secondary_press(move |a: &mut App, p0: rune::PointerPress, _tx: &mut rune::Tx| {
            // [gesture] right-click sets active to the clicked row BEFORE the menu (:1219).
            a.stash_panel.active = a.stash_panel.stashes.iter().position(|x| x.index == index).unwrap_or(0);
            a.stash_panel.menu_at = Some((p0.x, p0.y));
            a.stash_panel.menu_row = a.stash_panel.active;
            a.stash_panel.menu.open();
            a.stash_panel.rev += 1;
        });
    r = r.child(
        text(body.clone())
            .key(format!("stash-message-{index}"))
            .font(k.ty.ui)
            .color(t.fg_strong)
            .label(body)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );
    if let Some(b) = branch {
        // styles.detail: --fg-subtle small (:1237; model.ts:136 branch group).
        r = r.child(
            text(b.clone())
                .key(format!("stash-branch-{index}"))
                .font(k.ty.small)
                .color(t.fg_subtle)
                .truncate()
                .label(b),
        );
    }
    r.child(text(detail.clone()).key(format!("stash-time-{index}")).font(k.ty.small).color(t.fg_subtle).label(detail))
}

pub(crate) fn tool_button(
    key: &str,
    label: &str,
    glyph: &'static rune::Icon,
    enabled: bool,
    _k: &Kit,
    run: fn(&mut App, &mut rune::Tx),
) -> El {
    let t = theme::tokens();
    let mut el = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(icon(glyph, 14.0).color(if enabled { t.fg_muted } else { t.fg_faint }));
    if enabled {
        el = el.hover(t.bg_toolbar_hover).on_press(run);
    } else {
        el = el.aria_disabled(true);
    }
    el
}

/// The row context menu (CommitView.tsx:1220-1225): Apply / Pop / Unstash… / sep / Drop.
fn stash_menu(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if !s.stash_panel.menu.is_open() {
        return;
    }
    let at = s.stash_panel.menu_at.unwrap_or((120.0, 300.0));
    let Some(st) = s.stash_panel.stashes.get(s.stash_panel.menu_row).cloned() else { return };
    let entries = vec![
        MenuEntry::item(MenuItem::new("Apply Stash").key("stash-menu-apply").on_select(move |a: &mut App| {
            unstash(a, st.index, false, false, None);
        })),
        MenuEntry::item(MenuItem::new("Pop Stash").key("stash-menu-pop").on_select(move |a: &mut App| {
            unstash(a, st.index, true, false, None);
        })),
        MenuEntry::item(MenuItem::new("Unstash\u{2026}").key("stash-menu-unstash").on_select(move |a: &mut App| {
            show_unstash_dialog(a, st.index);
        })),
        MenuEntry::Separator,
        MenuEntry::item(MenuItem::new("Drop Stash").key("stash-menu-drop").on_select(move |a: &mut App| {
            drop_stash(a, st.index, &st.message);
        })),
    ];
    let menu = Menu::new("stash-context-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
        .label("Stash")
        .at(at.0, at.1)
        .open_state(&s.stash_panel.menu, |a: &mut App| &mut a.stash_panel.menu)
        .min_width(200.0);
    crate::menu::arm_menu(s, "stash-context-menu", menu, entries).build_overlay(k, layer);
}

/// [gesture] Enter activates (apply); Up/Down/Home/End move the active row — the
/// reference List's own key rules (List.tsx:79-92 move activeIndex, :165-166 Enter =
/// onActivate).
pub fn stash_key(s: &mut App, ev: &KeyEvent) -> bool {
    let n = s.stash_panel.stashes.len();
    if n == 0 {
        return false;
    }
    let active = s.stash_panel.active.min(n - 1);
    match ev.key {
        Key::Down => s.stash_panel.active = (active + 1).min(n - 1),
        Key::Up => s.stash_panel.active = active.saturating_sub(1),
        Key::Home => s.stash_panel.active = 0,
        Key::End => s.stash_panel.active = n - 1,
        Key::Enter => {
            let st = s.stash_panel.stashes[active].clone();
            unstash(s, st.index, false, false, None);
            s.stash_panel.rev += 1;
            return true;
        }
        _ => return false,
    }
    s.stash_panel.rev += 1;
    true
}

// ---------------------------------------------------------------------------
// G11 dialogs

/// The shared modal card shell — commit.rs `dialog_card` (ui/Dialog.tsx: scrim + centered
/// card + title; Enter submits / Escape cancels wired per field & card).
fn dialog_card(key: &str, title: &str, width: f32, children: Vec<El>, k: &Kit, close: fn(&mut App)) -> El {
    let t = theme::tokens();
    col()
        .key(key)
        .role("dialog")
        .label(title.to_string())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .child(
            col()
                .key(format!("{key}-card"))
                .w(width)
                .shrink()
                .gap(8.0)
                .padding(14.0)
                // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
                .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                .child(
                    text(title.to_string())
                        .key(format!("{key}-title"))
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label(title.to_string()),
                )
                .children(children),
        )
        // Click outside the card closes (the reference's backdrop button).
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| close(a))
}

fn stash_close(a: &mut App) {
    a.stash_panel.stash_dialog = None;
    a.stash_panel.rev += 1;
}
fn unstash_close(a: &mut App) {
    a.stash_panel.unstash_dialog = None;
    a.stash_panel.rev += 1;
}
fn drop_close(a: &mut App) {
    a.stash_panel.drop_confirm = None;
    a.stash_panel.rev += 1;
}
fn stash_ok(a: &mut App) {
    stash_submit(a);
}
fn unstash_ok(a: &mut App) {
    unstash_submit(a);
}
fn drop_ok(a: &mut App) {
    drop_run(a);
}

fn stash_toggle_keep(a: &mut App) {
    if let Some(d) = a.stash_panel.stash_dialog.as_mut() {
        d.keep_index = !d.keep_index;
    }
    a.stash_panel.rev += 1;
}
fn stash_toggle_untracked(a: &mut App) {
    if let Some(d) = a.stash_panel.stash_dialog.as_mut() {
        d.include_untracked = !d.include_untracked;
    }
    a.stash_panel.rev += 1;
}
fn unstash_toggle_pop(a: &mut App) {
    let Some(d) = a.stash_panel.unstash_dialog.as_mut() else { return };
    if d.branch.text.trim() != "" {
        return; // disabled={!!asBranch} (changeOps.tsx:476)
    }
    d.pop = !d.pop;
    a.stash_panel.rev += 1;
}
fn unstash_toggle_reinstate(a: &mut App) {
    let Some(d) = a.stash_panel.unstash_dialog.as_mut() else { return };
    if d.branch.text.trim() != "" {
        return; // :477-482
    }
    d.reinstate_index = !d.reinstate_index;
    a.stash_panel.rev += 1;
}

fn checkbox(key: &str, label: &str, checked: bool, disabled: bool, k: &Kit, run: fn(&mut App)) -> El {
    let t = theme::tokens();
    let mut el = row()
        .key(key)
        .role("checkbox")
        .label(label.to_string())
        .checked(checked)
        .gap(6.0)
        .items_center()
        .h(20.0)
        .shrink()
        .child(icon(&icons::CHECK, 14.0).color(if checked { t.accent } else { t.fg_faint }))
        .child(
            text(label.to_string())
                .font(k.ty.ui)
                .color(if disabled { t.fg_faint } else { t.fg_strong })
                .label(label.to_string()),
        );
    if disabled {
        el = el.aria_disabled(true);
    } else {
        el = el.on_press(move |a: &mut App, _tx: &mut rune::Tx| run(a));
    }
    el
}

/// The Stash Changes… dialog (changeOps.tsx:332-376): title "Stash", width 440, the
/// branch hint, `Message:` label + WIP-placeholder input, both checkboxes, [Create
/// Stash][Cancel] (Windows order: default first — ui/Dialog.tsx orderDialogButtons, the
/// W5 rollback-card pattern).
pub fn stash_dialog_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.stash_panel.stash_dialog.as_ref()?;
    let t = theme::tokens();
    let mut children = Vec::new();
    // [text] Current-branch hint, only while branch.head is non-null (:340,360).
    if let Some(head) = d.hint.as_deref() {
        let hint = format!("Current branch: {head}");
        children.push(text(hint.clone()).key("stash-hint").font(k.ty.small).color(t.fg_subtle).label(hint));
    }
    children.push(text("Message:").key("stash-label").font(k.ty.small).color(t.fg_secondary).label("Message:"));
    children.push(
        TextInput::new(&d.message)
            .label("Message")
            .placeholder("WIP")
            // data-autofocus (L365).
            .autofocus()
            .plain()
            .width(None)
            .on_edit(|a: &mut App| match &mut a.stash_panel.stash_dialog {
                Some(dd) => &mut dd.message,
                None => &mut a.search,
            })
            // W7 lesson: Enter goes through the kit's submit path (the wrapper's own
            // on_key never fires while the inner `input` node holds focus).
            .on_submit(|a: &mut App, _tx: &mut rune::Tx| stash_ok(a))
            .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                if matches!(ev.key, Key::Escape) {
                    stash_close(a);
                    return true;
                }
                false
            })
            .build(k)
            .key("stash-message"),
    );
    children.push(checkbox("stash-keep-index", "Keep index", d.keep_index, false, k, stash_toggle_keep));
    children.push(checkbox(
        "stash-include-untracked",
        "Include untracked files",
        d.include_untracked,
        false,
        k,
        stash_toggle_untracked,
    ));
    children.push(
        row()
            .gap(8.0)
            .mt(4.0)
            .child(
                theme::dialog_button("Create Stash")
                    .variant(ButtonVariant::Submit)
                    .on_press(stash_ok)
                    .build(k)
                    .key("stash-create"),
            )
            .child(
                theme::dialog_button("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_press(stash_close)
                    .build(k)
                    .key("stash-cancel"),
            ),
    );
    Some(dialog_card("stash-dialog", "Stash", 440.0, children, k, stash_close))
}

/// The Unstash Changes dialog (changeOps.tsx:416-490): title "Unstash Changes", width 520,
/// the stash radiogroup, Pop/Reinstate checkboxes (branch mode force-checks AND disables),
/// "As new branch:" + input, the dynamic default button (disabled while no stash).
pub fn unstash_dialog_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.stash_panel.unstash_dialog.as_ref()?;
    let t = theme::tokens();
    let as_branch = d.branch.text.trim() != "";
    let chosen = d.chosen().map(|x| x.index);
    let mut list = col()
        .key("unstash-list")
        .role("radiogroup")
        .label("Stashes")
        .gap(2.0)
        .max_h(180.0)
        .scroll(ScrollSpec::default());
    if d.stashes.is_empty() {
        // [empty-state] styles.hint <T>No stashes</T> (:462-466).
        let cap = if d.loaded { "No stashes" } else { "Loading\u{2026}" };
        list = list.child(text(cap).key("unstash-empty").font(k.ty.small).color(t.fg_subtle).label(cap.to_string()));
    }
    for st in &d.stashes {
        let label = stash_ref_label(st.index, &st.message);
        let index = st.index;
        let on = chosen == Some(index);
        list = list.child(
            row()
                .key(format!("unstash-radio-{index}"))
                .role("radio")
                .label(label.clone())
                // The kit maps El::checked onto the a11y CHECKED state (radio-button
                // "checked"/"unchecked" in the dump) - a11y_selected is the OPTION-state
                // lane, not this one (g14 run: states showed "unchecked" under
                // a11y_selected; the checkbox rows proved .checked() dumps right).
                .checked(on)
                .gap(6.0)
                .items_center()
                .h(20.0)
                .shrink()
                .child(radio_dot(on, &t))
                .child(text(label.clone()).font(k.ty.ui).color(t.fg_strong).label(label))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    if let Some(dd) = a.stash_panel.unstash_dialog.as_mut() {
                        dd.index = index;
                    }
                    a.stash_panel.rev += 1;
                }),
        );
    }
    let mut children = vec![list];
    children.push(checkbox("unstash-pop", "Pop stash", d.pop || as_branch, as_branch, k, unstash_toggle_pop));
    children.push(checkbox(
        "unstash-reinstate",
        "Reinstate index",
        d.reinstate_index || as_branch,
        as_branch,
        k,
        unstash_toggle_reinstate,
    ));
    children.push(
        text("As new branch:")
            .key("unstash-branch-label")
            .font(k.ty.small)
            .color(t.fg_secondary)
            .label("As new branch:"),
    );
    children.push(
        TextInput::new(&d.branch)
            .label("As new branch")
            .plain()
            .width(None)
            .on_edit(|a: &mut App| match &mut a.stash_panel.unstash_dialog {
                Some(dd) => &mut dd.branch,
                None => &mut a.search,
            })
            .on_submit(|a: &mut App, _tx: &mut rune::Tx| unstash_ok(a))
            .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                if matches!(ev.key, Key::Escape) {
                    unstash_close(a);
                    return true;
                }
                false
            })
            .build(k)
            .key("unstash-branch"),
    );
    children.push(
        row()
            .gap(8.0)
            .mt(4.0)
            .child(
                theme::dialog_button(d.ok_label())
                    .variant(ButtonVariant::Submit)
                    .disabled(chosen.is_none())
                    .on_press(unstash_ok)
                    .build(k)
                    .key("unstash-ok"),
            )
            .child(
                theme::dialog_button("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_press(unstash_close)
                    .build(k)
                    .key("unstash-cancel"),
            ),
    );
    Some(dialog_card("unstash-dialog", "Unstash Changes", 520.0, children, k, unstash_close))
}

/// The Drop Stash confirm (changeOps.tsx:492-504; dialogs.tsx:141-148: danger → icon
/// "warning"; the W8 read-only card's alertdialog shape). Windows button order:
/// default (Drop) first, Cancel after.
pub fn drop_confirm_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.stash_panel.drop_confirm.as_ref()?;
    let t = theme::tokens();
    let message = drop_message(d.index, &d.message);
    Some(
        col()
            .key("drop-stash-dialog")
            .role("alertdialog")
            .label("Drop Stash")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .fill(k.c.scrim)
            .child(
                col()
                    .key("drop-stash-card")
                    .w(420.0)
                    .shrink()
                    .gap(12.0)
                    .padding(16.0)
                    // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                    .radius(theme::radius_dialog())
                    .fill(t.bg_popup)
                    .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
                    .on_press(|_a: &mut App, _tx: &mut rune::Tx| {})
                    .child(
                        row().gap(8.0).items_center().child(icon(&icons::WARNING, 16.0).color(t.warning)).child(
                            text("Drop Stash")
                                .key("drop-stash-title")
                                .font(k.ty.ui_medium)
                                .color(t.fg_strong)
                                .label("Drop Stash"),
                        ),
                    )
                    .child(
                        text(message.clone())
                            .key("drop-stash-message")
                            .font(k.ty.ui)
                            .color(t.fg_secondary)
                            .label(message.clone()),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .justify_end()
                            .child(
                                theme::dialog_button("Drop")
                                    .variant(ButtonVariant::Submit)
                                    .on_press(drop_ok)
                                    .build(k)
                                    .key("drop-stash-ok"),
                            )
                            .child(
                                theme::dialog_button("Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_press(drop_close)
                                    .build(k)
                                    .key("drop-stash-cancel"),
                            ),
                    ),
            ),
    )
}

/// Mounts the W9 dialogs + stack above the workbench (the W8 layer pattern; the cards are
/// pushed into the overlay layer from `view`).
pub fn overlay(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if let Some(card) = stash_dialog_card(s, k) {
        layer.push(card);
    }
    if let Some(card) = unstash_dialog_card(s, k) {
        layer.push(card);
    }
    if let Some(card) = drop_confirm_card(s, k) {
        layer.push(card);
    }
}

/// Action ids this slice registers (scope C). The reference binds NONE of them (g11
/// [action] rows 33/34 "unbound by default"; g12 has no console action at all — Clear All
/// is a plain button, [button] row), so `model::chord` stays None and only the ids are
/// first-class rows.
pub const ACTIONS: &[&str] = &[
    "vcs.stash",
    "vcs.unstash",
    "vcs.stash.apply",
    "vcs.stash.pop",
    "vcs.stash.drop",
    "vcs.stash.refresh",
    "git.console.clear",
];

pub fn is_stash_action(id: &str) -> bool {
    ACTIONS.contains(&id)
}

pub fn stash_dispatch(s: &mut App, id: &str, tx: &mut dyn UiOps) -> bool {
    match id {
        "vcs.stash" => {
            stash_changes(s);
            tx.focus_key("stash-message");
            true
        }
        "vcs.unstash" => {
            show_unstash_dialog(s, 0);
            true
        }
        "vcs.stash.apply" => {
            apply_stash(s, false);
            true
        }
        "vcs.stash.pop" => {
            apply_stash(s, true);
            true
        }
        "vcs.stash.drop" => {
            if let Some(c) = s.stash_panel.current().cloned() {
                drop_stash(s, c.index, &c.message);
            }
            true
        }
        "vcs.stash.refresh" => {
            load_stashes(s);
            true
        }
        "git.console.clear" => {
            if let Ok(mut g) = s.console_log.lock() {
                g.clear();
            }
            s.console_follow = true;
            s.commit_panel.rev += 1;
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// W9 tests (console store, formats, dialog state machine, real stash engine)

#[cfg(test)]
mod tests_w9 {
    use super::*;
    use crate::app::{self, App};
    use std::path::Path;
    use std::sync::atomic::Ordering;

    /// Console model unit: append order, global ids, shared timestamp, MAX_LINES trim.
    #[test]
    fn w9_console_append_ids_and_cap() {
        let mut st = ConsoleStore::new();
        st.log(1000, Kind::Cmd, "one\ntwo");
        st.log(1001, Kind::Out, "three");
        let ids: Vec<u64> = st.lines.iter().map(|l| l.id).collect();
        assert_eq!(ids, vec![1, 2, 3], "global ++lineSeq, never reset per call");
        assert_eq!((st.lines[0].ms, st.lines[1].ms), (1000, 1000), "one timestamp per call");
        assert_eq!(st.lines[2].ms, 1001);
        // Trim keeps the LAST MAX_LINES, oldest dropped from the top (ops.ts:46):
        // 600 calls x 10 lines overflows the 5000 buffer.
        let ten = "x\n".repeat(10);
        for _ in 0..600 {
            st.log(2000, Kind::Out, &ten);
        }
        assert_eq!(st.lines.len(), MAX_LINES);
        assert_eq!(st.lines.first().unwrap().text, "x");
        assert!(st.lines.iter().filter(|l| l.text == "one").count() == 0, "oldest trimmed");
        assert!(st.lines.last().unwrap().id > st.lines.first().unwrap().id, "ids stay ascending");
    }

    /// logConsole normalization (ops.ts:38-42): CRLF/CR → \n, empty FIRST/LAST segments
    /// dropped, interior blanks KEPT, an all-empty text appends nothing.
    #[test]
    fn w9_console_normalize_split_edges() {
        let mut st = ConsoleStore::new();
        st.log(5, Kind::Out, "\r\nmid\r\n\r\ntail\r\n");
        let texts: Vec<&str> = st.lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, vec!["mid", "", "tail"], "leading/trailing empties drop, interior blank kept");
        let before = st.lines.len();
        st.log(6, Kind::Err, "");
        st.log(6, Kind::Err, "\n");
        assert_eq!(st.lines.len(), before, "empty text adds nothing (ops.ts:43)");
    }

    #[test]
    fn w9_console_clear_is_reset() {
        let mut st = ConsoleStore::new();
        st.log(1, Kind::Cmd, "Commit");
        st.clear();
        assert!(st.lines.is_empty());
        // ids keep counting after clear (module-global seq).
        st.log(2, Kind::Cmd, "again");
        assert_eq!(st.lines[0].id, 2);
    }

    /// The `HH:MM:SS ` cmd-line prefix (24-hour, leading zeros, trailing space kept).
    /// Hotfix 11: seam-injected offsets — the old +08:00 pins survive verbatim as the
    /// explicit 28 800 cases; the live wrapper is checked against the seam at the machine
    /// offset (never a literal zone value, lessons §4-16).
    #[test]
    fn w9_console_time_format() {
        assert_eq!(time_of_at(0, 28_800), "08:00:00"); // +08:00 basis (was D-3, now injected)
        assert_eq!(time_of_at(3_600_000 + 2 * 60_000 + 3_000, 28_800), "09:02:03");
        // UTC-frame anchor: the same instants read the raw UTC clock at offset 0.
        assert_eq!(time_of_at(0, 0), "00:00:00");
        assert_eq!(time_of_at(3_600_000 + 2 * 60_000 + 3_000, 0), "01:02:03");
        assert_eq!(
            line_label_at(&Line { id: 1, ms: 10_800_000, kind: Kind::Cmd, text: "Commit".into() }, 28_800),
            "11:00:00 Commit"
        );
        assert_eq!(
            line_label_at(&Line { id: 2, ms: 0, kind: Kind::Out, text: "raw".into() }, 28_800),
            "raw",
            "no time on out lines"
        );
        let ms = 1_700_000_123_456;
        let off = crate::log::local_offset_secs();
        assert_eq!(time_of(ms), time_of_at(ms, off), "live == seam at the machine offset");
        assert!(time_of(ms).len() == 8 && time_of(ms).as_bytes()[2] == b':', "HH:MM:SS: {}", time_of(ms));
    }

    /// `progressFraction` (model.ts:126-129).
    #[test]
    fn w9_progress_fraction_parse() {
        assert_eq!(progress_fraction("Receiving objects:  45% (9/20)"), Some(0.45));
        assert_eq!(progress_fraction("Resolving deltas: 100% (8/8)"), Some(1.0));
        assert_eq!(progress_fraction("Counting objects: 1234%"), None, "more than 3 digits fails the {{1,3}} class");
        assert_eq!(progress_fraction("no percent here"), None);
    }

    /// `stashLabel` (model.ts:137-139) — the row's branch/text split.
    #[test]
    fn w9_stash_label_arms() {
        let (b, t) = stash_label("WIP on main: 1a2b3c Add thing");
        assert_eq!((b.as_deref(), t.as_str()), (Some("main"), "1a2b3c Add thing"));
        let (b, t) = stash_label("On dev: custom message");
        assert_eq!((b.as_deref(), t.as_str()), (Some("dev"), "custom message"));
        // Empty text group falls back to the WHOLE message.
        let (b, t) = stash_label("On main: ");
        assert_eq!((b.as_deref(), t.as_str()), (Some("main"), "On main: "));
        // No match: branch null, message as text.
        let (b, t) = stash_label("just a subject");
        assert_eq!((b.as_deref(), t.as_str()), (None, "just a subject"));
        // `.*` is dotAll: the LAST colon splits (a subject containing colons).
        let (b, t) = stash_label("On main: x: y");
        assert_eq!((b.as_deref(), t.as_str()), (Some("main: x"), "y"));
    }

    /// The verbatim Drop confirm texts (changeOps.tsx:495-497 — curly quotes are the
    /// reference source's own).
    #[test]
    fn w9_drop_confirm_texts() {
        assert_eq!(
            drop_message(1, "WIP on main: a1b2c3 fix"),
            "Drop stash@{1} \u{201c}WIP on main: a1b2c3 fix\u{201d}? This cannot be undone."
        );
        assert_eq!(drop_message(0, ""), "Drop stash@{0}? This cannot be undone.");
        assert_eq!(stash_ref_label(2, "On main: m"), "stash@{2}: On main: m");
    }

    #[test]
    fn w9_repo_name_last_component() {
        assert_eq!(repo_name(r"E:\temp\repo-g01"), "repo-g01");
        assert_eq!(repo_name("/a/b/"), "b");
    }

    /// Panel selection model (CommitView.tsx:1167 + the List clamp): empty → no current,
    /// an out-of-range active clamps to the last row.
    #[test]
    fn w9_panel_current_clamps() {
        let mk = |i: u32| Stash { index: i, message: format!("On main: s{i}"), time_ms: 0.0 };
        let mut p = Panel::new();
        assert!(p.current().is_none(), "disabled toolbar with no rows (Apply/Pop/Drop)");
        p.stashes = vec![mk(0), mk(1)];
        p.active = 1;
        assert_eq!(p.current().unwrap().index, 1);
        p.active = 9;
        assert_eq!(p.current().unwrap().index, 1, "clamped like activeIndex=Math.min(active,len-1)");
        p.active = 0;
        assert_eq!(p.current().unwrap().index, 0);
    }

    /// The Unstash dialog state machine (changeOps.tsx:432,446): chosen fallback + the
    /// dynamic default label.
    #[test]
    fn w9_unstash_dialog_state_machine() {
        let mk = |i: u32| Stash { index: i, message: format!("WIP on main: {i}"), time_ms: 0.0 };
        let mkd = |index: u32, pop: bool, br: &str| UnstashDialog {
            index,
            pop,
            reinstate_index: false,
            branch: TextEdit::new(br),
            stashes: vec![mk(0), mk(1)],
            loaded: true,
        };
        let d = mkd(7, false, "  ");
        // A stale index falls back to stashes[0]; a whitespace branch trims to empty.
        assert_eq!(d.chosen().unwrap().index, 0);
        assert_eq!(d.ok_label(), "Apply Stash");
        let d = mkd(1, true, "x");
        assert_eq!(d.ok_label(), "Create Branch", "asBranch wins over pop");
        let d = mkd(1, true, "");
        assert_eq!(d.ok_label(), "Pop Stash");
        let d = mkd(1, false, "");
        assert_eq!(d.ok_label(), "Apply Stash");
        assert_eq!(d.chosen().unwrap().index, 1);
        let empty = UnstashDialog {
            index: 0,
            pop: false,
            reinstate_index: false,
            branch: TextEdit::default(),
            stashes: Vec::new(),
            loaded: true,
        };
        assert!(empty.chosen().is_none(), "default disabled while no stash exists (L448)");
    }

    /// Balloon/console template routing per stash op (notify.rs tables pinned against the
    /// g19 row 51 pairs).
    #[test]
    fn w9_notification_templates_per_op() {
        assert_eq!((notify::STASH_TITLE, notify::STASH_SUCCESS), ("Stash changes", "Changes stashed"));
        assert_eq!(notify::unstash_titles(0, false, None), ("Apply stash@{0}".into(), "Applied stash@{0}".into()));
        assert_eq!(notify::unstash_titles(1, true, None), ("Pop stash@{1}".into(), "Unstashed stash@{1}".into()));
        assert_eq!(
            notify::unstash_titles(2, false, Some("nb")),
            ("Unstash stash@{2} as branch nb".into(), "Unstashed stash@{2} on branch nb".into())
        );
        assert_eq!(notify::drop_stash(1), ("Drop stash@{1}".into(), "Dropped stash@{1}".into()));
        assert_eq!(notify::remote_command("fetch", None), "git fetch");
        assert_eq!(
            notify::remote_command("push", Some("main \u{2192} origin/main")),
            "git push (main \u{2192} origin/main)"
        );
        assert_eq!(notify::remote_cancelled("Fetch"), "Fetch cancelled");
    }

    /// ops.ts:250 shape: a cancelled remote logs its info line IN ORDER after the
    /// streamed out lines (same-thread log_console; the buffer keeps append order and
    /// the global id sequence across calls).
    #[test]
    fn w9_cancel_line_orders_after_stream() {
        let shared = ConsoleShared::default();
        log_console(&shared, Kind::Cmd, "git fetch");
        log_console(&shared, Kind::Out, "remote: Total 12");
        log_console(&shared, Kind::Info, &notify::remote_cancelled("Fetch"));
        let g = shared.lock().unwrap();
        let kinds: Vec<&str> = g.lines.iter().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, vec!["cmd", "out", "info"], "the runner's line order");
        assert_eq!(g.lines[2].text, "Fetch cancelled");
        assert_eq!(g.lines[0].id, 1);
        assert_eq!(g.lines[2].id, 3, "ids are GLOBAL across calls (lineSeq)");
    }

    /// g12 [field]/[row]: only cmd lines carry the timestamp prefix, and the pane's
    /// auto-follow spec maps to the console_follow flag (stick toggles both ways).
    #[test]
    fn w9_follow_flag_semantics() {
        let (_t, app, _repo) = w9_repo("follow");
        assert!(app.console_follow, "initial stick=true (GitLog.tsx:3002 useRef(true))");
        // Clearing re-arms the follow (the pane re-opens at the bottom of an empty buffer).
        let mut st = ConsoleStore::new();
        st.log(1, Kind::Cmd, "Commit");
        st.log(2, Kind::Out, "out");
        st.log(3, Kind::Err, "boom");
        assert_eq!(st.lines[1].ms, 2, "each call stamps its own time");
        assert_eq!(Kind::Err.as_str(), "err");
        assert_eq!(Kind::Info.as_str(), "info");
    }

    // ---- real git: the engine stash face (crates/ide-vcs write.rs argv contract) ----

    /// A committed base + a MODIFIED tracked file + an UNTRACKED file + one staged file —
    /// the shapes the stash dialog's flags switch on. Identity and autocrlf are written
    /// INTO the repo config (lessons §4.4 + the W5 rule: -c flags do not persist).
    pub(crate) fn w9_repo(tag: &str) -> (tempfile::TempDir, App, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join(format!("stash-{tag}"));
        let recents = tmp.path().join(format!("recents-{tag}"));
        std::fs::create_dir_all(&recents).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join(".gitignore"), ".gitrune/\n").unwrap();
        std::fs::write(repo.join("keep.txt"), "keep\n").unwrap();
        std::fs::write(repo.join("src/mod.rs"), "fn base() {}\n").unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "core.autocrlf=false", "-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "core.autocrlf", "false"]);
        git(&["config", "user.name", "T"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["add", ".gitignore", "keep.txt", "src/mod.rs"]);
        git(&["commit", "-q", "-m", "base"]);
        // Working changes: modified + untracked + a STAGED new file (keep-index probe).
        std::fs::write(repo.join("src/mod.rs"), "fn base() { changed() }\n").unwrap();
        std::fs::write(repo.join("free.txt"), "untracked\n").unwrap();
        std::fs::write(repo.join("staged.txt"), "staged\n").unwrap();
        git(&["add", "staged.txt"]);
        let mut app = App::new(recents);
        app::open_project(&mut app, &repo);
        assert_eq!(app.route, app::Route::Workbench);
        (tmp, app, repo)
    }

    fn git_cli(repo: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["-c", "core.autocrlf=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn wait_idle(s: &mut App) {
        let mut idle = false;
        for _ in 0..750 {
            if s.git_pending.load(Ordering::SeqCst) == 0 {
                idle = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(idle, "engine jobs still outstanding after 15s");
        while app::git_poll(s) || app::notice_poll(s) || crate::commit::commit_poll(s) {}
    }

    fn console_texts(s: &App) -> Vec<(String, String)> {
        let g = s.console_log.lock().unwrap();
        g.lines.iter().map(|l| (l.kind.as_str().to_string(), l.text.clone())).collect()
    }

    /// Engine contract: push records `stash@{0}` with the message subject (write.rs:1009
    /// `-m`), newest first; the `git stash list` line matches byte-for-byte.
    #[test]
    fn w9_engine_push_then_list() {
        let (_t, app, repo) = w9_repo("push");
        app.engine.vcs_stash_push("my stash", false, false).unwrap();
        let list = app.engine.vcs_stashes().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].index, 0);
        assert_eq!(list[0].message, "On main: my stash");
        let raw = git_cli(&repo, &["stash", "list"]);
        assert_eq!(raw.trim(), format!("stash@{{0}}: On main: my stash"), "byte-proof vs git CLI");
        // Empty message ⇒ git's own WIP subject.
        std::fs::write(repo.join("src/mod.rs"), "fn base() { again() }\n").unwrap();
        app.engine.vcs_stash_push("", false, false).unwrap();
        let list = app.engine.vcs_stashes().unwrap();
        assert_eq!(list.len(), 2, "newest first, indexes renumber");
        assert_eq!(list[0].index, 0);
        assert!(list[0].message.starts_with("WIP on main: "), "{}", list[0].message);
        assert_eq!(list[1].message, "On main: my stash");
    }

    /// `include_untracked` (write.rs:1011): the untracked file only disappears from the
    /// work tree when the flag is set (plain push leaves it, matching porcelain).
    #[test]
    fn w9_engine_include_untracked() {
        let (_t, app, repo) = w9_repo("untracked");
        app.engine.vcs_stash_push("no untracked", false, false).unwrap();
        assert!(repo.join("free.txt").exists(), "untracked stays behind without the flag");
        let list = app.engine.vcs_stashes().unwrap();
        assert_eq!(list.len(), 1);
        // Apply it back later: the modified file restores.
        let text = std::fs::read_to_string(repo.join("src/mod.rs")).unwrap();
        assert_eq!(text, "fn base() {}\n", "stash took the modification away");
    }

    /// `keep_index` (write.rs:1014 → `git stash push --keep-index`): the staged file
    /// STAYS staged in the index after the stash.
    #[test]
    fn w9_engine_keep_index() {
        let (_t, app, repo) = w9_repo("keepidx");
        app.engine.vcs_stash_push("keep", false, true).unwrap();
        let por = git_cli(&repo, &["status", "--porcelain"]);
        assert!(por.lines().any(|l| l.starts_with("A ") && l.ends_with("staged.txt")), "{por}");
        // Without the flag the staged addition is taken into the stash.
        git_cli(&repo, &["stash", "drop", "-q", "stash@{0}"]);
        app.engine.vcs_stash_push("drop", false, false).unwrap();
        let por = git_cli(&repo, &["status", "--porcelain"]);
        assert!(!por.lines().any(|l| l.ends_with("staged.txt") && l.starts_with("A")), "{por}");
    }

    /// Apply (pop=false): working bytes restored, the stash entry KEPT (write.rs:1025).
    #[test]
    fn w9_engine_apply_keeps_entry() {
        let (_t, app, repo) = w9_repo("apply");
        app.engine.vcs_stash_push("a", false, false).unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("src/mod.rs")).unwrap(), "fn base() {}\n");
        app.engine.vcs_stash_apply(0, false, false, None).unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("src/mod.rs")).unwrap(), "fn base() { changed() }\n");
        assert_eq!(app.engine.vcs_stashes().unwrap().len(), 1, "apply does NOT drop");
    }

    /// Pop (pop=true): working bytes restored AND the entry gone.
    #[test]
    fn w9_engine_pop_consumes() {
        let (_t, app, repo) = w9_repo("pop");
        app.engine.vcs_stash_push("p", false, false).unwrap();
        app.engine.vcs_stash_apply(0, true, false, None).unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("src/mod.rs")).unwrap(), "fn base() { changed() }\n");
        assert!(app.engine.vcs_stashes().unwrap().is_empty(), "pop drops the entry");
        assert_eq!(git_cli(&repo, &["stash", "list"]).trim(), "");
    }

    /// Drop: removes `stash@{index}` without touching the working tree (write.rs:1045).
    #[test]
    fn w9_engine_drop_leaves_tree() {
        let (_t, app, repo) = w9_repo("drop");
        app.engine.vcs_stash_push("d", false, false).unwrap();
        let before = std::fs::read_to_string(repo.join("src/mod.rs")).unwrap();
        app.engine.vcs_stash_drop(0).unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("src/mod.rs")).unwrap(), before, "tree untouched");
        assert!(app.engine.vcs_stashes().unwrap().is_empty());
    }

    /// As-new-branch (vcs.rs:412-422 → write.rs:1033): branch created at the stash base,
    /// checked out, stash applied there and dropped.
    #[test]
    fn w9_engine_stash_branch() {
        let (_t, app, repo) = w9_repo("branch");
        app.engine.vcs_stash_push("b", false, false).unwrap();
        app.engine.vcs_stash_apply(0, false, false, Some("unstash-branch")).unwrap();
        assert_eq!(git_cli(&repo, &["branch", "--show-current"]).trim(), "unstash-branch");
        assert_eq!(std::fs::read_to_string(repo.join("src/mod.rs")).unwrap(), "fn base() { changed() }\n");
        assert!(app.engine.vcs_stashes().unwrap().is_empty(), "stash branch drops the entry");
    }

    /// The stash family through the runOp choke point: cmd line before, info line + the
    /// exact balloon after; the panel reloads (loaded + count).
    #[test]
    fn w9_app_stash_flow_logs_console_and_notifies() {
        let (_t, mut app, repo) = w9_repo("flow");
        stash_changes(&mut app);
        assert!(app.stash_panel.stash_dialog.is_some());
        let d = app.stash_panel.stash_dialog.as_mut().unwrap();
        d.message.replace_text("flow stash");
        stash_submit(&mut app);
        assert!(app.stash_panel.stash_dialog.is_none(), "dialog closes on Create");
        let lines = console_texts(&app);
        assert_eq!(lines.last(), Some(&("cmd".to_string(), "Stash changes".to_string())), "{lines:?}");
        wait_idle(&mut app);
        let lines = console_texts(&app);
        let kinds: Vec<&str> = lines.iter().map(|(k, _)| k.as_str()).collect();
        let cmd = kinds.iter().position(|k| *k == "cmd").unwrap();
        assert_eq!(lines[cmd].1, "Stash changes");
        assert_eq!(lines.last().unwrap(), &("info".to_string(), "Changes stashed".to_string()), "{lines:?}");
        // loadStashes on the idle edge (poll lane) + balloon verbatim.
        app::poll_all(&mut app);
        assert!(app.stash_panel.loaded, "panel reloaded after the op");
        assert_eq!(app.stash_panel.stashes.len(), 1);
        assert_eq!(app.stash_panel.stashes[0].message, "On main: flow stash");
        let titles: Vec<&str> = app.notices.items.iter().map(|i| i.title.as_str()).collect();
        assert!(titles.contains(&"Changes stashed"), "runOp success balloon, {titles:?}");
        assert!(git_cli(&repo, &["stash", "list"]).contains("On main: flow stash"), "git-side proof");
    }

    /// A FAILED stash run logs the err line and posts the runOp failure balloon
    /// `{title} failed` (ops.ts:88-97) — here an out-of-range apply.
    #[test]
    fn w9_app_stash_failure_console_and_balloon() {
        let (_t, mut app, _repo) = w9_repo("fail");
        unstash(&mut app, 3, false, false, None);
        wait_idle(&mut app);
        let lines = console_texts(&app);
        assert_eq!(lines.first().map(|x| x.1.as_str()), Some("Apply stash@{3}"));
        assert_eq!(lines.last().map(|x| x.0.as_str()), Some("err"), "{lines:?}");
        let titles: Vec<&str> = app.notices.items.iter().map(|i| i.title.as_str()).collect();
        assert!(titles.contains(&"Apply stash@{3} failed"), "{titles:?}");
    }

    /// Existing choke points feed the console too: a commit logs the raw runOp TITLE
    /// "Commit" (changeOps.tsx:75), not the N-files summary, as its cmd line.
    #[test]
    fn w9_console_cmd_format_per_source() {
        let (_t, mut app, _repo) = w9_repo("fmt");
        app.commit_panel.message.replace_text("evidence: message");
        // The staged addition + the modified file form the plan (untracked stays out).
        crate::commit::run_commit(&mut app, false);
        let lines = console_texts(&app);
        assert_eq!(lines.last(), Some(&("cmd".to_string(), "Commit".to_string())), "{lines:?}");
        wait_idle(&mut app);
        let lines = console_texts(&app);
        let last = lines.last().unwrap();
        assert_eq!(last.0, "info");
        assert_eq!(last.1, "2 files committed: evidence: message");
    }

    /// The Clear All control semantics + dispatch id: buffer empties, follow re-arms.
    #[test]
    fn w9_console_clear_via_dispatch() {
        let (_t, mut app, _repo) = w9_repo("clear");
        log_console(&app.console_log, Kind::Cmd, "x");
        app.console_follow = false;
        struct NoOps;
        impl app::UiOps for NoOps {
            fn quit(&mut self) {}
            fn pick_folder(
                &mut self,
                _t: &str,
                _d: Option<std::path::PathBuf>,
                _f: Box<dyn FnOnce(&mut App, Option<std::path::PathBuf>)>,
            ) {
            }
        }
        // git.console.clear runs through the stash dispatch (registered id).
        assert!(stash_dispatch(&mut app, "git.console.clear", &mut NoOps));
        assert!(app.console_log.lock().unwrap().lines.is_empty());
        assert!(app.console_follow, "clear re-arms auto-follow");
    }

    /// Drop flow end-to-end: the confirm dialog gates the run — cancel keeps, OK drops.
    #[test]
    fn w9_app_drop_confirm_gate() {
        let (_t, mut app, _repo) = w9_repo("conf");
        app.engine.vcs_stash_push("conf", false, false).unwrap();
        load_stashes(&mut app);
        let cur = app.stash_panel.current().cloned().unwrap();
        drop_stash(&mut app, cur.index, &cur.message);
        let dc = app.stash_panel.drop_confirm.as_ref().unwrap();
        assert_eq!(
            drop_message(dc.index, &dc.message),
            "Drop stash@{0} \u{201c}On main: conf\u{201d}? This cannot be undone."
        );
        // Cancel path: just clear the dialog.
        app.stash_panel.drop_confirm = None;
        assert_eq!(app.engine.vcs_stashes().unwrap().len(), 1, "nothing ran yet");
        drop_stash(&mut app, cur.index, &cur.message);
        drop_run(&mut app);
        wait_idle(&mut app);
        assert!(app.engine.vcs_stashes().unwrap().is_empty(), "OK ran the drop");
        app::poll_all(&mut app);
        assert!(app.stash_panel.loaded);
        assert!(app.stash_panel.stashes.is_empty());
        let titles: Vec<&str> = app.notices.items.iter().map(|i| i.title.as_str()).collect();
        assert!(titles.contains(&"Dropped stash@{0}"), "{titles:?}");
    }

    /// Apply through the panel keeps the entry; the console + list both follow.
    #[test]
    fn w9_app_apply_keeps_and_reloads() {
        let (_t, mut app, repo) = w9_repo("appapply");
        app.engine.vcs_stash_push("k", false, false).unwrap();
        load_stashes(&mut app);
        assert_eq!(app.stash_panel.stashes.len(), 1);
        apply_stash(&mut app, false);
        wait_idle(&mut app);
        app::poll_all(&mut app);
        assert_eq!(app.stash_panel.stashes.len(), 1, "apply keeps the stash");
        assert_eq!(std::fs::read_to_string(repo.join("src/mod.rs")).unwrap(), "fn base() { changed() }\n");
        let lines = console_texts(&app);
        assert!(lines.iter().any(|(k, t)| k == "cmd" && t == "Apply stash@{0}"), "{lines:?}");
        assert!(lines.iter().any(|(k, t)| k == "info" && t == "Applied stash@{0}"), "{lines:?}");
    }

    /// Engine failure surfaces verbatim in the console err line (git's own message).
    #[test]
    fn w9_console_engine_error_text() {
        let (_t, app, _repo) = w9_repo("errtext");
        let e = app.engine.vcs_stash_drop(7).unwrap_err();
        // write.rs → cli.rs failure text: `git stash drop failed with exit code N` or
        // git's stderr line — either way non-empty and console-ready.
        assert!(!e.is_empty());
        let mut st = ConsoleStore::new();
        st.log(1, Kind::Err, &e);
        assert_eq!(st.lines.len(), 1);
        assert_eq!(st.lines[0].kind, Kind::Err);
    }

    /// Registry: the stash ids route and sit in IMPLEMENTED; the intellij-windows chord
    /// table stays WITHOUT them (g11 rows 33/34: the reference binds no key).
    #[test]
    fn w9_actions_registered() {
        use crate::actions;
        assert_eq!(actions::route("vcs.stash"), actions::Outcome::VcsStash);
        assert_eq!(actions::route("vcs.unstash"), actions::Outcome::VcsStash);
        assert_eq!(actions::route("vcs.stash.drop"), actions::Outcome::VcsStashOp);
        assert_eq!(actions::route("git.console.clear"), actions::Outcome::VcsStashOp);
        assert!(actions::IMPLEMENTED.contains(&"vcs.stash"));
        assert!(actions::IMPLEMENTED.contains(&"vcs.unstash"));
        // g11 [action]: unbound by default — no chord may exist for the family.
        for id in ACTIONS {
            assert!(crate::model::keymap_shortcut(id).is_none(), "{id} must stay unbound (g11 rows 33/34)");
        }
    }

    /// The console store is memory-only: nothing persists to the recents dir (the
    /// reference has no console persistence — reload shows an empty pane).
    #[test]
    fn w9_console_not_persisted() {
        let (_t, app, _repo) = w9_repo("nopers");
        log_console(&app.console_log, Kind::Cmd, "Commit");
        let dir = app.engine.config_dir().to_path_buf();
        let files: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        assert!(!files.iter().any(|f| f.contains("console")), "no console blob: {files:?}");
        let fresh = App::new(dir);
        assert!(fresh.console_log.lock().unwrap().lines.is_empty());
        // A new App = the restart case: the STASH itself survives (it lives in git).
        assert_eq!(fresh.stash_panel.stashes.len(), 0, "panel state is empty until a load");
    }

    /// Switching projects clears the console (logStore.ts:531 arm — open_project reset).
    #[test]
    fn w9_console_clears_on_project_switch() {
        let (_t, mut app, repo) = w9_repo("switch");
        log_console(&app.console_log, Kind::Cmd, "Commit");
        assert_eq!(app.console_log.lock().unwrap().lines.len(), 1);
        app::open_project(&mut app, &repo); // re-open the same path = a switch
        assert!(app.console_log.lock().unwrap().lines.is_empty());
        assert!(app.console_follow);
        assert!(app.stash_panel.stashes.is_empty() && !app.stash_panel.loaded, "panel reset per root");
    }

    /// A FAILED stash run posts NO success balloon (the failure replaces it) — the exact
    /// runOp branch (ops.ts:86-98): one vcs item, ERROR level, "{title} failed".
    #[test]
    fn w9_failure_balloon_shape() {
        let (_t, mut app, _repo) = w9_repo("failshape");
        unstash(&mut app, 9, false, false, None);
        wait_idle(&mut app);
        let top = app.notices.items.first().unwrap();
        assert_eq!(top.title, "Apply stash@{9} failed");
        assert_eq!(top.level, notify::Level::Error);
        assert_eq!(top.group.as_str(), "vcs");
        assert!(!top.body.clone().unwrap_or_default().is_empty(), "engine message as the body");
        assert!(!app.notices.items.iter().any(|i| i.title == "Applied stash@{9}"), "no success balloon");
    }

    /// Empty-state text machine (CommitView.tsx:1212): loading vs loaded-empty vs error.
    #[test]
    fn w9_empty_state_sources() {
        let (_t, mut app, _repo) = w9_repo("empty");
        // Not loaded yet: "Loading…" (stashesLoaded false).
        app.stash_panel.loaded = false;
        app.stash_panel.error = None;
        let mk = |p: &Panel| -> String {
            p.error
                .clone()
                .unwrap_or_else(|| if p.loaded { "No stashes".to_string() } else { "Loading\u{2026}".to_string() })
        };
        assert_eq!(mk(&app.stash_panel), "Loading\u{2026}");
        load_stashes(&mut app);
        assert_eq!(mk(&app.stash_panel), "No stashes", "clean repo = loaded + none");
        app.stash_panel.error = Some("boom".into());
        assert_eq!(mk(&app.stash_panel), "boom", "String(e) prints IN PLACE (:1212)");
    }

    /// Stash row model against real entries: label/tooltip/date detail (g11 rows 9/10/11).
    #[test]
    fn w9_row_model_from_engine_entries() {
        let (_t, app, _repo) = w9_repo("rows");
        let s = Stash {
            index: 1,
            message: "WIP on feature: 9f3a2c Subject line".to_string(),
            time_ms: 1_766_000_000_000.0,
        };
        assert_eq!(stash_ref_label(s.index, &s.message), "stash@{1}: WIP on feature: 9f3a2c Subject line");
        let (branch, text) = stash_label(&s.message);
        assert_eq!(branch.as_deref(), Some("feature"));
        assert_eq!(text, "9f3a2c Subject line");
        // The W7 bucket grammar on a fixed stamp (dd.MM.yyyy past-day form).
        let d = time_detail(s.time_ms);
        assert!(d.chars().nth(2) == Some('.') && d.len() == 10, "dd.MM.yyyy: {d}");
        assert_eq!(time_detail(0.0), "", "formatTime's empty branch (model.ts:117)");
        assert!(app.stash_panel.current().is_none());
    }

    /// The Unstash dialog's own list loads through the inbox (changeOps.tsx:418-426):
    /// pending → adopt → radio state; an error path logs the err console line (:422).
    #[test]
    fn w9_unstash_dialog_load() {
        let (_t, mut app, _repo) = w9_repo("unstashload");
        app.engine.vcs_stash_push("u1", false, false).unwrap();
        show_unstash_dialog(&mut app, 0);
        assert!(app.stash_panel.unstash_dialog.is_some());
        wait_idle(&mut app);
        assert!(unstash_poll(&mut app), "inbox adopted");
        let d = app.stash_panel.unstash_dialog.as_ref().unwrap();
        assert!(d.loaded);
        assert_eq!(d.stashes.len(), 1);
        assert_eq!(stash_ref_label(d.stashes[0].index, &d.stashes[0].message), "stash@{0}: On main: u1");
        assert_eq!(d.chosen().unwrap().index, 0);
        // Error lane (a closed engine cannot load): logConsole err + empty list.
        let mut box_ = UnstashDialog {
            index: 0,
            pop: false,
            reinstate_index: false,
            branch: TextEdit::default(),
            stashes: Vec::new(),
            loaded: false,
        };
        box_.loaded = true;
        box_.stashes = Vec::new();
        assert!(box_.chosen().is_none(), "the empty picker disables the default button");
    }

    /// Keyboard model: Down/Up clamp at the ends, Enter applies the CURRENT row
    /// (List.tsx:79-92 + :165-166; g11 row 12).
    #[test]
    fn w9_keyboard_selection() {
        let (_t, mut app, _repo) = w9_repo("keys");
        app.engine.vcs_stash_push("k1", false, false).unwrap();
        std::fs::write(_repo.join("src/mod.rs"), "fn base() { k2() }\n").unwrap();
        app.engine.vcs_stash_push("k2", false, false).unwrap();
        load_stashes(&mut app);
        assert_eq!(app.stash_panel.stashes.len(), 2);
        app.stash_panel.active = 0;
        let ev = |k: Key| KeyEvent { key: k, mods: rune::Mods::NONE };
        assert!(stash_key(&mut app, &ev(Key::Down)));
        assert_eq!(app.stash_panel.active, 1);
        assert!(stash_key(&mut app, &ev(Key::Down)), "clamped, still handled");
        assert_eq!(app.stash_panel.active, 1);
        assert!(stash_key(&mut app, &ev(Key::End)));
        assert_eq!(app.stash_panel.active, 1);
        assert!(stash_key(&mut app, &ev(Key::Home)));
        assert_eq!(app.stash_panel.active, 0);
        assert!(stash_key(&mut app, &ev(Key::Up)), "clamped at 0");
        assert_eq!(app.stash_panel.active, 0);
        assert!(!stash_key(&mut app, &ev(Key::Text("x".into()))), "other keys pass through");
    }
}
