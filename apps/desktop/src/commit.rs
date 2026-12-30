//! V5 W5 (gaps G7/G8): the Commit tool window + the Git window's Local Changes tab.
//! View + state ported component-for-component from the Tauri reference:
//! `src/features/vcs/CommitView.tsx` (ChangesTree 503-830, toolbar 613-663, CommitPanel
//! 1076-1131, CommitMessageField 917-1050), `changeOps.tsx` (commit pipeline 30-121,
//! rollback dialog 199-277, delete 123-147), `changelists.ts` / `changelistsUi.tsx`
//! (dialogs), `commitStore.ts` (draft/history/amend), `gitTabs.ts` (tab bars), with the
//! pure rules in [`crate::changes`]. The modal Commit dialog (G8 [dialog]) is absent
//! because the engine crate's shipped default is `vcs.commit.nonModal = true`
//! (`crates/ide-core/src/workflow_settings.rs:123`); the reference FRONTEND default is
//! false (workflowSettings.ts:208) — declared deviation, NOTE in coverage: the shell
//! follows the engine default so the non-modal Commit window is the live interface.
//!
//! Modes (CommitView.tsx:499-502): `Commit` = the Commit tool window (inclusion
//! checkboxes), `Local` = the Git window's Local Changes tab (no checkboxes, extra
//! toolbar buttons). Both trees share this panel's state exactly like the reference's
//! single `useCommit` store.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{ButtonVariant, Kit, Menu, MenuEntry, MenuItem, MenuState, TextArea, TextInput};

use ide_vcs::{ChangeKind, ChangelistState, CommitOptions, FileStatus};

use crate::app::{App, UiOps, active_file, flush_all_edits, notify, open_editor, tree_reload_soon};
use crate::changes as ch;
use crate::engine::Engine;
use crate::{fileicons, icons, model, theme, tree};

/// Which tree is rendering (CommitView.tsx:503 `mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The Commit tool window (inclusion checkboxes).
    Commit,
    /// The Git window's Local Changes tab (no checkboxes).
    Local,
}

// ---------------------------------------------------------------------------
// panel state (the reference's `useCommit` store + `useChangelists`)

/// The Rollback Changes dialog state (changeOps.tsx:207-277).
pub struct RollbackDialog {
    /// Indices into `Panel.status`.
    pub files: Vec<usize>,
    /// Checked file indices (starts = all).
    pub selected: HashSet<usize>,
    /// Footer "Delete local copies of added files" (L211, 235).
    pub delete_added: bool,
}

/// New / Edit Changelist prompt (changelistsUi.tsx:32-146).
pub struct ChangelistPrompt {
    /// Edit when Some(list id); New when None.
    pub id: Option<String>,
    /// Rels to move into the new list (Move dialog › New arm).
    pub move_rels: Vec<String>,
    pub name: TextEdit,
    pub comment: TextEdit,
    pub set_active: bool,
    pub error: Option<String>,
}

/// The Move-to-Changelist target dialog (changelistsUi.tsx:246-326).
pub struct MoveDialog {
    pub paths: Vec<String>,
    /// "existing" | "new" (radio mode, L265).
    pub mode: &'static str,
    pub target: String,
    pub name: TextEdit,
    pub comment: TextEdit,
    pub set_active: bool,
    pub error: Option<String>,
}

/// Delete Changelist confirm (changelistsUi.tsx:161-173).
pub struct DeleteListConfirm {
    pub id: String,
    pub message: String,
}

/// The change-file Delete… confirm (changeOps.tsx:123-147).
pub struct DeleteFilesConfirm {
    pub paths: Vec<String>,
    pub names: Vec<String>,
}

/// Everything the commit interface owns: the draft, inclusion, lists, dialogs. One
/// instance drives BOTH the Commit window and the Local Changes tab (one `useCommit`).
pub struct Panel {
    /// `vcs_status` snapshot (store.ts `status`).
    pub status: Vec<FileStatus>,
    /// `branch.operation` ("merge" enables an empty commit, CommitView.tsx:884/911).
    pub branch_operation: Option<String>,
    /// W10 (g14): `branch.head` — the operation banner/dialog title `Merging <head>`
    /// (operations.tsx:225 head = useVcs branch.head).
    pub branch_head: Option<String>,
    /// Loaded change lists (`useChangelists.state`).
    pub lists: ChangelistState,
    /// User inclusion overrides (`useCommit.checks`).
    pub checks: HashMap<String, ch::CheckState>,
    // view toggles (commitStore.ts:53-56: defaults false/false/true/false, persisted)
    pub group_by_dir: bool,
    pub group_by_staging: bool,
    pub diff_preview: bool,
    pub commit_diff_preview: bool,
    // tree state (CommitView.tsx:515-516)
    pub collapsed: Vec<String>,
    pub selected: Vec<String>,
    pub lead: Option<String>,
    pub row: usize,
    // draft + options (useCommit)
    pub message: TextEdit,
    pub amend: bool,
    pub sign_off: bool,
    pub author: TextEdit,
    pub run_hooks: bool,
    /// Per-project commit message history (commitStore.ts:122-144: localStorage
    /// `openidea.vcs.commitMessages:${root}`; the shell persists one blob in its own
    /// config dir — single-window shell, NOTE).
    pub history: Vec<String>,
    pub history_menu: MenuState,
    pub history_at: Option<(f32, f32)>,
    /// Commit Options popup (gear, CommitView.tsx:1117-1127).
    pub options_open: bool,
    pub options_at: Option<(f32, f32)>,
    /// View Options popup (eye, anchored at pointer).
    pub view_menu: MenuState,
    pub view_at: Option<(f32, f32)>,
    /// Tree context menu (+ pointer, owning row) and changelist-header menu.
    pub menu: MenuState,
    pub menu_row: usize,
    pub menu_at: Option<(f32, f32)>,
    pub list_menu_id: Option<String>,
    /// Empty-message inline alert (CommitView.tsx:871, 1017-1021).
    pub empty_error: bool,
    /// Failed before-commit checks; while shown, Commit means "Commit Anyway" (L34).
    pub check_problems: Vec<String>,
    /// `busy` in the runner (L886).
    pub busy: bool,
    /// A Commit-and-Push press: push runs after the commit succeeds.
    pub push_after_commit: bool,
    /// The preview pane's path (selection-driven diff input; content is W6).
    pub preview_path: Option<String>,
    /// A success balloon a finished engine job should print INSTEAD of the generic
    /// "{label} finished" line (runOp `success`, ops.ts:80-84); Some("") = no balloon.
    pub pending_notice: Option<String>,
    /// W8: the balloon KEY the running job owns (`vcs.remote` / `vcs.operation`,
    /// ops.ts:179/407): the outcome replaces or expires that one item.
    pub pending_notice_key: Option<&'static str>,
    /// W8: a remote/operation job is running (its progress balloon was posted):
    /// `useVcs.remoteBusy` + REMOTE_TITLE lookup for the outcome phrasing (ops.ts:117-128).
    pub remote_progress: bool,
    /// Which RemoteOp kind is running (`"fetch" | "pull" | "push" | …`).
    pub remote_op: String,
    /// W8: HEAD's commit BEFORE an update ran — the range start of "N files updated in
    /// M commits" (ops.ts:211-220 `publishedTip`/before-after pair).
    pub remote_head_before: Option<String>,
    /// W8: `{upstream, ahead}` captured before a push (ops.ts:214-217): the success line
    /// counts what the push carries, not what the branch is after it.
    pub push_ahead: Option<(String, u32)>,
    // dialogs
    pub rollback: Option<RollbackDialog>,
    pub cl_prompt: Option<ChangelistPrompt>,
    pub move_dialog: Option<MoveDialog>,
    pub delete_list: Option<DeleteListConfirm>,
    pub delete_files: Option<DeleteFilesConfirm>,
    // amend draft (commitStore.ts:147-184 amendData)
    pub amend_before: Option<String>,
    pub amend_message: Option<String>,
    /// `keptMessage` (commitStore.ts:192): what the last commit left in the field.
    pub kept_message: Option<String>,
    // caches
    pub rows_cache: Vec<(ch::ChangeNode, usize)>,
    pub roots_cache: Vec<ch::ChangeNode>,
    pub rev: u64,
    pub built_for: u64,
    /// Retry counter for the deferred message-field focus (menu-handback lesson, W4).
    pub focus_pending: u8,
    /// The Git tool window's content tab (gitTabs.ts:53-63 modal list; the log/console/
    /// worktree BODIES are W9/W13 — the rows render with their labels, NOTE).
    pub git_tab: &'static str,
    /// The Commit window's content tab ("changes" | "shelf" | "stashes").
    pub tab: &'static str,
    /// Hotfix-19 #7 (STATE row #7): focus-within of the changes `<Tree>` host (`commit-tree` /
    /// `local-changes-tree`) — the ref renders a focusable Tree (CommitView.tsx:703, Tree.tsx:638
    /// tabIndex=0) gated by Tree.module.css:76-78. Selected rows ride the active blue while focus
    /// holds, --bg-tree-selected-inactive otherwise (same lane as hf16 #6's commit list).
    pub focus_within: bool,
}

impl Panel {
    pub fn new() -> Self {
        Panel {
            status: Vec::new(),
            branch_operation: None,
            branch_head: None,
            lists: ch::initial_changelists(),
            checks: HashMap::new(),
            group_by_dir: false,
            group_by_staging: false,
            diff_preview: true,
            commit_diff_preview: false,
            // CommitView.tsx:515: the Unversioned Files group starts collapsed.
            collapsed: ch::initial_collapsed(),
            selected: Vec::new(),
            lead: None,
            row: 0,
            message: TextEdit::default(),
            amend: false,
            sign_off: false,
            author: TextEdit::default(),
            run_hooks: true,
            history: Vec::new(),
            history_menu: MenuState::new(),
            history_at: None,
            options_open: false,
            options_at: None,
            view_menu: MenuState::new(),
            view_at: None,
            menu: MenuState::new(),
            menu_row: usize::MAX,
            menu_at: None,
            list_menu_id: None,
            empty_error: false,
            check_problems: Vec::new(),
            busy: false,
            push_after_commit: false,
            preview_path: None,
            pending_notice: None,
            pending_notice_key: None,
            remote_progress: false,
            remote_op: String::new(),
            remote_head_before: None,
            push_ahead: None,
            rollback: None,
            cl_prompt: None,
            move_dialog: None,
            delete_list: None,
            delete_files: None,
            amend_before: None,
            amend_message: None,
            kept_message: None,
            rows_cache: Vec::new(),
            roots_cache: Vec::new(),
            rev: 0,
            built_for: u64::MAX,
            focus_pending: 0,
            git_tab: "changes",
            tab: "changes",
            focus_within: false,
        }
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

/// The persisted half of the panel (the reference's localStorage keys, commitStore.ts:53-56,
/// 122; the shell keeps ONE JSON blob in its own config dir — data isolation, lessons §4.13).
pub const PANEL_FILE: &str = "commit-panel.json";

pub fn load_state(dir: &std::path::Path) -> Panel {
    let mut p = Panel::new();
    let Ok(text) = std::fs::read_to_string(dir.join(PANEL_FILE)) else { return p };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return p };
    p.group_by_dir = v.get("groupByDir").and_then(|x| x.as_bool()).unwrap_or(p.group_by_dir);
    p.group_by_staging = v.get("groupByStaging").and_then(|x| x.as_bool()).unwrap_or(p.group_by_staging);
    p.diff_preview = v.get("diffPreview").and_then(|x| x.as_bool()).unwrap_or(p.diff_preview);
    p.commit_diff_preview = v.get("commitDiffPreview").and_then(|x| x.as_bool()).unwrap_or(p.commit_diff_preview);
    p.sign_off = v.get("signOff").and_then(|x| x.as_bool()).unwrap_or(p.sign_off);
    if let Some(hooks) = v.get("runHooks").and_then(|x| x.as_bool()) {
        p.run_hooks = hooks;
    }
    if let Some(author) = v.get("author").and_then(|x| x.as_str()) {
        p.author = TextEdit::new(author);
    }
    if let Some(hist) = v.get("history").and_then(|x| x.as_array()) {
        p.history = hist.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    }
    p
}

pub fn save_state(s: &mut App) {
    let v = serde_json::json!({
        "groupByDir": s.commit_panel.group_by_dir,
        "groupByStaging": s.commit_panel.group_by_staging,
        "diffPreview": s.commit_panel.diff_preview,
        "commitDiffPreview": s.commit_panel.commit_diff_preview,
        "signOff": s.commit_panel.sign_off,
        "runHooks": s.commit_panel.run_hooks,
        "author": s.commit_panel.author.text,
        "history": s.commit_panel.history,
    });
    let path = s.engine.config_dir().join(PANEL_FILE);
    let _ = std::fs::write(path, serde_json::to_vec_pretty(&v).unwrap_or_default());
}

// ---------------------------------------------------------------------------
// refresh (store.ts:180-234 refreshNow: vcs_status + branch info; changelists load/sync)

/// Pulls a fresh status snapshot into the panel and syncs change-list assignments
/// (`installChangelists.sync`, changelists.ts:199-226): new changes pin to the active
/// list, vanished files forget their assignment; a changed blob saves through the facade.
pub fn commit_refresh(s: &mut App) {
    if !s.engine.is_open() {
        let p = &mut s.commit_panel;
        p.status.clear();
        p.branch_operation = None;
        p.branch_head = None;
        p.roots_cache.clear();
        p.rows_cache.clear();
        p.rev += 1;
        return;
    }
    let status = s.engine.vcs_status().unwrap_or_default();
    s.vcs_status = status.clone();
    let operation = s.engine.vcs_branch_info().ok().map(|b| (b.operation, b.head));
    let lists = s.engine.vcs_changelists_load();
    let root = s.root_path.clone();
    let rels: HashSet<String> = ch::changed_rels(&status, &root).into_iter().collect();
    let lists = match ch::sync_assignments(&lists, &rels, false) {
        Some(next) => {
            let _ = s.engine.vcs_changelists_save(&next);
            next
        }
        None => lists,
    };
    let p = &mut s.commit_panel;
    p.status = status;
    p.branch_operation = operation.clone().and_then(|(o, _)| o);
    p.branch_head = operation.and_then(|(_, h)| h);
    p.lists = lists;
    // Forget overrides for files that are no longer changed (CommitView.tsx:592-598).
    let live: HashSet<String> = p.status.iter().map(ch::fpath).collect();
    p.checks.retain(|k, _| live.contains(k));
    p.preview_path = p.preview_path.take().filter(|path| live.contains(path));
    p.rev += 1;
    // Rebuild the row caches with the snapshot (the reference's derived render happens
    // on every state change; here `rev` alone would leave `node_by_key` reading stale
    // nodes - the shell's view gate in poll_all only rebuilds when a window is visible).
    refresh_caches(s);
    // W10 (g14 [notification]): applyStatus's conflict edge (store.ts:240-247): the
    // appeared/cleared balloons, the dialog auto-close and the auto-continue arm.
    crate::conflict::status_edge(s);
}

// ---------------------------------------------------------------------------
// tree build + flatten (CommitView.tsx:522-525, 585-589)

/// Roots for a panel + project root (the pure entry the tests drive).
pub fn roots_with(p: &Panel, root: &str) -> Vec<ch::ChangeNode> {
    let lists = if p.lists.lists.is_empty() { None } else { Some(&p.lists) };
    ch::build_change_tree(&p.status, root, p.group_by_dir, lists, p.group_by_staging)
}

/// Roots with the live project root.
pub fn roots_for(s: &App) -> Vec<ch::ChangeNode> {
    let root = s.root_path.clone();
    roots_with(&s.commit_panel, &root)
}

/// Flattens the visible rows: children stay hidden while the parent key is collapsed
/// (CommitView.tsx:585-589 expanded set).
pub fn visible_rows(roots: &[ch::ChangeNode], collapsed: &[String]) -> Vec<(ch::ChangeNode, usize)> {
    fn walk(nodes: &[ch::ChangeNode], depth: usize, collapsed: &[String], out: &mut Vec<(ch::ChangeNode, usize)>) {
        for n in nodes {
            out.push((n.clone(), depth));
            if n.children.is_empty() || collapsed.iter().any(|c| *c == n.key) {
                continue;
            }
            walk(&n.children, depth + 1, collapsed, out);
        }
    }
    let mut out = Vec::new();
    walk(roots, 0, collapsed, &mut out);
    out
}

/// Rebuilds the row caches when `rev` moved (mirrors app::tree_refresh_caches, W3).
pub fn refresh_caches(s: &mut App) -> bool {
    if s.commit_panel.built_for == s.commit_panel.rev {
        return false;
    }
    let roots = roots_for(s);
    let rows = visible_rows(&roots, &s.commit_panel.collapsed);
    let p = &mut s.commit_panel;
    p.roots_cache = roots;
    p.rows_cache = rows;
    p.built_for = p.rev;
    true
}

/// The node owning key `key` in the cache.
pub fn node_by_key<'a>(p: &'a Panel, key: &str) -> Option<&'a ch::ChangeNode> {
    fn find<'a>(nodes: &'a [ch::ChangeNode], key: &str) -> Option<&'a ch::ChangeNode> {
        for n in nodes {
            if n.key == key {
                return Some(n);
            }
            if let Some(f) = find(&n.children, key) {
                return Some(f);
            }
        }
        None
    }
    find(&p.roots_cache, key)
}

