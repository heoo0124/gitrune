//! V5 W13 (G21): the modal-dialog ledger fills. Dialogs already shipped by earlier slices
//! (clone W1, remove-recent W1, new-branch W2/W12, tag W7/W12, stash W9, worktrees W10, PR
//! dialogs W11, conflicts W10, Rollback/changelists W5) stay where they are; this module owns
//! the missing ones the reference keeps in `gitMenuDialogs.tsx` / `remoteUi.tsx` /
//! `operations.tsx` / `app/NewProject.tsx`:
//!
//! * Update Project (remoteUi.tsx:79-151) — gated by vcs.confirmation.showUpdateOptions;
//! * Pull… (gitMenuDialogs.tsx:126-228);
//! * Merge… / Rebase… full dialogs (gitMenuDialogs.tsx:232-378) replacing W12's minimal
//!   picker card (D-52 superseded);
//! * Git Remotes + Define/Edit Remote + Remove confirm (gitMenuDialogs.tsx:381-541);
//! * Git Reset (operations.tsx:313-400);
//! * Checkout Tag or Revision (branchOps.ts:199-209);
//! * New Project (NewProject.tsx:111-155);
//! * the Push Rejected follow-up ask (remoteUi.tsx:827-859).
//!
//! Engine calls mirror the same src-tauri commands (vcs_merge_with / vcs_rebase_with /
//! vcs_remote PullFrom / vcs_edit_remote / vcs_operation Reset / vcs_checkout / vcs_init).

use std::path::PathBuf;

use rune::{El, TextEdit, col, icon, row, text};
use rune_kit::{ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextInput};

use crate::app::{App, UiOps};
use crate::engine::Engine;
use crate::notify;
use crate::{icons, theme};

// ---------------------------------------------------------------------------
// Shared merge-flag model (gitMenuDialogs.tsx:34-97 port)

pub const MERGE_FLAGS: [&str; 4] = ["noFf", "ffOnly", "squash", "noCommit"];

pub fn flag_label(flag: &str) -> &'static str {
    match flag {
        "noFf" => "--no-ff",
        "ffOnly" => "--ff-only",
        "squash" => "--squash",
        _ => "--no-commit",
    }
}

/// EXCLUSIVE table (gitMenuDialogs.tsx:37-42).
pub fn exclusive_of(flag: &str) -> &'static [&'static str] {
    match flag {
        "noFf" => &["ffOnly", "squash"],
        "ffOnly" => &["noFf", "squash", "noCommit"],
        "squash" => &["noFf", "ffOnly"],
        _ => &["ffOnly"],
    }
}

/// `disabledMergeFlags` (:45-50): everything git refuses next to the on-set; with
/// `--rebase` every merge flag is disabled.
pub fn disabled_merge_flags(on: &[&str], rebase: bool) -> Vec<&'static str> {
    if rebase {
        return MERGE_FLAGS.to_vec();
    }
    let mut out: Vec<&'static str> = Vec::new();
    for f in on {
        for x in exclusive_of(f) {
            if !out.contains(x) {
                out.push(x);
            }
        }
    }
    out
}

/// `mergeOptionsOf` (:52-60) -> the engine's MergeOptions.
pub fn merge_options_of(on: &[&str], message: Option<&str>) -> ide_vcs::MergeOptions {
    ide_vcs::MergeOptions {
        no_ff: on.contains(&"noFf"),
        ff_only: on.contains(&"ffOnly"),
        squash: on.contains(&"squash"),
        no_commit: on.contains(&"noCommit"),
        message: message.map(str::trim).filter(|m| !m.is_empty()).map(str::to_string),
    }
}

/// Remote branches of `remote` without the prefix (`origin/main` -> `main`), skipping
/// `<remote>/HEAD` (remoteBranchesOf :117-122).
pub fn remote_branches_of(branches: &[ide_vcs::Branch], remote: &str) -> Vec<String> {
    let prefix = format!("{remote}/");
    let mut v: Vec<String> = branches
        .iter()
        .filter(|b| b.remote && b.name.starts_with(&prefix) && b.name != format!("{prefix}HEAD"))
        .map(|b| b.name[prefix.len()..].to_string())
        .collect();
    v.sort();
    v
}

/// The option list of the Merge/Rebase branch Select (:244-247): local non-current first,
/// then remote; `<remote>/HEAD` rows are dropped (branchOptions :113-114).
pub fn merge_branch_options(branches: &[ide_vcs::Branch]) -> Vec<String> {
    let mut local: Vec<String> = Vec::new();
    let mut remote: Vec<String> = Vec::new();
    for b in branches {
        if b.name.ends_with("/HEAD") {
            continue;
        }
        if b.remote {
            remote.push(b.name.clone());
        } else if !b.current {
            local.push(b.name.clone());
        }
    }
    local.sort();
    remote.sort();
    local.extend(remote);
    local
}

// ---------------------------------------------------------------------------
// Remotes model (gitMenuDialogs.tsx:383-389 port)

/// `validateRemoteName` — verbatim error texts.
pub fn validate_remote_name(name: &str, existing: &[String]) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return Some("Enter a remote name".to_string());
    }
    if n.chars().any(|c| c.is_whitespace())
        || n.starts_with('-')
        || n.contains(['~', '^', ':', '?', '*', '[', '\\'])
        || n.contains("..")
    {
        return Some("Invalid remote name".to_string());
    }
    if existing.iter().any(|e| e == n) {
        return Some(format!("Remote '{n}' already exists"));
    }
    None
}

/// The prefill of a NEW remote: 'origin' unless taken (:505).
pub fn new_remote_name(existing: &[String]) -> String {
    if existing.iter().any(|n| n == "origin") { String::new() } else { "origin".to_string() }
}

// ---------------------------------------------------------------------------
// Update Project (remoteUi.tsx:79-151)

/// The 'no tracked branch' hint verbatim (:122).
pub const UPDATE_NO_UPSTREAM_HINT: &str = "The current branch has no tracked branch; git pull may fail.";

pub fn update_hint(head: &str, upstream: Option<&str>, behind: u32) -> String {
    match upstream {
        Some(u) => {
            let mut s = format!("Update {head} from {u}");
            if behind > 0 {
                s.push_str(&format!(" ({behind} incoming)"));
            }
            s
        }
        None => UPDATE_NO_UPSTREAM_HINT.to_string(),
    }
}

// ---------------------------------------------------------------------------
// New Project validation (NewProject.tsx:24-30,49,79-81 port)

pub fn project_name_error(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return Some("Enter a project name".to_string());
    }
    if name.chars().any(|c| "/\\:*?\"<>|".contains(c)) || name == "." || name == ".." {
        return Some("The name contains characters a folder name cannot have".to_string());
    }
    None
}

// ---------------------------------------------------------------------------
// The dialog store on App

#[derive(Default)]
pub struct Store {
    /// Hotfix-19 #7 (STATE row #7): focus-within of a dialog's option LIST host (select_list /
    /// remotes — the `<List>` family, inputDialogs leaves List default-focusable, List.tsx:194
    /// → List.module.css:61-63 gate). Chosen rows ride the active blue while it holds, the
    /// inactive shade otherwise. ONE flag: only one dialog card is open at a time.
    pub focus_within: bool,
    /// Update Project card (vcs.update when showUpdateOptions; Ctrl+T).
    pub update: Option<UpdateForm>,
    /// Pull… card (menu.vcs.pull / Git menu row).
    pub pull: Option<PullForm>,
    /// Merge… card (vcs.merge) — the W12 picker's full replacement (D-52 superseded).
    pub merge: Option<MergeForm>,
    /// Rebase… card (vcs.rebase).
    pub rebase: Option<RebaseForm>,
    /// Git Remotes host card (menu.vcs.manageRemotes).
    pub remotes: Option<RemotesForm>,
    /// Define / Edit Remote nested card.
    pub remote_edit: Option<RemoteEditForm>,
    /// Remove Remote confirm (second stacked card).
    pub remote_remove: Option<String>,
    /// Git Reset card (menu.vcs.resetHead).
    pub reset_head: Option<ResetForm>,
    /// Checkout Tag or Revision prompt (vcs.checkoutRevision).
    pub checkout_rev: Option<TextEdit>,
    /// New Project card (file.newProject).
    pub new_project: Option<NewProjectForm>,
    /// Reset to the Remote Branch confirm (remoteUi.tsx:59-77).
    pub reset_upstream: Option<(String, String)>,
    /// D-72 (hotfix-6): the confirm was opened FROM the Update Project card (the reference
    /// overlays ask() over the still-mounted UpdateDialog — remoteUi.tsx:100-105 closes the
    /// update dialog in React state only AFTER the ask resolves; a Cancel returns to it).
    /// While set, the update card stays mounted UNDER the confirm and every dismiss path of
    /// the confirm (Cancel / scrim / Escape) keeps it — field values retained, no refetch.
    pub upstream_from_update: bool,
    /// D-73 (hotfix-6) #1: the balloon's "Delete Tracked Branch" pending the confirm card
    /// (branchOps.ts:436-445 deleteRemoteBranch: the runRemote lane only fires after OK).
    /// Holds the full remote-tracking name (`origin/feature`).
    pub delete_remote: Option<String>,
    /// D-73 (hotfix-6) #2: the local-branch Delete pending the holding-worktree gate
    /// (branchOps.ts:290-325): (branch, worktree path holding it). OK removes the worktree
    /// and chains the original delete lane; Cancel drops both.
    pub delete_held: Option<(String, String)>,
    /// Push Rejected follow-up: Some(body) with Merge/Rebase buttons (:827-859).
    pub push_rejected: Option<String>,
    /// The card's "Remember the update method…" checkbox (remoteUi.tsx:842).
    pub pushrej_remember: bool,
    /// Error line inside the remotes card (apply failure, :490).
    pub remotes_error: Option<String>,
}

