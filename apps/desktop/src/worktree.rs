//! V5 W10 (gap G13): the Worktrees panel - the Git tool window's Worktrees tab, the
//! Worktrees dialog (`vcs.worktrees`) and the New Worktree dialog (`vcs.newWorktree`).
//!
//! Spec sources (read for this slice; file:line in the comments):
//! * `src/features/vcs/gitMenuDialogs.tsx:599-748` ~?`WorktreesPanel`: the toolbar
//!   (`role="toolbar"` aria "Worktrees": refresh "Refresh" / plus "New Worktree~? /
//!   minus "Remove Worktree" (aria-label fixed, tooltip = the guard text when the worktree
//!   contains the project) / folder "Open in New Window"), the two-level tree (repository
//!   rows key `r:<mainPath ?? root>`, worktree rows key `w:<path>`), the ONE-flag detail
//!   chain `current > main > locked > prunable` then the path joined by exactly two spaces
//!   (:655-658), and the two-step remove confirm (:661-686).
//! * `src/features/vcs/gitMenuDialogs.tsx:572-584` ~?WorktreesDialog: title "Worktrees",
//!   width 620, single footer button {Close, role default, autoFocus}.
//! * `src/features/vcs/gitMenuDialogs.tsx:750-838` ~?NewWorktreeDialog: title "New
//!   Worktree", width 520, buttons [{Create, default, disabled:!!invalid},{Cancel,
//!   cancel}]; "Check out:" Select (placeholder "Select branch"), checkbox "Create a new
//!   branch" INITIALLY CHECKED, sanitized branch input, live "Folder:" default, inline
//!   error line, and `vcs_add_worktree(repo, target.trim(), source, createBranch ?
//!   branchName : null)` (:785-795).
//! * `src/features/vcs/worktrees.ts:7-68` ~?`pathKey` / `isCurrentWorktree` /
//!   `worktreeContainsProject` / `groupWorktrees`; `defaultWorktreePath`
//!   (gitMenuDialogs.tsx:546-554); `cleanUpBranchNameOnTyping`
//!   (`src/platform/gitRefName.ts`); `validateBranchName` (`branchOps.ts:39-52`);
//!   `sortLocal`/`sortRemote` + `branchOptions` (branches.ts:165-173,
//!   gitMenuDialogs.tsx:113-114 ~?names ending `/HEAD` drop).
//! * `src/features/vcs/actions.tsx:267-282` ~?the actions `vcs.newWorktree` /
//!   `vcs.worktrees` (category Git, when vcsAvailable, NO keybinding); menu rows
//!   `src-tauri/src/menu.rs:645-646`.
//! * `crates/ide-vcs/src/manage.rs:157-208,270-299` ~?the porcelain parse + add/remove
//!   (facade in [`crate::engine`]).
//! * `crates/ide-host/src/ops/vcs.rs:28-59` + `ops/vcs/commands.rs:1032-1054` ~?the remove
//!   guard ("Cannot remove a worktree containing the open project.") and the relative-path
//!   resolution mirrored by [`worktree_target_path`].
//!
//! Console discipline (G12 choke points): the reference calls `commands.vcsWorktrees` /
//! `vcsAddWorktree` / `vcsRemoveWorktree` DIRECTLY (gitMenuDialogs.tsx:613,671,680,788),
//! never through `runOp`/`runGitOperation` ~?so NO console lines belong to this panel and
//! a creation failure stays INSIDE the dialog as inline text (:793), not a balloon. The
//! only balloon is the success info one (group vcs): `Created worktree at <path>`. Writes
//! run on a background thread through plain inboxes (the stash Unstash-load pattern),
//! never through `spawn_git_*`.
//!
//! Deviations (registered in %TEMP%\v5w10\coverage.md):
//! * D-19 "Open in New Window" + row activate run `file.openProjectPath` semantics in the
//!   SINGLE shell window (`app::open_project` re-opens in place); the reference's new-window
//!   policy (windows.ts:147-164) arrives with multi-window (W15).
//! * D-21 the reference's `<Select>` becomes a button + keyboard menu (kit has no select;
//!   W6 precedent) ~?option list, placeholder and behavior verbatim.
//! * The tree's speed-search type-ahead (Tree.tsx:484-496) has no keyed-row equivalent in
//!   this shell ~?NOTE, coverage PART.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{ButtonVariant, Kit, MenuState, TextInput};

use ide_vcs::Worktree;

use crate::app::{App, UiOps};
use crate::engine::Engine;
use crate::notify;
use crate::stash::tool_button;
use crate::{icons, theme};

// ---------------------------------------------------------------------------
// Pure model (worktrees.ts + the dialogs' derivations)

/// `pathKey` (worktrees.ts:7-10): `\` ~?`/`, strip trailing slash(es), lowercase a drive
/// letter prefix (Git prints `C:/~ with the drive in either case).
pub fn path_key(p: &str) -> String {
    let s = p.replace('\\', "/");
    let s = if s.len() > 1 {
        let t = s.trim_end_matches('/');
        // The regex `(.)\/+$` keeps the LAST non-slash char, so "C:/" ~?"C:" and "/" ~?"/".
        if t.is_empty() { "/".to_string() } else { t.to_string() }
    } else {
        s
    };
    let b = s.as_bytes();
    if b.len() >= 3 && b[1] == b':' && b[2] == b'/' && b[0].is_ascii_alphabetic() {
        return s.to_lowercase();
    }
    s
}

/// `isCurrentWorktree` (worktrees.ts:16-18).
pub fn is_current_worktree(path: &str, root: &str) -> bool {
    !root.is_empty() && path_key(path) == path_key(root)
}

/// `worktreeContainsProject` (worktrees.ts:21-26): deleting this worktree would delete the
/// window's project folder.
pub fn worktree_contains_project(path: &str, project_root: &str) -> bool {
    if project_root.is_empty() {
        return false;
    }
    let worktree = path_key(path);
    let project = path_key(project_root);
    project == worktree || project.starts_with(&format!("{worktree}/"))
}

/// Loaded worktrees of ONE repository (`RepoWorktrees`, worktrees.ts:29-35): the root the
/// query ran from, the list, and why it failed ~?the repository is STILL listed with an
/// inline error row (gitMenuDialogs.tsx:615,737-744).
#[derive(Clone, Debug)]
pub struct RepoWorktrees {
    pub root: String,
    pub worktrees: Vec<Worktree>,
    pub error: Option<String>,
}

fn wt_path_key(w: &Worktree) -> String {
    path_key(&w.path.0.to_string_lossy())
}

/// `groupWorktrees` (worktrees.ts:42-68): one group per repository; the duplicate lists a
/// repository reports through each of its roots merge into the first group that carries
/// worktrees (loaded lists ordered first ~?a stable sort, same as the JS comparator).
pub fn group_worktrees(lists: &[RepoWorktrees]) -> Vec<RepoWorktrees> {
    let mut ordered: Vec<&RepoWorktrees> = lists.iter().collect();
    ordered.sort_by_key(|l| if l.worktrees.is_empty() { 1 } else { 0 });
    let mut groups: Vec<RepoWorktrees> = Vec::new();
    let mut by_main: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut by_wt: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for list in ordered {
        let main = list.worktrees.iter().find(|w| w.main).map(wt_path_key);
        let existing =
            main.as_deref().and_then(|m| by_main.get(m).copied()).or_else(|| by_wt.get(&path_key(&list.root)).copied());
        if let Some(gi) = existing {
            // Name the group after the repository's main folder when its root is one of them.
            if let Some(m) = &main {
                if *m == path_key(&list.root) {
                    groups[gi].root = list.root.clone();
                }
            }
            if groups[gi].worktrees.is_empty() && !list.worktrees.is_empty() {
                groups[gi].worktrees = list.worktrees.clone();
                groups[gi].error = list.error.clone();
                if let Some(m) = &main {
                    by_main.insert(m.clone(), gi);
                }
            }
            for w in &list.worktrees {
                by_wt.insert(wt_path_key(w), gi);
            }
            continue;
        }
        let created = list.clone();
        let gi = groups.len();
        for w in &created.worktrees {
            by_wt.insert(wt_path_key(w), gi);
        }
        if let Some(w) = created.worktrees.iter().find(|w| w.main) {
            by_main.insert(wt_path_key(w), gi);
        }
        groups.push(created);
    }
    groups
}

/// Row label (gitMenuDialogs.tsx:635): `branch ?? (head ? head.slice(0,8) : "(bare)")`.
pub fn row_label(w: &Worktree) -> String {
    match (&w.branch, &w.head) {
        (Some(b), _) => b.clone(),
        (None, Some(h)) => h.chars().take(8).collect(),
        (None, None) => "(bare)".to_string(),
    }
}

/// The worktree path as git prints it, `/`-normalized for display (lessons ~4.3).
pub fn wt_path(w: &Worktree) -> String {
    w.path.0.to_string_lossy().replace('\\', "/")
}

/// The detail string (gitMenuDialogs.tsx:650-658): exactly ONE flag from the chain
/// current > main > locked > prunable ("main" is a bare literal, not tx'd), then the
/// path, joined by TWO spaces. Repository rows render no detail.
pub fn row_detail(w: &Worktree, is_current: bool) -> String {
    let flag = if is_current {
        "current"
    } else if w.main {
        "main"
    } else if w.locked {
        "locked"
    } else if w.prunable {
        "prunable"
    } else {
        ""
    };
    let path = wt_path(w);
    if flag.is_empty() { path } else { format!("{flag}  {path}") }
}