/// The status indices under the current selection (`useCommit.selection`,
/// CommitView.tsx:724-731).
pub fn selected_files(s: &App) -> Vec<usize> {
    let p = &s.commit_panel;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for key in &p.selected {
        if let Some(n) = node_by_key(p, key) {
            for &i in &n.files {
                if seen.insert(i) {
                    out.push(i);
                }
            }
        }
    }
    out
}

/// The absolute paths under the current selection.
pub fn selection_paths(s: &App) -> Vec<String> {
    selected_files(s).iter().map(|&i| ch::strip_slash(&ch::fpath(&s.commit_panel.status[i])).to_string()).collect()
}

// ---------------------------------------------------------------------------
// selection + keyboard (Tree.tsx select semantics; CommitView.tsx:665-701)

pub fn select(s: &mut App, key: &str, extend: bool) {
    let row = s.commit_panel.rows_cache.iter().position(|(n, _)| n.key == key);
    let p = &mut s.commit_panel;
    if extend
        && let (Some(r), Some(lead)) = (row, p.lead.clone())
        && let Some(lr) = p.rows_cache.iter().position(|(n, _)| n.key == lead)
    {
        let (a, b) = if r <= lr { (r, lr) } else { (lr, r) };
        p.selected = p.rows_cache[a..=b].iter().map(|(n, _)| n.key.clone()).collect();
    } else {
        p.selected = vec![key.to_string()];
        p.lead = Some(key.to_string());
    }
    if let Some(r) = row {
        p.row = r;
    }
    // The preview pane follows the selection live (LocalChangesView 473: exactly one file;
    // otherwise the EmptyState shows again).
    let mut seen = HashSet::new();
    let mut files: Vec<usize> = Vec::new();
    for k in &p.selected {
        if let Some(n) = node_by_key(p, k) {
            for &i in &n.files {
                if seen.insert(i) {
                    files.push(i);
                }
            }
        }
    }
    p.preview_path = if files.len() == 1 {
        files.first().and_then(|&i| p.status.get(i)).map(|f| ch::strip_slash(&ch::fpath(f)).to_string())
    } else {
        None
    };
    p.rev += 1;
    // W6: single-click selection drives the preview pane (embedded DiffEditor,
    // LocalChangesView.tsx:473): spawn the side loads once per instance key.
    let pp = p.preview_path.clone();
    if let Some(pp) = pp {
        crate::app::ensure_preview_model(s, &pp);
    }
}

/// Enter / double-click: group/dir rows toggle expansion, file rows open the diff
/// (openNode, CommitView.tsx:202-209 → openDiff). W6: a regular diff tab; the preview pane
/// follows the selection too.
pub fn activate(s: &mut App, key: &str, mode: Mode) {
    let node = {
        let p = &s.commit_panel;
        let Some(n) = node_by_key(p, key) else { return };
        n.clone()
    };
    if node.ty != ch::NodeType::File {
        toggle_expand(s, key);
        return;
    }
    let path = node.path.clone().unwrap_or_default();
    s.commit_panel.preview_path = Some(path.clone());
    s.commit_panel.rev += 1;
    let _ = mode;
    crate::app::open_diff_for_path(s, &path, None);
}

pub fn toggle_expand(s: &mut App, key: &str) {
    let p = &mut s.commit_panel;
    if let Some(pos) = p.collapsed.iter().position(|c| c == key) {
        p.collapsed.remove(pos);
    } else {
        p.collapsed.push(key.to_string());
    }
    p.rev += 1;
}

/// The reference's `toggle` over the FULL selection (CommitView.tsx:600-609): a fully-on
/// aggregate collapses to "none", otherwise everything below gets included; a single file
/// flips per `toggledCheck`.
pub fn toggle_inclusion(s: &mut App, keys: &[String]) {
    let root = s.root_path.clone();
    let p = &mut s.commit_panel;
    let nodes: Vec<ch::ChangeNode> = keys.iter().filter_map(|k| node_by_key(p, k)).cloned().collect();
    if nodes.is_empty() {
        return;
    }
    let mut all: Vec<usize> = Vec::new();
    for n in &nodes {
        for &i in &n.files {
            if !all.contains(&i) {
                all.push(i);
            }
        }
    }
    let owned_files: Vec<FileStatus> = all.iter().filter_map(|&i| p.status.get(i).cloned()).collect();
    let effective = ch::with_list_defaults(&p.status, &root, &p.lists, &p.checks);
    let agg = ch::aggregate_check(&owned_files, &effective);
    let target =
        if agg.on == owned_files.len() && !agg.indeterminate { ch::CheckState::None } else { ch::CheckState::All };
    let single = nodes.len() == 1 && nodes[0].files.len() == 1;
    for n in &nodes {
        for &i in &n.files {
            let key = ch::fpath(&p.status[i]);
            if single {
                let cur = effective.get(&key).copied().unwrap_or_else(|| ch::initial_check(&p.status[i]));
                p.checks.insert(key, ch::toggled_check(cur));
            } else {
                p.checks.insert(key, target);
            }
        }
    }
    p.rev += 1;
}

/// Inclusion count for `canCommit` (useIncludedCount, CommitView.tsx:420-424).
pub fn included_count(s: &App) -> usize {
    let p = &s.commit_panel;
    let effective = ch::with_list_defaults(&p.status, &s.root_path, &p.lists, &p.checks);
    ch::plan_commit(&p.status, &effective).included.len()
}

/// Included files still conflicting (commitChanges guard, changeOps.tsx:45-54).
pub fn conflicts_included(s: &App) -> bool {
    let p = &s.commit_panel;
    let effective = ch::with_list_defaults(&p.status, &s.root_path, &p.lists, &p.checks);
    let plan = ch::plan_commit(&p.status, &effective);
    plan.included
        .iter()
        .any(|&i| tree::effective_kind(p.status[i].staged, p.status[i].unstaged) == Some(tree::VcsKind::Conflicted))
}

// ---------------------------------------------------------------------------
// engine jobs (ALL through ide-vcs' `Repo`; the shell never shells out to git — AGENTS.md)

/// Stage `paths` (vcs_stage, vcs.rs:203): runOp log title "Stage N files", NO success
/// balloon (g07 Stage row — Some("") suppresses the generic toast).
pub fn stage(s: &mut App, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let n = paths.len();
    crate::app::spawn_git_quiet(s, &format!("Stage {n} files"), move |e: &Engine| e.vcs_stage(&paths));
    s.commit_panel.pending_notice = Some(String::new());
    tree_reload_soon(s);
    s.commit_panel.rev += 1;
}

/// Unstage `paths` (vcs_unstage, vcs.rs:220): "Unstage N files", no balloon.
pub fn unstage(s: &mut App, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let n = paths.len();
    crate::app::spawn_git_quiet(s, &format!("Unstage {n} files"), move |e: &Engine| e.vcs_unstage(&paths));
    s.commit_panel.pending_notice = Some(String::new());
    tree_reload_soon(s);
    s.commit_panel.rev += 1;
}

/// The Rollback Changes dialog (changeOps.tsx:199-205): "No changes to roll back" when the
/// candidate set is empty; else the dialog with every file pre-checked.
pub fn show_rollback(s: &mut App, paths: Vec<String>) {
    let cand = ch::rollback_candidates(&paths, &s.commit_panel.status);
    if cand.is_empty() {
        notify(s, "No changes to roll back");
        return;
    }
    let p = &mut s.commit_panel;
    p.rollback =
        Some(RollbackDialog { files: cand.clone(), selected: cand.into_iter().collect(), delete_added: false });
    p.rev += 1;
}

/// Runs the Rollback dialog (changeOps.tsx:212-226): vcs_unstage the chosen staged paths,
/// then vcs_discard; balloon "Rolled back 1 file" / "Rolled back N files".
pub fn rollback_run(s: &mut App) {
    let Some(dlg) = s.commit_panel.rollback.as_ref() else { return };
    let mut chosen: Vec<usize> = dlg.files.iter().copied().filter(|i| dlg.selected.contains(i)).collect();
    chosen.sort_unstable();
    if chosen.is_empty() {
        return;
    }
    let delete_added = dlg.delete_added;
    let files: Vec<FileStatus> = chosen.iter().map(|&i| s.commit_panel.status[i].clone()).collect();
    let refs: Vec<&FileStatus> = files.iter().collect();
    let plan = ch::rollback_plan(&refs, delete_added);
    s.commit_panel.rollback = None;
    // saveAll first (changeOps.tsx:216): flushing the open documents is the shell's W4 path.
    flush_all_edits(s);
    let n = files.len();
    let unstage_paths: Vec<PathBuf> = plan.unstage.into_iter().map(PathBuf::from).collect();
    let discard_paths: Vec<PathBuf> = plan.discard.into_iter().map(PathBuf::from).collect();
    crate::app::spawn_git(s, "Rollback", move |e: &Engine, _on| {
        if !unstage_paths.is_empty() {
            e.vcs_unstage(&unstage_paths)?;
        }
        if !discard_paths.is_empty() {
            e.vcs_discard(&discard_paths)?;
        }
        Ok(())
    });
    // The success balloon replaces the generic "{label} finished" toast when the job lands.
    s.commit_panel.pending_notice =
        Some(if n == 1 { "Rolled back 1 file".to_string() } else { format!("Rolled back {n} files") });
    tree_reload_soon(s);
    s.commit_panel.rev += 1;
}

/// Delete… on files (changeOps.tsx:123-147): the confirm arms first; the run fs_deletes.
pub fn delete_files_confirm(s: &mut App, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    let names = paths.iter().map(|p| ch::base_name(p).to_string()).collect();
    s.commit_panel.delete_files = Some(DeleteFilesConfirm { paths, names });
    s.commit_panel.rev += 1;
}