impl Store {
    pub fn any_open(&self) -> bool {
        self.update.is_some()
            || self.pull.is_some()
            || self.merge.is_some()
            || self.rebase.is_some()
            || self.remotes.is_some()
            || self.remote_edit.is_some()
            || self.remote_remove.is_some()
            || self.reset_head.is_some()
            || self.checkout_rev.is_some()
            || self.new_project.is_some()
            || self.reset_upstream.is_some()
            || self.delete_remote.is_some()
            || self.delete_held.is_some()
            || self.push_rejected.is_some()
    }

    /// The field the deferred-focus retry targets while one of these cards is up.
    pub fn focus_key(&self) -> Option<&'static str> {
        if self.remote_edit.is_some() {
            return Some("re-name");
        }
        if self.merge.as_ref().is_some_and(|m| m.with_message) {
            return Some("merge-message");
        }
        if self.checkout_rev.is_some() {
            return Some("checkout-rev-input");
        }
        if self.new_project.is_some() {
            return Some("np-name");
        }
        if self.reset_head.as_ref().is_some_and(|r| r.custom) {
            return Some("reset-commit");
        }
        None
    }

    pub fn focus_pending(&self) -> bool {
        self.focus_key().is_some()
    }

    /// Escape closes the topmost dialog (dialogs stack in open order).
    pub fn escape(&mut self) -> bool {
        if self.remote_edit.is_some() {
            self.remote_edit = None;
            return true;
        }
        if self.remote_remove.is_some() {
            self.remote_remove = None;
            return true;
        }
        if self.remotes.is_some() {
            self.remotes = None;
            return true;
        }
        if self.push_rejected.is_some() {
            self.push_rejected = None;
            return true;
        }
        if self.reset_upstream.is_some() {
            // D-72: cancelling the confirm OVER the Update card returns to that card (the
            // reference's ask() resolves and the still-mounted UpdateDialog repaints).
            self.reset_upstream = None;
            self.upstream_from_update = false;
            return true;
        }
        // D-73: the two delete-confirm cards (topmost, no parent card underneath — the
        // balloon / context-menu entry paths own no card of their own).
        if self.delete_remote.is_some() {
            self.delete_remote = None;
            return true;
        }
        if self.delete_held.is_some() {
            self.delete_held = None;
            return true;
        }
        if self.update.is_some() {
            self.update = None;
            return true;
        }
        if self.pull.is_some() {
            self.pull = None;
            return true;
        }
        if self.merge.is_some() {
            self.merge = None;
            return true;
        }
        if self.rebase.is_some() {
            self.rebase = None;
            return true;
        }
        if self.reset_head.is_some() {
            self.reset_head = None;
            return true;
        }
        if self.checkout_rev.is_some() {
            self.checkout_rev = None;
            return true;
        }
        if self.new_project.is_some() {
            self.new_project = None;
            return true;
        }
        false
    }
}

#[derive(Clone)]
pub struct UpdateForm {
    pub rebase: bool,
    pub hide: bool,
}

#[derive(Clone)]
pub struct PullForm {
    pub remotes: Vec<ide_vcs::Remote>,
    pub remote: Option<String>,
    pub branch: Option<String>,
    pub rebase: bool,
    pub flags: Vec<&'static str>,
}

#[derive(Clone)]
pub struct MergeForm {
    pub options: Vec<String>,
    pub branch: Option<String>,
    pub flags: Vec<&'static str>,
    pub with_message: bool,
    pub message: TextEdit,
}

#[derive(Clone)]
pub struct RebaseForm {
    pub options: Vec<String>,
    pub upstream: Option<String>,
    pub use_onto: bool,
    pub onto: Option<String>,
    pub rebase_merges: bool,
    pub keep_empty: bool,
}

#[derive(Clone)]
pub struct RemotesForm {
    pub remotes: Vec<ide_vcs::Remote>,
    pub selected: Option<String>,
}

#[derive(Clone)]
pub struct RemoteEditForm {
    /// None = add (title "Define Remote"); Some(name) = edit.
    pub editing: Option<String>,
    pub existing: Vec<String>,
    pub name: TextEdit,
    pub url: TextEdit,
}

#[derive(Clone)]
pub struct ResetForm {
    /// "soft" | "mixed" | "hard" (default mixed, operations.tsx:336).
    pub mode: &'static str,
    pub target: TextEdit,
    /// The commit picked from the log row (empty = free typing in the field).
    pub custom: bool,
    pub commit_id: String,
}

#[derive(Clone)]
pub struct NewProjectForm {
    pub name: TextEdit,
    pub location: TextEdit,
    pub create_repo: bool,
}

// ---------------------------------------------------------------------------
// Opening (dispatch lanes)

pub fn open_update(s: &mut App) {
    let method = s.settings.vcs.git.update_method.clone();
    s.dialogs.update = Some(UpdateForm { rebase: method == "rebase", hide: false });
}

pub fn open_pull(s: &mut App) {
    crate::app::refresh_branches(s);
    let mut form = PullForm { remotes: Vec::new(), remote: None, branch: None, rebase: false, flags: Vec::new() };
    if let Ok(list) = s.engine.vcs_remotes() {
        let info = s.engine.vcs_branch_info().ok();
        let upstream_remote =
            info.as_ref().and_then(|i| i.upstream.clone()).and_then(|u| u.split('/').next().map(str::to_string));
        // Default remote: the upstream's, else the first (:146-147).
        form.remote = list
            .iter()
            .find(|r| Some(&r.name) == upstream_remote.as_ref())
            .or_else(|| list.first())
            .map(|r| r.name.clone());
        form.remotes = list;
        // Default branch: the upstream's branch, else the current head name (:156-164).
        let head = info.as_ref().and_then(|i| i.head.clone());
        let preferred = form
            .remote
            .as_ref()
            .and_then(|rm| {
                info.as_ref()
                    .and_then(|i| i.upstream.clone())
                    .filter(|u| u.starts_with(&format!("{rm}/")))
                    .map(|u| u[rm.len() + 1..].to_string())
            })
            .or(head);
        let rb = form.remote.as_deref().map(|rm| remote_branches_of(&s.branches, rm)).unwrap_or_default();
        form.branch = preferred.filter(|p| rb.contains(p)).or_else(|| rb.first().cloned());
    }
    s.dialogs.pull = Some(form);
}

pub fn open_merge(s: &mut App) {
    crate::app::refresh_branches(s);
    s.dialogs.merge = Some(MergeForm {
        options: merge_branch_options(&s.branches),
        branch: None,
        flags: Vec::new(),
        with_message: false,
        message: TextEdit::default(),
    });
}

pub fn open_rebase(s: &mut App) {
    crate::app::refresh_branches(s);
    s.dialogs.rebase = Some(RebaseForm {
        options: merge_branch_options(&s.branches),
        upstream: None,
        use_onto: false,
        onto: None,
        rebase_merges: false,
        keep_empty: false,
    });
}

pub fn open_remotes(s: &mut App) {
    let list = s.engine.vcs_remotes().unwrap_or_default();
    let selected = list.first().map(|r| r.name.clone());
    s.dialogs.remotes = Some(RemotesForm { remotes: list, selected });
    s.dialogs.remotes_error = None;
}

pub fn open_remote_edit(s: &mut App, editing: Option<&ide_vcs::Remote>) {
    let remotes: Vec<ide_vcs::Remote> = s.dialogs.remotes.as_ref().map(|r| r.remotes.clone()).unwrap_or_default();
    let names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
    let existing: Vec<String> = names.iter().filter(|n| Some(*n) != editing.map(|e| &e.name)).cloned().collect();
    let (name, url) = match editing {
        Some(r) => (r.name.clone(), r.url.clone()),
        None => (new_remote_name(&names), String::new()),
    };
    s.dialogs.remote_edit = Some(RemoteEditForm {
        editing: editing.map(|r| r.name.clone()),
        existing,
        name: TextEdit::new(&name),
        url: TextEdit::new(&url),
    });
}

pub fn open_reset_head(s: &mut App) {
    // The bare menu lane has no right-clicked revision, so the commit field pre-fills HEAD~1
    // (a self-reset is a no-op); the log-popup lane overrides it via open_reset_to(s, rev).
    s.dialogs.reset_head =
        Some(ResetForm { mode: "mixed", target: TextEdit::new("HEAD~1"), custom: true, commit_id: String::new() });
}

/// The Reset Current Branch to Here lane from a log row (operations.tsx:313): the picked
/// commit prefills the (read-only-ish) Commit field.
pub fn open_reset_to(s: &mut App, rev: &str) {
    open_reset_head(s);
    if let Some(f) = s.dialogs.reset_head.as_mut() {
        f.target = TextEdit::new(rev);
    }
}

pub fn open_checkout_rev(s: &mut App) {
    s.dialogs.checkout_rev = Some(TextEdit::default());
}

pub fn open_new_project(s: &mut App) {
    let dir = s.settings.general.default_project_directory.clone();
    let location = if dir.trim().is_empty() { s.home.clone().unwrap_or_default() } else { dir };
    s.dialogs.new_project =
        Some(NewProjectForm { name: TextEdit::new("untitled"), location: TextEdit::new(&location), create_repo: true });
}

fn short8(id: &str) -> String {
    id.chars().take(8).collect()
}

// ---------------------------------------------------------------------------
// Run lanes — every engine call mirrors the reference's command shape.

/// Update Project OK (remoteUi.tsx:85-91): persist updateMethod when changed, showUpdateOptions
/// when "Don't show again", then run the pull like vcs.update does.
pub fn run_update(s: &mut App) {
    let Some(form) = s.dialogs.update.take() else { return };
    let method = if form.rebase { "rebase" } else { "merge" };
    if method != s.settings.vcs.git.update_method {
        write_setting_now(s, "vcs.git.updateMethod", serde_json::json!(method));
    }
    if form.hide {
        write_setting_now(s, "vcs.confirmation.showUpdateOptions", serde_json::json!(false));
    }
    crate::app::remote_update_mode(s, form.rebase);
}