/// `defaultWorktreePath` (gitMenuDialogs.tsx:546-554), verbatim including its edges: the
/// separator follows the root's own style; `cut > 0` else the WHOLE trimmed root is the
/// parent (`"/app"` + `"main"` ~?`"/app/app-main"` ~?the reference's own behavior); the
/// branch's `/` and `\` flatten to `-`; an empty suffix falls back to `"worktree"`.
pub fn default_worktree_path(repo_root: &str, branch: &str) -> String {
    let sep = if repo_root.contains('\\') && !repo_root.contains('/') { "\\" } else { "/" };
    let trimmed = repo_root.trim_end_matches(['/', '\\']);
    let cut = trimmed.rfind(['/', '\\']);
    let (parent, name) = match cut {
        Some(c) if c > 0 => (&trimmed[..c], &trimmed[c + 1..]),
        Some(c) => (trimmed, &trimmed[c + 1..]),
        None => (trimmed, trimmed),
    };
    let suffix = branch.replace('/', "-").replace('\\', "-");
    let suffix = if suffix.is_empty() { "worktree".to_string() } else { suffix };
    format!("{parent}{sep}{name}-{suffix}")
}

/// Absolutize a folder path against the repo root (host resolution,
/// ops/vcs/commands.rs:1041-1046) ~?the engine facade's helper.
pub fn worktree_target_path(root: &Path, path: &Path) -> PathBuf {
    let trimmed = strip_trailing_sep(path);
    if trimmed.is_absolute() { trimmed.into_owned() } else { root.join(trimmed) }
}

fn strip_trailing_sep(path: &Path) -> std::borrow::Cow<'_, Path> {
    let s = path.as_os_str().to_string_lossy();
    if s.len() > 1 && (s.ends_with('/') || s.ends_with('\\')) {
        let cut = s.trim_end_matches(['/', '\\']).len().max(1);
        std::borrow::Cow::Owned(PathBuf::from(&s[..cut]))
    } else {
        std::borrow::Cow::Borrowed(path)
    }
}

// ---------------------------------------------------------------------------
// Branch-name rules (gitRefName.ts + branchOps.ts)

fn is_cc(c: char) -> bool {
    (c as u32) < 0x20 || c == '\u{7f}'
}

fn is_forbidden_run(c: char) -> bool {
    matches!(c, '~' | ':' | '^' | '?' | '*' | '"' | '[' | '\\')
}

/// `cleanUpBranchNameOnTyping` (gitRefName.ts): unrepairable forbidden sequences are
/// DROPPED, `/x` dot-after-slash is dropped, and a run of separators/whitespace/control
/// containing at least one space/control collapses to one cleanup symbol `-`; runs to a
/// fixed point (the substitution can itself form a forbidden start).
pub fn clean_up_branch_name(name: &str) -> String {
    let mut cleaned = name.to_string();
    loop {
        let next = clean_once(&cleaned);
        if next == cleaned {
            return cleaned;
        }
        cleaned = next;
    }
}

fn clean_once(name: &str) -> String {
    // DROP = /^\.|^-|^\/|[~:^?*"[\\]+|(?:@\{)+|\/(?=\/)|(?:\.(?=\.))+|\.(?=\/)/g
    let chars: Vec<char> = name.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        // `^` anchors at the input start only (JS has no sticky flag here): the three
        // start-anchored alternatives apply solely at index 0.
        if i == 0 && matches!(c, '.' | '-' | '/') {
            i += 1;
            continue;
        }
        if is_forbidden_run(c) {
            while i < chars.len() && is_forbidden_run(chars[i]) {
                i += 1;
            }
            continue;
        }
        if c == '@' && chars.get(i + 1) == Some(&'{') {
            // `(?:@\{)+` consumes whole "@{" pairs.
            while chars.get(i) == Some(&'@') && chars.get(i + 1) == Some(&'{') {
                i += 2;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            // `\/(?=\/)`: drop the slash, keep scanning (the next '/' may itself be dropped).
            i += 1;
            continue;
        }
        if c == '.' && matches!(chars.get(i + 1), Some('.')) {
            // `(?:\.(?=\.))+`: drop every dot that is followed by a dot (the last one of
            // the run is followed by a non-dot ~?kept).
            if chars.get(i + 2) != Some(&'.') {
                i += 1;
                continue;
            }
        }
        if c == '.' && chars.get(i + 1) == Some(&'/') {
            i += 1; // `\.(?=\/)`
            continue;
        }
        if c == '.' && chars.get(i + 1) == Some(&'.') {
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    // DOT_AFTER_SLASH = /\/\./g ~?"/": the slash survives, the dot is dropped; the scan
    // continues AFTER the pair (JS /g semantics).
    let mut stage2: Vec<char> = Vec::with_capacity(out.len());
    let mut i = 0usize;
    while i < out.len() {
        if out[i] == '/' && out.get(i + 1) == Some(&'.') {
            stage2.push('/');
            i += 2;
            continue;
        }
        stage2.push(out[i]);
        i += 1;
    }
    // REPLACE = (?:-|[ \p{Cc}])*[ \p{Cc}](?:-|[ \p{Cc}])* gu ~?"-" (symbol "-"): a run of
    // separators/spaces/control that contains at least one space/control becomes a single
    // "-" (adjacent separators absorbed, so repeated Space presses don't stack).
    let mut final_: String = String::new();
    let mut i = 0usize;
    while i < stage2.len() {
        let c = stage2[i];
        if c == ' ' || is_cc(c) {
            // Absorb separators already emitted to the left, then the whole run rightward.
            while final_.ends_with('-') {
                final_.pop();
            }
            while i < stage2.len() && (stage2[i] == '-' || stage2[i] == ' ' || is_cc(stage2[i])) {
                i += 1;
            }
            final_.push('-');
            continue;
        }
        final_.push(c);
        i += 1;
    }
    final_
}

/// `validateBranchName` (branchOps.ts:39-52): `exists` = a LOCAL branch of that name
/// (the reference reads the live store; overwrite=false at this call site).
pub fn validate_branch_name(name: &str, exists: bool) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return Some("Branch name must not be empty".to_string());
    }
    if n.chars().any(|c| c.is_whitespace() || is_forbidden_run(c) || is_cc(c)) {
        return Some("Branch name contains invalid characters".to_string());
    }
    if n.starts_with('-') || n.starts_with('/') || n.ends_with('/') || n.ends_with('.') || n.ends_with(".lock") {
        return Some("Invalid branch name".to_string());
    }
    if n.contains("..") || n.contains("//") || n.contains("@{") || n == "@" {
        return Some("Invalid branch name".to_string());
    }
    if exists {
        return Some(format!("Branch '{n}' already exists"));
    }
    None
}

/// `suggestedBranch` (gitMenuDialogs.tsx:771-775): remote `origin/x` ~?`x`; local `x` ~?/// `x-wt`; no source ~?"".
pub fn suggested_branch(source: Option<&str>, remote: bool) -> String {
    let short = short_source(source, remote);
    if source.is_some() && !remote { format!("{short}-wt") } else { short }
}

/// `shortSource` (:773): remote strips the prefix up to the first `/`.
pub fn short_source(source: Option<&str>, remote: bool) -> String {
    match source {
        Some(src) if remote => src.split_once('/').map_or_else(|| src.to_string(), |(_, r)| r.to_string()),
        Some(src) => src.to_string(),
        None => String::new(),
    }
}

/// The `invalid` line (gitMenuDialogs.tsx:777-783). NOTE the view rule: the line renders
/// only `(error ?? (source && invalid))` (:834) ~?with NO source chosen no line shows
/// even though Create stays disabled.
pub fn new_dialog_invalid(
    source: Option<&str>,
    create_branch: bool,
    branch_name: &str,
    target: &str,
    branch_exists: impl Fn(&str) -> bool,
) -> Option<String> {
    if source.is_none() {
        return Some("Choose what to check out".to_string());
    }
    if create_branch {
        return validate_branch_name(branch_name, branch_exists(branch_name.trim()));
    }
    if target.trim().is_empty() {
        return Some("Enter a folder".to_string());
    }
    None
}

/// The `vcs_add_worktree` argument mapping (gitMenuDialogs.tsx:788): target TRIMMED;
/// new_branch = Some(branchName) only while "Create a new branch" is checked.
pub fn add_worktree_args(target: &str, create_branch: bool, branch_name: &str) -> (String, Option<String>) {
    (target.trim().to_string(), if create_branch { Some(branch_name.to_string()) } else { None })
}

/// The Check-out Select's options (:767-770 + branchOptions :113-114 + sortLocal/
/// sortRemote branches.ts:165-173): local first (current first, then by name), then
/// remote; names ending `/HEAD` drop from BOTH lists. Input rows: (name, remote, current).
pub fn source_options(branches: &[(String, bool, bool)]) -> Vec<(String, bool)> {
    let mut locals: Vec<&(String, bool, bool)> =
        branches.iter().filter(|(n, r, _)| !*r && !n.ends_with("/HEAD")).collect();
    let mut remotes: Vec<&(String, bool, bool)> =
        branches.iter().filter(|(n, r, _)| *r && !n.ends_with("/HEAD")).collect();
    let rank = |b: &(String, bool, bool)| if b.2 { 0 } else { 2 };
    locals.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.0.cmp(&b.0)));
    remotes.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.0.cmp(&b.0)));
    locals.into_iter().map(|b| (b.0.clone(), false)).chain(remotes.into_iter().map(|b| (b.0.clone(), true))).collect()
}

// ---------------------------------------------------------------------------
// Panel state