pub fn delete_files_run(s: &mut App) {
    let Some(d) = s.commit_panel.delete_files.take() else { return };
    for path in &d.paths {
        let _ = s.engine.fs_delete(PathBuf::from(path).as_path());
    }
    notify(s, "Delete");
    tree_reload_soon(s);
    s.commit_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// the commit pipeline (changeOps.tsx:29-121; commitSelection.ts:77-102; commitUi.ts:34-61)

/// The `vcs_commit` options the facade takes — the reference's `selectionOf` shape
/// (commitSelection.ts:88-100): stage = plan.stage (+ partial whole-file fallback),
/// exclude = plan.exclude, plus the Author/Sign-off/Run-hooks/Amend choices. Partial-hunk
/// geometry is W6, so a "hunks" check commits the whole file here (NOTE: the same
/// degradation the reference applies when all blocks are included again, commitSelection.ts:63).
pub fn build_options(s: &App) -> (CommitOptions, usize) {
    let p = &s.commit_panel;
    let effective = ch::with_list_defaults(&p.status, &s.root_path, &p.lists, &p.checks);
    let plan = ch::plan_commit(&p.status, &effective);
    let mut stage_paths = plan.stage;
    stage_paths.extend(plan.partial.iter().cloned());
    let stage: Vec<ide_core::IpcPath> = stage_paths.into_iter().map(|x| PathBuf::from(x).into()).collect();
    let exclude: Vec<ide_core::IpcPath> = plan.exclude.into_iter().map(|x| PathBuf::from(x).into()).collect();
    let included = plan.included.len();
    let author = p.author.text.trim().to_string();
    let options = CommitOptions {
        amend: p.amend,
        sign_off: p.sign_off,
        author: (!author.is_empty()).then_some(author),
        run_hooks: p.run_hooks,
        partial: Vec::new(),
        stage,
        exclude,
    };
    (options, included)
}

/// Commit / Commit and Push… / Ctrl+Enter (useCommitRunner.run, CommitView.tsx:887-906 →
/// commitChanges, changeOps.tsx:30-121). `push` selects the "and Push" tail (commitUi.ts:50).
pub fn run_commit(s: &mut App, push: bool) {
    if s.commit_panel.busy {
        return;
    }
    let message = s.commit_panel.message.text.clone();
    let block = ch::commit_block(
        included_count(s),
        s.commit_panel.amend,
        s.commit_panel.branch_operation.as_deref() == Some("merge"),
        s.commit_panel.busy,
        &message,
        conflicts_included(s),
    );
    match block {
        ch::CommitBlock::EmptyMessage => {
            // The button stays ENABLED; the error lands at the field (CommitView.tsx:889-894).
            s.commit_panel.empty_error = true;
            s.commit_panel.focus_pending = 4;
            s.commit_panel.rev += 1;
            return;
        }
        ch::CommitBlock::NothingIncluded | ch::CommitBlock::Conflicts => {
            // changeOps.tsx:42,47-52: warnings, group vcs (no "Don't Show Again" rule for
            // errors only - warnings still offer it, notificationStore.ts:60-63).
            if let Some(w) = ch::commit_warning(block) {
                crate::app::push_notification(s, crate::notify::Request::vcs(crate::notify::Level::Warning, w));
            }
            return;
        }
        ch::CommitBlock::Ready => {}
    }
    // saveAll -> refreshNow -> currentPlan (changeOps.tsx:36-38): the refresh moved the plan.
    flush_all_edits(s);
    commit_refresh(s);
    let (options, included) = build_options(s);
    if included == 0 && !options.amend && s.commit_panel.branch_operation.as_deref() != Some("merge") {
        crate::app::push_notification(
            s,
            crate::notify::Request::vcs(crate::notify::Level::Warning, crate::notify::NO_CHANGES_SELECTED),
        );
        return;
    }
    // Before-commit checks (commitChecks.tsx): the shell has no reformat/analyzer engine
    // (W11/W15 own them) so no problems are produced; the checkProblems block, the
    // "Commit Anyway" relabel and the skip-on-second-press flow are fully wired (NOTE).
    s.commit_panel.busy = true;
    s.commit_panel.push_after_commit = push;
    s.commit_panel.rev += 1;
    // The reference sends `message.trim()` to vcsCommit (changeOps.tsx:74); an untrimmed
    // draft would store the trailing newline in HEAD and skew the amend swap proof.
    let label_msg = s.commit_panel.message.text.trim().to_string();
    let title = ch::commit_success_title(included, options.amend, &label_msg);
    // W9 (g12 [field]): runOp's cmd line for the commit runner is the raw TITLE
    // ("Commit" / "Amend commit" — ops.ts:76 with changeOps.tsx:75's title argument),
    // logged at spawn; the streamed/out lines are absent for this non-streaming call.
    crate::stash::log_console(
        &s.console_log,
        crate::stash::Kind::Cmd,
        if options.amend { "Amend commit" } else { "Commit" },
    );
    let dir = s.engine.config_dir().to_path_buf();
    let root = s.root_path.clone();
    let inbox = Arc::clone(&s.commit_inbox);
    let console = Arc::clone(&s.console_log);
    s.git_pending.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let pending = Arc::clone(&s.git_pending);
    std::thread::spawn(move || {
        let mut engine = Engine::new(dir);
        let result = engine
            .open_project(PathBuf::from(&root).as_path())
            .and_then(|()| engine.vcs_commit(&label_msg, &options))
            .map(|_id| ());
        // ops.ts:88: a failed commit logs its err line with the outcome.
        if let Err(e) = &result {
            crate::stash::log_console(&console, crate::stash::Kind::Err, e);
        }
        // The success title travels with the outcome (the balloon format, ops.ts:80-84).
        if let Ok(mut g) = inbox.lock() {
            *g = Some((title, result));
        }
        pending.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    });
}

/// `pushAfterCommit` (commitUi.ts:50-61): push the current branch. NOTE: the reference
/// opens the Push dialog for detached HEAD / multi-root (remoteUi.tsx, W12); the shell's
/// single repo with a target pushes directly (`vcs_remote` RemoteOp::Push equivalent).
pub fn push_after_commit(s: &mut App) {
    // W8: a push is a REMOTE op - progress balloon "Pushing…" + "Push successful"/
    // "Push failed" outcomes (ops.ts runRemote, REMOTE_TITLE push pair).
    crate::app::remote_push(s);
}

/// Commit Options checkboxes (CommitOptions.tsx:61-110): the before-commit checks are the
/// SETTINGS `vcs.commit.*` written immediately via settings_set (L18-26); Sign-off and
/// Run Git hooks live in the store (persisted with the panel blob).
pub fn set_check_setting(s: &mut App, key: &str, value: bool) {
    let _ = s.engine.settings_set(&format!("vcs.commit.{key}"), serde_json::json!(value.to_string()));
    s.settings = s.engine.settings_get_global();
    s.commit_panel.rev += 1;
    save_state(s);
}

/// The Amend checkbox (commitStore.ts:149-184): ON fetches HEAD's message via the engine's
/// log (limit 1, branch HEAD), pushes the draft into history and swaps it in; OFF restores
/// the draft only when the amend message was untouched.
pub fn set_amend(s: &mut App, on: bool) {
    s.commit_panel.amend = on;
    if !on {
        let before = s.commit_panel.amend_before.take();
        let amend_msg = s.commit_panel.amend_message.take();
        if let (Some(before), Some(amend_msg)) = (before, amend_msg)
            && s.commit_panel.message.text == amend_msg
        {
            s.commit_panel.message = TextEdit::new(before);
        }
        s.commit_panel.rev += 1;
        save_state(s);
        return;
    }
    // Unborn HEAD keeps the draft (the reference's catch, commitStore.ts:176-178).
    let head = s.engine.vcs_head_message().ok().flatten().map(|m| m.trim_end().to_string());
    let Some(last) = head else {
        s.commit_panel.rev += 1;
        return;
    };
    let before = s.commit_panel.message.text.clone();
    if before.trim() == last.trim() {
        s.commit_panel.rev += 1;
        return;
    }
    s.commit_panel.history = ch::remember_message(&s.commit_panel.history, &before);
    s.commit_panel.amend_before = Some(before);
    s.commit_panel.amend_message = Some(last.clone());
    s.commit_panel.message = TextEdit::new(last);
    s.commit_panel.focus_pending = 4;
    s.commit_panel.rev += 1;
    save_state(s);
}

/// The message-field edit effect (CommitView.tsx:925-928 + 1005): any typing clears the
/// empty-message alert AND the failed-before-commit-checks block (they concerned what was
/// about to be committed; the next press re-runs the checks). Kept as a function so the
/// behaviour is assertable from tests.
pub fn message_edited(s: &mut App) {
    s.commit_panel.empty_error = false;
    s.commit_panel.check_problems = ch::dismissed_check_problems(&s.commit_panel.check_problems);
    s.commit_panel.rev += 1;
}

/// Picking a history entry (CommitView.tsx:971-978): the FULL stored message lands and the
/// field gets focus.
pub fn apply_history(s: &mut App, index: usize) {
    if let Some(m) = s.commit_panel.history.get(index).cloned() {
        s.commit_panel.message = TextEdit::new(m);
        s.commit_panel.empty_error = false;
        s.commit_panel.focus_pending = 4;
        s.commit_panel.rev += 1;
    }
}

/// Fills an empty field from `commit.template` (commitStore.ts:228-251): vcs_config_get +
/// read the file, git's `#` lines stripped.
pub fn load_template(s: &mut App) {
    if !s.commit_panel.message.text.trim().is_empty() || !s.engine.is_open() {
        return;
    }
    let Ok(Some(value)) = s.engine.vcs_config_get("commit.template") else { return };
    if value.is_empty() {
        return;
    }
    // `templatePath` (commitStore.ts:229-233): `~/` in home, absolute stays, else repo-relative.
    let resolved: PathBuf = if value == "~" || value.starts_with("~/") {
        s.engine.home_dir().map(|h| h.join(&value[2..])).unwrap_or_else(|| PathBuf::from(&value))
    } else if value.starts_with('/') || (value.len() > 2 && &value[1..2] == ":") {
        PathBuf::from(&value)
    } else {
        PathBuf::from(format!("{}/{}", s.root_path.trim_end_matches('/'), value))
    };
    let Ok(text) = s.engine.fs_read_text(&resolved) else { return };
    let prepared = ch::prepared_message_text(&text);
    if prepared.is_empty() {
        return;
    }
    s.commit_panel.message = TextEdit::new(prepared.clone());
    s.commit_panel.kept_message = Some(prepared);
    s.commit_panel.rev += 1;
}

/// Adopts the finished commit job (the W5 arm of app::poll_all). Returns true when the
/// view must rebuild.
pub fn commit_poll(s: &mut App) -> bool {
    let outcome = s.commit_inbox.lock().ok().and_then(|mut g| g.take());
    let Some((title, result)) = outcome else { return false };
    s.commit_panel.busy = false;
    match result {
        Ok(()) => {
            let message = s.commit_panel.message.text.clone();
            // rememberMessage + amend reset + override pruning (changeOps.tsx:107-119).
            s.commit_panel.history = ch::remember_message(&s.commit_panel.history, &message);
            let effective = ch::with_list_defaults(
                &s.commit_panel.status,
                &s.root_path,
                &s.commit_panel.lists,
                &s.commit_panel.checks,
            );
            let plan = ch::plan_commit(&s.commit_panel.status, &effective);
            let committed: Vec<FileStatus> = plan.included.iter().map(|&i| s.commit_panel.status[i].clone()).collect();
            s.commit_panel.checks = ch::remaining_checks(&s.commit_panel.checks, &committed);
            s.commit_panel.amend = false;
            s.commit_panel.amend_before = None;
            s.commit_panel.amend_message = None;
            s.commit_panel.check_problems.clear();
            s.commit_panel.empty_error = false;
            // keepMessageAfterCommit (commitStore.ts:199-208): the committed message STAYS
            // unless clearInitialMessage; an emptied field loads commit.template.
            let clear = s.settings.vcs.commit.clear_initial_message;
            let kept = ch::message_after_commit(&message, clear);
            let empties = kept.is_empty();
            s.commit_panel.message = TextEdit::new(kept.clone());
            s.commit_panel.kept_message = (!empties).then_some(kept);
            save_state(s);
            // runOp success: group vcs, level INFO, the exact template (changeOps.tsx:84-104).
            // W9 (g12 [model]): ops.ts:82 also logs the SAME text as an info console line.
            crate::stash::log_console(&s.console_log, crate::stash::Kind::Info, &title);
            crate::app::push_notification(s, crate::notify::Request::vcs(crate::notify::Level::Info, title.clone()));
            let push = std::mem::take(&mut s.commit_panel.push_after_commit);
            commit_refresh(s);
            tree_reload_soon(s);
            if empties {
                load_template(s);
            }
            if push {
                push_after_commit(s);
            }
        }
        Err(e) => {
            // runOp's failure shape (ops.ts:91-97): title "{Commit|Amend commit} failed"
            // (changeOps.tsx:75), body = the engine message, level ERROR, group vcs.
            s.commit_panel.push_after_commit = false;
            let label = if s.commit_panel.amend { "Amend commit" } else { "Commit" };
            crate::app::push_notification(
                s,
                crate::notify::Request::vcs(crate::notify::Level::Error, crate::notify::op_failed(label))
                    .body(e.clone()),
            );
        }
    }
    s.commit_panel.rev += 1;
    true
}

// ---------------------------------------------------------------------------
// changelist operations (changelists.ts + changelistsUi.tsx)

/// `updateChangelists` (changelists.ts:155-165): adopt, persist through the facade
/// (vcs_changelists_save; the reference debounces 250ms — the shell saves at once, NOTE).
/// The facade's save mirrors the reference command's `keep_private` (the `.gitrune`
/// ignore entries, ops/vcs/commands.rs:1271).
fn update_lists<F: FnOnce(&ChangelistState) -> ChangelistState>(s: &mut App, f: F) {
    let next = f(&s.commit_panel.lists);
    if next != s.commit_panel.lists {
        s.commit_panel.lists = next;
        let _ = s.engine.vcs_changelists_save(&s.commit_panel.lists);
        s.commit_panel.rev += 1;
    }
}

pub fn open_new_changelist(s: &mut App, move_rels: Vec<String>) {
    let p = &mut s.commit_panel;
    p.cl_prompt = Some(ChangelistPrompt {
        id: None,
        move_rels,
        name: TextEdit::default(),
        comment: TextEdit::default(),
        set_active: false,
        error: None,
    });
    p.rev += 1;
}

pub fn open_edit_changelist(s: &mut App, id: &str) {
    let Some(list) = s.commit_panel.lists.lists.iter().find(|l| l.id == id).cloned() else { return };
    let already_active = s.commit_panel.lists.active == id;
    let p = &mut s.commit_panel;
    p.cl_prompt = Some(ChangelistPrompt {
        id: Some(id.to_string()),
        move_rels: Vec::new(),
        name: TextEdit::new(&list.name),
        comment: TextEdit::new(&list.comment),
        set_active: already_active,
        error: None,
    });
    p.rev += 1;
}

/// OK on the New / Edit prompt (changelistsUi.tsx:85-92, 124-131): validate, then
/// addList/editList (+ moveFiles), Set active when asked.
pub fn cl_prompt_run(s: &mut App) {
    let Some(pr) = s.commit_panel.cl_prompt.as_ref() else { return };
    let error = ch::validate_list_name(&s.commit_panel.lists, &pr.name.text, pr.id.as_deref());
    if error.is_some() {
        if let Some(pp) = s.commit_panel.cl_prompt.as_mut() {
            pp.error = error;
        }
        return;
    }
    let (id, name, comment, active, move_rels) = {
        let pr = s.commit_panel.cl_prompt.as_ref().unwrap();
        (pr.id.clone(), pr.name.text.clone(), pr.comment.text.clone(), pr.set_active, pr.move_rels.clone())
    };
    s.commit_panel.cl_prompt = None;
    match id {
        None => update_lists(s, |st| {
            let (mut next, new_id) = ch::add_list(st, &name, &comment, active);
            if !move_rels.is_empty() {
                next = ch::move_files(&next, &move_rels, &new_id);
            }
            next
        }),
        Some(id) => update_lists(s, |st| {
            let edited = ch::edit_list(st, &id, &name, &comment);
            if active { ch::set_active_list(&edited, &id) } else { edited }
        }),
    }
    s.commit_panel.rev += 1;
}

/// Delete Changelist… (changelistsUi.tsx:148-175): active → info balloon; with files →
/// the danger confirm; else remove directly (files move to the active list).
pub fn delete_changelist(s: &mut App, id: &str) {
    let st = s.commit_panel.lists.clone();
    let Some(list) = st.lists.iter().find(|l| l.id == id).cloned() else { return };
    if id == st.active {
        notify(s, "The active changelist cannot be deleted");
        return;
    }
    let count = st.files.values().filter(|l| *l == id).count();
    if count > 0 {
        let active_name = st.lists.iter().find(|l| l.id == st.active).map(|l| l.name.clone()).unwrap_or_default();
        let message = ch::delete_changelist_message(&list.name, count, &active_name);
        s.commit_panel.delete_list = Some(DeleteListConfirm { id: id.to_string(), message });
        s.commit_panel.rev += 1;
        return;
    }
    let id = id.to_string();
    update_lists(s, |st| ch::remove_list(st, &id));
}

/// Delete Changelist confirm → Delete (changelistsUi.tsx:169-174).
pub fn delete_list_run(s: &mut App) {
    let Some(d) = s.commit_panel.delete_list.take() else { return };
    let id = d.id.clone();
    update_lists(s, |st| ch::remove_list(st, &id));
}

/// Move to Another Changelist… ("Select changes to move" guard, changelistsUi.tsx:203-221).
pub fn open_move_dialog(s: &mut App, paths: Vec<String>) {
    if paths.is_empty() {
        notify(s, "Select changes to move");
        return;
    }
    let target = s.commit_panel.lists.active.clone();
    let p = &mut s.commit_panel;
    p.move_dialog = Some(MoveDialog {
        paths,
        mode: "existing",
        target,
        name: TextEdit::default(),
        comment: TextEdit::default(),
        set_active: false,
        error: None,
    });
    p.rev += 1;
}

/// OK on the move dialog (changelistsUi.tsx:269-283): existing → moveFiles; new →
/// addList + move into it.
pub fn move_run(s: &mut App) {
    let root = s.root_path.clone();
    let Some(d) = s.commit_panel.move_dialog.as_ref() else { return };
    let rels: Vec<String> = d.paths.iter().map(|p| ch::rel_to(&root, ch::strip_slash(p))).collect();
    if d.mode == "new" {
        let error = ch::validate_list_name(&s.commit_panel.lists, &d.name.text, None);
        if error.is_some() {
            if let Some(mm) = s.commit_panel.move_dialog.as_mut() {
                mm.error = error;
            }
            return;
        }
        let (name, comment, active) = (d.name.text.clone(), d.comment.text.clone(), d.set_active);
        s.commit_panel.move_dialog = None;
        update_lists(s, |st| {
            let (mut next, id) = ch::add_list(st, &name, &comment, active);
            for r in rels {
                next.files.insert(r, id.clone());
            }
            next
        });
    } else {
        let target = d.target.clone();
        s.commit_panel.move_dialog = None;
        update_lists(s, |st| ch::move_files(st, &rels, &target));
    }
    s.commit_panel.rev += 1;
}

pub fn set_active_changelist(s: &mut App, id: &str) {
    let id = id.to_string();
    update_lists(s, |st| ch::set_active_list(st, &id));
}

/// Commit… on a list: include exactly its changes and focus the message
/// (`commitChangelist`, changelistsUi.tsx:181-186).
pub fn commit_list(s: &mut App, id: &str) {
    let (status, root) = (s.commit_panel.status.clone(), s.root_path.clone());
    let lists = s.commit_panel.lists.clone();
    let p = &mut s.commit_panel;
    p.checks = ch::checks_for_list(&status, &root, &lists, id);
    p.tab = "changes";
    p.focus_pending = 6;
    p.rev += 1;
}

/// Commit File…: include exactly these paths (changelistsUi.tsx:188-195).
pub fn commit_files(s: &mut App, paths: Vec<String>) {
    let status = s.commit_panel.status.clone();
    let p = &mut s.commit_panel;
    p.checks = ch::checks_for_paths(&status, &paths);
    p.tab = "changes";
    p.focus_pending = 6;
    p.rev += 1;
}

/// Add to VCS (changeOps.tsx:283-307): unversioned targets only (a tracked change inside a
/// selected folder is NOT staged); nothing → the reference's info balloon.
pub fn add_to_vcs(s: &mut App, paths: Vec<String>) {
    let status = s.commit_panel.status.clone();
    let untracked: Vec<String> = status
        .iter()
        .filter(|f| {
            f.unstaged == Some(ChangeKind::Untracked)
                || tree::effective_kind(f.staged, f.unstaged) == Some(tree::VcsKind::Untracked)
        })
        .map(|f| ch::strip_slash(&ch::fpath(f)).to_string())
        .collect();
    let wanted: HashSet<String> = paths.iter().map(|p| ch::strip_slash(p).to_string()).collect();
    // A selected FOLDER takes the untracked files below it (addToVcsTargets, L286-290).
    let targets: Vec<PathBuf> = untracked
        .into_iter()
        .filter(|u| wanted.contains(u) || wanted.iter().any(|w| u.starts_with(&format!("{w}/"))))
        .map(PathBuf::from)
        .collect();
    if targets.is_empty() {
        notify(s, "Nothing to add: the files are already under version control");
        return;
    }
    let n = targets.len();
    crate::app::spawn_git_quiet(s, &format!("Add {n} files to Git"), move |e: &Engine| e.vcs_stage(&targets));
    s.commit_panel.pending_notice = Some(String::new());
    tree_reload_soon(s);
    s.commit_panel.rev += 1;
}

// ---------------------------------------------------------------------------
// dispatch (the G7/G8 action ids; app.rs routes through this)

/// ids that ONLY exist on the commit screen (never reach the project tree).
pub fn commit_only(id: &str) -> bool {
    matches!(
        id,
        "vcs.commitAndPush"
            | "vcs.toggleAmend"
            | "vcs.showMessageHistory"
            | "vcs.stage"
            | "vcs.unstage"
            | "vcs.changelist.new"
            | "vcs.changelist.edit"
            | "vcs.changelist.delete"
            | "vcs.changelist.setActive"
            | "vcs.changelist.move"
            | "vcs.changelist.commit"
    )
}

/// Executes the G7/G8 action ids against the panel state. Returns true when consumed.
pub fn commit_dispatch(s: &mut App, id: &str, tx: &mut dyn UiOps) -> bool {
    match id {
        // vcs.commit (⌃K): show the Commit window + focus the message (openCommit →
        // showLocalChanges("changes"), commitUi.ts:17-32).
        "vcs.commit" => {
            s.tw.show("commit");
            crate::app::save_tw_layout(s);
            s.commit_panel.focus_pending = 6;
            tx.focus_key("commit-message");
            s.commit_panel.rev += 1;
            true
        }
        "vcs.commitAndPush" => {
            // Ctrl+Alt+K (actions.tsx:179-191): open the window when nothing was typed.
            let typed = !s.commit_panel.message.text.trim().is_empty() || s.commit_panel.amend;
            if !typed {
                return commit_dispatch(s, "vcs.commit", tx);
            }
            run_commit(s, true);
            true
        }
        "vcs.toggleAmend" => {
            let on = !s.commit_panel.amend;
            set_amend(s, on);
            true
        }
        "vcs.showMessageHistory" => {
            if !s.commit_panel.history.is_empty() {
                // Anchor under the history button; the fixed fallback keeps headless
                // dumps deterministic (same pattern as the W4 status menus).
                let at = s.commit_panel.history_at.unwrap_or((240.0, 620.0));
                s.commit_panel.history_at = Some(at);
                s.commit_panel.history_menu.open();
            }
            true
        }
        "vcs.rollback" => {
            show_rollback(s, selection_paths(s));
            true
        }
        "vcs.addToVcs" => {
            add_to_vcs(s, selection_paths(s));
            true
        }
        "vcs.stage" => {
            stage(s, selection_paths(s).into_iter().map(PathBuf::from).collect());
            true
        }
        "vcs.unstage" => {
            unstage(s, selection_paths(s).into_iter().map(PathBuf::from).collect());
            true
        }
        "vcs.changelist.new" => {
            open_new_changelist(s, Vec::new());
            true
        }
        "vcs.changelist.edit" | "vcs.changelist.delete" | "vcs.changelist.setActive" | "vcs.changelist.commit" => {
            let list_id = {
                let p = &s.commit_panel;
                p.selected.iter().filter_map(|k| node_by_key(p, k)).find_map(|n| n.changelist.clone())
            };
            match id {
                "vcs.changelist.edit" => {
                    if let Some(l) = list_id {
                        open_edit_changelist(s, &l);
                    }
                }
                "vcs.changelist.delete" => {
                    if let Some(l) = list_id {
                        delete_changelist(s, &l);
                    }
                }
                "vcs.changelist.setActive" => {
                    if let Some(l) = list_id {
                        set_active_changelist(s, &l);
                    }
                }
                _ => {
                    if let Some(l) = list_id {
                        s.tw.show("commit");
                        commit_list(s, &l);
                    }
                }
            }
            true
        }
        "vcs.changelist.move" => {
            open_move_dialog(s, selection_paths(s));
            true
        }
        // Show Diff: the W6 viewer — regular diff tab (workingDiffData; the reference opens the
        // DiffEditor through the editor service, compare.tsx:151 → openDiff).
        "vcs.showDiff" => {
            let paths = selection_paths(s);
            if let Some(p0) = paths.first() {
                s.commit_panel.preview_path = Some(p0.clone());
                crate::app::open_diff_for_path(s, p0, None);
            } else {
                notify(s, "Show Diff: select a file first");
            }
            s.commit_panel.rev += 1;
            true
        }
        // Unimplemented reference actions answer with a NOTE toast (never a silent no-op).
        "vcs.shelve" => {
            notify(s, "Shelve Changes… arrives with W8 (vcs_shelve)");
            true
        }
        "vcs.createPatch" => {
            notify(s, "Create Patch… arrives with W8 (vcs_create_patch + vcs_write_patch)");
            true
        }
        "vcs.resolveConflicts" => {
            // W10 (G14): the real handler (conflictsUi.tsx:34-40) - open the
            // Conflicts dialog, or notify "No merge conflicts" when nothing is.
            crate::conflict::show_conflicts_dialog(s);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// THE VIEW (CommitView.tsx 503-1131): toolbar, change tree, message field, buttons

fn glyph(i: &'static rune::Icon, size: f32) -> El {
    icon(i, size)
}

fn vcs_color(t: &theme::Tokens, kind: tree::VcsKind) -> rune::Color {
    match kind {
        tree::VcsKind::Modified | tree::VcsKind::Renamed => t.vcs_modified,
        tree::VcsKind::Added => t.vcs_added,
        tree::VcsKind::Deleted => t.vcs_deleted,
        tree::VcsKind::Untracked => t.vcs_untracked,
        tree::VcsKind::Ignored => t.vcs_ignored,
        tree::VcsKind::Conflicted => t.vcs_conflict,
    }
}

/// One toolbar icon button (IconButton size small: 20×20 box, 14px glyph — the W3
/// `icon_tool` pattern; bar 32px, gaps 2px, padding 0 6px, CommitView.module.css:21-28).
fn tool_button(
    key: &str,
    mode_key: &str,
    label: &str,
    shortcut: Option<&'static str>,
    ic: &'static rune::Icon,
    pressed: Option<bool>,
    on_press: fn(&mut App, &mut rune::Tx),
) -> El {
    let t = theme::tokens();
    let aria = match shortcut {
        Some(sc) => format!("{label} ({sc})"),
        None => label.to_string(),
    };
    // aria-pressed has no rune setter at this rev (W2 lesson) — a11y-selected stands in.
    row()
        // Mode-scoped keys: BOTH trees can be on screen at once (the reference's commit
        // window + the Git window's local tab), so plain keys would collide in tap routing.
        .key(format!("tw-commit-tool-{mode_key}{key}"))
        .role("button")
        .label(aria.clone())
        .help(aria)
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .a11y_selected(pressed.unwrap_or(false))
        .child(glyph(ic, 14.0).color(if pressed.unwrap_or(false) { t.accent } else { t.fg_muted }))
        .hover(t.bg_toolbar_hover)
        .on_press(move |a: &mut App, tx: &mut rune::Tx| on_press(a, tx))
}

fn tb_refresh(a: &mut App, _tx: &mut rune::Tx) {
    commit_refresh(a);
}
fn tb_commit(a: &mut App, tx: &mut rune::Tx) {
    commit_dispatch(a, "vcs.commit", tx);
}
fn tb_rollback(a: &mut App, tx: &mut rune::Tx) {
    commit_dispatch(a, "vcs.rollback", tx);
}
fn tb_new_cl(a: &mut App, tx: &mut rune::Tx) {
    commit_dispatch(a, "vcs.changelist.new", tx);
}
fn tb_update(a: &mut App, tx: &mut rune::Tx) {
    crate::app::dispatch(a, "vcs.update", tx);
}
fn tb_view(a: &mut App, _tx: &mut rune::Tx) {
    let at = a.commit_panel.view_at.unwrap_or((300.0, 120.0));
    a.commit_panel.view_at = Some(at);
    a.commit_panel.view_menu.open();
    a.commit_panel.rev += 1;
}
fn tb_preview(a: &mut App, _tx: &mut rune::Tx) {
    a.commit_panel.commit_diff_preview = !a.commit_panel.commit_diff_preview;
    save_state(a);
    a.commit_panel.rev += 1;
}
fn tb_locate(a: &mut App, _tx: &mut rune::Tx) {
    // selectOpened (CommitView.tsx:580-584): reveal the active editor's row.
    if let Some(path) = active_file(a).map(str::to_string) {
        reveal_path(a, &path);
    }
}
fn tb_expand(a: &mut App, _tx: &mut rune::Tx) {
    a.commit_panel.collapsed.clear();
    a.commit_panel.rev += 1;
}
fn tb_collapse(a: &mut App, _tx: &mut rune::Tx) {
    // Collapse All collapses every non-file node (CommitView.tsx:657-662).
    let keys = node_keys(&a.commit_panel, |n| n.ty != ch::NodeType::File);
    a.commit_panel.collapsed = keys;
    a.commit_panel.rev += 1;
}

fn node_keys(p: &Panel, pred: impl Fn(&ch::ChangeNode) -> bool) -> Vec<String> {
    fn walk(nodes: &[ch::ChangeNode], pred: &dyn Fn(&ch::ChangeNode) -> bool, out: &mut Vec<String>) {
        for n in nodes {
            if pred(n) {
                out.push(n.key.clone());
            }
            walk(&n.children, pred, out);
        }
    }
    let mut out = Vec::new();
    walk(&p.roots_cache, &pred, &mut out);
    out
}

/// The tree toolbar (CommitView.tsx:613-663; g07 toolbar rows 3-11):
/// Refresh | [Commit…] local | Rollback… | [New Changelist…] local | Update Project… |
/// View Options ▾ | [Preview Diff] commit-only | 1×16 sep | Select Opened File |
/// Expand All | Collapse All. No stage/unstage buttons (g07-41 negative fact).
fn toolbar(s: &App, mode: Mode) -> El {
    // Commit-mode keys stay PLAIN (`tw-commit-tool-refresh`, the scheme earlier evidence
    // scripts assert); only the local tab's bar prefixes `local-`, so both bars can be on
    // screen at once without tap-key collisions.
    let mk = if mode == Mode::Commit { "" } else { "local-" };
    let key = if mode == Mode::Commit { "commit" } else { "local" };
    let mut bar = row()
        .key(format!("commit-toolbar-{key}"))
        .role("toolbar")
        .label("Changes")
        .h(32.0)
        .shrink()
        .gap(2.0)
        .pl(6.0)
        .pr(6.0)
        .items_center()
        .child(tool_button("refresh", mk, "Refresh", None, &icons::REFRESH, None, tb_refresh));
    if mode == Mode::Local {
        bar = bar.child(tool_button(
            "commit",
            mk,
            "Commit…",
            model::shortcut_label("vcs.commit"),
            &icons::COMMIT,
            None,
            tb_commit,
        ));
    }
    bar = bar.child(tool_button(
        "rollback",
        mk,
        "Rollback…",
        model::shortcut_label("vcs.rollback"),
        &icons::UNDO,
        None,
        tb_rollback,
    ));
    if mode == Mode::Local {
        bar = bar.child(tool_button("changelist", mk, "New Changelist…", None, &icons::CHANGELIST, None, tb_new_cl));
    }
    bar = bar
        .child(tool_button(
            "update",
            mk,
            "Update Project…",
            model::shortcut_label("vcs.update"),
            &icons::GIT_PULL,
            None,
            tb_update,
        ))
        .child(tool_button("view", mk, "View Options", None, &icons::SHOW, None, tb_view));
    if mode == Mode::Commit {
        bar = bar.child(tool_button(
            "preview",
            mk,
            "Preview Diff",
            None,
            &icons::EDITOR_PREVIEW,
            Some(s.commit_panel.commit_diff_preview),
            tb_preview,
        ));
    }
    bar = bar
        .child(row().key(format!("commit-toolbar-{key}-sep")).w(1.0).h(16.0).shrink().fill(theme::tokens().border))
        .child(tool_button("locate", mk, "Select Opened File", None, &icons::LOCATE, None, tb_locate))
        .child(tool_button("expand", mk, "Expand All", None, &icons::EXPAND_ALL, None, tb_expand))
        .child(tool_button("collapse", mk, "Collapse All", None, &icons::COLLAPSE_ALL, None, tb_collapse));
    bar
}

/// Expands the ancestors of a file path and selects its row (revealNode, 540-548).
pub fn reveal_path(s: &mut App, path: &str) {
    let key = {
        let p = &s.commit_panel;
        p.rows_cache
            .iter()
            .map(|(n, _)| n)
            .find(|n| n.ty == ch::NodeType::File && n.path.as_deref() == Some(path))
            .map(|n| n.key.clone())
    };
    let Some(key) = key else { return };
    let parents = ancestor_keys(&s.commit_panel, &key);
    for a in parents {
        if let Some(pos) = s.commit_panel.collapsed.iter().position(|c| *c == a) {
            s.commit_panel.collapsed.remove(pos);
        }
    }
    select(s, &key, false);
}

fn ancestor_keys(p: &Panel, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    fn walk<'a>(nodes: &'a [ch::ChangeNode], key: &str, trail: &mut Vec<&'a str>, out: &mut Vec<String>) -> bool {
        for n in nodes {
            if n.key == key {
                out.extend(trail.iter().map(|s| s.to_string()));
                return true;
            }
            trail.push(&n.key);
            if walk(&n.children, key, trail, out) {
                return true;
            }
            trail.pop();
        }
        false
    }
    walk(&p.roots_cache, key, &mut Vec::new(), &mut out);
    out
}

/// The View Options popup (CommitView.tsx:621-641): header "Group By", Directory,
/// Staging State, and (mode=local only) separator + Show Diff Preview. Checkmarks read
/// the live state at build time (Menu.tsx:333 role=menuitemcheckbox).
fn view_entries(s: &App, mode: Mode) -> Vec<MenuEntry> {
    let p = &s.commit_panel;
    let mut out = vec![
        // header row (Menu.tsx kind header): disabled row carrying the title (W3 pattern).
        MenuEntry::item(MenuItem::new("Group By").key("commit-opt-groupby-header").aria_disabled(true)),
        MenuEntry::item(MenuItem::new("Directory").key("commit-opt-directory").checked(p.group_by_dir).on_select(
            |a: &mut App| {
                a.commit_panel.group_by_dir = !a.commit_panel.group_by_dir;
                save_state(a);
                a.commit_panel.rev += 1;
            },
        )),
        MenuEntry::item(
            MenuItem::new("Staging State").key("commit-opt-staging").checked(p.group_by_staging).on_select(
                |a: &mut App| {
                    a.commit_panel.group_by_staging = !a.commit_panel.group_by_staging;
                    save_state(a);
                    a.commit_panel.rev += 1;
                },
            ),
        ),
    ];
    if mode == Mode::Local {
        out.push(MenuEntry::Separator);
        out.push(MenuEntry::item(
            MenuItem::new("Show Diff Preview").key("commit-opt-diff-preview").checked(p.diff_preview).on_select(
                |a: &mut App| {
                    a.commit_panel.diff_preview = !a.commit_panel.diff_preview;
                    save_state(a);
                    a.commit_panel.rev += 1;
                },
            ),
        ));
    }
    out
}

/// The file-node context menu (CommitView.tsx:272-378; g07 menu rows 16-38) — exact item
/// order and labels; rows the shell stubs answer with a NOTE toast.
fn file_menu(s: &App, mode: Mode) -> Vec<MenuEntry> {
    let files = selected_files(s);
    let refs: Vec<&FileStatus> = files.iter().map(|&i| &s.commit_panel.status[i]).collect();
    let conflicted =
        refs.iter().any(|f| f.unstaged == Some(ChangeKind::Conflicted) || f.staged == Some(ChangeKind::Conflicted));
    let untracked = refs.iter().any(|f| f.unstaged == Some(ChangeKind::Untracked));
    let deletable = ch::deletable_files(&refs);
    let to_ignore = {
        let nodes: Vec<ch::ChangeNode> =
            s.commit_panel.selected.iter().filter_map(|k| node_by_key(&s.commit_panel, k)).cloned().collect();
        let root = s.root_path.clone();
        ch::ignore_targets(&nodes, &[root], &s.commit_panel.status)
    };
    let some_changes_group = refs.iter().any(|f| ch::group_of(f) == Some(ch::GroupId::Changes));
    let first_path = refs.first().map(|f| ch::strip_slash(&ch::fpath(f)).to_string());
    let kind_deleted = refs
        .first()
        .map(|f| tree::effective_kind(f.staged, f.unstaged) == Some(tree::VcsKind::Deleted))
        .unwrap_or(true);
    let has_cl = s
        .commit_panel
        .selected
        .iter()
        .any(|k| node_by_key(&s.commit_panel, k).and_then(|n| n.changelist.as_ref()).is_some());
    let paths: Vec<String> = refs.iter().map(|f| ch::strip_slash(&ch::fpath(f)).to_string()).collect();
    let mut out: Vec<MenuEntry> = Vec::new();
    if conflicted {
        // Accept Yours / Accept Theirs + separator (L285-296): W7 owns the conflict merge
        // side (acceptSide → vcs ops), so the rows answer as NOTE stubs (ids registered).
        out.push(MenuEntry::item(
            MenuItem::new("Accept Yours")
                .key("commit-menu-accept-yours")
                .on_select(|a: &mut App| notify(a, "Accept Yours arrives with W7 (vcs_conflict_versions + vcs_stage)")),
        ));
        out.push(MenuEntry::item(
            MenuItem::new("Accept Theirs").key("commit-menu-accept-theirs").on_select(|a: &mut App| {
                notify(a, "Accept Theirs arrives with W7 (vcs_conflict_versions + vcs_stage)")
            }),
        ));
        out.push(MenuEntry::Separator);
    }
    // Commit File… (L298-303): include exactly these changes, focus the message.
    let cf = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Commit File\u{2026}")
            .icon(&icons::COMMIT)
            .key("commit-menu-commit-file")
            .aria_disabled(!some_changes_group)
            .on_select(move |a: &mut App| {
                a.commit_panel.menu.close();
                commit_files(a, cf.clone());
            }),
    ));
    out.push(MenuEntry::Separator);
    // Show Diff (L305-309, vcs.showDiff ⌃D): preview + stub toast (W6 owns the viewer).
    let sd = first_path.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Show Diff")
            .icon(&icons::DIFF)
            .key("commit-menu-diff")
            .shortcut(model::shortcut_label("vcs.showDiff").unwrap_or("Ctrl+D").to_string())
            .on_select(move |a: &mut App| {
                a.commit_panel.menu.close();
                if let Some(p0) = &sd {
                    a.commit_panel.preview_path = Some(p0.clone());
                    let _ = mode;
                    // W6: the viewer opens as a regular tab (openDiff, compare.tsx:151).
                    crate::app::open_diff_for_path(a, p0, None);
                }
                a.commit_panel.rev += 1;
            }),
    ));
    // Jump to Source (L310-316): F4 opens the file in the editor.
    let jump = first_path.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Jump to Source")
            .icon(&icons::EXTERNAL_LINK)
            .key("commit-menu-jump")
            .shortcut("F4".to_string())
            .aria_disabled(jump.is_none() || kind_deleted)
            .on_select(move |a: &mut App| {
                a.commit_panel.menu.close();
                if let Some(p0) = &jump {
                    open_editor(a, p0, false, true);
                }
            }),
    ));
    out.push(MenuEntry::Separator);
    if conflicted {
        out.push(MenuEntry::item(
            MenuItem::new("Resolve Conflicts\u{2026}")
                .key("commit-menu-resolve")
                .help("vcs.resolveConflicts")
                .on_select(|a: &mut App| {
                    a.commit_panel.menu.close();
                    notify(a, "Resolve Conflicts… arrives with W7 (vcs_conflict_versions)");
                }),
        ));
    }
    // Rollback… (L321, vcs.rollback ⌃⌥Z): the dialog over the selection.
    let rb = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Rollback\u{2026}")
            .key("commit-menu-rollback")
            .shortcut(model::shortcut_label("vcs.rollback").unwrap_or("Ctrl+Alt+Z").to_string())
            .on_select(move |a: &mut App| {
                a.commit_panel.menu.close();
                show_rollback(a, rb.clone());
            }),
    ));
    if untracked {
        let up = paths.clone();
        out.push(MenuEntry::item(
            MenuItem::new("Add to VCS")
                .icon(&icons::PLUS)
                .key("commit-menu-add")
                .shortcut(model::shortcut_label("vcs.addToVcs").unwrap_or("Ctrl+Alt+A").to_string())
                .on_select(move |a: &mut App| {
                    a.commit_panel.menu.close();
                    add_to_vcs(a, up.clone());
                }),
        ));
    }
    if !deletable.is_empty() {
        let dp = deletable.clone();
        out.push(MenuEntry::item(
            MenuItem::new("Delete\u{2026}")
                .icon(&icons::TRASH)
                .key("commit-menu-delete")
                .shortcut("Delete".to_string())
                .danger(true)
                .on_select(move |a: &mut App| {
                    a.commit_panel.menu.close();
                    delete_files_confirm(a, dp.clone());
                }),
        ));
    }
    if !to_ignore.is_empty() {
        let ig = to_ignore.clone();
        out.push(MenuEntry::item(
            MenuItem::new("Add to .gitignore").key("commit-menu-ignore").help("vcs.ignoreShared").on_select(
                move |a: &mut App| {
                    a.commit_panel.menu.close();
                    crate::menu::add_to_ignore(
                        a,
                        ig.iter().map(PathBuf::from).collect(),
                        ide_vcs::IgnoreDestination::Gitignore,
                    );
                },
            ),
        ));
    }
    // Stage / Unstage (L345-357): the g07-41 negative fact — staging lives ONLY in these
    // menus, never on the toolbar.
    let any_unstaged = refs.iter().any(|f| f.unstaged.is_some());
    let any_staged = refs.iter().any(|f| f.staged.is_some());
    let sp = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Stage").icon(&icons::PLUS).key("commit-menu-stage").aria_disabled(!any_unstaged).on_select(
            move |a: &mut App| {
                a.commit_panel.menu.close();
                stage(a, sp.iter().map(PathBuf::from).collect());
            },
        ),
    ));
    let ust = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Unstage").icon(&icons::MINUS).key("commit-menu-unstage").aria_disabled(!any_staged).on_select(
            move |a: &mut App| {
                a.commit_panel.menu.close();
                unstage(a, ust.iter().map(PathBuf::from).collect());
            },
        ),
    ));
    out.push(MenuEntry::Separator);
    if has_cl {
        let mp = paths.clone();
        out.push(MenuEntry::item(
            MenuItem::new("Move to Another Changelist\u{2026}")
                .key("commit-menu-move")
                .shortcut(model::shortcut_label("vcs.changelist.move").unwrap_or("Alt+Shift+M").to_string())
                .on_select(move |a: &mut App| {
                    a.commit_panel.menu.close();
                    open_move_dialog(a, mp.clone());
                }),
        ));
    }
    // Shelve / patches (L361-363): W8 stubs (ids registered).
    out.push(MenuEntry::item(MenuItem::new("Shelve Changes\u{2026}").key("commit-menu-shelve").on_select(
        |a: &mut App| {
            a.commit_panel.menu.close();
            notify(a, "Shelve Changes… arrives with W8 (vcs_shelve)");
        },
    )));
    out.push(MenuEntry::item(MenuItem::new("Create Patch\u{2026}").key("commit-menu-patch").on_select(
        |a: &mut App| {
            a.commit_panel.menu.close();
            notify(a, "Create Patch… arrives with W8 (vcs_create_patch + vcs_write_patch)");
        },
    )));
    out.push(MenuEntry::item(MenuItem::new("Copy as Patch to Clipboard").key("commit-menu-copy-patch").on_select(
        |a: &mut App| {
            a.commit_panel.menu.close();
            notify(a, "Copy as Patch to Clipboard arrives with W8 (vcs_create_patch)");
        },
    )));
    out.push(MenuEntry::Separator);
    // Show History / local history / annotate (L365-372): the log tab is W9; local history
    // (W3 dialog) and blame run for real.
    let hist_disabled = first_path.is_none();
    out.push(MenuEntry::item(
        MenuItem::new("Show History")
            .icon(&icons::HISTORY)
            .key("commit-menu-history")
            .aria_disabled(hist_disabled)
            .on_select(|a: &mut App| {
                a.commit_panel.menu.close();
                notify(a, "Show History opens the Git log tab with W9 (vcs_log + vcs_log_refs)");
            }),
    ));
    let lh = first_path.clone();
    out.push(MenuEntry::item(MenuItem::new("Show Local History").key("commit-menu-localhistory").on_select(
        move |a: &mut App| {
            a.commit_panel.menu.close();
            if let Some(p0) = &lh {
                a.local_history = Some(p0.clone());
                a.local_history_rows = crate::menu::list_local_history(a, p0, false);
            }
        },
    )));
    let an = first_path.clone();
    out.push(MenuEntry::item(MenuItem::new("Annotate with Git Blame").key("commit-menu-annotate").on_select(
        move |a: &mut App| {
            a.commit_panel.menu.close();
            if let Some(p0) = &an {
                crate::menu::blame_path(a, p0.clone());
            }
        },
    )));
    out.push(MenuEntry::Separator);
    // Copy Path / Copy File Name (L374-375): one per line (copyChangePaths, 260-270).
    let cp = paths.clone();
    out.push(MenuEntry::item(MenuItem::new("Copy Path").icon(&icons::COPY).key("commit-menu-copy-path").on_select_tx(
        move |a: &mut App, tx: &mut rune::Tx| {
            a.commit_panel.menu.close();
            tx.copy(cp.join("\n"));
        },
    )));
    let names: String = paths.iter().map(|p| ch::base_name(p)).collect::<Vec<_>>().join("\n");
    out.push(MenuEntry::item(
        MenuItem::new("Copy File Name").icon(&icons::COPY).key("commit-menu-copy-name").on_select_tx(
            move |a: &mut App, tx: &mut rune::Tx| {
                a.commit_panel.menu.close();
                tx.copy(names.clone());
            },
        ),
    ));
    out
}