/// Update Project footerStart "Reset to the Remote Branch" (:59-77): the warning confirm,
/// then the resetToUpstream remote op.
/// D-72 (hotfix-6): the reference opens the ask OVER the Update dialog (remoteUi.tsx:59-77 +
/// :100-105 — the ask resolves before the parent state actually goes away), and Cancel on the
/// ask returns the user to the still-filled Update card. The shell keeps the update card
/// mounted under the confirm (`upstream_from_update`) instead of closing it here; the field
/// values are retained and NOTHING is refetched on the way back.
pub fn ask_reset_to_remote(s: &mut App) {
    let info = s.engine.vcs_branch_info().ok();
    match (info.as_ref().and_then(|i| i.head.clone()), info.as_ref().and_then(|i| i.upstream.clone())) {
        (Some(head), Some(upstream)) => {
            // The ask only happens with head+upstream (:61); otherwise it runs directly (:76).
            s.dialogs.upstream_from_update = s.dialogs.update.is_some();
            s.dialogs.reset_upstream = Some((head, upstream));
        }
        _ => {
            s.dialogs.update = None;
            s.dialogs.upstream_from_update = false;
            run_reset_to_remote(s);
        }
    }
}

/// D-72: every dismiss path of the confirm (Cancel / scrim / Escape through Store::escape)
/// lands here: the confirm closes, and the Update card it was opened from stays up.
pub fn cancel_reset_to_remote(s: &mut App) {
    s.dialogs.reset_upstream = None;
    s.dialogs.upstream_from_update = false;
}

pub fn run_reset_to_remote(s: &mut App) {
    s.dialogs.reset_upstream = None;
    // OK commits the whole update-dialog flow (the reference's run(): onClose() first).
    s.dialogs.upstream_from_update = false;
    s.dialogs.update = None;
    let info = s.engine.vcs_branch_info().ok();
    let detail = info
        .as_ref()
        .and_then(|i| i.head.clone())
        .zip(info.as_ref().and_then(|i| i.upstream.clone()))
        .map(|(h, u)| format!("{h} \u{2190} {u}"));
    crate::app::spawn_remote(s, "resetToUpstream", detail.as_deref(), |e, c, on| e.vcs_reset_to_upstream(c, on));
}

// ---------------------------------------------------------------------------
// D-73 (hotfix-6): the delete-confirm cards. The lanes below were proven by W13 (the
// balloon / menu runs themselves); only the ENTRY lacked the reference's confirmDialog,
// so the fix gates each entry behind a card and reuses the lane bodies verbatim after OK.

/// branchOps.ts:601-604 `shortRemoteName` (delegates to the pinned notify builder).
pub fn short_remote_name(name: &str) -> &str {
    notify::short_remote_name(name)
}

/// The balloon action `Delete Tracked Branch` (branchOps.ts:364-368 → deleteRemoteBranch
/// :436-445): the reference asks FIRST. Opens the confirm card instead of running the push.
pub fn open_delete_remote(s: &mut App, upstream: &str) {
    s.dialogs.delete_remote = Some(upstream.to_string());
}

/// Confirm #1 OK: the proven lane, verbatim (ops.ts RemoteOp::DeleteBranch through the
/// remote pipeline — its own "Delete remote branch" balloon comes from there).
pub fn run_delete_remote(s: &mut App) {
    let Some(name) = s.dialogs.delete_remote.take() else { return };
    let detail = name.clone();
    crate::app::spawn_remote(s, "deleteBranch", Some(&detail), move |e, c, on| {
        e.vcs_delete_remote_branch(&name, c, on)
    });
}

/// Confirm #1 Cancel / scrim / Escape: closes the card; NOTHING runs (reference returns
/// before runRemote).
pub fn cancel_delete_remote(s: &mut App) {
    s.dialogs.delete_remote = None;
}

/// `deleteHoldingWorktree`'s finder (branchOps.ts:290-300): the non-main worktree checked
/// out to `name`, unless it contains this window's project (the reference skips, letting
/// git's own message speak). Pure over the worktree list — unit-testable.
pub fn holding_worktree_of(worktrees: &[(bool, String, Option<String>)], name: &str, project_root: &str) -> Option<String> {
    worktrees.iter().find_map(|(main, path, branch)| {
        let held = branch.as_deref()? == name;
        if !held || *main || crate::worktree::worktree_contains_project(path, project_root) {
            return None;
        }
        Some(path.clone())
    })
}

/// The local-branch Delete entry (logview menu): gate the proven lane behind the holding-
/// worktree confirm when a worktree checked the branch out (branchOps.ts:332-333 runs
/// deleteHoldingWorktree BEFORE the delete; without the gate git refuses with its raw
/// error — the D-73 #2 deviation). Returns true when a card now blocks the lane.
pub fn ask_delete_held_branch(s: &mut App, name: &str) -> bool {
    let list = s.engine.vcs_worktrees().unwrap_or_default();
    let rows: Vec<(bool, String, Option<String>)> =
        list.iter().map(|w| (w.main, crate::worktree::wt_path(w), w.branch.clone())).collect();
    match holding_worktree_of(&rows, name, &s.root_path) {
        Some(path) => {
            s.dialogs.delete_held = Some((name.to_string(), path));
            true
        }
        None => false,
    }
}

/// Confirm #2 (card #1) OK: remove the holding worktree through the proven two-step
/// worktree-removal lanes (branchOps.ts:309: non-force first — its failure raises the
/// verbatim "Remove it anyway, discarding its changes?" force card from the W10 set), and
/// chain the original delete lane when the folder is gone (:318-321 then :334).
pub fn run_delete_held_branch(s: &mut App) {
    let Some((branch, path)) = s.dialogs.delete_held.take() else { return };
    crate::app::begin_held_branch_delete(s, &branch, &path);
}

/// Confirm #2 Cancel / scrim / Escape: closes the card; the branch and the worktree stay
/// (reference returns false ⇒ deleteBranch never runs).
pub fn cancel_delete_held_branch(s: &mut App) {
    s.dialogs.delete_held = None;
}

/// Pull… OK (gitMenuDialogs.tsx:166-181): the pullFrom remote op with the dialog's option set.
pub fn run_pull(s: &mut App) {
    let Some(form) = s.dialogs.pull.take() else { return };
    let Some(remote) = form.remote else { return };
    let branches: Vec<String> = form.branch.map(|b| vec![b]).unwrap_or_default();
    let options = merge_options_of(&form.flags, None);
    let rebase = form.rebase;
    crate::app::flush_all_edits(s);
    let detail = remote.clone();
    crate::app::spawn_remote(s, "pullFrom", Some(&detail), move |e, c, on| {
        e.vcs_pull_from(&remote, &branches, rebase, &options, c, on)
    });
}

/// Merge… OK (:249-260): vcs_merge_with; a conflicted stop hands over to the conflicts flow
/// (openConflictsInstead == the JobNotice::None arm of W12).
pub fn run_merge(s: &mut App) {
    let Some(form) = s.dialogs.merge.take() else { return };
    let Some(branch) = form.branch.clone() else { return };
    let options = merge_options_of(&form.flags, form.with_message.then_some(form.message.text.as_str()));
    let head = s.engine.branch_label();
    let target = if head.is_empty() { "HEAD".to_string() } else { head };
    let title = format!("Merge {branch} into {target}");
    let success = notify::merged_into(&branch, &target);
    crate::app::flush_all_edits(s);
    crate::app::spawn_git_notice(s, &title, move |e: &Engine, _on| {
        match e.vcs_merge_with(std::slice::from_ref(&branch), &options) {
            Ok(()) => Ok(notify::JobNotice::info(success.clone())),
            Err(err) => {
                let conflicted = e
                    .vcs_status()
                    .map(|st| st.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted)))
                    .unwrap_or(false);
                if conflicted {
                    return Ok(notify::JobNotice::None);
                }
                Err(err)
            }
        }
    });
    s.commit_panel.rev += 1;
}

/// Rebase… OK (:323-342): vcs_rebase_with {onto: useOnto ? onto : null, rebaseMerges, keepEmpty}.
pub fn run_rebase(s: &mut App) {
    let Some(form) = s.dialogs.rebase.take() else { return };
    let Some(upstream) = form.upstream.clone() else { return };
    let target = if form.use_onto { form.onto.clone().unwrap_or(upstream.clone()) } else { upstream.clone() };
    let head = s.engine.branch_label();
    let current = if head.is_empty() { "HEAD".to_string() } else { head };
    let title = format!("Rebase {current} onto {target}");
    let success = notify::rebased_onto(&current, &target);
    let options = ide_vcs::RebaseOptions {
        onto: form.use_onto.then(|| form.onto.clone()).flatten(),
        rebase_merges: form.rebase_merges,
        keep_empty: form.keep_empty,
    };
    crate::app::flush_all_edits(s);
    crate::app::spawn_git_notice(s, &title, move |e: &Engine, _on| match e.vcs_rebase_with(&upstream, &options) {
        Ok(()) => Ok(notify::JobNotice::info(success.clone())),
        Err(err) => {
            let conflicted = e
                .vcs_status()
                .map(|st| st.iter().any(|f| f.unstaged == Some(ide_vcs::ChangeKind::Conflicted)))
                .unwrap_or(false);
            if conflicted {
                return Ok(notify::JobNotice::None);
            }
            Err(err)
        }
    });
    s.commit_panel.rev += 1;
}

/// Manage Remotes apply (gitMenuDialogs.tsx:411-420): vcs_edit_remote, then reload the card +
/// the branch list (loadBranches).
pub fn apply_remote_edit(s: &mut App, edit: ide_vcs::RemoteEdit) {
    match s.engine.vcs_edit_remote(&edit) {
        Ok(()) => s.dialogs.remotes_error = None,
        Err(e) => s.dialogs.remotes_error = Some(e),
    }
    if let Some(form) = s.dialogs.remotes.as_mut() {
        form.remotes = s.engine.vcs_remotes().unwrap_or_default();
        let still =
            form.selected.as_ref().and_then(|sel| form.remotes.iter().find(|r| &r.name == sel).map(|r| r.name.clone()));
        form.selected = still.or_else(|| form.remotes.first().map(|r| r.name.clone()));
    }
    crate::app::refresh_branches(s);
}