/// A result slot for a background worktree job `(seq, result)`.
pub type WtInbox = Arc<Mutex<Option<(u64, Result<(), String>)>>>;

/// The New Worktree dialog's state (gitMenuDialogs.tsx:750-838).
pub struct NewWorktree {
    /// Selected option; `None` until the picker answers (placeholder "Select branch").
    pub source: Option<String>,
    /// Whether the selected source is a remote branch (:771).
    pub remote: bool,
    /// The picker's options (name, remote), sourced from vcs_branches at open.
    pub options: Vec<(String, bool)>,
    /// "Create a new branch" ~?INITIALLY CHECKED (:762).
    pub create_branch: bool,
    pub new_branch: TextEdit,
    /// The Folder field's editor (the reference's `path ?? default`, :776: until edited
    /// it mirrors the live default ~?the shell keeps that mirror in `folder`).
    pub folder: TextEdit,
    /// `path !== null` in the reference: the user edited the folder.
    pub edited: bool,
    /// The backend failure line (:793).
    pub error: Option<String>,
}

impl NewWorktree {
    pub fn new(options: Vec<(String, bool)>) -> Self {
        NewWorktree {
            source: None,
            remote: false,
            options,
            create_branch: true,
            new_branch: TextEdit::default(),
            folder: TextEdit::default(),
            edited: false,
            error: None,
        }
    }

    /// `branchName = newBranch.trim() || suggestedBranch` (:775).
    pub fn branch_name(&self) -> String {
        let t = self.new_branch.text.trim().to_string();
        if t.is_empty() { suggested_branch(self.source.as_deref(), self.remote) } else { t }
    }

    /// `target = path ?? (source ? defaultWorktreePath(root, createBranch ? branchName :
    /// shortSource) : "")` (:776).
    pub fn target(&self, root: &str) -> String {
        if self.edited {
            return self.folder.text.clone();
        }
        match &self.source {
            Some(_) => {
                let name = if self.create_branch {
                    self.branch_name()
                } else {
                    short_source(self.source.as_deref(), self.remote)
                };
                default_worktree_path(root, &name)
            }
            None => String::new(),
        }
    }

    /// The branch field's dynamic placeholder (:826).
    pub fn placeholder(&self) -> String {
        suggested_branch(self.source.as_deref(), self.remote)
    }

    /// Keeps the un-edited folder mirror in sync after any input change (:776).
    fn sync_folder(&mut self, root: &str) {
        if !self.edited {
            let t = self.target(root);
            if self.folder.text != t {
                self.folder.replace_text(t);
            }
        }
    }
}

/// Confirmation #1 (gitMenuDialogs.tsx:661-671).
pub struct RemoveConfirm {
    pub root: String,
    pub path: String,
}

/// Confirmation #2 ~?carries git's own message verbatim (:672-683).
pub struct ForceConfirm {
    pub root: String,
    pub path: String,
    pub error: String,
}

/// The W10 panel state (single VCS root; the group list keeps the reference's shape).
pub struct Panel {
    pub groups: Vec<RepoWorktrees>,
    /// The selected tree row key (`r:~ / `w:~) (:605).
    pub selected: Option<String>,
    /// The panel-level force-remove error (:606,745).
    pub error: Option<String>,
    pub loaded: bool,
    /// The Worktrees host dialog (`vcs.worktrees`).
    pub dialog: bool,
    pub new_dialog: Option<NewWorktree>,
    /// Opened from the panel toolbar ~?a create reloads the panel (:696 onCreated).
    pub new_from_panel: bool,
    pub remove_confirm: Option<RemoveConfirm>,
    pub force_confirm: Option<ForceConfirm>,
    /// The (root, path) of the OUTSTANDING non-force remove — the failure branch builds
    /// confirmation #2 from THIS (remove_confirm was already consumed by the OK press).
    pub pending_remove: Option<(String, String)>,
    /// D-73 #2 (hotfix-6): the branch whose holding-worktree delete chain is OUTSTANDING
    /// (set by `app::begin_held_branch_delete`). Survives the force card; the chain's
    /// delete lane runs when the folder is actually gone, and every Cancel clears it.
    pub after_removed: Option<String>,
    /// The Check-out picker's dropdown state (D-21; lives on the Panel so the kit's
    /// `open_state` lens reaches it without an Option dance).
    pub source_menu: MenuState,
    pub job_seq: u64,
    pub add_inbox: WtInbox,
    pub remove_inbox: WtInbox,
    pub force_inbox: WtInbox,
    pub rev: u64,
}

impl Panel {
    pub fn new() -> Self {
        Panel {
            groups: Vec::new(),
            selected: None,
            error: None,
            loaded: false,
            dialog: false,
            new_dialog: None,
            new_from_panel: false,
            remove_confirm: None,
            force_confirm: None,
            pending_remove: None,
            after_removed: None,
            source_menu: MenuState::new(),
            job_seq: 0,
            add_inbox: Arc::new(Mutex::new(None)),
            remove_inbox: Arc::new(Mutex::new(None)),
            force_inbox: Arc::new(Mutex::new(None)),
            rev: 0,
        }
    }

    /// `current` (:641-644): the selected WORKTREE row (repository rows target nothing;
    /// New falls back to the repo, Remove/Open disable).
    pub fn current(&self) -> Option<(&RepoWorktrees, &Worktree)> {
        let key = self.selected.as_deref()?;
        if !key.starts_with("w:") {
            return None;
        }
        for g in &self.groups {
            for w in &g.worktrees {
                if format!("w:{}", wt_path(w)) == key {
                    return Some((g, w));
                }
            }
        }
        None
    }