/// The changelist-header context menu (listMenu, CommitView.tsx:211-250; g07 row 39):
/// Commit… (only when the list has files) / sep / New / Edit / [inactive: Set Active +
/// Delete] / sep / Rollback / Stage / Unstage / [sep / Shelve / Create Patch].
fn list_menu(s: &App, id: &str, active: bool, count: usize) -> Vec<MenuEntry> {
    let paths: Vec<String> = s
        .commit_panel
        .status
        .iter()
        .filter(|f| {
            ch::group_of(f) == Some(ch::GroupId::Changes)
                && ch::list_of(&s.commit_panel.lists, &ch::rel_to(&s.root_path, ch::strip_slash(&ch::fpath(f)))) == id
        })
        .map(|f| ch::strip_slash(&ch::fpath(f)).to_string())
        .collect();
    let set: HashSet<&str> = paths.iter().map(|p| p.as_str()).collect();
    let any_staged =
        s.commit_panel.status.iter().any(|f| set.contains(ch::strip_slash(&ch::fpath(f))) && f.staged.is_some());
    let any_unstaged =
        s.commit_panel.status.iter().any(|f| set.contains(ch::strip_slash(&ch::fpath(f))) && f.unstaged.is_some());
    let mut out: Vec<MenuEntry> = Vec::new();
    if count > 0 {
        let cid = id.to_string();
        out.push(MenuEntry::item(
            MenuItem::new("Commit\u{2026}").key("commit-list-commit").help("vcs.changelist.commit").on_select(
                move |a: &mut App| {
                    a.commit_panel.menu.close();
                    commit_list(a, &cid);
                },
            ),
        ));
    }
    out.push(MenuEntry::Separator);
    out.push(MenuEntry::item(MenuItem::new("New Changelist\u{2026}").key("commit-list-new").on_select(
        |a: &mut App| {
            a.commit_panel.menu.close();
            open_new_changelist(a, Vec::new());
        },
    )));
    let eid = id.to_string();
    out.push(MenuEntry::item(
        MenuItem::new("Edit Changelist\u{2026}")
            .key("commit-list-edit")
            .shortcut(model::shortcut_label("vcs.changelist.edit").unwrap_or("F2").to_string())
            .on_select(move |a: &mut App| {
                a.commit_panel.menu.close();
                open_edit_changelist(a, &eid);
            }),
    ));
    // The ACTIVE list never offers Set Active / Delete (g07 row 39; changelistMenu.test.ts).
    if !active {
        let aid = id.to_string();
        out.push(MenuEntry::item(MenuItem::new("Set Active Changelist").key("commit-list-setactive").on_select(
            move |a: &mut App| {
                a.commit_panel.menu.close();
                set_active_changelist(a, &aid);
            },
        )));
        let did = id.to_string();
        out.push(MenuEntry::item(
            MenuItem::new("Delete Changelist\u{2026}").key("commit-list-delete").danger(true).on_select(
                move |a: &mut App| {
                    a.commit_panel.menu.close();
                    delete_changelist(a, &did);
                },
            ),
        ));
    }
    out.push(MenuEntry::Separator);
    let rp: Vec<String> = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Rollback\u{2026}")
            .key("commit-list-rollback")
            .shortcut(model::shortcut_label("vcs.rollback").unwrap_or("Ctrl+Alt+Z").to_string())
            .aria_disabled(count == 0)
            .on_select(move |a: &mut App| {
                a.commit_panel.menu.close();
                show_rollback(a, rp.clone());
            }),
    ));
    let st: Vec<String> = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Stage").icon(&icons::PLUS).key("commit-list-stage").aria_disabled(!any_unstaged).on_select(
            move |a: &mut App| {
                a.commit_panel.menu.close();
                stage(a, st.iter().map(PathBuf::from).collect());
            },
        ),
    ));
    let ust: Vec<String> = paths.clone();
    out.push(MenuEntry::item(
        MenuItem::new("Unstage").icon(&icons::MINUS).key("commit-list-unstage").aria_disabled(!any_staged).on_select(
            move |a: &mut App| {
                a.commit_panel.menu.close();
                unstage(a, ust.iter().map(PathBuf::from).collect());
            },
        ),
    ));
    // Shelve / Create Patch ride on the header too (CommitView.tsx:241-247, only when the
    // list has files) — g07 row 39.
    if count > 0 {
        out.push(MenuEntry::Separator);
        out.push(MenuEntry::item(MenuItem::new("Shelve Changes\u{2026}").key("commit-list-shelve").on_select(
            |a: &mut App| {
                a.commit_panel.menu.close();
                notify(a, "Shelve Changes… arrives with W8 (vcs_shelve)");
            },
        )));
        out.push(MenuEntry::item(MenuItem::new("Create Patch\u{2026}").key("commit-list-patch").on_select(
            |a: &mut App| {
                a.commit_panel.menu.close();
                notify(a, "Create Patch… arrives with W8 (vcs_create_patch + vcs_write_patch)");
            },
        )));
    }
    out
}