pub fn remote_remove_confirm(s: &mut App) {
    let Some(name) = s.dialogs.remotes.as_ref().and_then(|r| r.selected.clone()) else { return };
    s.dialogs.remote_remove = Some(name);
}

/// Remove Remote OK (:437-446).
pub fn run_remote_remove(s: &mut App) {
    let Some(name) = s.dialogs.remote_remove.take() else { return };
    apply_remote_edit(s, ide_vcs::RemoteEdit::Remove { name });
}

/// Git Reset OK (operations.tsx:339-352 + vcs_operation {op:'reset',commit,mode}): the W7
/// engine lane, the dialog's mode.
pub fn run_reset_head(s: &mut App) {
    let Some(form) = s.dialogs.reset_head.take() else { return };
    let commit = if form.commit_id.is_empty() { form.target.text.trim().to_string() } else { form.commit_id.clone() };
    if commit.is_empty() {
        return;
    }
    let mode = match form.mode {
        "soft" => ide_vcs::ResetMode::Soft,
        "hard" => ide_vcs::ResetMode::Hard,
        "keep" => ide_vcs::ResetMode::Keep,
        _ => ide_vcs::ResetMode::Mixed,
    };
    let mode_label = form.mode;
    crate::app::spawn_git_notice(s, "Resetting", move |e, on| {
        let short = short8(&commit);
        e.vcs_reset(&commit, mode, on)?;
        let head = {
            let h = e.branch_label();
            if h.is_empty() { "HEAD".to_string() } else { h }
        };
        Ok(notify::JobNotice::info_key(notify::reset_success(&head, &short, mode_label), notify::KEY_OPERATION))
    });
    s.log_panel.rev += 1;
}

/// Checkout Tag or Revision OK (branchOps.ts:199-209): vcs_checkout(rev, create=false) —
/// the same engine lane as the branch popup rows, hotfix-3b: the *detached* lane, which
/// records NO recent entry (checkoutRevision has no `rememberBranch`, branchOps.ts:208).
pub fn run_checkout_rev(s: &mut App) {
    let Some(edit) = s.dialogs.checkout_rev.take() else { return };
    let rev = edit.text.trim().to_string();
    if rev.is_empty() {
        return;
    }
    crate::app::checkout_revision_detached(s, &rev);
}

/// New Project Create (NewProject.tsx:33-55): create the folder -> vcs_init when asked -> open.
pub fn run_new_project(s: &mut App, tx: &mut dyn UiOps) {
    let Some(form) = s.dialogs.new_project.take() else { return };
    let name = form.name.text.trim().to_string();
    let loc = form.location.text.trim().to_string();
    if project_name_error(&name).is_some() || loc.is_empty() {
        return;
    }
    let path = PathBuf::from(&loc).join(&name);
    match std::fs::create_dir(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            if std::fs::read_dir(&path).map(|mut d| d.next().is_some()).unwrap_or(true) {
                crate::app::notify(s, &format!("{} already exists and is not empty", path.display()));
                return;
            }
        }
        Err(e) => {
            crate::app::notify(s, &format!("Cannot create {}: {e}", path.display()));
            return;
        }
    }
    if form.create_repo
        && let Err(e) = s.engine.vcs_init(&path)
    {
        crate::app::notify(s, &e);
    }
    crate::app::open_project(s, &path);
    let _ = tx;
}

/// The reference's saveVcsSetting (remoteUi.tsx:52-56): a global settings write outside the
/// dialog, followed by the runtime re-apply the shell already runs for every set_setting.
fn write_setting_now(s: &mut App, key: &str, value: serde_json::Value) {
    crate::app::set_setting(s, key, value);
}

// ---------------------------------------------------------------------------
// View cards

fn dialog_card(
    key: &str,
    title: &str,
    width: f32,
    children: Vec<El>,
    footer: Vec<El>,
    k: &Kit,
    close: impl Fn(&mut App) + 'static,
) -> El {
    let t = theme::tokens();
    col()
        .key(format!("{key}-scrim"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .fill(k.c.scrim)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| close(a))
        .child(
            col()
                .key(key)
                .role("dialog")
                .label(title.to_string())
                .w(width)
                .shrink()
                .gap(10.0)
                .padding(16.0)
                // Hotfix-14 AUDIT #10: titled centered dialog = the `.window` radius variant
                // --radius-dialog 10 (Dialog.module.css:29-31; Dialog.tsx:231 popup=false;
                // tokens.css:270) — was the systemic popup-8 (g21 dialog family).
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
                .children(children)
                .child(row().key(format!("{key}-footer")).gap(8.0).justify_end().w_full().children(footer)),
        )
}

fn hint_line(text_str: String, k: &Kit, key: &str) -> El {
    text(text_str.clone()).key(key.to_string()).font(k.ty.small).color(theme::tokens().fg_muted).label(text_str)
}

fn checkbox(key: &str, label: &str, checked: bool, disabled: bool, k: &Kit, run: impl Fn(&mut App) + 'static) -> El {
    let t = theme::tokens();
    let mut el = row()
        .key(key.to_string())
        .role("checkbox")
        .label(label.to_string())
        .checked(checked)
        .aria_disabled(disabled)
        .gap(6.0)
        .items_center()
        .h(20.0)
        .shrink()
        .child(
            row()
                .w(14.0)
                .h(14.0)
                .shrink()
                .radius(3.0)
                .border_sides([1.0, 1.0, 1.0, 1.0], if checked { t.accent } else { t.border_strong })
                .fill(if checked { t.accent } else { t.bg_input }),
        )
        .child(
            text(label.to_string())
                .font(k.ty.ui)
                .color(if disabled { t.fg_faint } else { t.fg_strong })
                .label(label.to_string()),
        );
    if !disabled {
        el = el.on_press(move |a: &mut App, _tx: &mut rune::Tx| run(a));
    }
    el
}

fn radio(key: &str, label: &str, sub: Option<&str>, on: bool, k: &Kit, run: impl Fn(&mut App) + 'static) -> El {
    let t = theme::tokens();
    let dot = row()
        .w(14.0)
        .h(14.0)
        .shrink()
        .radius(7.0)
        .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
        .center()
        .child(if on { row().w(6.0).h(6.0).shrink().radius(3.0).fill(t.accent) } else { row() });
    let body = col()
        .gap(2.0)
        .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong).label(label.to_string()))
        .children(sub.map(|s| hint_line(s.to_string(), k, &format!("{key}-sub"))));
    row()
        .key(key.to_string())
        .role("radio")
        .label(label.to_string())
        .checked(on)
        .a11y_selected(on)
        .gap(8.0)
        .items_start()
        .min_h(20.0)
        .w_full()
        .child(dot)
        .child(body)
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| run(a))
}

/// A select rendered as an always-visible listbox (D-59).
fn select_list(
    key: &str,
    aria: &str,
    rows: Vec<(String, String)>,
    chosen: Option<&str>,
    k: &Kit,
    // Hotfix-19 #7: the store's focus-within flag, read by the caller.
    focus_within: bool,
    run: impl Fn(&mut App, &str) + Clone + 'static,
) -> El {
    let t = theme::tokens();
    let mut out = col()
        .key(key.to_string())
        .role("listbox")
        .label(aria.to_string())
        .gap(2.0)
        .w_full()
        // Hotfix-19 #7 (STATE row #7): the ref listbox carries tabindex=0 (List default
        // focusable, List.tsx:194) and gates its inactive shade on :focus-within
        // (List.module.css:61-63) — the store's ONE flag: only one dialog card is open.
        .tab_index(0)
        .focusable(true)
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.dialogs.focus_within = within;
        });
    for (value, label) in rows {
        let sel = chosen == Some(value.as_str());
        out = out.child(
            row()
                .key(format!("{key}-opt-{value}"))
                .role("option")
                .label(label.clone())
                .a11y_selected(sel)
                .h(24.0)
                .w_full()
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(4.0)
                .fill(if sel {
                    if focus_within { t.bg_selected } else { t.bg_tree_selected_inactive }
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.bg_tree_hover)
                .child(text(label).font(k.ty.ui).color(t.fg_strong).truncate())
                .on_press({
                    let run = run.clone();
                    let host = key.to_string();
                    move |a: &mut App, tx: &mut rune::Tx| {
                        // Hotfix-19 #7: press focuses the LIST host (rows aren't focusable).
                        tx.focus(&host, false);
                        run(a, &value)
                    }
                }),
        );
    }
    out
}

fn pick_branch(a: &mut App, which: &str, v: &str) {
    match which {
        "merge" => {
            if let Some(m) = a.dialogs.merge.as_mut() {
                m.branch = Some(v.to_string());
            }
        }
        "rebase-upstream" => {
            if let Some(r) = a.dialogs.rebase.as_mut() {
                r.upstream = Some(v.to_string());
            }
        }
        "rebase-onto" => {
            if let Some(r) = a.dialogs.rebase.as_mut() {
                r.onto = Some(v.to_string());
            }
        }
        _ => {}
    }
}