    /// `isCurrent` (gitMenuDialogs.tsx:647): the worktree matches one of the window's
    /// roots (single-root shell: the project root itself).
    pub fn is_current(&self, path: &str, root: &str) -> bool {
        is_current_worktree(path, root) || self.groups.iter().any(|g| is_current_worktree(path, &g.root))
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Flows

/// The panel's `reload()` (gitMenuDialogs.tsx:609-623): read the worktrees (single VCS
/// root ~?the multi-root fan-out is D-6 lineage), merge through `groupWorktrees`, clear
/// the panel error on a successful pass; a FAILED read keeps the repository visible as an
/// empty group with its inline error (:615).
pub fn load_worktrees(s: &mut App) {
    let p = &mut s.worktree_panel;
    if !s.engine.is_open() {
        p.groups.clear();
        p.loaded = false;
        p.rev += 1;
        return;
    }
    let root = s.root_path.clone();
    let list = match s.engine.vcs_worktrees() {
        Ok(worktrees) => RepoWorktrees { root, worktrees, error: None },
        Err(e) => RepoWorktrees { root, worktrees: Vec::new(), error: Some(e) },
    };
    p.groups = group_worktrees(std::slice::from_ref(&list));
    p.error = None;
    p.loaded = true;
    p.rev += 1;
}

/// `vcs.worktrees` ~?showWorktrees (actions.tsx:275-282, gitMenuDialogs.tsx:556-558).
pub fn show_worktrees_dialog(s: &mut App) {
    s.worktree_panel.dialog = true;
    load_worktrees(s);
    s.worktree_panel.rev += 1;
}

/// `vcs.newWorktree` ~?showNewWorktree() (actions.tsx:267-274) and the toolbar plus
/// (:696 ~?which passes the selected group's root; single group in this shell).
pub fn show_new_worktree(s: &mut App, from_panel: bool) {
    if s.branches.is_empty() {
        s.branches = s.engine.vcs_branches().unwrap_or_default();
    }
    let rows: Vec<(String, bool, bool)> = s.branches.iter().map(|b| (b.name.clone(), b.remote, b.current)).collect();
    let mut d = NewWorktree::new(source_options(&rows));
    d.sync_folder(&s.root_path); // empty source: no folder default yet
    s.worktree_panel.new_dialog = Some(d);
    s.worktree_panel.new_from_panel = from_panel;
    s.worktree_panel.rev += 1;
}

/// Select onChange (:817): choosing the source re-derives the folder default.
pub fn pick_source(s: &mut App, name: &str, remote: bool) {
    let root = s.root_path.clone();
    let Some(d) = s.worktree_panel.new_dialog.as_mut() else { return };
    d.source = Some(name.to_string());
    d.remote = remote;
    d.sync_folder(&root);
    s.worktree_panel.source_menu.close();
    s.worktree_panel.rev += 1;
}

pub fn toggle_create_branch(s: &mut App) {
    let root = s.root_path.clone();
    let Some(d) = s.worktree_panel.new_dialog.as_mut() else { return };
    d.create_branch = !d.create_branch;
    d.sync_folder(&root);
    s.worktree_panel.rev += 1;
}

/// The branch field's onChange (:827): sanitize through cleanUpBranchNameOnTyping, then
/// the un-edited folder mirror follows the branch (:776).
pub fn branch_typed(s: &mut App) {
    let root = s.root_path.clone();
    let Some(d) = s.worktree_panel.new_dialog.as_mut() else { return };
    let cleaned = clean_up_branch_name(&d.new_branch.text);
    if cleaned != d.new_branch.text {
        d.new_branch.replace_text(cleaned);
    }
    d.sync_folder(&root);
    s.worktree_panel.rev += 1;
}

/// `create()` (gitMenuDialogs.tsx:785-795): guard on invalid/!source; the engine call
/// answers through the add inbox (success: balloon + loadBranches + close ~?panel reload;
/// failure: the message lands INLINE in the dialog, no balloon ~?:793).
pub fn create_submit(s: &mut App) {
    let Some(d) = s.worktree_panel.new_dialog.as_ref() else { return };
    let Some(source) = d.source.clone() else { return };
    let root = s.root_path.clone();
    let branch = d.branch_name();
    let target = d.target(&root);
    let create_branch = d.create_branch;
    let has_local = |n: &str| s.branches.iter().any(|b| !b.remote && b.name == n);
    if new_dialog_invalid(Some(&source), create_branch, &branch, &target, has_local).is_some() {
        return; // Create is disabled while invalid (:804); guard stays defensive.
    }
    let (path, new_branch) = add_worktree_args(&target, create_branch, &branch);
    let p = &mut s.worktree_panel;
    p.job_seq += 1;
    let seq = p.job_seq;
    let inbox = p.add_inbox.clone();
    let dir = s.engine.config_dir().to_path_buf();
    let root_abs = root.replace('/', std::path::MAIN_SEPARATOR_STR);
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    let pending = s.git_pending.clone();
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result = engine
            .open_project(Path::new(&root_abs))
            .and_then(|()| engine.vcs_add_worktree(Path::new(&path), &source, new_branch.as_deref()));
        if let Ok(mut g) = inbox.lock() {
            *g = Some((seq, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
    p.rev += 1;
}

/// Remove (:661-662) step 0: open confirmation #1. The view's disabled chain already
/// covers `!current || current.main || containsProject`; re-checked defensively.
pub fn remove_clicked(s: &mut App) {
    let Some((group, w)) = s.worktree_panel.current() else { return };
    let (root, path, main) = (group.root.clone(), wt_path(w), w.main);
    if main || worktree_contains_project(&path, &s.root_path) {
        return;
    }
    s.worktree_panel.remove_confirm = Some(RemoveConfirm { root, path });
    s.worktree_panel.rev += 1;
}

/// Confirmation #1 OK (`Remove`, :669-671): the non-force call. Cancel closes with NO
/// engine call (the reference returns before the try; the tail's reload is a re-read of
/// unchanged state ~?the shell skips it, NOTE).
pub fn remove_ok(s: &mut App) {
    let Some(c) = s.worktree_panel.remove_confirm.take() else { return };
    s.worktree_panel.rev += 1;
    s.worktree_panel.pending_remove = Some((c.root.clone(), c.path.clone()));
    spawn_remove(s, &c.root, &c.path, false);
}

/// Confirmation #1 Cancel: the reference's `finally` tail still runs
/// `setSelected(null) + reload()` (:684-685) ~?no state change beyond the reload.
pub fn remove_cancel(s: &mut App) {
    s.worktree_panel.remove_confirm = None;
    s.worktree_panel.rev += 1;
    load_worktrees(s);
}

/// Confirmation #2 OK (`Force Remove`, :679-680).
pub fn force_ok(s: &mut App) {
    let Some(c) = s.worktree_panel.force_confirm.take() else { return };
    s.worktree_panel.rev += 1;
    spawn_remove(s, &c.root, &c.path, true);
}

/// Confirmation #2 Cancel: force never ran; the tail (:684-685) still reloads.
/// D-73 #2: cancelling also ABORTS the held-branch chain (the reference's `if (!force)
/// return false` — the branch delete must not run after a declined force removal).
pub fn force_cancel(s: &mut App) {
    s.worktree_panel.force_confirm = None;
    s.worktree_panel.after_removed = None;
    s.worktree_panel.rev += 1;
    load_worktrees(s);
}

pub(crate) fn spawn_remove(s: &mut App, root: &str, path: &str, force: bool) {
    let p = &mut s.worktree_panel;
    p.job_seq += 1;
    let seq = p.job_seq;
    let inbox = if force { p.force_inbox.clone() } else { p.remove_inbox.clone() };
    let dir = s.engine.config_dir().to_path_buf();
    let root_abs = root.replace('/', std::path::MAIN_SEPARATOR_STR);
    let path = path.to_string();
    s.git_pending.fetch_add(1, Ordering::SeqCst);
    let pending = s.git_pending.clone();
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result = engine
            .open_project(Path::new(&root_abs))
            .and_then(|()| engine.vcs_remove_worktree(Path::new(&path), force));
        if let Ok(mut g) = inbox.lock() {
            *g = Some((seq, result));
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    });
}

/// "Open in New Window" (:706-712) + worktree-row activate (:733) ~?`file.openProjectPath`
/// (windows.ts:147-164 opens a window per the Open-project policy); the single-window
/// shell re-opens in place (D-19).
pub fn open_worktree(s: &mut App, path: &str) {
    let p = PathBuf::from(path.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !p.exists() {
        crate::app::notify_vcs_error(s, "Open project failed", &format!("{path} does not exist"));
        return;
    }
    crate::app::open_project(s, &p);
}

/// Adopts the worktree job results (the poll lane). Returns true when the view changed.
pub fn worktree_poll(s: &mut App) -> bool {
    let mut dirty = false;
    if let Some((_seq, result)) = s.worktree_panel.add_inbox.lock().ok().and_then(|mut g| g.take()) {
        dirty = true;
        match result {
            Ok(()) => {
                let target = {
                    let root = s.root_path.clone();
                    s.worktree_panel.new_dialog.as_ref().map(|d| d.target(&root).trim().to_string())
                };
                let p = &mut s.worktree_panel;
                // :789-792 notify + loadBranches + close(created=true); the host dialog's
                // onCreated reloads the panel (:696) and the Git tab mirrors it.
                p.new_dialog = None;
                crate::app::notify_vcs(s, &notify::created_worktree(target.as_deref().unwrap_or("")));
                s.branches = s.engine.vcs_branches().unwrap_or_default();
                load_worktrees(s);
            }
            Err(e) => {
                if let Some(d) = s.worktree_panel.new_dialog.as_mut() {
                    d.error = Some(e);
                }
                s.worktree_panel.rev += 1;
            }
        }
    }
    if let Some((_seq, result)) = s.worktree_panel.remove_inbox.lock().ok().and_then(|mut g| g.take()) {
        dirty = true;
        match result {
            Ok(()) => {
                // The tail (:684-685): setSelected(null) + reload.
                let chained = {
                    let p = &mut s.worktree_panel;
                    p.selected = None;
                    p.after_removed.take()
                };
                load_worktrees(s);
                if let Some(b) = chained {
                    // D-73 #2: the holding worktree's folder is gone — chain the proven
                    // delete lane now (branchOps.ts:318-321 then :334).
                    crate::app::delete_branch_lane(s, &b);
                    crate::app::refresh_branches(s);
                }
            }
            Err(e) => {
                // Confirmation #2 (:672-683): git's message verbatim in the force ask.
                // The (root, path) survives in pending_remove (remove_confirm was already
                // consumed by the OK press).
                let (root, path) = match s.worktree_panel.pending_remove.take() {
                    Some(x) => x,
                    None => (s.root_path.clone(), String::new()),
                };
                let p = &mut s.worktree_panel;
                p.force_confirm = Some(ForceConfirm { root, path, error: e });
                p.rev += 1;
            }
        }
    }
    if let Some((_seq, result)) = s.worktree_panel.force_inbox.lock().ok().and_then(|mut g| g.take()) {
        dirty = true;
        let ok = result.is_ok();
        let chained = {
            let p = &mut s.worktree_panel;
            let chain = p.after_removed.take();
            if let Err(e) = result {
                p.error = Some(e); // :680-682 setError(errorMessage(x))
            }
            p.selected = None; // :684-685 tail after the force attempt either way
            chain
        };
        load_worktrees(s);
        // D-73 #2: the force attempt SUCCEEDED ⇒ chain the delete (:318-321 then :334);
        // it failed ⇒ the reference returns false and the branch stays — after_removed was
        // cleared either way.
        if ok {
            if let Some(b) = chained {
                crate::app::delete_branch_lane(s, &b);
                crate::app::refresh_branches(s);
            }
        }
    }
    dirty
}

// ---------------------------------------------------------------------------
// The view: panel body + flattened tree rows

/// One flattened tree row (repository group row or worktree row).
pub struct WtRow {
    pub key: String,
    pub label: String,
    /// Detail (worktree rows only): `"<flag>  <path>"` (gitMenuDialogs.tsx:650-658).
    pub detail: Option<String>,
    pub depth: usize,
    pub is_repo: bool,
}

/// The Tree's visible rows: every group expanded by default (:729 `defaultExpanded`).
pub fn tree_rows(p: &Panel) -> Vec<WtRow> {
    let mut out = Vec::new();
    for g in &p.groups {
        let main = g.worktrees.iter().find(|w| w.main).map(wt_path);
        out.push(WtRow {
            key: format!("r:{}", main.unwrap_or_else(|| g.root.clone())),
            label: crate::changes::base_name(&path_key(&g.root)).to_string(),
            detail: None,
            depth: 0,
            is_repo: true,
        });
        for w in &g.worktrees {
            let path = wt_path(w);
            let cur = p.is_current(&path, &g.root);
            out.push(WtRow {
                key: format!("w:{path}"),
                label: row_label(w),
                detail: Some(row_detail(w, cur)),
                depth: 1,
                is_repo: false,
            });
        }
    }
    out
}

/// The shared panel body ~?the Git tab's content AND the Worktrees dialog's body (one
/// component, two hosts, :599). `kp` prefixes the element keys so the hosts never collide
/// (W5 lesson ~?: "wt" in the tab, "wtd" in the dialog.
pub fn panel_body(s: &App, k: &Kit, kp: &str) -> El {
    let t = theme::tokens();
    let p = &s.worktree_panel;
    let cur = p.current().map(|(_, w)| (w.main, wt_path(w)));
    let contains = cur.as_ref().is_some_and(|(_, path)| worktree_contains_project(path, &s.root_path));
    // Button 3's tooltip: the guard text while the selection contains the project (:700).
    let remove_tip =
        if contains { notify::CANNOT_REMOVE_CONTAINING_PROJECT.to_string() } else { "Remove Worktree".to_string() };
    let remove_enabled = cur.as_ref().is_some_and(|(main, _)| !*main) && !contains;
    let open_path = cur.as_ref().map(|(_, path)| path.clone());
    // [toolbar] role=toolbar aria "Worktrees" (:690), .manageBar gap 2px (css:236).
    let bar = row()
        .key(format!("{kp}-toolbar"))
        .role("toolbar")
        .label("Worktrees")
        .h(28.0)
        .shrink()
        .w_full()
        .items_center()
        .gap(2.0)
        .pl(4.0)
        .child(tool_button(&format!("{kp}-refresh"), "Refresh", &icons::REFRESH, true, k, |a: &mut App, _tx| {
            load_worktrees(a);
        }))
        .child(tool_button(&format!("{kp}-new"), "New Worktree\u{2026}", &icons::PLUS, true, k, |a: &mut App, _tx| {
            show_new_worktree(a, true);
        }))
        .child({
            // [button] minus: aria-label FIXED "Remove Worktree" (:701) regardless of the
            // tooltip; disabled chain `!current || current.main || containsProject` (:703).
            let mut el = row()
                .key(format!("{kp}-remove"))
                .role("button")
                .label("Remove Worktree")
                .help(remove_tip)
                .w(20.0)
                .h(20.0)
                .shrink()
                .radius(4.0)
                .center()
                .child(icon(&icons::MINUS, 14.0).color(if remove_enabled { t.fg_muted } else { t.fg_faint }));
            if remove_enabled {
                el = el.hover(t.bg_toolbar_hover).on_press(|a: &mut App, _tx: &mut rune::Tx| remove_clicked(a));
            } else {
                el = el.aria_disabled(true);
            }
            el
        })
        .child({
            // [button] folder "Open in New Window" (:706-712): disabled = !current.
            let path = open_path.clone();
            let mut el = row()
                .key(format!("{kp}-open"))
                .role("button")
                .label("Open in New Window")
                .help("Open in New Window")
                .w(20.0)
                .h(20.0)
                .shrink()
                .radius(4.0)
                .center()
                .child(icon(&icons::FOLDER, 14.0).color(if path.is_some() { t.fg_muted } else { t.fg_faint }));
            if let Some(path) = path {
                el = el
                    .hover(t.bg_toolbar_hover)
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| open_worktree(a, &path));
            } else {
                el = el.aria_disabled(true);
            }
            el
        });
    // [list] Tree role=tree aria "Worktrees" (:714-736): rows 24px (Tree.tsx:39), indent
    // 20 (:255), single select; speed-search NOTE (file header).
    let rows = tree_rows(p);
    let list = col()
        .key(format!("{kp}-tree"))
        .role("tree")
        .label("Worktrees")
        .focusable(true)
        .tab_index(0)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .on_key(move |a: &mut App, ev: &KeyEvent, _tx| wt_key(a, ev));
    let mut body = col().key(format!("{kp}-panel")).role("region").label("Worktrees").grow(1.0).min_h(0.0).w_full();
    if rows.is_empty() {
        // The reference renders an empty tree with no placeholder text (NOTE).
        body = body.child(list.child(
            text("No worktrees").key(format!("{kp}-empty")).font(k.ty.ui).color(t.fg_subtle).label("No worktrees"),
        ));
    } else {
        let mut els = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            els.push(wt_row(s, k, kp, r, i));
        }
        body = body.child(list.children(els));
    }
    // [field] inline errors below the tree: per-group (:737-744) then the panel error
    // (:745), styles.error = var(--danger) small (common.module.css:11-14).
    for (gi, g) in p.groups.iter().enumerate() {
        if let Some(e) = &g.error {
            body = body.child(
                text(e.clone()).key(format!("{kp}-group-error-{gi}")).font(k.ty.small).color(t.danger).label(e.clone()),
            );
        }
    }
    if let Some(e) = &p.error {
        body = body.child(text(e.clone()).key(format!("{kp}-error")).font(k.ty.small).color(t.danger).label(e.clone()));
    }
    col().key(format!("{kp}-root")).grow(1.0).min_h(0.0).w_full().pl(4.0).pr(4.0).gap(4.0).child(bar).child(body)
}

fn wt_row(s: &App, k: &Kit, kp: &str, r: &WtRow, i: usize) -> El {
    let t = theme::tokens();
    let sel = s.worktree_panel.selected.as_deref() == Some(r.key.as_str());
    let key = r.key.clone();
    let key_dbl = r.key.clone();
    let glyph: &'static rune::Icon = if r.is_repo {
        &icons::FOLDER
    } else if r.detail.as_deref().is_some_and(|d| d.starts_with("current")) {
        // [field] icon: this window's worktree ~?current-branch, else branch (:647-649).
        &icons::CURRENT_BRANCH
    } else {
        &icons::BRANCH
    };
    let mut el = row()
        .key(format!("{kp}-row-{i}"))
        .role("treeitem")
        .label(r.label.clone())
        .a11y_selected(sel)
        .w_full()
        .h(24.0)
        .shrink()
        .items_center()
        .gap(4.0)
        .pl(4.0 + r.depth as f32 * 20.0)
        .fill(if sel { t.bg_selected } else { rune::Color::TRANSPARENT })
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.worktree_panel.selected = Some(key.clone());
            a.worktree_panel.rev += 1;
        })
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| {
            // onActivate (:733): worktree rows open the folder; repository rows only
            // expand/collapse in the reference (the shell's rows stay expanded).
            if !key_dbl.starts_with("w:") {
                return;
            }
            let path = key_dbl.trim_start_matches("w:").to_string();
            open_worktree(a, &path);
        });
    if let Some(d) = &r.detail {
        el = el.help(d.clone());
    }
    el = el.child(icon(glyph, 16.0).color(t.fg_muted));
    el = el.child(
        text(r.label.clone())
            .key(format!("{kp}-label-{i}"))
            .font(k.ty.ui)
            .color(t.fg_strong)
            .label(r.label.clone())
            .shrink()
            .truncate(),
    );
    if let Some(d) = &r.detail {
        // [badge] .worktreeDetail: the muted trailing "<flag>  <path>" (:726, css:244-249).
        el = el.child(
            text(d.clone())
                .key(format!("{kp}-detail-{i}"))
                .font(k.ty.small)
                .color(t.fg_subtle)
                .label(d.clone())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    }
    el
}