/// The inclusion checkbox glyph (CheckMark, CommitView.tsx:380-408): role=checkbox,
/// aria-checked true|mixed|false, 14px box (radius 3), check/minus glyph inside.
fn check_mark(i: usize, agg: &ch::Aggregate, label: &str) -> El {
    let t = theme::tokens();
    let on = agg.checked || agg.indeterminate;
    let inner: El = if agg.indeterminate {
        glyph(&icons::MINUS, 10.0).color(t.fg_button_primary)
    } else if agg.checked {
        glyph(&icons::CHECK, 10.0).color(t.fg_button_primary)
    } else {
        row().key(format!("commit-check-empty-{i}")).w(0.0).h(0.0).shrink()
    };
    let base = row()
        .key(format!("commit-check-{i}"))
        .role("checkbox")
        .label(format!("Include {label} in commit"))
        .help(label.to_string())
        .w(14.0)
        .h(14.0)
        .shrink()
        .radius(3.0)
        .center()
        .fill(if on { t.accent } else { t.bg_input })
        .border_sides([1.0, 1.0, 1.0, 1.0], if on { t.accent } else { t.border_strong })
        .child(inner);
    // aria-checked: mixed → checked_mixed(), true/false → checked().
    if agg.indeterminate { base.checked_mixed() } else { base.checked(agg.checked) }
}

/// One change-tree row. Reference DOM (hotfix-7 anatomy fix): the tree mounts the
/// 16px chevron column FIRST on EVERY row (Tree.tsx:727-740 — `{row.expandable && <Icon/>}`
/// INSIDE an always-present `.chevron` span, Tree.module.css:112-118 `flex:none; width:16px`),
/// and renderNode (CommitView.tsx:748-825) then appends [check][icon][label][group count]
/// [partial badge][detail]. Row height 24px, indent 4 + depth*20 (g07-12 verbatim:
/// "chevron 16px at 0; then 14px inclusion check, then 16px icon, label, trailing detail").
/// File rows carry an EMPTY slot (the same `tree-chevron-pad` rule the project tree pins,
/// menu.rs:345-350): rendering the check before the chevron and skipping the slot on leaves
/// drifted every leaf label 16-20px LEFT of its directory column ("misaligned badges",
/// hotfix-7 user image q1).
fn change_row(s: &App, k: &Kit, i: usize, n: &ch::ChangeNode, depth: usize, mode: Mode) -> El {
    let t = theme::tokens();
    let p = &s.commit_panel;
    let selected = p.selected.iter().any(|x| *x == n.key);
    let expanded = !p.collapsed.iter().any(|c| *c == n.key);
    let effective = ch::with_list_defaults(&p.status, &s.root_path, &p.lists, &p.checks);
    let agg = node_aggregate(n, &effective, &p.status);
    // Hotfix-8: shares the tree indent lane (behavior.tsx:342-344 hint names the Commit tree
    // explicitly: "Project, Structure, Commit and other tool window trees indent less").
    let indent = tree::row_indent(depth, s.settings.appearance.small_tree_indents);
    let mut content = row()
        .key(format!("commit-row-{i}"))
        .role("treeitem")
        .label(row_aria(n, &agg, mode))
        .a11y_selected(selected)
        .expanded(n.ty != ch::NodeType::File && expanded)
        .w_full()
        .h(tree::metrics::ROW_H)
        .shrink()
        .items_center()
        .gap(4.0)
        .pl(indent)
        .pr(8.0)
        .radius(tree::metrics::ROW_RADIUS)
        .fill(if selected {
            // Hotfix-19 #7 (STATE row #7): the ref renders this as a focusable `<Tree>`
            // (CommitView.tsx:703 → Tree.module.css:72-78) — unfocused selection rides
            // --bg-tree-selected-inactive, active blue under focus-within.
            if p.focus_within {
                t.bg_tree_selected
            } else {
                t.bg_tree_selected_inactive
            }
        } else {
            rune::Color::TRANSPARENT
        })
        // Hotfix-16 #12 (STATE row #12): `.fileRow:hover` = --bg-hover SOLID (common.module.css:
        // 58-59, #2e2f30/#ededed), not the 6%-white tree overlay — the old lane measured ~half
        // the spec strength in light mode.
        .hover(t.bg_hover);
    // Chevron column FIRST on every row (Tree.tsx:727-740): 16px, chevron-right/down for
    // expandables, an EMPTY 16px slot on leaves — the same pad the project tree renders
    // (`tree-chevron-pad`, menu.rs:345-350) so file labels share the dir label column.
    if n.ty != ch::NodeType::File {
        content = content
            .child(glyph(if expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, 16.0).color(t.fg_muted));
    } else {
        content = content.child(
            row().key(format!("commit-chevron-pad-{i}")).w(tree::metrics::CHEVRON_W).h(tree::metrics::ROW_H).shrink(),
        );
    }
    // Inclusion checkbox in every mode except "local" (CommitView.tsx:512).
    if mode == Mode::Commit {
        let key = n.key.clone();
        content = content.child(check_mark(i, &agg, &n.label).on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            toggle_inclusion(a, &[key.clone()]);
        }));
    }
    // Icons: group rows render NONE (L808); dir folder/folder-open; file fileIconName (L810).
    if n.ty == ch::NodeType::Dir {
        content = content.child(
            row()
                .key(format!("commit-icon-{i}"))
                .w(16.0)
                .h(16.0)
                .shrink()
                .center()
                .child(glyph(if expanded { &icons::FOLDER_OPEN } else { &icons::FOLDER }, 16.0).color(t.fg_muted)),
        );
    } else if n.ty == ch::NodeType::File {
        let ic: &'static rune::Icon =
            fileicons::by_name().get(tree::file_icon_name(&n.label)).copied().unwrap_or(&fileicons::FT_FILE);
        content = content.child(
            row()
                .key(format!("commit-icon-{i}"))
                .w(16.0)
                .h(16.0)
                .shrink()
                .center()
                .child(glyph(ic, 16.0).color(t.fg_muted)),
        );
    }
    // Label: files carry the per-kind VCS colour (KIND_COLOR, L757 + tooltip KIND_LABEL);
    // group labels --fg-strong, inactive lists muted (.inactiveList, css:232).
    let label_color = match (n.ty, n.kind) {
        (ch::NodeType::File, Some(kind)) => vcs_color(&t, kind),
        (ch::NodeType::Group, _) if !n.active => t.fg_secondary,
        _ => t.fg_strong,
    };
    let aria_help = match (n.ty, n.kind) {
        (ch::NodeType::File, Some(kind)) => {
            let f = n.files.first().and_then(|&x| p.status.get(x));
            match f.and_then(|f| f.renamed_from.as_ref()) {
                Some(from) => format!("{} (from {from})", kind.label()),
                None => kind.label().to_string(),
            }
        }
        _ => n.label.clone(),
    };
    content = content.child(
        text(n.label.clone())
            .key(format!("commit-label-{i}"))
            .font(if n.ty == ch::NodeType::Group { k.ty.ui_medium } else { k.ty.ui })
            .color(label_color)
            .truncate()
            .help(aria_help)
            .label(n.label.clone()),
    );
    // Group trailing count ("1 file" / "N files", L816; list comment rides as detail L822).
    if n.ty == ch::NodeType::Group {
        let cnt = ch::file_count(n.files.len());
        content = content
            .child(text(cnt.clone()).key(format!("commit-count-{i}")).font(k.ty.small).color(t.fg_subtle).label(cnt));
    }
    // "partial" badge for partially staged files (L817-821).
    if n.ty == ch::NodeType::File
        && n.files.first().copied().and_then(|x| p.status.get(x)).is_some_and(ch::is_partially_staged)
    {
        content = content.child(
            text("partial")
                .key(format!("commit-partial-{i}"))
                .help("Partially staged: only staged hunks are committed")
                .font(k.ty.small)
                .color(t.vcs_modified)
                .label("partial"),
        );
    }
    if let Some(d) = &n.detail {
        content = content.child(
            text(d.clone()).key(format!("commit-detail-{i}")).font(k.ty.small).color(t.fg_subtle).label(d.clone()),
        );
    }
    let key = n.key.clone();
    let key2 = key.clone();
    let key3 = key.clone();
    content = content
        // Single click selects (g07-40; the preview follows in `select`).
        .on_press(move |a: &mut App, tx: &mut rune::Tx| {
            // Hotfix-19 #7: pointer press focuses the tree host (rows aren't focusable) so the
            // selection flips to the active lane, like a real click (hf16 #6 pattern).
            tx.focus(if mode == Mode::Commit { "commit-tree" } else { "local-changes-tree" }, false);
            select(a, &key, false)
        })
        .on_double_press(move |a: &mut App, _tx: &mut rune::Tx| activate(a, &key2, mode))
        .on_secondary_press(move |a: &mut App, p0: rune::PointerPress, _tx: &mut rune::Tx| {
            // Right-click outside the selection replaces it first (Tree.tsx:580-583).
            if !a.commit_panel.selected.iter().any(|x| *x == key3) {
                select(a, &key3, false);
            }
            a.commit_panel.menu_row = i;
            a.commit_panel.menu_at = Some((p0.x, p0.y));
            // listMenu ONLY on a changelist GROUP header row; file/dir rows below one still
            // get the file menu (CommitView.tsx:733-738).
            a.commit_panel.list_menu_id = list_menu_for(&a.commit_panel, &key3);
            a.commit_panel.menu.open();
            a.commit_panel.rev += 1;
        });
    content
}