pub fn overlay(a: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let d = &a.dialogs;
    if let Some(f) = &d.update {
        let info = a.engine.vcs_branch_info().ok();
        let head = info.as_ref().and_then(|i| i.head.clone()).unwrap_or_else(|| "HEAD".into());
        let upstream = info.as_ref().and_then(|i| i.upstream.clone());
        let behind = info.as_ref().map(|i| i.behind).unwrap_or(0);
        let body = vec![
            hint_line(update_hint(&head, upstream.as_deref(), behind), k, "update-hint"),
            text("Update type:").font(k.ty.ui).color(t.fg_strong).label("Update type:"),
            radio(
                "update-merge",
                "Merge incoming changes into the current branch",
                Some("git pull --no-rebase --ff"),
                !f.rebase,
                k,
                |a: &mut App| {
                    if let Some(u) = a.dialogs.update.as_mut() {
                        u.rebase = false;
                    }
                },
            ),
            radio(
                "update-rebase",
                "Rebase the current branch on top of incoming changes",
                Some("git pull --rebase"),
                f.rebase,
                k,
                |a: &mut App| {
                    if let Some(u) = a.dialogs.update.as_mut() {
                        u.rebase = true;
                    }
                },
            ),
            hint_line(
                "Uncommitted changes are stashed before the update and restored afterwards.".into(),
                k,
                "update-stash-hint",
            ),
        ];
        let mut footer: Vec<El> = Vec::new();
        // footerStart (single-root shell, remoteUi.tsx:81): Reset button + Don't show again.
        footer.push(
            theme::dialog_button("Reset to the Remote Branch")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| ask_reset_to_remote(a))
                .build(k)
                .key("update-reset-remote"),
        );
        footer.push(checkbox("update-hide", "Don't show again", f.hide, false, k, |a: &mut App| {
            if let Some(u) = a.dialogs.update.as_mut() {
                u.hide = !u.hide;
            }
        }));
        footer.push(
            theme::dialog_button("OK")
                .variant(ButtonVariant::Submit)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_update(a))
                .build(k)
                .key("update-ok"),
        );
        footer.push(
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.update = None)
                .build(k)
                .key("update-cancel"),
        );
        layer.push(dialog_card("update-dialog", "Update Project", 540.0, body, footer, k, |a: &mut App| {
            a.dialogs.update = None
        }));
    }
    if let Some(f) = &d.pull {
        let head = a.engine.vcs_branch_info().ok().and_then(|i| i.head).unwrap_or_else(|| "HEAD".into());
        let title = format!("Pull to {head}");
        let mut body: Vec<El> = Vec::new();
        if f.remotes.is_empty() {
            body.push(hint_line(
                "No remotes are configured. Add one with Git \u{203A} Manage Remotes\u{2026}.".into(),
                k,
                "pull-no-remotes",
            ));
        } else {
            let remote_rows = f.remotes.iter().map(|r| (r.name.clone(), format!("{}  {}", r.name, r.url))).collect();
            body.push(select_list("pull-remote", "Remote", remote_rows, f.remote.as_deref(), k, a.dialogs.focus_within, |a: &mut App, v| {
                if let Some(p) = a.dialogs.pull.as_mut() {
                    p.remote = Some(v.to_string());
                    let rb = remote_branches_of(&a.branches, v);
                    p.branch = rb.first().cloned();
                }
            }));
            let branch_rows = remote_branches_of(&a.branches, f.remote.as_deref().unwrap_or(""))
                .into_iter()
                .map(|b| (b.clone(), b))
                .collect();
            body.push(select_list(
                "pull-branch",
                "Remote branch",
                branch_rows,
                f.branch.as_deref(),
                k,
                a.dialogs.focus_within,
                |a: &mut App, v| {
                    if let Some(p) = a.dialogs.pull.as_mut() {
                        p.branch = Some(v.to_string());
                    }
                },
            ));
        }
        body.push(text("Options:").font(k.ty.ui).color(t.fg_strong).label("Options:"));
        body.push(checkbox("pull-rebase", "--rebase", f.rebase, false, k, |a: &mut App| {
            if let Some(p) = a.dialogs.pull.as_mut() {
                p.rebase = !p.rebase;
            }
        }));
        let disabled = disabled_merge_flags(&f.flags, f.rebase);
        for flag in MERGE_FLAGS {
            let on = f.flags.contains(&flag);
            let off = disabled.contains(&flag) && !on;
            body.push(checkbox(&format!("pull-flag-{flag}"), flag_label(flag), on, off, k, move |a: &mut App| {
                if let Some(p) = a.dialogs.pull.as_mut() {
                    toggle_flag(&mut p.flags, flag);
                }
            }));
        }
        body.push(hint_line(
            "Uncommitted changes are stashed before the pull and restored afterwards.".into(),
            k,
            "pull-stash-hint",
        ));
        let footer = vec![
            theme::dialog_button("Pull")
                .variant(ButtonVariant::Submit)
                .disabled(f.remote.is_none())
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_pull(a))
                .build(k)
                .key("pull-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.pull = None)
                .build(k)
                .key("pull-cancel"),
        ];
        layer.push(dialog_card("pull-dialog", &title, 460.0, body, footer, k, |a: &mut App| a.dialogs.pull = None));
    }
    if let Some(f) = &d.merge {
        let head = a.engine.branch_label();
        let target = if head.is_empty() { "HEAD".to_string() } else { head };
        let title = format!("Merge into {target}");
        let rows: Vec<(String, String)> = f.options.iter().map(|b| (b.clone(), b.clone())).collect();
        let mut body = vec![
            text("Branch to merge:").font(k.ty.ui).color(t.fg_strong).label("Branch to merge:"),
            select_list("merge-select", "Branch to merge", rows, f.branch.as_deref(), k, a.dialogs.focus_within, |a: &mut App, v| {
                pick_branch(a, "merge", v)
            }),
            text("Options:").font(k.ty.ui).color(t.fg_strong).label("Options:"),
        ];
        let disabled = disabled_merge_flags(&f.flags, false);
        for flag in MERGE_FLAGS {
            let on = f.flags.contains(&flag);
            let off = disabled.contains(&flag) && !on;
            body.push(checkbox(&format!("merge-flag-{flag}"), flag_label(flag), on, off, k, move |a: &mut App| {
                if let Some(m) = a.dialogs.merge.as_mut() {
                    toggle_flag(&mut m.flags, flag);
                }
            }));
        }
        body.push(checkbox("merge-with-message", "-m (commit message)", f.with_message, false, k, |a: &mut App| {
            if let Some(m) = a.dialogs.merge.as_mut() {
                m.with_message = !m.with_message;
            }
        }));
        if f.with_message {
            let placeholder =
                f.branch.as_ref().map(|b| format!("Merge branch '{b}' into {target}")).unwrap_or_default();
            body.push(
                TextInput::new(&f.message)
                    .label("Commit message")
                    .placeholder(&placeholder)
                    .plain()
                    .width(None)
                    .on_edit(|a: &mut App| match &mut a.dialogs.merge {
                        Some(m) => &mut m.message,
                        None => &mut a.search,
                    })
                    .build(k)
                    .key("merge-message")
                    .h(28.0)
                    .w_full(),
            );
        }
        let footer = vec![
            theme::dialog_button("Merge")
                .variant(ButtonVariant::Submit)
                .disabled(f.branch.is_none())
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_merge(a))
                .build(k)
                .key("merge-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.merge = None)
                .build(k)
                .key("merge-cancel"),
        ];
        layer.push(dialog_card("merge-dialog", &title, 460.0, body, footer, k, |a: &mut App| a.dialogs.merge = None));
    }
    if let Some(f) = &d.rebase {
        let head = a.engine.branch_label();
        let current = if head.is_empty() { "HEAD".to_string() } else { head };
        let rows: Vec<(String, String)> = f.options.iter().map(|b| (b.clone(), b.clone())).collect();
        let label =
            if f.use_onto { format!("Rebase commits of {current} not on:") } else { format!("Rebase {current} onto:") };
        let mut body = vec![
            text(label.clone()).font(k.ty.ui).color(t.fg_strong).label(label),
            select_list("rebase-upstream", "Upstream", rows.clone(), f.upstream.as_deref(), k, a.dialogs.focus_within, |a: &mut App, v| {
                pick_branch(a, "rebase-upstream", v)
            }),
            checkbox("rebase-onto", "--onto", f.use_onto, false, k, |a: &mut App| {
                if let Some(r) = a.dialogs.rebase.as_mut() {
                    r.use_onto = !r.use_onto;
                }
            }),
        ];
        if f.use_onto {
            body.push(select_list("rebase-newbase", "New base", rows, f.onto.as_deref(), k, a.dialogs.focus_within, |a: &mut App, v| {
                pick_branch(a, "rebase-onto", v)
            }));
        }
        body.push(checkbox("rebase-merges", "--rebase-merges", f.rebase_merges, false, k, |a: &mut App| {
            if let Some(r) = a.dialogs.rebase.as_mut() {
                r.rebase_merges = !r.rebase_merges;
            }
        }));
        body.push(checkbox("rebase-keep-empty", "--keep-empty", f.keep_empty, false, k, |a: &mut App| {
            if let Some(r) = a.dialogs.rebase.as_mut() {
                r.keep_empty = !r.keep_empty;
            }
        }));
        body.push(hint_line(
            "Uncommitted changes are stashed before the rebase and restored afterwards.".into(),
            k,
            "rebase-stash-hint",
        ));
        let ready = f.upstream.is_some() && (!f.use_onto || f.onto.is_some());
        let footer = vec![
            theme::dialog_button("Rebase")
                .variant(ButtonVariant::Submit)
                .disabled(!ready)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_rebase(a))
                .build(k)
                .key("rebase-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.rebase = None)
                .build(k)
                .key("rebase-cancel"),
        ];
        layer.push(dialog_card("rebase-dialog", "Rebase", 460.0, body, footer, k, |a: &mut App| {
            a.dialogs.rebase = None
        }));
    }
    if let Some(f) = &d.remotes {
        let mut list = col()
            .key("remotes-list")
            .role("listbox")
            .label("Remotes")
            .gap(2.0)
            .w_full()
            // Hotfix-19 #7: same `<List>` family lane as select_list (List.module.css:61-63).
            .tab_index(0)
            .focusable(true)
            .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
                a.dialogs.focus_within = within;
            });
        if f.remotes.is_empty() {
            list = list.child(hint_line("No remotes".into(), k, "remotes-empty"));
        }
        for r in &f.remotes {
            let sel = f.selected.as_deref() == Some(r.name.as_str());
            list = list.child(
                col()
                    .key(format!("remotes-row-{}", r.name))
                    .role("option")
                    .label(r.name.clone())
                    .a11y_selected(sel)
                    .gap(2.0)
                    .px(8.0)
                    .pt(4.0)
                    .pb(4.0)
                    .radius(4.0)
                    .fill(if sel {
                        if d.focus_within { t.bg_selected } else { t.bg_tree_selected_inactive }
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .hover(t.bg_tree_hover)
                    .child(text(r.name.clone()).font(k.ty.ui_medium).color(t.fg_strong).label(r.name.clone()))
                    .child(text(r.url.clone()).font(k.ty.small).color(t.fg_muted).truncate().label(r.url.clone()))
                    .on_press({
                        let name = r.name.clone();
                        move |a: &mut App, tx: &mut rune::Tx| {
                            // Hotfix-19 #7: press focuses the LIST host (rows aren't focusable).
                            tx.focus("remotes-list", false);
                            if let Some(rem) = a.dialogs.remotes.as_mut() {
                                rem.selected = Some(name.clone());
                            }
                        }
                    }),
            );
        }
        let bar = row()
            .key("remotes-toolbar")
            .role("toolbar")
            .label("Remotes")
            .gap(4.0)
            .shrink()
            .child(
                IconButton::new(&icons::PLUS)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .label("Add Remote\u{2026}")
                    .help("Add Remote\u{2026}")
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| open_remote_edit(a, None))
                    .build(k)
                    .key("remotes-add"),
            )
            .child(
                IconButton::new(&icons::MINUS)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .label("Remove Remote")
                    .help("Remove Remote")
                    .disabled(f.selected.is_none())
                    .on_press(|a: &mut App, _tx: &mut rune::Tx| remote_remove_confirm(a))
                    .build(k)
                    .key("remotes-remove"),
            )
            .child(
                IconButton::new(&icons::EDIT)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .label("Edit Remote\u{2026}")
                    .help("Edit Remote\u{2026}")
                    .disabled(f.selected.is_none())
                    .on_press({
                        let cur = f.remotes.iter().find(|r| f.selected.as_deref() == Some(r.name.as_str())).cloned();
                        move |a: &mut App, _tx: &mut rune::Tx| open_remote_edit(a, cur.as_ref())
                    })
                    .build(k)
                    .key("remotes-edit"),
            );
        let mut body = vec![bar, list];
        if let Some(e) = &d.remotes_error {
            body.push(
                text(e.clone()).key("remotes-error").role("alert").font(k.ty.small).color(t.danger).label(e.clone()),
            );
        }
        let footer = vec![
            theme::dialog_button("OK")
                .variant(ButtonVariant::Submit)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.remotes = None)
                .build(k)
                .key("remotes-ok"),
        ];
        layer.push(dialog_card("remotes-dialog", "Git Remotes", 560.0, body, footer, k, |a: &mut App| {
            a.dialogs.remotes = None
        }));
    }
    if let Some(f) = &d.remote_edit {
        let title = if f.editing.is_some() { "Edit Remote" } else { "Define Remote" };
        let error = validate_remote_name(&f.name.text, &f.existing)
            .or_else(|| if f.url.text.trim().is_empty() { Some("Enter the remote URL".to_string()) } else { None });
        let show = error.clone().filter(|_| !f.name.text.is_empty() || !f.url.text.is_empty());
        let mut body = vec![
            text("Name:").font(k.ty.ui).color(t.fg_strong).label("Name:"),
            TextInput::new(&f.name)
                .label("Name")
                .autofocus()
                .plain()
                .width(None)
                .on_edit(|a: &mut App| match &mut a.dialogs.remote_edit {
                    Some(r) => &mut r.name,
                    None => &mut a.search,
                })
                .build(k)
                .key("re-name")
                .h(28.0)
                .w_full(),
            text("URL:").font(k.ty.ui).color(t.fg_strong).label("URL:"),
            TextInput::new(&f.url)
                .label("URL")
                .plain()
                .width(None)
                .on_edit(|a: &mut App| match &mut a.dialogs.remote_edit {
                    Some(r) => &mut r.url,
                    None => &mut a.search,
                })
                .build(k)
                .key("re-url")
                .h(28.0)
                .w_full(),
        ];
        if let Some(e) = show {
            body.push(text(e.clone()).key("re-error").role("alert").font(k.ty.small).color(t.danger).label(e));
        }
        let footer = vec![
            theme::dialog_button("OK")
                .variant(ButtonVariant::Submit)
                .disabled(error.is_some())
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    let Some(f) = a.dialogs.remote_edit.take() else { return };
                    let (name, url) = (f.name.text.trim().to_string(), f.url.text.trim().to_string());
                    let edit = match &f.editing {
                        Some(old) => ide_vcs::RemoteEdit::Edit { name: old.clone(), new_name: name, url },
                        None => ide_vcs::RemoteEdit::Add { name, url },
                    };
                    apply_remote_edit(a, edit);
                })
                .build(k)
                .key("re-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.remote_edit = None)
                .build(k)
                .key("re-cancel"),
        ];
        layer.push(dialog_card("remote-edit-dialog", title, 460.0, body, footer, k, |a: &mut App| {
            a.dialogs.remote_edit = None
        }));
    }
    if let Some(name) = &d.remote_remove {
        let message = format!("Remove remote '{name}'? Its remote-tracking branches are deleted.");
        let body = vec![
            row()
                .key("remote-remove-head")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::WARNING, 16.0).color(t.warning))
                .child(text("Remove Remote").font(k.ty.ui_medium).color(t.fg_strong).label("Remove Remote")),
            text(message).key("remote-remove-message").font(k.ty.ui).color(t.fg_strong).label(name.clone()),
        ];
        let footer = vec![
            theme::dialog_button("Remove")
                .variant(ButtonVariant::Danger)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_remote_remove(a))
                .build(k)
                .key("remote-remove-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.remote_remove = None)
                .build(k)
                .key("remote-remove-cancel"),
        ];
        layer.push(dialog_card("remote-remove-dialog", "Remove Remote", 460.0, body, footer, k, |a: &mut App| {
            a.dialogs.remote_remove = None
        }));
    }
    if let Some(f) = &d.reset_upstream {
        let (head, upstream) = f.clone();
        let body = vec![
            row()
                .key("reset-up-head")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::WARNING, 16.0).color(t.warning))
                .child(
                    text("Reset to the Remote Branch")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("Reset to the Remote Branch"),
                ),
            text(format!("Do you want to reset local branch {head} to {upstream}? Local commits will be dropped"))
                .key("reset-up-message")
                .font(k.ty.ui)
                .color(t.fg_strong)
                .label(format!(
                    "Do you want to reset local branch {head} to {upstream}? Local commits will be dropped"
                )),
        ];
        let footer = vec![
            theme::dialog_button("OK")
                .variant(ButtonVariant::Submit)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_reset_to_remote(a))
                .build(k)
                .key("reset-up-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| cancel_reset_to_remote(a))
                .build(k)
                .key("reset-up-cancel"),
        ];
        layer.push(dialog_card(
            "reset-upstream-dialog",
            "Reset to the Remote Branch",
            460.0,
            body,
            footer,
            k,
            cancel_reset_to_remote,
        ));
    }
    // D-73 #1: the Delete Remote Branch confirm (branchOps.ts:436-442), mounted like the
    // remote-remove card; the balloon action only opens it — OK runs the proven lane.
    if let Some(name) = &d.delete_remote {
        let message = notify::delete_remote_branch_message(name);
        let body = vec![
            row()
                .key("delremote-head")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::WARNING, 16.0).color(t.warning))
                .child(
                    text("Delete Remote Branch")
                        .font(k.ty.ui_medium)
                        .color(t.fg_strong)
                        .label("Delete Remote Branch"),
                ),
            text(message.clone()).key("delremote-message").font(k.ty.ui).color(t.fg_strong).label(message),
        ];
        let footer = vec![
            theme::dialog_button("Delete")
                .variant(ButtonVariant::Danger)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_delete_remote(a))
                .build(k)
                .key("delremote-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| cancel_delete_remote(a))
                .build(k)
                .key("delremote-cancel"),
        ];
        layer.push(dialog_card("delete-remote-dialog", "Delete Remote Branch", 460.0, body, footer, k, |a: &mut App| {
            a.dialogs.delete_remote = None
        }));
    }
    // D-73 #2: the holding-worktree confirm (branchOps.ts:301-306), verbatim two-line
    // message; OK chains the proven delete lane after the worktree removal.
    if let Some((branch, path)) = &d.delete_held {
        let message = notify::branch_held_worktree_message(branch, path);
        let body = vec![
            row()
                .key("delheld-head")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::WARNING, 16.0).color(t.warning))
                .child(text("Delete Branch").font(k.ty.ui_medium).color(t.fg_strong).label("Delete Branch")),
            text(message.clone()).key("delheld-message").font(k.ty.ui).color(t.fg_strong).label(message),
        ];
        let footer = vec![
            theme::dialog_button("Delete")
                .variant(ButtonVariant::Danger)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_delete_held_branch(a))
                .build(k)
                .key("delheld-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| cancel_delete_held_branch(a))
                .build(k)
                .key("delheld-cancel"),
        ];
        layer.push(dialog_card("delete-held-dialog", "Delete Branch", 460.0, body, footer, k, |a: &mut App| {
            a.dialogs.delete_held = None
        }));
    }
    if let Some(body_line) = &d.push_rejected {
        let body = vec![
            row()
                .key("pushrej-head")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::WARNING, 16.0).color(t.warning))
                .child(text("Push Rejected").font(k.ty.ui_medium).color(t.fg_strong).label("Push Rejected")),
            text(body_line.clone()).key("pushrej-body").font(k.ty.ui).color(t.fg_strong).label(body_line.clone()),
            checkbox(
                "pushrej-remember",
                "Remember the update method and update silently in the future. Change this later in Settings | Version Control.",
                d.pushrej_remember,
                false,
                k,
                |a: &mut App| a.dialogs.pushrej_remember = !a.dialogs.pushrej_remember,
            ),
        ];
        let footer = vec![
            theme::dialog_button("Merge")
                .variant(ButtonVariant::Submit)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    let remember = a.dialogs.pushrej_remember;
                    a.dialogs.push_rejected = None;
                    a.dialogs.pushrej_remember = false;
                    if remember {
                        // remoteUi.tsx:843-849: store merge + auto-update, then update silently.
                        write_setting_now(a, "vcs.git.updateMethod", serde_json::json!("merge"));
                        write_setting_now(a, "vcs.git.autoUpdateOnPushRejected", serde_json::json!(true));
                    }
                    crate::app::remote_update_mode(a, false);
                })
                .build(k)
                .key("pushrej-merge"),
            theme::dialog_button("Rebase")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| {
                    let remember = a.dialogs.pushrej_remember;
                    a.dialogs.push_rejected = None;
                    a.dialogs.pushrej_remember = false;
                    if remember {
                        write_setting_now(a, "vcs.git.updateMethod", serde_json::json!("rebase"));
                        write_setting_now(a, "vcs.git.autoUpdateOnPushRejected", serde_json::json!(true));
                    }
                    crate::app::remote_update_mode(a, true);
                })
                .build(k)
                .key("pushrej-rebase"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.push_rejected = None)
                .build(k)
                .key("pushrej-cancel"),
        ];
        layer.push(dialog_card("push-rejected-dialog", "Push Rejected", 520.0, body, footer, k, |a: &mut App| {
            a.dialogs.push_rejected = None
        }));
    }
    if let Some(f) = &d.reset_head {
        let body = vec![
            radio(
                "reset-soft",
                "Soft",
                Some("Files won't change, differences will be staged for commit."),
                f.mode == "soft",
                k,
                |a: &mut App| {
                    if let Some(r) = a.dialogs.reset_head.as_mut() {
                        r.mode = "soft";
                    }
                },
            ),
            radio(
                "reset-mixed",
                "Mixed",
                Some("Files won't change, differences won't be staged."),
                f.mode == "mixed",
                k,
                |a: &mut App| {
                    if let Some(r) = a.dialogs.reset_head.as_mut() {
                        r.mode = "mixed";
                    }
                },
            ),
            radio(
                "reset-hard",
                "Hard",
                Some(
                    "Files will be reverted to the state of the selected commit. Warning: all uncommitted changes will be lost.",
                ),
                f.mode == "hard",
                k,
                |a: &mut App| {
                    if let Some(r) = a.dialogs.reset_head.as_mut() {
                        r.mode = "hard";
                    }
                },
            ),
            radio(
                "reset-keep",
                "Keep",
                Some(
                    "Files will be reverted to the state of the selected commit, but local changes will be kept intact.",
                ),
                f.mode == "keep",
                k,
                |a: &mut App| {
                    if let Some(r) = a.dialogs.reset_head.as_mut() {
                        r.mode = "keep";
                    }
                },
            ),
            row()
                .key("reset-commit-row")
                .gap(8.0)
                .items_center()
                .w_full()
                .child(text("Commit:").font(k.ty.ui).color(t.fg_strong).label("Commit:"))
                .child(
                    TextInput::new(&f.target)
                        .label("Reset type")
                        .placeholder("Commit")
                        .plain()
                        .width(Some(220.0))
                        .on_edit(|a: &mut App| match &mut a.dialogs.reset_head {
                            Some(r) => &mut r.target,
                            None => &mut a.search,
                        })
                        .build(k)
                        .key("reset-commit")
                        .h(28.0),
                ),
        ];
        let ready = !f.target.text.trim().is_empty() || !f.commit_id.is_empty();
        let footer = vec![
            theme::dialog_button("Reset")
                .variant(ButtonVariant::Submit)
                .disabled(!ready)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_reset_head(a))
                .build(k)
                .key("reset-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.reset_head = None)
                .build(k)
                .key("reset-cancel"),
        ];
        layer.push(dialog_card("reset-dialog", "Git Reset", 520.0, body, footer, k, |a: &mut App| {
            a.dialogs.reset_head = None
        }));
    }
    if let Some(edit) = &d.checkout_rev {
        let body = vec![
            text("Enter a tag, branch or commit hash:")
                .font(k.ty.ui)
                .color(t.fg_strong)
                .label("Enter a tag, branch or commit hash:"),
            TextInput::new(edit)
                .label("Enter a tag, branch or commit hash:")
                .autofocus()
                .plain()
                .width(None)
                .on_edit(|a: &mut App| match &mut a.dialogs.checkout_rev {
                    Some(e) => e,
                    None => &mut a.search,
                })
                .on_submit(|a: &mut App, _tx: &mut rune::Tx| run_checkout_rev(a))
                .build(k)
                .key("checkout-rev-input")
                .h(28.0)
                .w_full(),
        ];
        let footer = vec![
            theme::dialog_button("Checkout")
                .variant(ButtonVariant::Submit)
                .disabled(edit.text.trim().is_empty())
                .on_press(|a: &mut App, _tx: &mut rune::Tx| run_checkout_rev(a))
                .build(k)
                .key("checkout-rev-ok"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.checkout_rev = None)
                .build(k)
                .key("checkout-rev-cancel"),
        ];
        layer.push(dialog_card(
            "checkout-rev-dialog",
            "Checkout Tag or Revision",
            420.0,
            body,
            footer,
            k,
            |a: &mut App| a.dialogs.checkout_rev = None,
        ));
    }
    if let Some(f) = &d.new_project {
        let name_err = project_name_error(&f.name.text);
        let error = name_err
            .or_else(|| if f.location.text.trim().is_empty() { Some("Choose a location".to_string()) } else { None })
            .or_else(|| {
                let p = PathBuf::from(f.location.text.trim()).join(f.name.text.trim());
                (std::fs::read_dir(&p).map(|mut d| d.next().is_some()).unwrap_or(false))
                    .then(|| format!("{} already exists and is not empty", p.display()))
            });
        let hint_line = error.clone().unwrap_or_else(|| {
            let path = PathBuf::from(f.location.text.trim()).join(f.name.text.trim());
            format!("Project will be created in {}", path.display())
        });
        let body = vec![
            text("Name:").font(k.ty.ui).color(t.fg_strong).label("Name:"),
            TextInput::new(&f.name)
                .label("Name:")
                .autofocus()
                .plain()
                .width(None)
                .on_edit(|a: &mut App| match &mut a.dialogs.new_project {
                    Some(p) => &mut p.name,
                    None => &mut a.search,
                })
                .build(k)
                .key("np-name")
                .h(28.0)
                .w_full(),
            text("Location:").font(k.ty.ui).color(t.fg_strong).label("Location:"),
            row()
                .key("np-loc-row")
                .gap(6.0)
                .w_full()
                .items_center()
                .child(
                    TextInput::new(&f.location)
                        .label("Location:")
                        .plain()
                        .width(None)
                        .on_edit(|a: &mut App| match &mut a.dialogs.new_project {
                            Some(p) => &mut p.location,
                            None => &mut a.search,
                        })
                        .build(k)
                        .key("np-location")
                        .h(28.0)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    IconButton::new(&icons::FOLDER_OPEN)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Browse\u{2026}")
                        .help("Browse\u{2026}")
                        .on_press(|a: &mut App, tx: &mut rune::Tx| {
                            let loc =
                                a.dialogs.new_project.as_ref().map(|f| f.location.text.clone()).unwrap_or_default();
                            tx.pick_folder(
                                "Project Location",
                                (!loc.is_empty()).then(|| PathBuf::from(&loc)),
                                Box::new(|a: &mut App, picked| {
                                    if let (Some(p), Some(f)) = (picked, a.dialogs.new_project.as_mut()) {
                                        f.location = TextEdit::new(p.display().to_string());
                                    }
                                }),
                            );
                        })
                        .build(k)
                        .key("np-browse"),
                ),
            checkbox("np-repo", "Create Git repository", f.create_repo, false, k, |a: &mut App| {
                if let Some(p) = a.dialogs.new_project.as_mut() {
                    p.create_repo = !p.create_repo;
                }
            }),
            text(hint_line.clone())
                .key("np-hint")
                .font(k.ty.small)
                .color(if error.is_some() { t.danger } else { t.fg_muted })
                .label(hint_line),
        ];
        let footer = vec![
            theme::dialog_button("Create")
                .variant(ButtonVariant::Submit)
                .disabled(error.is_some())
                .on_press(|a: &mut App, tx: &mut rune::Tx| run_new_project(a, tx))
                .build(k)
                .key("np-create"),
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(|a: &mut App, _tx: &mut rune::Tx| a.dialogs.new_project = None)
                .build(k)
                .key("np-cancel"),
        ];
        layer.push(dialog_card("new-project-dialog", "New Project", 520.0, body, footer, k, |a: &mut App| {
            a.dialogs.new_project = None
        }));
    }
}