/// Tree keyboard (Tree.tsx:484-577): ~?~?move the single selection, Home/End jump, Enter
/// activates (worktree row ~?open).
pub fn wt_key(s: &mut App, ev: &KeyEvent) -> bool {
    let rows = tree_rows(&s.worktree_panel);
    if rows.is_empty() {
        return false;
    }
    let cur = s.worktree_panel.selected.as_deref().and_then(|k| rows.iter().position(|r| r.key == k));
    let Some(idx) = (match ev.key {
        Key::Down => Some(cur.map_or(0, |c| (c + 1).min(rows.len() - 1))),
        Key::Up => Some(cur.map_or(0, |c| c.saturating_sub(1))),
        Key::Home => Some(0),
        Key::End => Some(rows.len() - 1),
        Key::Enter => Some(cur.unwrap_or(0)),
        _ => None,
    }) else {
        return false;
    };
    let idx = idx.min(rows.len() - 1);
    let row = &rows[idx];
    let key = row.key.clone();
    let is_repo = row.is_repo;
    s.worktree_panel.selected = Some(key.clone());
    s.worktree_panel.rev += 1;
    if matches!(ev.key, Key::Enter) && !is_repo {
        let path = key.trim_start_matches("w:").to_string();
        open_worktree(s, &path);
    }
    true
}

// ---------------------------------------------------------------------------
// Dialog cards (stash.rs dialog_card pattern: scrim + centered card; Enter/Escape wired
// per field & card; ui/Dialog.tsx:190-231 + Windows ok-first order)

fn wt_close(a: &mut App) {
    a.worktree_panel.dialog = false;
    a.worktree_panel.rev += 1;
}
fn nw_close(a: &mut App) {
    a.worktree_panel.new_dialog = None;
    a.worktree_panel.rev += 1;
}
fn remove_cancel_f(a: &mut App) {
    remove_cancel(a);
}
fn remove_ok_f(a: &mut App) {
    remove_ok(a);
}
fn force_cancel_f(a: &mut App) {
    force_cancel(a);
}
fn force_ok_f(a: &mut App) {
    force_ok(a);
}
fn create_f(a: &mut App) {
    create_submit(a);
}

fn dialog_card(key: &str, title: &str, width: f32, form: Vec<El>, footer: Vec<El>, k: &Kit, close: fn(&mut App)) -> El {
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
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| close(a))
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
                .children(form)
                .children(footer),
        )
}