/// Which context menu a right-clicked row opens: the changelist LIST menu only for a GROUP
/// header row (`type === "group"`, CommitView.tsx:733-738 — file/dir rows under a list still
/// get the FILE menu even though `changelist` tags every descendant, changes.ts:214-220).
pub fn list_menu_for(p: &Panel, key: &str) -> Option<String> {
    let n = node_by_key(p, key)?;
    (n.ty == ch::NodeType::Group).then(|| n.changelist.clone()).flatten()
}

/// aria label of a row: checkbox state rides in the name (g08 [checkbox] aria-label).
fn row_aria(n: &ch::ChangeNode, agg: &ch::Aggregate, mode: Mode) -> String {
    if mode == Mode::Local {
        return n.label.clone();
    }
    let state = if agg.indeterminate {
        "mixed"
    } else if agg.checked {
        "checked"
    } else {
        "unchecked"
    };
    format!("{} {state}", n.label)
}

fn node_aggregate(
    n: &ch::ChangeNode,
    checks: &HashMap<String, ch::CheckState>,
    status: &[FileStatus],
) -> ch::Aggregate {
    let owned: Vec<FileStatus> = n.files.iter().filter_map(|&i| status.get(i).cloned()).collect();
    ch::aggregate_check(&owned, checks)
}

/// The change tree body (ChangesTree render, CommitView.tsx:664-827): role=tree,
/// aria-label "Changes", the keyboard block (665-701), "No local changes" empty line
/// (743-747), the context + View Options overlays (pointer `.at` + build_overlay, W4 lesson).
pub fn tree_body(s: &App, k: &Kit, layer: &mut Vec<El>, mode: Mode) -> El {
    let p = &s.commit_panel;
    let rows: Vec<(ch::ChangeNode, usize)> =
        if p.built_for == p.rev { p.rows_cache.clone() } else { visible_rows(&roots_for(s), &p.collapsed) };
    let mut el = col()
        .key(if mode == Mode::Commit { "commit-tree" } else { "local-changes-tree" })
        .role("tree")
        .label("Changes")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(0.0)
        .tab_index(0)
        .focusable(true)
        .scroll(ScrollSpec::default())
        .on_key(move |a: &mut App, ev: &KeyEvent, tx: &mut rune::Tx| tree_key(a, ev, mode, tx))
        // Hotfix-19 #7 (STATE row #7): mirror `.tree:focus-within` (Tree.module.css:76-78).
        .on_focus_within_change(|a: &mut App, within: bool, _tx: &mut rune::Tx| {
            a.commit_panel.focus_within = within;
        });
    if rows.is_empty() {
        el = el.child(
            text("No local changes")
                .key(if mode == Mode::Commit { "commit-tree-empty" } else { "local-changes-empty" })
                .font(k.ty.ui)
                .color(theme::tokens().fg_subtle)
                .pl(12.0)
                .pt(8.0),
        );
    }
    for (i, (n, depth)) in rows.iter().enumerate() {
        el = el.child(change_row(s, k, i, n, *depth, mode));
    }
    // Context menu over the owning row (file or changelist-header variant).
    if p.menu.is_open() {
        let entries = match &p.list_menu_id {
            Some(id) => {
                let count = p.rows_cache.get(p.menu_row).map(|(n, _)| n.files.len()).unwrap_or(0);
                let active = p.lists.active == *id;
                list_menu(s, id, active, count)
            }
            None => file_menu(s, mode),
        };
        let (x, y) = p.menu_at.unwrap_or((200.0, 200.0));
        crate::menu::arm_menu(
            s,
            if mode == Mode::Commit { "commit-tree-menu" } else { "local-changes-menu" },
            Menu::new(if mode == Mode::Commit { "commit-tree-menu" } else { "local-changes-menu" }).selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Changes")
                .open_state(&p.menu, |a: &mut App| &mut a.commit_panel.menu)
                .at(x, y)
                .min_width(260.0),
            entries,
        )
        .build_overlay(k, layer);
    }
    // View Options popup (eye button).
    if p.view_menu.is_open() {
        let (x, y) = p.view_at.unwrap_or((300.0, 120.0));
        crate::menu::arm_menu(
            s,
            "commit-view-menu",
            Menu::new("commit-view-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("View Options")
                .open_state(&p.view_menu, |a: &mut App| &mut a.commit_panel.view_menu)
                .at(x, y)
                .min_width(220.0),
            view_entries(s, mode),
        )
        .build_overlay(k, layer);
    }
    el
}

/// Tree keyboard (CommitView.tsx:665-701): Space toggles inclusion (checkboxes ONLY —
/// NOT in the Local Changes tab), Delete/Backspace deletes the selected changelist (group
/// row) or runs Delete… on files present on disk, F4 opens, Ctrl+C/Shift+C copy, Enter
/// activates, arrows move the lead row (Tree.tsx:484-577).
pub fn tree_key(s: &mut App, ev: &KeyEvent, mode: Mode, tx: &mut rune::Tx) -> bool {
    let m = ev.mods;
    let keys = s.commit_panel.selected.clone();
    match &ev.key {
        Key::Text(t) if t == " " && !m.cmd && !m.ctrl && mode == Mode::Commit => {
            if !keys.is_empty() {
                toggle_inclusion(s, &keys);
                return true;
            }
            false
        }
        Key::Enter => {
            if let Some(lead) = s.commit_panel.lead.clone() {
                activate(s, &lead, mode);
                return true;
            }
            false
        }
        Key::Delete | Key::Backspace if !m.cmd => {
            // Group row with a changelist → delete it; file/dir rows → Delete… on files
            // that exist on disk (L672-684).
            let node = s
                .commit_panel
                .lead
                .clone()
                .and_then(|k| node_by_key(&s.commit_panel, &k))
                .map(|n| (n.changelist.clone(), n.ty));
            match node {
                Some((Some(id), ch::NodeType::Group)) => {
                    delete_changelist(s, &id);
                    true
                }
                Some((_, ty)) if ty != ch::NodeType::Group => {
                    let refs: Vec<&FileStatus> = selected_files(s).iter().map(|&i| &s.commit_panel.status[i]).collect();
                    let dels = ch::deletable_files(&refs);
                    if !dels.is_empty() {
                        delete_files_confirm(s, dels);
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            }
        }
        Key::Function(4) => {
            // F4 = Jump to Source (L685-690).
            let path =
                s.commit_panel.lead.clone().and_then(|k| node_by_key(&s.commit_panel, &k)).and_then(|n| n.path.clone());
            if let Some(p0) = path {
                open_editor(s, &p0, false, true);
                return true;
            }
            false
        }
        Key::Text(t) if m.cmd && t == "c" => {
            // Ctrl+C copies the file NAMES, Ctrl+Shift+C the ABSOLUTE paths (L692-699).
            let files = selection_paths(s);
            if m.shift {
                tx.copy(files.join("\n"));
            } else {
                tx.copy(files.iter().map(|p| ch::base_name(p)).collect::<Vec<_>>().join("\n"));
            }
            true
        }
        Key::Down | Key::Up => {
            let dir = if matches!(ev.key, Key::Down) { 1 } else { -1 };
            let len = s.commit_panel.rows_cache.len();
            if len == 0 {
                return false;
            }
            let next = (s.commit_panel.row as i64 + dir).clamp(0, len as i64 - 1) as usize;
            if let Some((n, _)) = s.commit_panel.rows_cache.get(next) {
                let key = n.key.clone();
                select(s, &key, m.shift);
                return true;
            }
            false
        }
        Key::Right => {
            // Expand the focused row (Tree.tsx keyboard model).
            if let Some(lead) = s.commit_panel.lead.clone()
                && s.commit_panel.collapsed.iter().any(|c| *c == lead)
            {
                toggle_expand(s, &lead);
                return true;
            }
            false
        }
        Key::Left => {
            if let Some(lead) = s.commit_panel.lead.clone()
                && !s.commit_panel.collapsed.iter().any(|c| *c == lead)
            {
                toggle_expand(s, &lead);
                return true;
            }
            false
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// CommitPanel: the message field + buttons (CommitView.tsx:917-1131)

/// The bar above the textarea (commitBar L953-987, css 103-115: 32px, gap 4, pad 0 6 0 12):
/// [Amend][history button][grow][subject counter].
fn commit_bar(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let p = &s.commit_panel;
    let amend = row()
        .key("commit-amend")
        .role("checkbox")
        .label("Amend")
        .help("Amend")
        .checked(p.amend)
        .gap(6.0)
        .items_center()
        .h(20.0)
        .shrink()
        .child(glyph(&icons::CHECK, 14.0).color(if p.amend { t.accent } else { t.fg_faint }))
        .child(text("Amend").font(k.ty.ui).color(t.fg_strong).label("Amend"))
        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
            let on = !a.commit_panel.amend;
            set_amend(a, on);
        });
    let hist_enabled = !p.history.is_empty();
    let history = row()
        .key("commit-history-button")
        .role("button")
        .label("Commit Message History (Ctrl+M)")
        .help("Commit Message History")
        .aria_disabled(!hist_enabled)
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(&icons::HISTORY, 14.0).color(if hist_enabled { t.fg_muted } else { t.fg_faint }))
        .hover(t.bg_toolbar_hover)
        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
            if a.commit_panel.history.is_empty() {
                return;
            }
            a.commit_panel.history_at = Some((240.0, 620.0));
            a.commit_panel.history_menu.open();
            a.commit_panel.rev += 1;
        });
    // Subject counter (L982-986): ONLY when limitSubject && first line > subjectLimit.
    let first = p.message.text.split('\n').next().unwrap_or("").to_string();
    let counter = (s.settings.vcs.commit.limit_subject
        && first.chars().count() > s.settings.vcs.commit.subject_limit as usize)
        .then(|| {
            text(format!("{}/{}", first.chars().count(), s.settings.vcs.commit.subject_limit))
                .key("commit-subject-counter")
                .help("Subject line length")
                .font(k.ty.small)
                .color(t.fg_faint)
        });
    let mut bar = row().key("commit-bar").h(32.0).shrink().gap(4.0).pl(12.0).pr(6.0).items_center();
    bar = bar.child(amend).child(history);
    bar = bar.child(row().key("commit-bar-grow").grow(1.0).min_w(0.0));
    if let Some(c) = counter {
        bar = bar.child(c);
    }
    bar
}

/// The message field + the inspections/alerts under it (CommitMessageField, L988-1047).
fn message_field(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let p = &s.commit_panel;
    let area = TextArea::new(&p.message)
        .label("Commit message")
        .placeholder("Commit Message")
        .width(None)
        .rows(4)
        .plain()
        .return_inserts_newline(true)
        .invalid(p.empty_error)
        .on_edit(|a: &mut App| &mut a.commit_panel.message)
        // Any edit clears the empty-message error (L1005), and the failed-checks block too:
        // "The failed checks concern what was about to be committed: editing it dismisses
        // them" (CommitView.tsx:925-928 useEffect on [message, amend, included]).
        .on_change(|a: &mut App, _tx: &mut rune::Tx| message_edited(a))
        // Any edit clears the empty-message error (L1005); bare Enter = newline, the
        // commit chords are previewed here (L1008-1015).
        .on_key_preview(|a: &mut App, ev: &KeyEvent, tx: &mut rune::Tx| {
            if matches!(ev.key, Key::Enter) && (ev.mods.cmd || ev.mods.ctrl) {
                run_commit(a, ev.mods.alt);
                return true;
            }
            if matches!(ev.key, Key::Escape) {
                tx.focus("commit-tree", false);
                return true;
            }
            false
        })
        .build(k)
        .key("commit-message");
    let mut col = col().key("commit-message-col").gap(2.0).shrink().child(commit_bar(s, k)).child(area);
    // Empty-message inline alert (role=alert, L1017-1021): "Specify commit message".
    if p.empty_error {
        let msg = ch::specify_commit_message();
        col = col.child(
            text(msg.to_string())
                .key("commit-empty-alert")
                .role("alert")
                .font(k.ty.small)
                .color(t.danger)
                .label(msg.to_string()),
        );
    }
    // Message inspections (role=status, joined " · ", subject-length suppressed → counter;
    // L1022-1026 + 946).
    let cfg = ch::Inspect {
        blank_line_after_subject: s.settings.vcs.commit.blank_line_after_subject,
        limit_subject: s.settings.vcs.commit.limit_subject,
        subject_limit: s.settings.vcs.commit.subject_limit as usize,
        limit_body: s.settings.vcs.commit.limit_body,
        body_limit: s.settings.vcs.commit.body_limit as usize,
    };
    let problems: Vec<String> =
        ch::message_problems(&p.message.text, cfg).into_iter().filter(|x| !x.starts_with("Subject line")).collect();
    if !problems.is_empty() {
        let joined = problems.join(" \u{b7} ");
        col = col.child(
            text(joined.clone())
                .key("commit-inspections")
                .role("status")
                .font(k.ty.small)
                .color(t.fg_faint)
                .label(joined),
        );
    }
    // Failed before-commit checks (role=alert with the warning glyph, L1027-1047): wired;
    // the shell's check engine produces no problems (W11/W15) so the block stays empty.
    if !p.check_problems.is_empty() {
        let joined = p.check_problems.join(" \u{b7} ");
        col = col.child(
            row()
                .key("commit-check-problems")
                .role("alert")
                .gap(6.0)
                .items_center()
                .child(glyph(&icons::WARNING, 14.0).color(t.warning))
                .child(text(joined.clone()).font(k.ty.small).color(t.fg_secondary).label(joined)),
        );
    }
    // Commit Message History popup (L965-979): rows = first line sliced to 80 chars;
    // picking writes the FULL message and focuses the field. Empty history → no rows and
    // the button is disabled (L960).
    if p.history_menu.is_open() {
        let items: Vec<MenuEntry> = p
            .history
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let label = ch::history_label(m);
                MenuEntry::item(MenuItem::new(label.clone()).key(format!("commit-history-{i}")).on_select(
                    move |a: &mut App| {
                        a.commit_panel.history_menu.close();
                        apply_history(a, i);
                    },
                ))
            })
            .collect();
        let (x, y) = p.history_at.unwrap_or((240.0, 620.0));
        crate::menu::arm_menu(
            s,
            "commit-history-menu",
            Menu::new("commit-history-menu").selected_fill(crate::theme::tokens().bg_tree_selected)
                .label("Recent commit messages")
                .open_state(&p.history_menu, |a: &mut App| &mut a.commit_panel.history_menu)
                .at(x, y)
                .min_width(320.0),
            items,
        )
        .build_overlay(k, layer);
    }
    col
}