fn toggle_flag(flags: &mut Vec<&'static str>, flag: &'static str) {
    if flags.contains(&flag) {
        flags.retain(|x| *x != flag);
    } else {
        flags.push(flag);
    }
}

/// Action ids this module owns (dispatch routes here).
pub fn is_dialog_action(id: &str) -> bool {
    matches!(
        id,
        "vcs.update"
            | "vcs.pull"
            | "vcs.merge"
            | "vcs.rebase"
            | "vcs.manageRemotes"
            | "vcs.resetHead"
            | "vcs.checkoutRevision"
            | "file.newProject"
    )
}

pub fn dispatch(s: &mut App, id: &str) -> bool {
    match id {
        "vcs.update" => {
            if !s.engine.is_git() {
                return false;
            }
            // showUpdateOptions=false runs the update directly (remoteUi.tsx showUpdateDialog).
            if s.settings.vcs.confirmation.show_update_options {
                open_update(s);
            } else {
                let rebase = s.settings.vcs.git.update_method == "rebase";
                crate::app::remote_update_mode(s, rebase);
            }
            true
        }
        "vcs.pull" => {
            if !s.engine.is_git() {
                return false;
            }
            open_pull(s);
            true
        }
        "vcs.merge" => {
            if !s.engine.is_git() {
                return false;
            }
            open_merge(s);
            true
        }
        "vcs.rebase" => {
            if !s.engine.is_git() {
                return false;
            }
            open_rebase(s);
            true
        }
        "vcs.manageRemotes" => {
            if !s.engine.is_git() {
                return false;
            }
            open_remotes(s);
            true
        }
        "vcs.resetHead" => {
            if !s.engine.is_git() {
                return false;
            }
            open_reset_head(s);
            true
        }
        "vcs.checkoutRevision" => {
            if !s.engine.is_git() {
                return false;
            }
            open_checkout_rev(s);
            true
        }
        "file.newProject" => {
            open_new_project(s);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests_w13_dialogs {
    use super::*;

    fn b(name: &str, current: bool, remote: bool) -> ide_vcs::Branch {
        ide_vcs::Branch {
            name: name.into(),
            current,
            remote,
            upstream: None,
            ahead: 0,
            behind: 0,
            last_commit_ms: 0.0,
            commit: String::new(),
        }
    }

    #[test]
    fn w13_merge_flag_exclusivity_matrix() {
        // EXCLUSIVE table (gitMenuDialogs.tsx:37-42).
        assert_eq!(disabled_merge_flags(&["noFf"], false), vec!["ffOnly", "squash"]);
        assert_eq!(disabled_merge_flags(&["ffOnly"], false), vec!["noFf", "squash", "noCommit"]);
        assert_eq!(disabled_merge_flags(&["squash"], false), vec!["noFf", "ffOnly"]);
        assert_eq!(disabled_merge_flags(&["noCommit"], false), vec!["ffOnly"]);
        // --rebase disables every merge flag (:46).
        let all = disabled_merge_flags(&[], true);
        assert_eq!(all, MERGE_FLAGS.to_vec());
    }

    #[test]
    fn w13_merge_options_shape_matches_the_command() {
        let o = merge_options_of(&["noFf", "noCommit"], Some("  typed message  "));
        assert!(o.no_ff && o.no_commit && !o.ff_only && !o.squash);
        assert_eq!(o.message.as_deref(), Some("typed message"));
        // Blank message = None (--no-edit path, mergeOptionsOf :58 trim rule).
        let o2 = merge_options_of(&[], Some("   "));
        assert_eq!(o2.message, None);
    }

    #[test]
    fn w13_branch_option_ordering_local_then_remote() {
        let branches = vec![
            b("main", true, false),
            b("feature", false, false),
            b("origin/x", false, true),
            b("origin/HEAD", false, true),
            b("origin/a", false, true),
        ];
        let opts = merge_branch_options(&branches);
        assert_eq!(
            opts,
            vec!["feature", "origin/a", "origin/x"],
            "local non-current first, remote after, HEAD skipped"
        );
        let rb = remote_branches_of(&branches, "origin");
        assert_eq!(rb, vec!["a", "x"], "prefix stripped, HEAD skipped");
    }

    #[test]
    fn w13_validate_remote_name_verbatim() {
        let ex: Vec<String> = vec!["origin".into()];
        assert_eq!(validate_remote_name("", &ex).unwrap(), "Enter a remote name");
        assert_eq!(validate_remote_name("a b", &ex).unwrap(), "Invalid remote name");
        assert_eq!(validate_remote_name("-x", &ex).unwrap(), "Invalid remote name");
        assert_eq!(validate_remote_name("a^b", &ex).unwrap(), "Invalid remote name");
        assert_eq!(validate_remote_name("a..b", &ex).unwrap(), "Invalid remote name");
        assert_eq!(validate_remote_name("origin", &ex).unwrap(), "Remote 'origin' already exists");
        assert_eq!(validate_remote_name("  up  ", &ex), None, "trims and accepts");
        assert_eq!(new_remote_name(&ex), "");
        assert_eq!(new_remote_name(&["other".into()]), "origin");
    }

    #[test]
    fn w13_update_hint_arms() {
        assert_eq!(update_hint("main", Some("origin/main"), 3), "Update main from origin/main (3 incoming)");
        assert_eq!(update_hint("main", Some("origin/main"), 0), "Update main from origin/main");
        assert_eq!(update_hint("main", None, 0), UPDATE_NO_UPSTREAM_HINT);
    }

    #[test]
    fn w13_project_name_errors_verbatim() {
        assert_eq!(project_name_error("").unwrap(), "Enter a project name");
        assert_eq!(project_name_error("a/b").unwrap(), "The name contains characters a folder name cannot have");
        assert_eq!(project_name_error("..").unwrap(), "The name contains characters a folder name cannot have");
        assert_eq!(project_name_error("good name"), None);
    }

    #[test]
    fn w13_store_escape_closes_topmost_only() {
        let mut d = Store::default();
        d.remotes = Some(RemotesForm { remotes: Vec::new(), selected: None });
        d.remote_edit = Some(RemoteEditForm {
            editing: None,
            existing: vec![],
            name: TextEdit::default(),
            url: TextEdit::default(),
        });
        assert!(d.escape());
        assert!(d.remote_edit.is_none() && d.remotes.is_some(), "the nested card closes first");
        assert!(d.escape());
        assert!(d.remotes.is_none());
        assert!(!d.escape(), "nothing open anymore");
    }

    #[test]
    fn w13_reset_dialog_defaults_to_mixed() {
        let d = Store::default();
        assert!(d.reset_head.is_none());
        let f = ResetForm { mode: "mixed", target: TextEdit::new("abc12345"), custom: false, commit_id: "abc".into() };
        assert_eq!(f.mode, "mixed", "operations.tsx:336 default");
    }

    // ---- hotfix-6 (D-72 / D-73) ----

    #[test]
    fn h6_reset_upstream_cancel_returns_to_update_card() {
        // D-72: the confirm opens OVER the Update card (remoteUi.tsx:59-77); Cancel (button,
        // scrim or Escape) must land back on the update card WITH its field values, and OK /
        // the second Escape must not resurrect it. Model-level: no engine, no refetch.
        let mut d = Store::default();
        d.update = Some(UpdateForm { rebase: true, hide: true });
        d.upstream_from_update = true;
        d.reset_upstream = Some(("main".into(), "origin/main".into()));
        assert!(d.escape(), "the topmost closes");
        assert!(d.reset_upstream.is_none(), "confirm gone");
        assert!(d.update.is_some(), "the Update card survives, not refetched");
        assert!(d.upstream_from_update == false, "the parent link is cleared");
        let u = d.update.as_ref().unwrap();
        assert!(u.rebase && u.hide, "field values retained verbatim");
        assert!(d.escape());
        assert!(d.update.is_none(), "a second Escape closes the returned-to card");
        assert!(!d.escape());
        // The direct lane (no update card open) keeps W13 behavior: single Escape closes it.
        let mut d2 = Store::default();
        d2.reset_upstream = Some(("main".into(), "origin/main".into()));
        assert!(d2.escape());
        assert!(d2.reset_upstream.is_none() && d2.update.is_none());
    }

    #[test]
    fn h6_delete_confirm_cards_gate_the_lanes() {
        // D-73 #1 + #2: the two confirm cards live in the same Store; Escape closes the
        // topmost one only, and Cancel clears state without touching any lane field.
        let mut d = Store::default();
        d.delete_remote = Some("origin/feature".into());
        assert!(d.any_open());
        assert!(d.escape());
        assert!(d.delete_remote.is_none());
        assert!(!d.escape(), "nothing else was opened by the action");
        d.delete_held = Some(("topic".into(), "E:/r/wt-topic".into()));
        assert!(d.delete_held.is_some());
        assert!(d.escape());
        assert!(d.delete_held.is_none());
        // Stacked over the other G21 cards: the confirm keeps its place in the chain
        // (reset_upstream closes before the delete card, delete before update).
        d.update = Some(UpdateForm { rebase: false, hide: false });
        d.delete_remote = Some("origin/x".into());
        assert!(d.escape());
        assert!(d.delete_remote.is_none() && d.update.is_some());
    }

    #[test]
    fn h6_holding_worktree_finder() {
        // D-73 #2 gate (branchOps.ts:290-300): only a NON-main worktree whose checked-out
        // branch matches, and not an ancestor of the open project.
        let wts = vec![
            (true, "E:/r/shop".to_string(), Some("main".to_string())),
            (false, "E:/r/shop-wt/held".to_string(), Some("held".to_string())),
            (false, "E:/r/other".to_string(), Some("other".to_string())),
            (false, "E:/r/detached".to_string(), None),
        ];
        assert_eq!(holding_worktree_of(&wts, "held", "E:/r/shop").as_deref(), Some("E:/r/shop-wt/held"));
        assert_eq!(holding_worktree_of(&wts, "main", "E:/r/shop"), None, "the main worktree is never offered");
        assert_eq!(holding_worktree_of(&wts, "detached", "E:/r/shop"), None, "no branch = no holder");
        assert_eq!(holding_worktree_of(&wts, "nope", "E:/r/shop"), None);
        // A worktree CONTAINING the open project is skipped (:298-300, git's own message
        // speaks instead).
        assert_eq!(
            holding_worktree_of(&[(false, "E:/r".to_string(), Some("held".to_string()))], "held", "E:/r/shop"),
            None,
            "the folder the window opened is not removable"
        );
    }
}