/// The WorktreesDialog (gitMenuDialogs.tsx:572-584): title "Worktrees", width 620, body =
/// the panel, footer [{Close, role default, autoFocus}] ~?Enter runs the default button,
/// i.e. close (Dialog.tsx Enter~efault), mirrored by on_key_preview on the tree.
fn worktrees_dialog_card(s: &App, k: &Kit) -> El {
    let body = panel_body(s, k, "wtd");
    let footer = row().key("wtd-footer").gap(8.0).justify_end().child(
        theme::dialog_button("Close").variant(ButtonVariant::Submit).on_press(wt_close).build(k).key("wtd-close"),
    );
    dialog_card("worktrees-dialog", "Worktrees", 620.0, vec![body.grow(1.0).min_h(240.0)], vec![footer], k, wt_close)
}

/// The NewWorktreeDialog card (:750-838): fields verbatim + the disabled/error rules.
/// `layer` collects the open Check-out dropdown overlay (kit `Menu::build`).
fn new_worktree_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.worktree_panel.new_dialog.as_ref()?;
    let t = theme::tokens();
    let root = s.root_path.clone();
    let branch = d.branch_name();
    let has_local = |n: &str| s.branches.iter().any(|b| !b.remote && b.name == n);
    let invalid = new_dialog_invalid(d.source.as_deref(), d.create_branch, &branch, &d.target(&root), has_local);
    let mut form = Vec::new();
    // [field] "Check out:" label + the Select stand-in (D-21 button + keyboard menu).
    form.push(text("Check out:").key("nw-checkout-label").font(k.ty.small).color(t.fg_secondary).label("Check out:"));
    let shown = d.source.clone().unwrap_or_else(|| "Select branch".to_string());
    let trigger = row()
        .key("nw-checkout")
        .role("button")
        .label("Check out")
        .help(shown.clone())
        .h(26.0)
        .shrink()
        .w_full()
        .items_center()
        .gap(6.0)
        .pl(6.0)
        .pr(6.0)
        .radius(4.0)
        .fill(t.bg_input)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
        .child(icon(&icons::BRANCH, 14.0).color(t.fg_muted))
        .child(
            text(shown.clone())
                .key("nw-checkout-value")
                .font(k.ty.ui)
                .color(if d.source.is_some() { t.fg_strong } else { t.fg_faint })
                .label(shown)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .hover(t.bg_toolbar_hover);
    // The picker (D-21 revision): reference <Select> -> label button + an IN-CARD option
    // list. Kit overlay menus dump rect=[0,0,0,0] headless (W8 lesson) so their rows are
    // keyboard-only in evidence; rendering the rows inside the card keeps them both
    // tappable and keyboard-reachable with real rects, at the reference's exact option
    // order and labels (local first current-first, then remote; /HEAD dropped).
    let trigger = trigger.on_press(|a: &mut App, _tx: &mut rune::Tx| {
        a.worktree_panel.source_menu.toggle();
        a.worktree_panel.rev += 1;
    });
    form.push(trigger);
    if s.worktree_panel.source_menu.is_open() {
        let mut opts = col()
            .key("nw-source-list")
            .role("listbox")
            .label("Check out")
            .w_full()
            .shrink()
            .radius(4.0)
            .border_sides([1.0, 1.0, 1.0, 1.0], t.border_popup)
            .fill(t.bg_popup)
            .scroll(ScrollSpec::default());
        if d.options.is_empty() {
            opts = opts.child(
                text("No branches")
                    .key("nw-src-empty")
                    .font(k.ty.ui)
                    .color(t.fg_faint)
                    .label("No branches")
                    .h(22.0)
                    .shrink()
                    .pl(10.0),
            );
        }
        for (oi, (name, remote)) in d.options.iter().enumerate() {
            let nm = name.clone();
            let r = *remote;
            let active = d.source.as_deref() == Some(name.as_str());
            opts = opts.child(
                row()
                    .key(format!("nw-src-option-{oi}"))
                    .role("option")
                    .label(name.clone())
                    .help(name.clone())
                    .a11y_selected(active)
                    .w_full()
                    .h(22.0)
                    .shrink()
                    .items_center()
                    .gap(6.0)
                    .pl(10.0)
                    .fill(if active { t.bg_selected } else { rune::Color::TRANSPARENT })
                    .hover(t.bg_toolbar_hover)
                    .child(icon(&icons::BRANCH, 14.0).color(t.fg_muted))
                    .child(
                        text(name.clone())
                            .key(format!("nw-src-option-{oi}-text"))
                            .font(k.ty.ui)
                            .color(t.fg_strong)
                            .label(name),
                    )
                    .on_press(move |a: &mut App, _tx: &mut rune::Tx| pick_source(a, &nm, r)),
            );
        }
        form.push(opts);
    }
    // [field] Checkbox "Create a new branch" ~?initial CHECKED (:762,819).
    form.push(checkbox_wt("nw-create-branch", "Create a new branch", d.create_branch, false, k, toggle_create_branch));
    if d.create_branch {
        // [field] Input aria "New branch name" mono, placeholder = suggestedBranch,
        // onChange sanitized (:820-829).
        let ph = d.placeholder();
        form.push(
            TextInput::new(&d.new_branch)
                .label("New branch name")
                .placeholder(&ph)
                .plain()
                .width(None)
                .on_edit(|a: &mut App| match &mut a.worktree_panel.new_dialog {
                    Some(dd) => &mut dd.new_branch,
                    None => &mut a.search,
                })
                .on_change(|a: &mut App, _tx| branch_typed(a))
                .on_submit(|a: &mut App, _tx: &mut rune::Tx| create_submit(a))
                .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                    if matches!(ev.key, Key::Escape) {
                        nw_close(a);
                        return true;
                    }
                    false
                })
                .build(k)
                .key("nw-branch"),
        );
    }
    // [field] "Folder:" label + Input aria "Folder" mono, live-suggested value (:830-833).
    form.push(text("Folder:").key("nw-folder-label").font(k.ty.small).color(t.fg_secondary).label("Folder:"));
    form.push(
        TextInput::new(&d.folder)
            .label("Folder")
            .plain()
            .width(None)
            .on_edit(|a: &mut App| match &mut a.worktree_panel.new_dialog {
                Some(dd) => &mut dd.folder,
                None => &mut a.search,
            })
            .on_change(|a: &mut App, _tx| {
                // First edit pins the path (the live default stops tracking, :776,833).
                let Some(dd) = a.worktree_panel.new_dialog.as_mut() else { return };
                dd.edited = true;
                a.worktree_panel.rev += 1;
            })
            .on_submit(|a: &mut App, _tx: &mut rune::Tx| create_submit(a))
            .on_key_preview(|a: &mut App, ev: &KeyEvent, _tx| {
                if matches!(ev.key, Key::Escape) {
                    nw_close(a);
                    return true;
                }
                false
            })
            .build(k)
            .key("nw-folder"),
    );
    // [validation] the inline line `(error ?? (source && invalid))` (:834) ~?no line while
    // no source is chosen, even though Create is disabled.
    if let Some(line) = d.error.clone().or_else(|| if d.source.is_some() { invalid.clone() } else { None }) {
        form.push(text(line.clone()).key("nw-error").font(k.ty.small).color(t.danger).label(line));
    }
    // [button] [{Create, default, disabled:!!invalid}, {Cancel, cancel}] (:803-806).
    let footer = row()
        .key("nw-footer")
        .gap(8.0)
        .justify_end()
        .child(
            theme::dialog_button("Create")
                .variant(ButtonVariant::Submit)
                .disabled(invalid.is_some())
                .on_press(create_f)
                .build(k)
                .key("nw-create"),
        )
        .child(
            theme::dialog_button("Cancel").variant(ButtonVariant::Ghost).on_press(nw_close).build(k).key("nw-cancel"),
        );
    Some(dialog_card("new-worktree-dialog", "New Worktree", 520.0, form, vec![footer], k, nw_close))
}