/// The button row (commitActions, L1090-1128, css 157-176):
/// [Commit][Commit and Push…][grow][gear]. "Commit and Rebase" needs the Log Fixup…
/// target (W9; absent here — NOTE g08-68).
fn commit_buttons(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = theme::tokens();
    let p = &s.commit_panel;
    let included = included_count(s);
    let merging = p.branch_operation.as_deref() == Some("merge");
    let can = ch::can_commit(included, p.amend, merging, p.busy);
    let label = ch::commit_label(p.amend, !p.check_problems.is_empty());
    let commit = theme::dialog_button(label)
        .variant(ButtonVariant::Submit)
        .disabled(!can)
        .on_press(|a: &mut App| run_commit(a, false))
        .build(k)
        .key("commit-button")
        .help("\u{2318}\u{21A9}")
        .label(label.to_string());
    let push_label = ch::commit_and_push_label(p.amend);
    // remoteBusy (CommitView.tsx:1108): any running engine job disables it (app.rs flag).
    let remote_busy = s.commit_remote_busy;
    let push = theme::dialog_button(push_label)
        .variant(ButtonVariant::Ghost)
        .disabled(!can || remote_busy)
        .on_press(|a: &mut App| run_commit(a, true))
        .build(k)
        .key("commit-push-button")
        .help("\u{2325}\u{2318}\u{21A9}")
        .label(push_label.to_string())
        // .pushButton { flex: 0 1 auto; min-width: 0 } (CommitView.module.css:166-169): the
        // push label truncates in narrow panes so the gear row NEVER overflows out of reach.
        .shrink()
        .min_w(0.0);
    let gear = row()
        .key("commit-options-gear")
        .role("button")
        .label("Commit Options")
        .help("Commit Options")
        .w(20.0)
        .h(20.0)
        .shrink()
        .radius(4.0)
        .center()
        .child(glyph(&icons::SETTINGS, 14.0).color(t.fg_muted))
        .hover(t.bg_toolbar_hover)
        .on_press(|a: &mut App, _tx: &mut rune::Tx| {
            a.commit_panel.options_at = Some((560.0, 700.0));
            a.commit_panel.options_open = !a.commit_panel.options_open;
            a.commit_panel.rev += 1;
        });
    if p.options_open {
        options_popup(s, k, layer);
    }
    row()
        .key("commit-actions")
        .gap(8.0)
        .pl(10.0)
        .pr(6.0)
        .pt(8.0)
        .pb(10.0)
        .items_center()
        .child(commit)
        .child(push)
        // The grow spacer must have NO width basis (`.hint{margin-left:auto}` in the
        // reference): w_full here squeezed the gear to 0 width in the 240px pane.
        .child(row().key("commit-actions-grow").grow(1.0).min_w(0.0))
        .child(gear)
}

/// One popup checkbox row (optRow, css:115).
fn opt_checkbox(key: &str, label: &str, on: bool, run: fn(&mut App), k: &Kit) -> El {
    let t = theme::tokens();
    row()
        .key(key)
        .role("checkbox")
        .label(label.to_string())
        .checked(on)
        .gap(6.0)
        .items_center()
        .h(20.0)
        .shrink()
        .child(glyph(&icons::CHECK, 14.0).color(if on { t.accent } else { t.fg_faint }))
        .child(text(label.to_string()).font(k.ty.ui).color(t.fg_strong).label(label.to_string()))
        .on_press(move |a: &mut App, _tx: &mut rune::Tx| run(a))
}

fn opt_signoff(a: &mut App) {
    a.commit_panel.sign_off = !a.commit_panel.sign_off;
    save_state(a);
    a.commit_panel.rev += 1;
}
fn opt_hooks(a: &mut App) {
    a.commit_panel.run_hooks = !a.commit_panel.run_hooks;
    save_state(a);
    a.commit_panel.rev += 1;
}
fn opt_reformat(a: &mut App) {
    let on = !a.settings.vcs.commit.reformat;
    set_check_setting(a, "reformat", on);
}
fn opt_optimize(a: &mut App) {
    let on = !a.settings.vcs.commit.optimize_imports;
    set_check_setting(a, "optimizeImports", on);
}
fn opt_cleanup(a: &mut App) {
    let on = !a.settings.vcs.commit.cleanup;
    set_check_setting(a, "cleanup", on);
}
fn opt_analyze(a: &mut App) {
    let on = !a.settings.vcs.commit.analyze_code;
    set_check_setting(a, "analyzeCode", on);
}
fn opt_todo(a: &mut App) {
    let on = !a.settings.vcs.commit.check_todo;
    set_check_setting(a, "checkTodo", on);
}
fn opt_close(a: &mut App) {
    a.commit_panel.options_open = false;
    a.commit_panel.rev += 1;
}

/// The Commit Options popup (CommitOptions.tsx:61-134): sections Git (Author + Sign-off),
/// Commit Checks (Reformat / Optimize imports / Cleanup / Run Git hooks), Advanced Commit
/// Checks (Analyze code / Check TODO). width 340, top-start placement; a keyed overlay box
/// stands in for the kit Popup primitive (the W4 status-menu pattern).
fn options_popup(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let t = theme::tokens();
    let p = &s.commit_panel;
    let (x, y) = p.options_at.unwrap_or((560.0, 700.0));
    let author = row()
        .key("commit-opt-author-row")
        .gap(8.0)
        .items_center()
        .child(text("Author:").font(k.ty.ui).color(t.fg_muted).label("Author:"))
        .child(
            TextInput::new(&p.author)
                .label("Author")
                .description("Name <email>; empty uses the configured Git user")
                .plain()
                .width(None)
                .on_edit(|a: &mut App| &mut a.commit_panel.author)
                .build(k)
                .key("commit-opt-author"),
        );
    let c = &s.settings.vcs.commit;
    let col_el = col()
        .key("commit-options-card")
        .role("dialog")
        .label("Commit Options")
        .w(340.0)
        .shrink()
        .gap(6.0)
        .pl(16.0)
        .pr(16.0)
        .pt(4.0)
        .pb(12.0)
        .radius(theme::radius_popup())
        .fill(t.bg_popup)
        .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
        .child(text("Git").key("commit-opt-title-git").font(k.ty.ui_medium).color(t.fg_strong).label("Git"))
        .child(author)
        .child(opt_checkbox("commit-opt-signoff", "Sign-off commit", p.sign_off, opt_signoff, k))
        .child(
            text("Commit Checks")
                .key("commit-opt-title-checks")
                .font(k.ty.ui_medium)
                .color(t.fg_strong)
                .label("Commit Checks"),
        )
        .child(opt_checkbox("commit-opt-reformat", "Reformat code", c.reformat, opt_reformat, k))
        .child(opt_checkbox("commit-opt-optimize", "Optimize imports", c.optimize_imports, opt_optimize, k))
        .child(opt_checkbox("commit-opt-cleanup", "Cleanup", c.cleanup, opt_cleanup, k))
        .child(opt_checkbox("commit-opt-hooks", "Run Git hooks", p.run_hooks, opt_hooks, k))
        .child(
            text("Advanced Commit Checks")
                .key("commit-opt-title-advanced")
                .font(k.ty.ui_medium)
                .color(t.fg_strong)
                .label("Advanced Commit Checks"),
        )
        .child(opt_checkbox("commit-opt-analyze", "Analyze code", c.analyze_code, opt_analyze, k))
        // "Check TODO" carries the inline Configure link (CommitOptions.tsx:52-58 + 95-107):
        // a button row running action file.settings (the shell's W15 settings stub notes it).
        .child(
            row()
                .key("commit-opt-todo-row")
                .gap(8.0)
                .items_center()
                .child(opt_checkbox("commit-opt-todo", "Check TODO", c.check_todo, opt_todo, k))
                .child(
                    row()
                        .key("commit-opt-configure")
                        .role("button")
                        .label("Configure")
                        .help("Configure")
                        .shrink()
                        .child(text("Configure").font(k.ty.small).color(t.accent).label("Configure"))
                        .on_press(|a: &mut App, tx: &mut rune::Tx| {
                            crate::app::dispatch(a, "file.settings", tx);
                        }),
                ),
        )
        .child(
            theme::dialog_button("Close")
                .variant(ButtonVariant::Ghost)
                .on_press(opt_close)
                .build(k)
                .key("commit-options-close"),
        );
    // IDEA opens the options WITHOUT focusing the Author field (L130): no autofocus here.
    layer.push(col().key("commit-options-anchor").absolute(x, y).w_full().h_full().child(col_el).on_press(
        |a: &mut App, _tx: &mut rune::Tx| {
            a.commit_panel.options_open = false;
            a.commit_panel.rev += 1;
        },
    ));
}

// ---------------------------------------------------------------------------
// dialogs (Rollback Changes / changelist prompts / Delete confirms)

/// The shared modal card shell (dialogs.tsx Dialog via the W3 delete-confirm pattern:
/// title + body + buttons over a scrim; backdrop click closes).
fn dialog_card(key: &str, title: &str, children: Vec<El>, k: &Kit, close: fn(&mut App)) -> El {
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
                .w(460.0)
                .shrink()
                .gap(12.0)
                .padding(16.0)
                // Hotfix-14 AUDIT #10: dialog card → --radius-dialog 10 (tokens.css:270).
                .radius(theme::radius_dialog())
                .fill(t.bg_popup)
                .border_sides([1.0, 1.0, 1.0, 1.0], t.border_strong)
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

fn rb_close(a: &mut App) {
    a.commit_panel.rollback = None;
    a.commit_panel.rev += 1;
}
fn cl_close(a: &mut App) {
    a.commit_panel.cl_prompt = None;
    a.commit_panel.rev += 1;
}
fn mv_close(a: &mut App) {
    a.commit_panel.move_dialog = None;
    a.commit_panel.rev += 1;
}
fn dl_close(a: &mut App) {
    a.commit_panel.delete_list = None;
    a.commit_panel.rev += 1;
}
fn df_close(a: &mut App) {
    a.commit_panel.delete_files = None;
    a.commit_panel.rev += 1;
}
fn cl_ok(a: &mut App) {
    cl_prompt_run(a);
}
fn mv_ok(a: &mut App) {
    move_run(a);
}
fn dl_ok(a: &mut App) {
    delete_list_run(a);
}
fn df_ok(a: &mut App) {
    delete_files_run(a);
}
fn rb_ok(a: &mut App) {
    rollback_run(a);
}
fn cl_toggle_active(a: &mut App) {
    if let Some(pp) = a.commit_panel.cl_prompt.as_mut() {
        pp.set_active = !pp.set_active;
    }
    a.commit_panel.rev += 1;
}
fn mv_toggle_existing(a: &mut App) {
    if let Some(mm) = a.commit_panel.move_dialog.as_mut() {
        mm.mode = if mm.mode == "existing" { "new" } else { "existing" };
    }
    a.commit_panel.rev += 1;
}
fn mv_toggle_new(a: &mut App) {
    if let Some(mm) = a.commit_panel.move_dialog.as_mut() {
        mm.mode = if mm.mode == "new" { "existing" } else { "new" };
    }
    a.commit_panel.rev += 1;
}
fn dlg_toggle_delete_added(a: &mut App) {
    if let Some(d) = a.commit_panel.rollback.as_mut() {
        d.delete_added = !d.delete_added;
    }
    a.commit_panel.rev += 1;
}

/// The Rollback Changes dialog (changeOps.tsx:207-277): title, the "{selected} of {total}
/// file(s) will be reverted…" line, per-file checkboxes, the footer checkbox when any file
/// is staged-added, [Rollback][Cancel].
pub fn rollback_card(s: &App, k: &Kit) -> Option<El> {
    let dlg = s.commit_panel.rollback.as_ref()?;
    let t = theme::tokens();
    let total = dlg.files.len();
    let selected = dlg.selected.len();
    let body = ch::rollback_message(selected, total);
    let has_added =
        dlg.files.iter().any(|&i| s.commit_panel.status.get(i).is_some_and(|f| f.staged == Some(ChangeKind::Added)));
    let mut list = col()
        .key("rollback-files")
        .role("group")
        .label("Files to roll back")
        .gap(2.0)
        .max_h(240.0)
        .scroll(ScrollSpec::default());
    for &i in &dlg.files {
        let Some(f) = s.commit_panel.status.get(i) else { continue };
        let path = ch::fpath(f);
        let name = ch::base_name(&path).to_string();
        let rel = ch::rel_to(&s.root_path, ch::strip_slash(&path));
        let dir = ch::dir_name(&rel);
        let kind = tree::effective_kind(f.staged, f.unstaged);
        let checked = dlg.selected.contains(&i);
        list = list.child(
            row()
                .key(format!("rollback-file-{i}"))
                .gap(6.0)
                .items_center()
                .h(20.0)
                .shrink()
                .child(
                    row()
                        .key(format!("rollback-check-{i}"))
                        .role("checkbox")
                        .label(format!("Include {name}"))
                        .checked(checked)
                        .w(14.0)
                        .h(14.0)
                        .shrink()
                        .radius(3.0)
                        .center()
                        .fill(if checked { t.accent } else { t.bg_input })
                        .border_sides([1.0, 1.0, 1.0, 1.0], if checked { t.accent } else { t.border_strong })
                        .child(if checked {
                            glyph(&icons::CHECK, 10.0).color(t.fg_button_primary)
                        } else {
                            row().key(format!("rollback-check-none-{i}")).w(0.0).h(0.0).shrink()
                        })
                        .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                            let Some(d) = a.commit_panel.rollback.as_mut() else { return };
                            if !d.selected.remove(&i) {
                                d.selected.insert(i);
                            }
                            a.commit_panel.rev += 1;
                        }),
                )
                .child(
                    text(name.clone()).font(k.ty.ui).color(kind.map_or(t.fg_strong, |x| vcs_color(&t, x))).label(name),
                )
                .child(text(dir.clone()).font(k.ty.small).color(t.fg_subtle).label(dir)),
        );
    }
    let footer = has_added.then(|| {
        row()
            .key("rollback-delete-added")
            .role("checkbox")
            .label("Delete local copies of added files")
            .checked(dlg.delete_added)
            .gap(6.0)
            .items_center()
            .h(20.0)
            .shrink()
            .child(glyph(&icons::CHECK, 14.0).color(if dlg.delete_added { t.accent } else { t.fg_faint }))
            .child(
                text("Delete local copies of added files")
                    .font(k.ty.ui)
                    .color(t.fg_strong)
                    .label("Delete local copies of added files"),
            )
            .on_press(dlg_toggle_delete_added)
    });
    let mut bottom = row().gap(8.0).items_center();
    if let Some(f) = footer {
        bottom = bottom.child(f).child(row().key("rollback-footer-grow").grow(1.0).w_full());
    }
    // Windows dialog order: the default button first (orderDialogButtons, ui/Dialog.tsx).
    bottom = bottom
        .child(
            theme::dialog_button("Rollback")
                .variant(ButtonVariant::Submit)
                .disabled(selected == 0)
                .on_press(rb_ok)
                .build(k)
                .key("rollback-run"),
        )
        .child(
            theme::dialog_button("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(rb_close)
                .build(k)
                .key("rollback-cancel"),
        );
    Some(dialog_card(
        "rollback-dialog",
        "Rollback Changes",
        vec![text(body.clone()).key("rollback-message").font(k.ty.ui).color(t.fg_strong).label(body), list, bottom],
        k,
        rb_close,
    ))
}