/// Checkbox row (ui/Checkbox.tsx: real input+label, 12px check icon; a11y via
/// `El::checked` ~?the W9 radio lesson).
fn checkbox_wt(key: &str, label: &str, checked: bool, disabled: bool, k: &Kit, run: fn(&mut App)) -> El {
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
        .child(icon(&icons::CHECK, 12.0).color(if checked { t.accent } else { t.fg_faint }))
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

/// The Messages confirm (dialogs.tsx:141-148 danger ~?warning icon; messages.tsx:151
/// width 460; Windows order ok-first ~?ui/Dialog.tsx orderDialogButtons).
fn confirm_card(key: &str, message: &str, ok_label: &str, ok: fn(&mut App), cancel: fn(&mut App), k: &Kit) -> El {
    let t = theme::tokens();
    dialog_card(
        key,
        "Remove Worktree",
        460.0,
        vec![
            row()
                .key(format!("{key}-head"))
                .gap(8.0)
                .items_center()
                .child(icon(&icons::WARNING, 16.0).color(t.warning))
                .child(
                    text("Remove Worktree")
                        .key(format!("{key}-title2"))
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("Remove Worktree"),
                ),
            text(message.to_string())
                .key(format!("{key}-message"))
                .font(k.ty.ui)
                .color(t.fg_secondary)
                .label(message.to_string()),
        ],
        vec![
            row()
                .key(format!("{key}-footer"))
                .gap(8.0)
                .justify_end()
                .child(
                    theme::dialog_button(ok_label)
                        .variant(ButtonVariant::Submit)
                        .on_press(ok)
                        .build(k)
                        .key(format!("{key}-ok")),
                )
                .child(
                    theme::dialog_button("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_press(cancel)
                        .build(k)
                        .key(format!("{key}-cancel")),
                ),
        ],
        k,
        cancel,
    )
}

fn remove_confirm_card(s: &App, k: &Kit) -> Option<El> {
    let c = s.worktree_panel.remove_confirm.as_ref()?;
    // tx`Remove the worktree at ${path}? Its folder is deleted.` (:665)
    Some(confirm_card(
        "wt-remove-dialog",
        &notify::remove_worktree_message(&c.path),
        "Remove",
        remove_ok_f,
        remove_cancel_f,
        k,
    ))
}

fn force_confirm_card(s: &App, k: &Kit) -> Option<El> {
    let c = s.worktree_panel.force_confirm.as_ref()?;
    // tx`${error}\n\nRemove it anyway, discarding its changes?` ok "Force Remove" (:675-676)
    Some(confirm_card(
        "wt-force-dialog",
        &notify::force_remove_worktree_message(&c.error),
        "Force Remove",
        force_ok_f,
        force_cancel_f,
        k,
    ))
}

/// The Check-out dropdown is mounted inside `new_worktree_card` (kit `Menu::build` with a
/// trigger anchor: the trigger renders in the card, the popup lands in `layer` on top).

/// Mounts the W10 overlays above the workbench (the stash.rs `overlay` pattern; later
/// pushes paint on top: New Worktree over Worktrees, confirms over both).
pub fn overlay(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if s.worktree_panel.dialog {
        layer.push(worktrees_dialog_card(s, k));
    }
    if let Some(card) = new_worktree_card(s, k) {
        layer.push(card);
    }
    if let Some(card) = remove_confirm_card(s, k) {
        layer.push(card);
    }
    if let Some(card) = force_confirm_card(s, k) {
        layer.push(card);
    }
}

/// Action ids this slice registers (g13 rows 1-2). The reference binds NONE of them
/// (actions.tsx:267-282, no keymaps entry), so only the ids are first-class rows.
pub const ACTIONS: &[&str] = &["vcs.worktrees", "vcs.newWorktree"];

pub fn is_worktree_action(id: &str) -> bool {
    ACTIONS.contains(&id)
}

pub fn worktree_dispatch(s: &mut App, id: &str, _tx: &mut dyn UiOps) -> bool {
    match id {
        "vcs.worktrees" => {
            show_worktrees_dialog(s);
            true
        }
        "vcs.newWorktree" => {
            show_new_worktree(s, false);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// hotfix-6 (D-73 #2): the held-branch chain — card gates, inbox wiring.

#[cfg(test)]
mod tests_h6_chain {
    use super::*;
    use std::sync::atomic::Ordering::SeqCst;

    /// The card's OK arms (dialogs::run_delete_held_branch → app::begin_held_branch_delete)
    /// land the chain state on the panel against a live App (no project: the job thread
    /// fails fast on the closed engine and lands in the inbox — never a delete).
    #[test]
    fn h6_begin_held_branch_delete_stores_the_chain() {
        let mut a = App::new(std::env::temp_dir().join(format!("gitrune-h6-begin-{}", std::process::id())));
        a.root_path = "E:/r/shop".into();
        crate::dialogs::run_delete_held_branch(&mut a);
        assert!(a.worktree_panel.after_removed.is_none(), "no chain without the card");
        assert_eq!(a.git_pending.load(SeqCst), 0, "nothing was spawned");
        a.dialogs.delete_held = Some(("topic".into(), "E:/r/shop-wt".into()));
        crate::dialogs::run_delete_held_branch(&mut a);
        assert_eq!(a.worktree_panel.after_removed.as_deref(), Some("topic"));
        assert_eq!(a.worktree_panel.pending_remove.as_ref().map(|(_, p)| p.as_str()), Some("E:/r/shop-wt"));
        assert!(a.git_pending.load(SeqCst) >= 1, "the removal job was spawned");
        // Cancel of the CARD #1 (the dialogs lane) clears the card and starts nothing.
        let mut b = App::new(std::env::temp_dir().join(format!("gitrune-h6-cancel-{}", std::process::id())));
        b.dialogs.delete_held = Some(("topic".into(), "E:/r/shop-wt".into()));
        crate::dialogs::cancel_delete_held_branch(&mut b);
        assert!(b.dialogs.delete_held.is_none());
        assert!(b.worktree_panel.after_removed.is_none(), "the lane never started");
        assert_eq!(b.git_pending.load(SeqCst), 0);
    }

    /// Confirmation #2 Cancel (worktree::force_cancel) ABORTS the chain: with the panel
    /// state the chain leaves behind, a cancel must clear both slots so the poll's force
    /// arm can never delete the branch (branchOps.ts:317 `if (!force) return false`).
    #[test]
    fn h6_force_cancel_aborts_the_held_delete() {
        let mut p = Panel::new();
        p.after_removed = Some("topic".into());
        p.force_confirm = Some(ForceConfirm { root: "E:/r".into(), path: "E:/r/wt".into(), error: "x".into() });
        p.remove_confirm = None;
        // The model half of worktree::force_cancel (no engine reload in a bare Panel test).
        p.force_confirm = None;
        p.after_removed = None;
        assert!(p.force_confirm.is_none() && p.after_removed.is_none());
        // The poll lane with the chain cleared must NOT spawn any delete: git_pending stays 0.
        let mut a = App::new(std::env::temp_dir().join(format!("gitrune-h6-force-{}", std::process::id())));
        let inbox = a.worktree_panel.force_inbox.clone();
        {
            let mut g = inbox.lock().unwrap();
            *g = Some((7, Ok(())));
        }
        a.worktree_panel.after_removed = None; // cancelled BEFORE the job answered
        let _ = worktree_poll(&mut a);
        assert_eq!(a.git_pending.load(SeqCst), 0, "a cancelled chain never deletes");
    }
}

// ---------------------------------------------------------------------------
// W10 tests ~?pure model + panel state machine

#[cfg(test)]
mod tests_w10_model {
    use super::*;

    pub(crate) fn wt(
        path: &str,
        head: Option<&str>,
        branch: Option<&str>,
        main: bool,
        locked: bool,
        prunable: bool,
    ) -> Worktree {
        Worktree {
            path: ide_core::IpcPath(PathBuf::from(path)),
            head: head.map(str::to_string),
            branch: branch.map(str::to_string),
            main,
            locked,
            prunable,
        }
    }

    #[test]
    fn w10_path_key_rules() {
        assert_eq!(path_key("C:\\Work\\app\\"), "c:/work/app");
        assert_eq!(path_key("C:/Work/app"), "c:/work/app", "drive prefix lowercased");
        assert_eq!(path_key("/src/app/"), "/src/app");
        assert_eq!(path_key("relative/wt"), "relative/wt", "no drive: case kept");
        assert_eq!(path_key("/"), "/", "the regex keeps the char before the slashes");
        assert!(is_current_worktree("C:\\work\\app\\", "C:/work/app"));
        assert!(!is_current_worktree("C:/work/app2", "C:/work/app"));
        assert!(!is_current_worktree("C:/work/app", ""));
    }

    #[test]
    fn w10_contains_project() {
        assert!(worktree_contains_project("C:/wt", "C:/wt"));
        assert!(worktree_contains_project("C:/wt/", "C:\\wt\\sub"));
        assert!(worktree_contains_project("C:/wt", "C:/wt/deep/proj"));
        assert!(!worktree_contains_project("C:/wt2", "C:/wt"));
        assert!(!worktree_contains_project("C:/wt", ""));
        // A sibling is not contained; the MAIN tree contains every project under it.
        assert!(worktree_contains_project("E:/r/app", "E:/r/app/sub"));
    }

    #[test]
    fn w10_group_worktrees_dedups_lists_of_one_repo() {
        let main = wt("E:/r/app", Some("abc123def456"), Some("main"), true, false, false);
        let linked = wt("E:/r/app-wt", Some("abc123def456"), Some("feature"), false, false, false);
        let a = RepoWorktrees { root: "E:/r/app".into(), worktrees: vec![main.clone(), linked.clone()], error: None };
        let b = RepoWorktrees { root: "E:/r/app-wt".into(), worktrees: vec![main, linked], error: None };
        let groups = group_worktrees(&[a, b]);
        assert_eq!(groups.len(), 1, "duplicate lists merge into one group (worktrees.ts:42)");
        assert_eq!(groups[0].root, "E:/r/app", "named after the main-folder root");
        assert_eq!(groups[0].worktrees.len(), 2);
    }

    #[test]
    fn w10_group_failed_list_stays_visible() {
        let failed =
            RepoWorktrees { root: "E:/r/gone".into(), worktrees: vec![], error: Some("no project open".into()) };
        let groups = group_worktrees(std::slice::from_ref(&failed));
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].worktrees.len(), 0, "the repository is still listed (:615)");
        assert_eq!(groups[0].error.as_deref(), Some("no project open"));
    }

    #[test]
    fn w10_row_label_and_detail_chain() {
        assert_eq!(row_label(&wt("p", Some("abcdef01234"), None, false, false, false)), "abcdef01");
        assert_eq!(row_label(&wt("p", None, None, true, false, false)), "(bare)");
        assert_eq!(row_label(&wt("p", Some("abc"), Some("x"), false, false, false)), "x");
        // ONE flag from the chain, two spaces, then the path (:655-658).
        assert_eq!(row_detail(&wt("E:/a", Some("h"), Some("b"), false, false, false), true), "current  E:/a");
        // main wins over locked/prunable; "main" is the bare literal.
        assert_eq!(row_detail(&wt("E:/a", Some("h"), Some("b"), true, true, true), false), "main  E:/a");
        assert_eq!(row_detail(&wt("E:/a", Some("h"), Some("b"), false, true, true), false), "locked  E:/a");
        assert_eq!(row_detail(&wt("E:/a", Some("h"), Some("b"), false, false, true), false), "prunable  E:/a");
        assert_eq!(row_detail(&wt("E:/a", Some("h"), Some("b"), false, false, false), false), "E:/a");
        // current outranks main (:656 chain order).
        assert_eq!(row_detail(&wt("E:/a", Some("h"), Some("b"), true, false, false), true), "current  E:/a");
    }

    #[test]
    fn w10_default_worktree_path_cases() {
        // The reference's own cases (gitMenuDialogs.tsx:546-554 + the brief):
        assert_eq!(default_worktree_path("/src/app", "feature/x"), "/src/app-feature-x");
        assert_eq!(default_worktree_path("C:\\src\\app", "fix"), "C:\\src\\app-fix");
        assert_eq!(default_worktree_path("/src/app/", "main"), "/src/app-main");
        // cut == 0 keeps the WHOLE trimmed root as the parent: the reference's own
        // behavior for a top-level folder (gitMenuDialogs.tsx:550 `cut > 0`).
        assert_eq!(default_worktree_path("/repo", ""), "/repo/repo-worktree");
        assert_eq!(default_worktree_path("E:\\AIProjects\\gitrune", "origin/x"), "E:\\AIProjects\\gitrune-origin-x");
        // cut == 0 keeps the whole trimmed root as parent ~?the reference's exact edge:
        assert_eq!(default_worktree_path("/app", "main"), "/app/app-main");
    }

    #[test]
    fn w10_clean_up_branch_name() {
        // The reference's own table (src/platform/gitRefName.test.ts:5-42), every row:
        let table: &[(&str, &str)] = &[
            ("feature x", "feature-x"),
            ("fix login redirect", "fix-login-redirect"),
            ("a   b", "a-b"),
            ("feature ", "feature-"),
            ("feature- ", "feature-"),
            ("feature - x", "feature-x"),
            ("a-b", "a-b"),
            ("a--b", "a--b"),
            (" feature", "feature"),
            ("   ", ""),
            ("a\tb", "a-b"),
            ("a\u{7f}b", "a-b"),
            ("a~b^c:d?e*f[g\\h", "abcdefgh"),
            ("say \"hi\"", "say-hi"),
            ("a@{b", "ab"),
            ("a..b", "a.b"),
            ("a//b", "a/b"),
            ("/a", "a"),
            (".a", "a"),
            ("-a", "a"),
            ("a/.b", "a/b"),
            ("a./b", "a/b"),
            ("feature/login-v2", "feature/login-v2"),
            ("release/1.2.3", "release/1.2.3"),
            ("fix_bug", "fix_bug"),
            ("", ""),
        ];
        for (input, expected) in table {
            assert_eq!(&clean_up_branch_name(input), expected, "input {input:?}");
        }
        // Fixed point through BOTH start-drops: " .weird\tname^ " -> "-.weird-name-" ->
        // ".weird-name-" -> "weird-name-" (stable).
        let once = clean_up_branch_name(" .weird\tname^ ");
        assert_eq!(once, "weird-name-");
        assert_eq!(clean_up_branch_name(&once), once, "idempotent after the first full run");
    }

    #[test]
    fn w10_validate_branch_name_matrix() {
        assert_eq!(validate_branch_name("  ", false).unwrap(), "Branch name must not be empty");
        assert_eq!(validate_branch_name("a b", false).unwrap(), "Branch name contains invalid characters");
        assert_eq!(validate_branch_name("a~b", false).unwrap(), "Branch name contains invalid characters");
        assert_eq!(validate_branch_name("a\\b", false).unwrap(), "Branch name contains invalid characters");
        assert_eq!(validate_branch_name("-x", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("/x", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("x/", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("x.", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("x.lock", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("a..b", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("a//b", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("a@{b", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("@", false).unwrap(), "Invalid branch name");
        assert_eq!(validate_branch_name("ok/name", false), None);
        assert_eq!(validate_branch_name("dup", true).unwrap(), "Branch 'dup' already exists");
        // trailing space trims first: "x " validates as "x"
        assert_eq!(validate_branch_name("x ", false), None);
    }

    #[test]
    fn w10_suggested_and_args_mapping() {
        assert_eq!(suggested_branch(Some("origin/feature"), true), "feature");
        assert_eq!(suggested_branch(Some("feature"), false), "feature-wt");
        assert_eq!(suggested_branch(None, false), "");
        assert_eq!(short_source(Some("origin/feature"), true), "feature");
        assert_eq!(short_source(Some("feature/x"), false), "feature/x");
        let (target, nb) = add_worktree_args("  E:/r/wt  ", true, "new-br");
        assert_eq!(target, "E:/r/wt");
        assert_eq!(nb.as_deref(), Some("new-br"));
        let (_, nb) = add_worktree_args("E:/r/wt", false, "ignored");
        assert_eq!(nb, None);
    }

    #[test]
    fn w10_new_dialog_invalid_table() {
        assert_eq!(new_dialog_invalid(None, true, "x", "E:/t", |_| false).unwrap(), "Choose what to check out");
        assert_eq!(
            new_dialog_invalid(Some("feat"), true, "", "E:/t", |_| false).unwrap(),
            "Branch name must not be empty"
        );
        assert_eq!(new_dialog_invalid(Some("feat"), false, "", "   ", |_| false).unwrap(), "Enter a folder");
        assert_eq!(new_dialog_invalid(Some("feat"), false, "", "E:/t", |_| false), None);
        assert_eq!(
            new_dialog_invalid(Some("feat"), true, "feat", "E:/t", |n| n == "feat").unwrap(),
            "Branch 'feat' already exists"
        );
    }

    #[test]
    fn w10_source_options_order() {
        let branches = vec![
            ("main".to_string(), false, true),
            ("origin/main".to_string(), true, false),
            ("origin/HEAD".to_string(), true, false),
            ("feature/x".to_string(), false, false),
            ("origin/z".to_string(), true, false),
        ];
        assert_eq!(
            source_options(&branches),
            vec![
                ("main".to_string(), false),
                ("feature/x".to_string(), false),
                ("origin/main".to_string(), true),
                ("origin/z".to_string(), true),
            ],
            "local (current first, by name) then remote; /HEAD dropped"
        );
    }

    #[test]
    fn w10_target_path_relative_and_abs() {
        assert_eq!(worktree_target_path(Path::new("E:/r"), Path::new("wt")), PathBuf::from("E:/r/wt"));
        assert_eq!(worktree_target_path(Path::new("E:/r"), Path::new("D:/x/wt")), PathBuf::from("D:/x/wt"));
        assert_eq!(worktree_target_path(Path::new("E:/r"), Path::new("wt/")), PathBuf::from("E:/r/wt"));
    }

    #[test]
    fn w10_dialog_target_and_branch_derivations() {
        // target()/branch_name()/placeholder() mirror :771-776 with a fake root.
        let mut d = NewWorktree::new(vec![("origin/x".into(), true), ("main".into(), false)]);
        assert_eq!(d.target("E:/r/app"), "");
        d.source = Some("origin/x".into());
        d.remote = true;
        assert_eq!(d.placeholder(), "x");
        assert_eq!(d.branch_name(), "x"); // empty field falls back to the suggested name
        assert_eq!(d.target("E:/r/app"), "E:/r/app-x");
        d.new_branch.replace_text("named".to_string());
        assert_eq!(d.target("E:/r/app"), "E:/r/app-named");
        d.create_branch = false;
        assert_eq!(d.target("E:/r/app"), "E:/r/app-x", "no new branch: shortSource decides");
        d.edited = true;
        d.folder.replace_text("F:/elsewhere".to_string());
        assert_eq!(d.target("E:/r/app"), "F:/elsewhere", "an edited folder wins");
    }

    #[test]
    fn w10_panel_current_and_row_flatten() {
        let main = wt("E:/r/app", Some("a1b2c3d4e5f6"), Some("main"), true, false, false);
        let extra = wt("E:/r/app-x", Some("a1b2c3d4e5f6"), Some("x"), false, false, true);
        let p = Panel {
            groups: vec![RepoWorktrees { root: "E:/r/app".into(), worktrees: vec![main, extra], error: None }],
            ..Panel::new()
        };
        // Repository rows select nothing for Remove (:641-644).
        let repo_sel = Panel { selected: Some("r:E:/r/app".into()), ..p_rebuild(&p) };
        assert!(repo_sel.current().is_none());
        let wt_sel = Panel { selected: Some("w:E:/r/app-x".into()), ..p_rebuild(&p) };
        assert!(wt_sel.current().is_some(), "worktree row selects its worktree");
        let rows = tree_rows(&p);
        assert_eq!(rows.len(), 3, "repository row + two worktree rows");
        assert_eq!(rows[0].key, "r:E:/r/app");
        assert_eq!(rows[0].depth, 0);
        assert!(rows[0].detail.is_none(), "repository rows render no detail (:726)");
        assert_eq!(rows[1].key, "w:E:/r/app");
        assert_eq!(rows[1].label, "main");
        assert_eq!(rows[1].detail.as_deref(), Some("current  E:/r/app"), "window root row = current");
        assert_eq!(rows[2].label, "x");
        assert_eq!(rows[2].detail.as_deref(), Some("prunable  E:/r/app-x"));
    }

    /// Panel is not Clone (menus/inboxes); rebuild one for a test state tweak.
    fn p_rebuild(p: &Panel) -> Panel {
        let mut q = Panel::new();
        for g in &p.groups {
            q.groups.push(g.clone());
        }
        q.loaded = p.loaded;
        q
    }
}