/// The New / Edit Changelist dialog (changelistsUi.tsx:32-146): Name (validated), Comment,
/// Set active, [OK][Cancel].
pub fn changelist_card(s: &App, k: &Kit) -> Option<El> {
    let pr = s.commit_panel.cl_prompt.as_ref()?;
    let t = theme::tokens();
    let title = if pr.id.is_some() { "Edit Changelist" } else { "New Changelist" };
    // Reference validation (changelistsUi.tsx:80-105): the error COMPUTES live
    // (`validateListName(state, value.name)`), the OK button disables on it, but the inline
    // line only renders once a name was typed (`{value.name && error && ...}`).
    let live = ch::validate_list_name(&s.commit_panel.lists, &pr.name.text, pr.id.as_deref());
    let valid = live.is_none();
    let shown = pr.error.clone().or_else(|| live.filter(|_| !pr.name.text.trim().is_empty()));
    let mut children = vec![
        row()
            .key("cl-name-row")
            .gap(8.0)
            .items_center()
            .child(text("Name:").font(k.ty.ui).color(t.fg_muted).label("Name:"))
            .child(
                TextInput::new(&pr.name)
                    .label("Changelist name")
                    .placeholder("Changelist name")
                    // data-autofocus on the name field (ChangelistForm, L43).
                    .autofocus()
                    .plain()
                    .width(None)
                    .invalid(shown.is_some())
                    .on_edit(|a: &mut App| match &mut a.commit_panel.cl_prompt {
                        Some(pp) => {
                            pp.error = None;
                            &mut pp.name
                        }
                        None => &mut a.search,
                    })
                    .build(k)
                    .key("cl-name"),
            ),
        row()
            .key("cl-comment-row")
            .gap(8.0)
            .items_center()
            .child(text("Comment:").font(k.ty.ui).color(t.fg_muted).label("Comment:"))
            .child(
                TextArea::new(&pr.comment)
                    .label("Changelist comment")
                    .plain()
                    .rows(2)
                    .width(None)
                    .on_edit(|a: &mut App| match &mut a.commit_panel.cl_prompt {
                        Some(pp) => &mut pp.comment,
                        None => &mut a.search,
                    })
                    .build(k)
                    .key("cl-comment"),
            ),
        opt_checkbox("cl-set-active", "Set active", pr.set_active, cl_toggle_active, k),
    ];
    if let Some(err) = &shown {
        children
            .push(text(err.clone()).key("cl-error").role("alert").font(k.ty.small).color(t.danger).label(err.clone()));
    }
    children.push(
        row()
            .gap(8.0)
            .justify_end()
            .child(
                theme::dialog_button("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_press(cl_close)
                    .build(k)
                    .key("cl-cancel"),
            )
            .child(
                theme::dialog_button("OK")
                    .variant(ButtonVariant::Submit)
                    .disabled(!valid)
                    .on_press(cl_ok)
                    .build(k)
                    .key("cl-ok"),
            ),
    );
    Some(dialog_card("changelist-dialog", title, children, k, cl_close))
}

/// The Move-to-Changelist dialog (changelistsUi.tsx:246-326): hint count, Existing/New
/// radios + target list, new-list form, [OK][Cancel].
pub fn move_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.commit_panel.move_dialog.as_ref()?;
    let t = theme::tokens();
    let hint = ch::file_count(d.paths.len());
    let mut select_row =
        col().key("move-existing-select").role("listbox").label("Existing changelist").gap(2.0).shrink();
    for l in &s.commit_panel.lists.lists {
        let id = l.id.clone();
        let label = if l.id == s.commit_panel.lists.active { format!("{} (active)", l.name) } else { l.name.clone() };
        let chosen = d.mode == "existing" && d.target == id;
        select_row = select_row.child(
            row()
                .key(format!("move-target-{id}"))
                .role("option")
                .label(label.clone())
                .a11y_selected(chosen)
                .gap(6.0)
                .items_center()
                .h(20.0)
                .shrink()
                .child(glyph(&icons::CHECK, 12.0).color(if chosen { t.accent } else { rune::Color::TRANSPARENT }))
                .child(text(label.clone()).font(k.ty.ui).color(t.fg_strong).label(label))
                .on_press(move |a: &mut App, _tx: &mut rune::Tx| {
                    if let Some(mm) = a.commit_panel.move_dialog.as_mut() {
                        mm.mode = "existing";
                        mm.target = id.clone();
                    }
                    a.commit_panel.rev += 1;
                }),
        );
    }
    let mut children = vec![
        text(hint.clone()).key("move-hint").font(k.ty.small).color(t.fg_subtle).label(hint),
        opt_checkbox("move-mode-existing", "Existing changelist:", d.mode == "existing", mv_toggle_existing, k),
        select_row,
        opt_checkbox("move-mode-new", "New changelist:", d.mode == "new", mv_toggle_new, k),
    ];
    if d.mode == "new" {
        children.push(
            row()
                .key("move-name-row")
                .gap(8.0)
                .items_center()
                .child(text("Name:").font(k.ty.ui).color(t.fg_muted).label("Name:"))
                .child(
                    TextInput::new(&d.name)
                        .label("Changelist name")
                        .plain()
                        .width(None)
                        .invalid(d.error.is_some())
                        .on_edit(|a: &mut App| match &mut a.commit_panel.move_dialog {
                            Some(mm) => &mut mm.name,
                            None => &mut a.search,
                        })
                        .build(k)
                        .key("move-name"),
                ),
        );
        if let Some(err) = &d.error {
            children.push(
                text(err.clone()).key("move-error").role("alert").font(k.ty.small).color(t.danger).label(err.clone()),
            );
        }
    }
    children.push(
        row()
            .gap(8.0)
            .justify_end()
            .child(
                theme::dialog_button("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_press(mv_close)
                    .build(k)
                    .key("move-cancel"),
            )
            .child(theme::dialog_button("OK").variant(ButtonVariant::Submit).on_press(mv_ok).build(k).key("move-ok")),
    );
    Some(dialog_card("move-dialog", "Move Changes to Another Changelist", children, k, mv_close))
}

/// The Delete Changelist danger confirm (changelistsUi.tsx:161-173).
pub fn delete_list_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.commit_panel.delete_list.as_ref()?;
    let t = theme::tokens();
    let message = d.message.clone();
    Some(dialog_card(
        "delete-list-dialog",
        "Delete Changelist",
        vec![
            text(message.clone()).key("delete-list-message").font(k.ty.ui).color(t.fg_strong).label(message),
            row()
                .gap(8.0)
                .justify_end()
                .child(
                    theme::dialog_button("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_press(dl_close)
                        .build(k)
                        .key("delete-list-cancel"),
                )
                .child(
                    theme::dialog_button("Delete")
                        .variant(ButtonVariant::Danger)
                        .on_press(dl_ok)
                        .build(k)
                        .key("delete-list-delete"),
                ),
        ],
        k,
        dl_close,
    ))
}

/// The Delete… confirm (changeOps.tsx:123-147): "Delete 'x'?" / "Delete N items?" +
/// "Items are moved to the Trash.", buttons Delete/Cancel, danger tone.
pub fn delete_files_card(s: &App, k: &Kit) -> Option<El> {
    let d = s.commit_panel.delete_files.as_ref()?;
    let t = theme::tokens();
    let question = if d.names.len() == 1 {
        format!("Delete '{}'?", d.names[0])
    } else {
        format!("Delete {} items?", d.names.len())
    };
    let body = format!("{question} Items are moved to the Trash.");
    Some(dialog_card(
        "delete-files-dialog",
        "Delete",
        vec![
            text(body.clone()).key("delete-files-message").font(k.ty.ui).color(t.fg_strong).label(body),
            row()
                .gap(8.0)
                .justify_end()
                .child(
                    theme::dialog_button("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .on_press(df_close)
                        .build(k)
                        .key("delete-files-cancel"),
                )
                .child(
                    theme::dialog_button("Delete")
                        .variant(ButtonVariant::Danger)
                        .on_press(df_ok)
                        .build(k)
                        .key("delete-files-delete"),
                ),
        ],
        k,
        df_close,
    ))
}

// ---------------------------------------------------------------------------
// The two panels (CommitToolWindow 156-170 + LocalChangesView 471-496)

/// The Commit tool window body (mode="commit", ChangesPanel 431-465): left split pane
/// (tree 62% over CommitPanel 38%) + optional preview (commitDiffPreview default false).
pub fn commit_body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    if !s.engine.is_git() {
        // EmptyState icon="commit" title "Version control is not configured" body
        // "Open a Git repository to commit changes." (CommitView.tsx:163-168).
        let t = theme::tokens();
        return col()
            .key("tw-commit-empty")
            .role("region")
            .label("Commit")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .gap(6.0)
            .child(glyph(&icons::TW_COMMIT, 24.0).color(t.fg_muted))
            .child(
                text("Version control is not configured")
                    .key("tw-commit-empty-title")
                    .font(k.ty.ui_medium)
                    .color(t.fg_strong)
                    .label("Version control is not configured"),
            )
            .child(
                text("Open a Git repository to commit changes.")
                    .key("tw-commit-empty-body")
                    .font(k.ty.ui)
                    .color(t.fg_subtle)
                    .label("Open a Git repository to commit changes."),
            );
    }
    let left = col()
        .key("commit-left")
        .grow(62.0)
        .min_h(0.0)
        .min_w(0.0)
        .child(toolbar(s, Mode::Commit))
        // W10 (g14 [banner]): OperationBanner above the changes (CommitView.tsx:664).
        .children(crate::conflict::banner_el(s, k, "commit").into_iter())
        .child(tree_body(s, k, layer, Mode::Commit))
        .child(message_field(s, k, layer))
        .child(commit_buttons(s, k, layer));
    // W9 (g11 [tab] row 38): the Commit window's content tabs — "stashes" swaps the tree
    // column for the StashesPanel (CommitView.tsx:135-171 uncombined layout).
    if s.commit_panel.tab == "stashes" {
        let mut split = row().key("commit-split").grow(1.0).min_h(0.0).w_full();
        split = split.child(
            col().key("commit-stashes").grow(1.0).min_w(0.0).min_h(0.0).child(crate::stash::stash_body(s, k, layer)),
        );
        return split;
    }
    if s.commit_panel.tab == "shelf" {
        return col().key("commit-split").grow(1.0).min_h(0.0).w_full().child(placeholder_pane(
            s,
            k,
            "commit-shelf",
            "Shelf arrives with W13",
        ));
    }
    let mut split = row().key("commit-split").grow(1.0).min_h(0.0).w_full();
    split = split.child(left);
    if s.commit_panel.commit_diff_preview {
        split = split.child(preview_pane(s, k, "commit-preview", layer));
    }
    split
}

/// The Git window's Local Changes tab (LocalChangesView 471-496): tree + side preview
/// (diffPreview default true). No checkboxes; the toolbar gains Commit…/New Changelist….
pub fn local_changes_body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let tree_col = col()
        .key("local-changes-left")
        .grow(50.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(toolbar(s, Mode::Local))
        // The same banner on the Git window's Local Changes tab (one component).
        .children(crate::conflict::banner_el(s, k, "local").into_iter())
        .child(tree_body(s, k, layer, Mode::Local));
    let mut split = row().key("local-changes-split").grow(1.0).min_h(0.0).w_full();
    split = split.child(tree_col);
    if s.commit_panel.diff_preview {
        split = split.child(preview_pane(s, k, "local-changes-preview", layer));
    }
    split
}

/// The embedded diff preview pane (W6): the same DiffEditor as the tab host, `embedded:true`
/// variant (g10 [reference]: tab controls suppressed only; toolbar/labels/counter identical).
/// Side loads spawn on selection (`select`/`activate` call `ensure_preview_model`); this render
/// arm stays &App (no IO in the frame loop). Without exactly one selection: the EmptyState lines
/// (CommitView.tsx:456-458), rendered by the shared view.
fn preview_pane(s: &App, k: &Kit, key: &str, layer: &mut Vec<El>) -> El {
    crate::app::diff_preview_view(s, k, key, layer)
}

/// The Commit window's content tabs (CommitTabs 136-154): "Commit" (id "changes") plus the
/// shelf/stash tabs. W9: the Stash tab carries the live count badge (styles.count,
/// CommitView.module.css:7-10 — `stashCount || undefined`, so 0 renders nothing; the Shelf
/// tab only shows when shelfCount>0 or it is selected — gitTabs.ts:37, the shell has no
/// shelf engine yet so an unselected empty Shelf tab is skipped like the reference).
pub fn commit_tabs(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let stash_count = s.stash_panel.stashes.len();
    let mut bar = row()
        .key("commit-tabs")
        .role("tablist")
        .label("Commit")
        // Hotfix-14 AUDIT #9: Tabs.module.css:15 `.compact { height: 28px }` (variant="compact",
        // GitLog.tsx:173) — was 30; the band IS --h-tab 28 (tokens.css:261, theme::h_tab).
        .h(theme::h_tab())
        .shrink()
        .gap(2.0)
        .pl(8.0)
        .items_center();
    let defs: [(&str, &str, Option<usize>); 3] =
        [("changes", "Commit", None), ("shelf", "Shelf", None), ("stashes", "Stash", Some(stash_count))];
    for (id, label, count) in defs {
        if id == "shelf" && s.commit_panel.tab != "shelf" {
            // Shelf tab hidden unless shelfCount>0 or it is the selected tab (gitTabs.ts:37).
            continue;
        }
        let active = s.commit_panel.tab == id;
        let mut tab = row()
            .key(format!("commit-tab-{id}"))
            .role("tab")
            .label(label.to_string())
            .a11y_selected(active)
            // Hotfix-14 AUDIT #9: tab pill 22 = calc(strip 28 − 6px) (Tabs.module.css:34-36,
            // the min-height 22 floor — GitLog.tsx:173 / CommitView.tsx:143 compact lane); 24→22.
            .h(22.0)
            .shrink()
            .radius(4.0)
            .pl(8.0)
            .pr(8.0)
            .gap(4.0)
            .items_center()
            .child(
                text(label.to_string())
                    .font(k.ty.small)
                    .color(if active { t.fg_strong } else { t.fg_muted })
                    .label(label.to_string()),
            );
        // [decoration] count badge: --fg-subtle, --fs-tiny, AFTER the label; omitted at 0.
        if let Some(c) = count.filter(|x| *x > 0) {
            let cs = c.to_string();
            tab = tab.child(
                text(cs.clone()).key(format!("commit-tab-{id}-count")).font(k.ty.small).color(t.fg_subtle).label(cs),
            );
        }
        // STATE-AUDIT F3: the ACTIVE content tab rides the --bg-tab-selected pill lane
        // (Tabs.module.css:46-48 — the compact variant shares it, GitLog.tsx:173). Pre-fix the
        // active pill had ink emphasis only, no background (measured u6: git-tab-log fill
        // #00000000). Same one-constant lane as the editor strip (F1).
        bar = bar.child(tab.fill(if active { t.bg_tab_selected } else { rune::Color::TRANSPARENT }).hover(t.bg_toolbar_hover).on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.commit_panel.tab = id;
            a.commit_panel.rev += 1;
            if id == "stashes" {
                crate::stash::load_stashes(a);
            }
        }));
    }
    bar
}

/// The Git window's content tab bar (gitTabs.ts:53-63 modal list): Local Changes | Shelf |
/// Stash(count) | Log | Console | Worktrees. W9: the Stash + Console BODIES are real
/// (`stash::stash_body` / `stash::console_body`); the count badge renders per g11
/// [decoration] (`stashCount || undefined`). The shell has no per-log-tab closable rows yet
/// (the reference appends them at runtime, gitTabs.ts:57-59 — NOTE W14).
pub fn git_tabs(s: &App, k: &Kit) -> El {
    let t = theme::tokens();
    let stash_count = s.stash_panel.stashes.len();
    let mut bar = row()
        .key("git-tabs")
        .role("tablist")
        .label("Git")
        // Hotfix-14 AUDIT #9: compact strip band 28 (Tabs.module.css:15; was 30).
        .h(theme::h_tab())
        .shrink()
        .gap(2.0)
        .pl(8.0)
        .items_center();
    let defs: [(&str, &str, Option<usize>); 6] = [
        ("changes", "Local Changes", None),
        ("shelf", "Shelf", None),
        ("stashes", "Stash", Some(stash_count)),
        ("log", "Log", None),
        ("console", "Console", None),
        ("worktrees", "Worktrees", None),
    ];
    for (id, label, count) in defs {
        if id == "shelf" && s.commit_panel.git_tab != "shelf" {
            continue; // gitTabs.ts:37 (no shelf engine yet; hidden unless selected).
        }
        let active = s.commit_panel.git_tab == id;
        let mut tab = row()
            .key(format!("git-tab-{id}"))
            .role("tab")
            .label(label.to_string())
            .a11y_selected(active)
            // Hotfix-14 AUDIT #9: tab pill 22 = calc(strip 28 − 6px) (Tabs.module.css:34-36,
            // the min-height 22 floor — GitLog.tsx:173 / CommitView.tsx:143 compact lane); 24→22.
            .h(22.0)
            .shrink()
            .radius(4.0)
            .pl(8.0)
            .pr(8.0)
            .gap(4.0)
            .items_center()
            .child(
                text(label.to_string())
                    .font(k.ty.small)
                    .color(if active { t.fg_strong } else { t.fg_muted })
                    .label(label.to_string()),
            );
        if let Some(c) = count.filter(|x| *x > 0) {
            let cs = c.to_string();
            tab = tab.child(
                text(cs.clone()).key(format!("git-tab-{id}-count")).font(k.ty.small).color(t.fg_subtle).label(cs),
            );
        }
        // STATE-AUDIT F3 (lane, same as commit_tabs above): active Git tab = --bg-tab-selected.
        bar = bar.child(tab.fill(if active { t.bg_tab_selected } else { rune::Color::TRANSPARENT }).hover(t.bg_toolbar_hover).on_press(move |a: &mut App, _tx: &mut rune::Tx| {
            a.commit_panel.git_tab = id;
            a.commit_panel.rev += 1;
            // [state] entering the Stash tab refreshes the list (store.ts
            // loadStashes / refreshNow, g11 row 46).
            if id == "stashes" {
                crate::stash::load_stashes(a);
            }
            // W10 (g13 [ipc]): the panel's mount effect reloads the worktrees
            // (gitMenuDialogs.tsx:624-626 useEffect on [repos]).
            if id == "worktrees" {
                crate::worktree::load_worktrees(a);
            }
        }));
    }
    bar
}

/// The Git window body: tab bar + the selected tab's content (the modal default puts
/// Local Changes first — gitTabs.ts:55).
pub fn git_body(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let tab = s.commit_panel.git_tab;
    let content = match tab {
        "changes" => local_changes_body(s, k, layer),
        "log" => crate::logview::log_body(s, k, layer),
        // W9 (G12/G11): the real Console + Stash bodies.
        "console" => crate::stash::console_body(s, k, layer),
        "worktrees" => crate::worktree::panel_body(s, k, "wt"),
        "shelf" => placeholder_pane(s, k, "git-shelf", "Shelf arrives with W13"),
        _ => crate::stash::stash_body(s, k, layer),
    };
    col().key("git-body").grow(1.0).min_h(0.0).w_full().child(git_tabs(s, k)).child(content)
}

fn placeholder_pane(s: &App, k: &Kit, key: &str, msg: &str) -> El {
    let _ = s;
    col().key(format!("{key}-body")).role("region").label(msg.to_string()).grow(1.0).min_h(0.0).w_full().pl(8.0).child(
        text(msg.to_string()).key(format!("{key}-placeholder")).font(k.ty.ui).color(theme::tokens().fg_muted).pt(12.0),
    )
}
